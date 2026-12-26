//! `htoml`: reads, queries, edits and formats TOML.
#![cfg_attr(not(test), no_main)]

mod cli;
mod cst;
mod edit;
mod fmt;
mod json;
mod lex;
mod options;
mod parse;
mod path;
mod save;
mod sys;
mod text;

use cli::Shell;
use edit::Refusal;
use options::{Action, Dest, Exit, Input};
use parse::Found;
use std::ffi::{c_char, c_int};
use std::os::fd::AsRawFd;
use text::{Error, Spec};

const VERSION: &str = concat!("htoml ", env!("CARGO_PKG_VERSION"), "\n");

enum Fault {
    /// Standard output is a pipe nobody reads.
    Closed,
    Io {
        path: String,
        errno: i32,
    },
    Edit {
        file: String,
        refusal: Refusal,
    },
    NoValue(String),
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    let args = unsafe { sys::init(argc, argv) };
    let result = match options::parse(&args) {
        Ok((action, spec)) => {
            // Decoder test suites want 1 for an invalid document.
            let decoder = matches!(action, Action::Print { tagged: true, .. });
            return run(action, spec).unwrap_or_else(|f| report(f, if decoder { 1 } else { 2 }));
        }
        Err(Exit::Usage(text)) => {
            sys::warn(text.as_bytes());
            return 2;
        }
        Err(Exit::Help(text)) => print(text),
        Err(Exit::Version) => print(VERSION),
        Err(Exit::Completions(shell)) => print(match shell {
            Shell::Bash => include_str!("completions/htoml.bash"),
            Shell::Zsh => include_str!("completions/htoml.zsh"),
            Shell::Fish => include_str!("completions/htoml.fish"),
        }),
    };
    result.map_or_else(|f| report(f, 2), |()| 0)
}

/// Prints the message for `fault` and returns the exit code; `invalid` is the one for bad TOML.
fn report(fault: Fault, invalid: c_int) -> c_int {
    let (text, code) = match fault {
        Fault::Closed => return 0,
        Fault::Io { path, errno } => (format!("{path}: {}", sys::message(errno)), 2),
        Fault::NoValue(path)
        | Fault::Edit {
            refusal: Refusal::NotFound(path),
            ..
        } => (format!("no value at `{path}`"), 1),
        Fault::Edit { file, refusal } => match refusal {
            Refusal::Parse(e) => {
                let Error {
                    line,
                    col,
                    offset,
                    msg,
                } = e;
                let text = format!("{file}:{line}:{col}: {msg} (byte {offset})");
                (text, invalid)
            }
            Refusal::Conflict { path, msg } => (format!("{file}: `{path}`: {msg}"), 2),
            Refusal::NotFound(_) => unreachable!("handled above"),
        },
    };
    sys::warn(format!("htoml: {text}\n").as_bytes());
    code
}

/// `path` with bytes that are not UTF-8 written as `\xNN`.
fn shown(path: &[u8]) -> String {
    let mut out = String::with_capacity(path.len());
    for chunk in path.utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

fn label(file: &Input) -> String {
    file.as_ref().map_or("<stdin>".into(), |f| shown(f))
}

fn io(file: &Input) -> impl Fn(i32) -> Fault {
    move |errno| Fault::Io {
        path: label(file),
        errno,
    }
}

fn invalid(file: &Input) -> impl Fn(Error) -> Fault {
    move |e| Fault::Edit {
        file: label(file),
        refusal: Refusal::Parse(e),
    }
}

fn load(file: &Input) -> Result<Vec<u8>, Fault> {
    let read = || match file {
        None => sys::read_all(0, 0),
        Some(path) => {
            let fd = sys::open(path, libc::O_RDONLY, 0)?;
            let size = sys::fstat(fd.as_raw_fd())?.st_size;
            sys::read_all(fd.as_raw_fd(), size as usize)
        }
    };
    read().map_err(io(file))
}

fn print(text: &str) -> Result<(), Fault> {
    sys::write_all(sys::STDOUT, text.as_bytes()).map_err(|errno| match errno {
        libc::EPIPE => Fault::Closed,
        _ => Fault::Io {
            path: "<stdout>".into(),
            errno,
        },
    })
}

fn run(action: Action, spec: Spec) -> Result<c_int, Fault> {
    match action {
        Action::Check(files) => {
            // Every file is checked; the worst result decides.
            let check = |file: &Input| {
                let text = load(file)?;
                parse::check(&text, spec).map_err(invalid(file)).map(|_| 0)
            };
            let codes = files
                .iter()
                .map(|f| check(f).unwrap_or_else(|e| report(e, 2)));
            return Ok(codes.max().unwrap_or(0));
        }
        Action::Print { file, tagged } => {
            let text = load(&file)?;
            let out = convert(&text, spec, tagged, None).map_err(invalid(&file))?;
            print(&out.expect("the document itself always exists"))?;
        }
        Action::Get {
            file,
            tagged,
            path,
            segs,
        } => {
            let text = load(&file)?;
            let out = convert(&text, spec, tagged, Some(&segs)).map_err(invalid(&file))?;
            print(&out.ok_or(Fault::NoValue(path))?)?;
        }
        Action::Edit { file, ops, dest } => {
            publish(&file, &dest, |text| {
                edit::edit(text, &ops, spec).map_err(|refusal| Fault::Edit {
                    file: label(&file),
                    refusal,
                })
            })?;
        }
        Action::Fmt {
            files,
            check,
            style,
            dest,
        } => {
            let mut code = 0;
            for file in &files {
                let format = |text: &[u8]| fmt::format(text, style, spec).map_err(invalid(file));
                if check {
                    let text = load(file)?;
                    if format(&text)?.as_bytes() != text {
                        sys::warn(format!("htoml: {}: needs formatting\n", label(file)).as_bytes());
                        code = 1;
                    }
                } else {
                    publish(file, &dest, format)?;
                }
            }
            return Ok(code);
        }
    }
    Ok(0)
}

/// Writes what `change` makes of `file` to `dest`.
fn publish(
    file: &Input,
    dest: &Dest,
    change: impl Fn(&[u8]) -> Result<String, Fault>,
) -> Result<(), Fault> {
    match (dest, file) {
        (Dest::InPlace, Some(path)) => {
            let (target, old) = save::Target::open(path).map_err(io(file))?;
            let new = change(&old)?;
            if new.as_bytes() == old {
                return Ok(());
            }
            target.replace(new.as_bytes()).map_err(io(file))
        }
        (Dest::File(path), _) => {
            let new = change(&load(file)?)?;
            save::output(path, new.as_bytes()).map_err(io(&Some(path.clone())))
        }
        (Dest::Stdout | Dest::InPlace, _) => print(&change(&load(file)?)?),
    }
}

/// The document, or the value at `path`, as a line of JSON.
fn convert(
    bytes: &[u8],
    spec: Spec,
    tagged: bool,
    path: Option<&[path::Seg]>,
) -> Result<Option<String>, Error> {
    let raw = parse::decode(bytes)?;
    let text = text::normalize(raw);
    let doc = parse::read(raw, &text, spec, true)?;
    let Some(found) = path.map_or(Some(Found::Table(0)), |p| doc.select(p)) else {
        return Ok(None);
    };
    let mut out = String::with_capacity(if path.is_some() {
        64
    } else {
        raw.len() * 5 / 4
    });
    json::write(&mut out, &doc, found, tagged);
    out.push('\n');
    Ok(Some(out))
}
