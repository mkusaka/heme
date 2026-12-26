//! `hsed`: a POSIX and GNU `sed` for the C locale, a port of Blood's `bsed`.
#![cfg_attr(not(test), no_main)]

mod entry;
mod err;
mod fast;
mod io;
mod needle;
mod regex;
mod script;
mod simd;
mod subst;
mod sys;
#[cfg(test)]
mod tests;
mod translate;
mod vm;

use err::{Res, SedError, os_message};
use io::{InPlace, Output, Reader, WriteFiles};
use script::{Break, Options, Script};
use std::collections::HashMap;
use std::io::Read;
use translate::Dialect;
use vm::{Mode, Outcome, Shared};

const VERSION: &str = concat!("hsed ", env!("CARGO_PKG_VERSION"), "\n");
const HELP: &str = "\
usage: hsed [OPTION]... [SCRIPT] [FILE]...
Interpret a script of editing commands for each FILE.

  -n, --quiet, --silent           suppress automatic printing of pattern space
  -e SCRIPT, --expression=SCRIPT  add SCRIPT to the program
  -f FILE, --file=FILE            add the script read from FILE to the program
  -E, -r, --regexp-extended       use extended regular expressions
  -i[SUFFIX], --in-place[=SUFFIX]  edit files in place, backing up with SUFFIX
  -s, --separate                  treat each FILE as a separate stream
  -z, --null-data                 separate lines with NUL bytes
  -u, --unbuffered                flush output after every line
  -l N, --line-length=N           wrap the l command at N characters (default 70)
      --posix                     disable GNU extensions
      --help                      show this help and exit
      --version                   show the version and exit

If no -e or -f is given, the first operand is the script. With no FILE, or
when FILE is -, read standard input.
";

enum Source {
    Text(Vec<u8>),
    File(String),
}

struct Config {
    quiet: bool,
    dialect: Dialect,
    in_place: Option<String>,
    separate: bool,
    null_data: bool,
    unbuffered: bool,
    posix: bool,
    line_wrap: u64,
    scripts: Vec<Source>,
    files: Vec<String>,
}

enum Command {
    Run(Box<Config>),
    Print(&'static str),
}

fn bad<T>(m: impl Into<String>) -> Res<T> {
    Err(SedError::usage(m))
}

fn utf8(v: Vec<u8>) -> Res<String> {
    String::from_utf8(v).map_err(|_| SedError::usage("invalid UTF-8 byte sequence in argument"))
}

fn line_length(v: &[u8]) -> Res<u64> {
    let shown = String::from_utf8_lossy(v);
    if v.is_empty() || !v.iter().all(u8::is_ascii_digit) {
        return bad(format!("invalid line-length argument: '{shown}'"));
    }
    shown
        .parse()
        .map_err(|_| SedError::usage(format!("line-length argument out of range: '{shown}'")))
}

impl Config {
    /// Applies an option that takes a value.
    fn value(&mut self, flag: u8, v: Vec<u8>) -> Res<()> {
        match flag {
            b'e' => self.scripts.push(Source::Text(v)),
            b'f' => self.scripts.push(Source::File(utf8(v)?)),
            b'l' => self.line_wrap = line_length(&v)?,
            _ => {
                self.separate = true;
                self.in_place = Some(utf8(v)?);
            }
        }
        Ok(())
    }

    /// Applies an option without a value; `false` when there is no such option.
    fn flag(&mut self, flag: u8) -> bool {
        match flag {
            b'n' => self.quiet = true,
            b'E' | b'r' => self.dialect = Dialect::Ere,
            b's' => self.separate = true,
            b'z' => self.null_data = true,
            b'u' => self.unbuffered = true,
            _ => return false,
        }
        true
    }
}

fn parse_args(args: Vec<Vec<u8>>, env_posix: bool) -> Res<Command> {
    let mut c = Config {
        quiet: false,
        dialect: Dialect::Bre,
        in_place: None,
        separate: false,
        null_data: false,
        unbuffered: false,
        posix: env_posix,
        line_wrap: 70,
        scripts: vec![],
        files: vec![],
    };
    let mut operands = vec![];
    let mut only_operands = false;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if only_operands || a == b"-" || a.first() != Some(&b'-') {
            operands.push(a);
            only_operands |= env_posix;
            continue;
        }
        let Some(long) = a.strip_prefix(b"--") else {
            for (i, &f) in a.iter().enumerate().skip(1) {
                if c.flag(f) {
                    continue;
                }
                if !matches!(f, b'e' | b'f' | b'i' | b'l') {
                    let ch = String::from_utf8_lossy(&a[i..=i]);
                    return bad(format!("invalid option -- '{ch}'"));
                }
                let rest = a[i + 1..].to_vec();
                // -i only takes a suffix attached to it.
                let v = if rest.is_empty() && f != b'i' {
                    it.next().ok_or_else(|| {
                        let f = char::from(f);
                        SedError::usage(format!("option requires an argument -- '{f}'"))
                    })?
                } else {
                    rest
                };
                c.value(f, v)?;
                break;
            }
            continue;
        };
        let (name, inline) = match long.iter().position(|b| *b == b'=') {
            Some(p) => (&long[..p], Some(long[p + 1..].to_vec())),
            None => (long, None),
        };
        let value = match name {
            b"expression" => b'e',
            b"file" => b'f',
            b"line-length" => b'l',
            b"in-place" => b'i',
            _ => 0,
        };
        if value != 0 {
            let v = match inline {
                Some(v) => v,
                None if value == b'i' => vec![],
                None => it.next().ok_or_else(|| {
                    let name = String::from_utf8_lossy(name);
                    SedError::usage(format!("option '--{name}' requires an argument"))
                })?,
            };
            c.value(value, v)?;
            continue;
        }
        let known = match long {
            b"" => {
                only_operands = true;
                true
            }
            b"help" => return Ok(Command::Print(HELP)),
            b"version" => return Ok(Command::Print(VERSION)),
            b"posix" => {
                c.posix = true;
                true
            }
            b"quiet" | b"silent" => c.flag(b'n'),
            b"regexp-extended" => c.flag(b'E'),
            b"separate" => c.flag(b's'),
            b"null-data" => c.flag(b'z'),
            b"unbuffered" => c.flag(b'u'),
            _ => false,
        };
        if !known {
            let shown = String::from_utf8_lossy(&a);
            return bad(format!("unrecognized option '{shown}'"));
        }
    }
    let mut operands = operands.into_iter();
    if c.scripts.is_empty() {
        let Some(s) = operands.next() else {
            return bad("no script specified");
        };
        c.scripts.push(Source::Text(s));
    }
    c.files = operands.map(utf8).collect::<Res<_>>()?;
    if c.in_place.is_some() {
        if c.files.is_empty() {
            return bad("no input files");
        }
        if c.files.iter().any(|f| f == "-") {
            return bad("cannot use -i with standard input");
        }
    }
    Ok(Command::Run(Box::new(c)))
}

fn read_script(path: &str) -> Res<Vec<u8>> {
    let mut v = vec![];
    if path == "-" {
        sys::stdin()
            .and_then(|mut f| f.read_to_end(&mut v))
            .map_err(|e| {
                let m = os_message(&e);
                SedError::fatal(format!("couldn't read standard input: {m}"))
            })?;
        return Ok(v);
    }
    std::fs::read(sys::path(path))
        .map_err(|e| SedError::fatal(format!("couldn't open file {path}: {}", os_message(&e))))
}

fn load_script(c: &Config) -> Res<Script> {
    let mut src = vec![];
    // Where each source but the last one ends; text and regexes may not run across.
    let mut breaks = HashMap::new();
    for (i, s) in c.scripts.iter().enumerate() {
        let more = i + 1 < c.scripts.len();
        let physical = match s {
            Source::Text(t) => {
                src.extend_from_slice(t);
                false
            }
            Source::File(p) => {
                let t = read_script(p)?;
                if t.is_empty() {
                    continue;
                }
                src.extend_from_slice(&t);
                t.ends_with(b"\n")
            }
        };
        if more && physical {
            breaks.insert(src.len() - 1, Break::Physical);
        } else if more {
            breaks.insert(src.len(), Break::Synthetic);
            src.push(b'\n');
        }
    }
    let opt = Options {
        dialect: c.dialect,
        posix: c.posix,
        null_data: c.null_data,
        line_wrap: c.line_wrap,
    };
    script::parse(&src, &breaks, opt)
}

fn run_stream(
    script: &mut Script,
    mode: Mode,
    files: &[String],
    out: &mut Output,
    wfiles: &mut WriteFiles,
    shared: &mut Shared,
) -> Res<Outcome> {
    let reader = Reader::new(files, mode.sep, mode.separate, script.uses_last);
    match fast::plan(script, mode, files.len()) {
        Some(plan) => fast::run(script, &plan, mode, reader, out),
        None => vm::run(script, mode, reader, out, wfiles, shared),
    }
}

/// Edits one file whose temporary is open. The temporary goes away unless all went well.
fn edit_in_place(
    script: &mut Script,
    mode: Mode,
    file: &String,
    (target, mut out): (InPlace, Output),
    suffix: &str,
    wfiles: &mut WriteFiles,
    shared: &mut Shared,
) -> Res<Outcome> {
    let one = std::slice::from_ref(file);
    let r = run_stream(script, mode, one, &mut out, wfiles, shared)?;
    if !r.failed {
        InPlace::finish(out)?;
        wfiles.flush()?;
        target.commit(suffix)?;
    }
    Ok(r)
}

/// Edits every file through its own temporary. `q` ends the run after committing its file.
fn run_in_place(
    script: &mut Script,
    mode: Mode,
    files: &[String],
    suffix: &str,
    wfiles: &mut WriteFiles,
) -> Res<u8> {
    let mut shared = Shared::new(script);
    let mut status = 0;
    for file in files {
        let (target, out) = match InPlace::begin(file) {
            Ok(x) => x,
            Err(e) if e.code == 4 => {
                return Err(SedError::fatal(format!("couldn't edit {file}: {}", e.msg)));
            }
            Err(e) => {
                sys::warn(&format!("can't read {file}: {}", e.msg));
                status = if status == 0 { e.code } else { status };
                continue;
            }
        };
        let r = edit_in_place(
            script,
            mode,
            file,
            (target, out),
            suffix,
            wfiles,
            &mut shared,
        )?;
        if status == 0 {
            status = r.code;
        }
        if r.quit {
            break;
        }
    }
    Ok(status)
}

fn run(c: &Config) -> Res<u8> {
    let mut script = load_script(c)?;
    let mode = Mode {
        sep: if c.null_data { 0 } else { b'\n' },
        separate: c.separate,
        posix: c.posix,
        quiet: c.quiet || script.quiet,
        unbuffered: c.unbuffered,
    };
    let mut wfiles = WriteFiles::open(&script.write_files, c.unbuffered)?;
    if let Some(suffix) = &c.in_place {
        let r = run_in_place(&mut script, mode, &c.files, suffix, &mut wfiles);
        let flushed = wfiles.flush();
        return r.and_then(|code| flushed.map(|()| code));
    }
    let mut shared = Shared::new(&script);
    let mut out = Output::stdout();
    let r = run_stream(
        &mut script,
        mode,
        &c.files,
        &mut out,
        &mut wfiles,
        &mut shared,
    )?;
    wfiles.flush()?;
    Ok(r.code)
}

fn start(args: Vec<Vec<u8>>) -> u8 {
    let env_posix = sys::posixly_correct();
    let r = parse_args(args, env_posix).and_then(|cmd| match cmd {
        Command::Run(c) => run(&c),
        Command::Print(text) => match sys::write_stdout(text.as_bytes()) {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                Err(SedError::fatal(format!("write error: {}", os_message(&e))))
            }
            _ => Ok(0),
        },
    });
    r.unwrap_or_else(|e| {
        sys::warn(&e.msg);
        e.code
    })
}

/// The C entry point; see `entry.rs` for why it is not Rust's.
///
/// # Safety
///
/// `argv` must point to `argc` valid NUL-terminated strings, as the system guarantees.
#[cfg(not(test))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: libc::c_int, argv: *const *const libc::c_char) -> libc::c_int {
    entry::prepare();
    // SAFETY: the caller passes the process arguments.
    let args = unsafe { entry::arguments(argc, argv) };
    libc::c_int::from(start(args))
}
