//! jq 1.8 in Rust, ported from Blood's `bjq`. The library exists for the `hjq` binary and its
//! tests; it has no stable interface.
pub mod ast;
pub mod builtins;
pub mod cli;
pub mod eval;
pub mod fast;
pub mod fold;
pub mod format;
pub mod input;
pub mod json;
pub mod jstr;
pub mod libm;
pub mod math;
pub mod num;
pub mod ops;
pub mod origin;
pub mod os;
pub mod parse;
pub mod paths;
pub mod regex;
pub mod stack;
pub mod stream;
pub mod time;
pub mod value;
pub mod write;

use cli::{Bad, Cli, Show};
use eval::{Exc, Run};
use input::{Feed, Source, Stop};
use json::Mode;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use stream::{Output, Session, say};
use value::Value;

fn exit_code(n: i64) -> i32 {
    // jq reports a negative status as success.
    i32::try_from(n.clamp(0, 255)).unwrap_or(0)
}

fn parent(p: &Path) -> PathBuf {
    match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.into(),
        _ => ".".into(),
    }
}

fn execute(c: Cli, name: &str, stack: usize) -> i32 {
    let mut out = Output {
        file: os::standard(1),
        buf: vec![],
        fmt: c.fmt,
        unbuffered: c.unbuffered,
        produced: false,
        truthy: false,
    };
    let text = match c.show {
        Show::Run => None,
        Show::Help => Some(cli::HELP),
        Show::Version => Some(cli::VERSION),
        Show::Build => Some(cli::BUILD),
    };
    if let Some(t) = text {
        out.buf.extend_from_slice(t.as_bytes());
        return match out.flush() {
            // Help is best effort, as in jq.
            Err(e) if c.show != Show::Help => failure(e),
            _ => 0,
        };
    }
    let filter = match &c.filter_file {
        None => c.filter.unwrap_or_else(|| ".".into()),
        Some(p) => match std::fs::read(p) {
            Err(e) => {
                let why = os::error_text(&e);
                say(&format!(
                    "{name}: Could not open {}: {why}\n",
                    input::shown(p)
                ));
                return 2;
            }
            Ok(b) => match String::from_utf8(b) {
                Ok(s) => s,
                Err(_) => {
                    say("jq: error: the filter file is not UTF-8\njq: 1 compile error\n");
                    return 3;
                }
            },
        },
    };
    let libs = parse::Libs {
        dirs: c.libraries.clone(),
        origin: parent(Path::new(name)),
        home: std::env::var_os("HOME").map_or(".".into(), PathBuf::from),
    };
    let mut prog = match parse::compile(&filter, c.vars, &libs) {
        Ok(p) => p,
        Err(f) => {
            say(&(f.text() + "\n"));
            return 3;
        }
    };
    if let Some(p) = &c.filter_file {
        let full = p.canonicalize().unwrap_or(p.clone());
        prog.origin_dir = input::shown(&parent(&full));
    }
    prog.libraries = c.libraries;
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    out.fmt.color = !c.mono && (c.color || (os::is_tty(1) && !no_color));
    let sources = if c.files.is_empty() {
        vec![Source::Stdin]
    } else {
        c.files
    };
    let events = c.fmt.seq || c.mode != Mode::Values;
    let pull = prog.reads_source() || (!c.raw_input && events);
    let feed = if pull {
        Feed::new(sources.clone(), c.raw_input, c.slurp, c.mode, c.fmt.seq)
    } else {
        Feed::new(vec![], false, false, Mode::Values, false)
    };
    // The program lives until exit, so evaluation can borrow it freely.
    let prog = Box::leak(Box::new(prog));
    let mut s = Session::new(
        Run::new(prog, libs, feed, stack::call_depth_cap(stack)),
        out,
        c.slurp,
    );
    let r = if pull {
        s.pulling(c.null_input)
    } else if c.null_input {
        s.deliver(Value::Null).map_err(Stop::Exc)
    } else {
        s.files(&sources, c.raw_input)
    };
    let had_io = s.run.feed.borrow().site.had_io;
    let code = match r {
        Ok(()) => None,
        Err(Stop::Exc(Exc::Halt(n))) => Some(exit_code(if c.exit_status { n.abs() } else { n })),
        Err(Stop::Exc(Exc::Output(m))) => return failure(Exc::Output(m)),
        Err(Stop::Parse(m)) => {
            if let Err(e) = s.out.flush() {
                return failure(e);
            }
            say(&format!("jq: parse error: {m}\n"));
            return if had_io { 2 } else { 5 };
        }
        // `source` reports read errors, and `deliver` evaluation errors.
        Err(Stop::Io(_) | Stop::Exc(_)) => Some(5),
    };
    if let Err(e) = s.out.flush() {
        return failure(e);
    }
    // Exiting frees everything at once.
    let (failed, produced, truthy) = (s.failed, s.out.produced, s.out.truthy);
    std::mem::forget(s);
    match code {
        Some(n) => n,
        None if had_io => 2,
        None if failed => 5,
        None if !c.exit_status => 0,
        None if !produced => 4,
        None => i32::from(!truthy),
    }
}

fn failure(e: Exc) -> i32 {
    if let Exc::Output(m) = e {
        say(&format!("jq: error: writing output failed: {m}\n"));
    }
    2
}

/// Runs the command line of this process and answers its exit code.
fn run(stack: usize) -> i32 {
    let mut argv: Vec<OsString> = std::env::args_os().collect();
    let name = if argv.is_empty() {
        "hjq".into()
    } else {
        argv.remove(0)
    };
    let shown = name.to_string_lossy();
    match cli::parse(&argv) {
        Ok(c) => execute(c, &shown, stack),
        Err(Bad::File(m)) => {
            say(&format!("{shown}: {m}\n"));
            2
        }
        Err(Bad::Usage(m)) => {
            say(&format!(
                "{shown}: {m}\nUse {shown} --help for help with command-line options,\nor see the jq manpage, or online docs  at https://jqlang.github.io/jq\n"
            ));
            2
        }
    }
}

/// The whole program: never returns.
pub fn main() -> ! {
    os::restore_sigpipe();
    // Evaluation recurses natively, so it needs far more stack than the main thread has. The
    // pages are only reserved until they are used.
    for part in [1, 4, 16] {
        let bytes = stack::WANTED_STACK_BYTES / part;
        let t = std::thread::Builder::new().stack_size(bytes);
        if let Ok(t) = t.spawn(move || std::process::exit(run(bytes))) {
            // The thread exits the process; a panic is the only way back.
            let _ = t.join();
            std::process::exit(5);
        }
    }
    say("hjq: cannot allocate a stack\n");
    std::process::exit(5);
}
