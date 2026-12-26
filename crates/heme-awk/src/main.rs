//! `hawk`: POSIX awk, a port of Blood's `bawk`.

// The Rust runtime would ignore SIGPIPE before `main` and lose the inherited action, which
// both this process and its children must keep.
#![cfg_attr(not(test), no_main)]

mod array;
mod ast;
mod bstr;
mod code;
mod compile;
mod format;
mod input;
mod lexer;
mod lru;
mod num;
mod opt;
mod parser;
mod prefilter;
mod record;
mod regex;
mod scan;
mod streams;
mod symbols;
mod sys;
#[cfg(test)]
mod tests;
mod utf;
mod value;
mod vm;

use std::io::Read;
use std::os::unix::ffi::OsStringExt;

use lexer::is_name;
use streams::write_stderr;
use utf::display;
use vm::{Fail, Options, Vm};

const HELP: &str = "usage: hawk [-F fs] [-v var=value] [-f progfile | -e prog | 'prog'] [--posix] [-safe] [--version] [file ...]\n";
/// Upstream's version string, so that programs checking it behave the same.
const VERSION: &str = concat!("hawk ", env!("CARGO_PKG_VERSION"), "\n");
/// Trees deeper than this are compiled on a separate, larger stack.
const DEEP: u32 = 500;

enum Setting {
    Fs(Vec<u8>),
    Var(Vec<u8>, Vec<u8>),
}

enum Part {
    File(Vec<u8>),
    Text(Vec<u8>),
}

struct Cli {
    settings: Vec<Setting>,
    parts: Vec<Part>,
    operands: Vec<Vec<u8>>,
    posix: bool,
    safe: bool,
}

enum Parsed {
    Print(&'static str),
    Run(Cli),
}

fn parse_cli(args: Vec<Vec<u8>>, posix: bool) -> Result<Parsed, String> {
    let mut cli = Cli {
        settings: vec![],
        parts: vec![],
        operands: vec![],
        posix,
        safe: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg.len() <= 1 || arg[0] != b'-' {
            cli.operands.push(arg);
            break;
        }
        match &arg[..] {
            b"--" => break,
            b"-h" | b"--help" => return Ok(Parsed::Print(HELP)),
            b"-V" | b"--version" | b"-version" => return Ok(Parsed::Print(VERSION)),
            b"--posix" => cli.posix = true,
            b"-safe" | b"--safe" | b"--sandbox" => cli.safe = true,
            _ => {
                let missing = match arg[1] {
                    b'F' => "no field separator",
                    b'v' => "no variable argument to -v",
                    b'f' => "no program filename",
                    b'e' => "no program text after -e",
                    _ => return Err(format!("unknown option {}", display(&arg))),
                };
                let value = if arg.len() > 2 {
                    arg[2..].to_vec()
                } else {
                    args.next().ok_or(missing)?
                };
                match arg[1] {
                    b'F' => cli.settings.push(Setting::Fs(value)),
                    b'f' => cli.parts.push(Part::File(value)),
                    b'e' => cli.parts.push(Part::Text(value)),
                    _ => match value.iter().position(|b| *b == b'=') {
                        Some(eq) if is_name(&value[..eq]) => cli
                            .settings
                            .push(Setting::Var(value[..eq].to_vec(), value[eq + 1..].to_vec())),
                        _ => {
                            return Err(format!("invalid -v option argument: {}", display(&value)));
                        }
                    },
                }
            }
        }
    }
    cli.operands.extend(args);
    for s in &mut cli.settings {
        if let Setting::Fs(fs) = s {
            *fs = if !cli.posix && fs == b"t" {
                b"\t".to_vec()
            } else {
                utf::unescape(fs, true)
            };
        }
    }
    if cli.parts.is_empty() {
        if cli.operands.is_empty() {
            return Err("missing program".into());
        }
        cli.parts.push(Part::Text(cli.operands.remove(0)));
    }
    Ok(Parsed::Run(cli))
}

fn say(msg: &str) {
    write_stderr(format!("hawk: {msg}\n").as_bytes());
}

fn say_fail(msg: &str, safe: bool) {
    if safe && !msg.starts_with("safe mode:") {
        say(&format!("safe mode: {msg}"));
    } else {
        say(msg);
    }
}

fn read_stdin(out: &mut Vec<u8>) -> std::io::Result<()> {
    let mut buf = [0; 8192];
    loop {
        match sys::read_stdin(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Joined program text and where each part of it came from.
struct Source {
    text: Vec<u8>,
    /// Name and first line of each part; empty when errors need no file name.
    parts: Vec<(String, u32)>,
}

impl Source {
    fn load(cli: &Cli) -> Result<Source, String> {
        let mut src = Source {
            text: vec![],
            parts: vec![],
        };
        let named = cli.parts.len() > 1 || matches!(cli.parts[0], Part::File(_));
        let mut line = 1;
        for (i, part) in cli.parts.iter().enumerate() {
            if i > 0 {
                src.text.push(b'\n');
            }
            let from = src.text.len();
            let name = match part {
                Part::Text(t) => {
                    src.text.extend_from_slice(t);
                    "<command-line>".to_string()
                }
                Part::File(path) => {
                    let shown = display(path);
                    let read = if path == b"-" || (!cli.posix && path == b"/dev/stdin") {
                        read_stdin(&mut src.text)
                    } else if cli.safe {
                        return Err(format!("safe mode: -f {shown} is disabled"));
                    } else {
                        sys::open(path).and_then(|mut f| f.read_to_end(&mut src.text).map(|_| ()))
                    };
                    read.map_err(|_| format!("can't open file {shown}"))?;
                    shown
                }
            };
            if named {
                src.parts.push((name, line));
                line += memchr::memchr_iter(b'\n', &src.text[from..]).count() as u32 + 1;
            }
        }
        Ok(src)
    }

    fn locate(&self, line: u32) -> String {
        let part = self.parts.iter().rev().find(|p| p.1 <= line);
        match part.or(self.parts.last()) {
            Some((name, first)) => {
                let line = line.saturating_sub(*first) + 1;
                format!("at source line {line} source file {name}")
            }
            None => format!("at source line {line}"),
        }
    }
}

fn compile(
    ast: &ast::Ast,
    utf8: bool,
    posix: bool,
) -> Result<code::Program, symbols::CompileError> {
    if ast.max_depth <= DEEP {
        return compile::compile(ast, utf8, posix);
    }
    let stack = (ast.max_depth as usize * 4096).min(4 << 30) + (16 << 20);
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(s, || compile::compile(ast, utf8, posix))
            .map_err(|_| symbols::CompileError {
                line: 0,
                msg: "program nesting too deep".into(),
            })?
            .join()
            .expect("compiler thread")
    })
}

fn run(name: Vec<u8>, args: Vec<Vec<u8>>) -> u8 {
    run_in(name, args, false)
}

/// With `sandbox`, the program is held to the rules of `-safe`, but it may still come from
/// a file.
fn run_in(name: Vec<u8>, args: Vec<Vec<u8>>, sandbox: bool) -> u8 {
    let posix = sys::var("POSIXLY_CORRECT").is_some();
    let cli = match parse_cli(args, posix) {
        Err(e) => {
            say(&e);
            return 2;
        }
        Ok(Parsed::Print(text)) => {
            let mut out = streams::Streams::new(posix);
            out.out.extend_from_slice(text.as_bytes());
            return match out.flush_out() {
                Ok(()) => 0,
                Err(e) => {
                    say(&e.msg);
                    2
                }
            };
        }
        Ok(Parsed::Run(cli)) => cli,
    };
    let src = match Source::load(&cli) {
        Ok(s) => s,
        Err(e) => {
            say(&e);
            return 2;
        }
    };
    let safe = cli.safe || sandbox;
    let utf8 = utf::detect_utf8(cli.posix);
    let (ast, regexes) = match parser::parse(&src.text, cli.posix, utf8, safe) {
        Ok(p) => p,
        Err(e) if e.safe => {
            say_fail(&e.msg, true);
            return 2;
        }
        Err(e) => {
            say(&format!("syntax error {}: {}", src.locate(e.line), e.msg));
            return 2;
        }
    };
    let prog = match compile(&ast, utf8, cli.posix) {
        Ok(p) => p,
        Err(e) => {
            if e.line > 0 {
                say(&format!("{} {}", e.msg, src.locate(e.line)));
            } else {
                say(&e.msg);
            }
            return 2;
        }
    };
    let opt = Options {
        posix: cli.posix,
        utf8,
        safe,
    };
    let mut vm = Vm::new(&prog, &regexes, opt);
    vm.set_args(&name, cli.operands);
    let setup = cli.settings.into_iter().try_for_each(|s| match s {
        Setting::Fs(fs) => {
            vm.set_fs(&fs);
            Ok(())
        }
        Setting::Var(name, text) => vm.assign_arg(&name, &text),
    });
    let code = match setup.and_then(|()| vm.run()) {
        Ok(code) => code,
        Err(Fail { msg, safe }) => {
            vm.close();
            say_fail(&msg, safe);
            2
        }
    };
    // The process is about to end; freeing every value one by one would only cost time.
    std::mem::forget(vm);
    code
}

fn start() -> i32 {
    let mut args = std::env::args_os().map(OsStringExt::into_vec);
    let name = args.next().unwrap_or_else(|| b"hawk".to_vec());
    run(name, args.collect()).into()
}

#[cfg(not(test))]
#[unsafe(no_mangle)]
pub extern "C" fn main(_: libc::c_int, _: *const *const libc::c_char) -> libc::c_int {
    start()
}

#[cfg(test)]
fn main() {
    std::process::exit(start());
}
