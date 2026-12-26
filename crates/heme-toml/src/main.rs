//! `htoml`: reads, queries, edits and formats TOML.
#![cfg_attr(not(test), no_main)]

mod cst;
mod edit;
mod fmt;
mod json;
mod lex;
mod options;
mod out;
mod parse;
mod path;
mod save;
mod simd;
mod sys;
#[cfg(test)]
mod tests;
mod text;

use edit::Refusal;
use heme_cli as cli;
use options::{Action, Dest, Exit, Input};
use std::ffi::{c_char, c_int};
use std::os::fd::AsRawFd;
use text::{Error, Spec};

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
        Err(Exit::Info(text)) => print(text.as_bytes()),
    };
    result.map_or_else(|f| report(f, 2), |()| 0)
}

/// Prints the message for `fault` and returns the exit code; `invalid` is the one for bad TOML.
/// Every file builds a list of its tables. Without this, macOS keeps the pages of each long one.
#[global_allocator]
static HEAP: heme_alloc::Heap = heme_alloc::Heap;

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

/// Input that is only read, for which a file is mapped instead of copied.
enum Contents {
    Mapped(sys::Map),
    Read(Vec<u8>),
}

impl std::ops::Deref for Contents {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Contents::Mapped(m) => m,
            Contents::Read(v) => v,
        }
    }
}

fn view(file: &Input) -> Result<Contents, Fault> {
    let Some(path) = file else {
        return load(file).map(Contents::Read);
    };
    let read = || {
        let fd = sys::open(path, libc::O_RDONLY, 0)?;
        let text = match sys::Map::new(fd.as_raw_fd()) {
            Some(map) => Contents::Mapped(map),
            // A pipe, or a file that only seems empty, is read through the same descriptor.
            None => Contents::Read(sys::read_all(fd.as_raw_fd(), 0)?),
        };
        sys::close(fd)?;
        Ok(text)
    };
    read().map_err(io(file))
}

fn print(text: &[u8]) -> Result<(), Fault> {
    sys::write_all(sys::STDOUT, text).map_err(|errno| match errno {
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
                let text = view(file)?;
                parse::check(&text, spec).map_err(invalid(file)).map(|_| 0)
            };
            let codes = files
                .iter()
                .map(|f| check(f).unwrap_or_else(|e| report(e, 2)));
            return Ok(codes.max().unwrap_or(0));
        }
        Action::Print { file, tagged } => {
            let text = view(&file)?;
            let mut out = Vec::new();
            parse::to_json(&text, spec, tagged, &mut out).map_err(invalid(&file))?;
            out.push(b'\n');
            print(&out)?;
        }
        Action::Get {
            file,
            tagged,
            path,
            segs,
        } => {
            let text = view(&file)?;
            let mut out = Vec::new();
            let found = parse::select_json(&text, &segs, spec, tagged, &mut out);
            if !found.map_err(invalid(&file))? {
                return Err(Fault::NoValue(path));
            }
            out.push(b'\n');
            print(&out)?;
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
                return target.close().map_err(io(file));
            }
            target.replace(new.as_bytes()).map_err(io(file))
        }
        (Dest::File(path), _) => {
            let new = change(&load(file)?)?;
            save::output(path, new.as_bytes()).map_err(io(&Some(path.clone())))
        }
        (Dest::Stdout | Dest::InPlace, _) => print(change(&load(file)?)?.as_bytes()),
    }
}
