//! `hdiff`: differences between files and directories, and unified patches.
#![cfg_attr(not(test), no_main)]

mod columns;
mod compare;
mod content;
mod files;
mod fold;
mod lines;
mod options;
mod patch;
mod render;
mod rows;
mod script;
mod simd;
mod sys;

#[cfg(test)]
mod tests;

use files::{Code, Failure, warn};
use options::{Fault, Options};
use patch::Refusal;
use std::ffi::{c_char, c_int};
use std::sync::LazyLock;

static HELP: LazyLock<String> = LazyLock::new(options::help);

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    let args = unsafe { sys::init(argc, argv) };
    match run(&args) {
        Ok(code) => code,
        Err(Failure::Stdout(e)) => {
            warn(b"", &format!("standard output: {}", sys::message(e)));
            2
        }
        Err(Failure::Input(path, e)) => {
            warn(&path, &format!(": {}", sys::message(e)));
            2
        }
    }
}

/// GNU's two lines for a wrong command line.
fn misuse(text: &str, name: &[u8], end: &str) -> Code {
    let hint = "hdiff: Try 'hdiff --help' for more information.";
    let line = [
        text.as_bytes(),
        name,
        end.as_bytes(),
        b"\n",
        hint.as_bytes(),
    ];
    warn(&line.concat(), "");
    Ok(2)
}

fn run(args: &[Vec<u8>]) -> Code {
    let usage = || {
        sys::warn(format!("{}\n", *HELP).as_bytes());
        Ok(2)
    };
    let print = |s: &str| -> Code {
        sys::write_all(sys::STDOUT, s.as_bytes())?;
        Ok(0)
    };
    let o = match options::parse(args) {
        Ok(o) => o,
        Err(Fault::Help) => return print(&HELP),
        Err(Fault::Version(line)) => return print(&line),
        Err(Fault::Usage) => return usage(),
        Err(Fault::Bad(text)) => return misuse(&text, b"", ""),
        Err(Fault::TooManyLabels) => {
            warn(b"", "too many file label options");
            return Ok(2);
        }
    };
    if o.stat && (o.apply || o.out.is_some()) || !o.apply && (o.check || o.out.is_some()) {
        return usage();
    }
    match &o.operands[..] {
        [] => {
            let last = args.last().map_or(&b"hdiff"[..], |a| a);
            misuse("missing operand after '", last, "'")
        }
        [one] => misuse("missing operand after '", one, "'"),
        [_, _] if o.apply => apply(&o),
        [_, _] => files::run(&o),
        [_, _, extra, ..] => misuse("extra operand '", extra, "'"),
    }
}

fn apply(o: &Options) -> Code {
    let (patch, base) = (&o.operands[0], &o.operands[1]);
    if patch == b"-" && base == b"-" {
        warn(b"", "cannot read both patch and base from standard input");
        return Ok(2);
    }
    let shown = |name: &[u8]| String::from_utf8_lossy(name).into_owned();
    let text = content::read_operand(patch)?;
    let old = content::read_operand(base)?;
    let new = match patch::apply(&old, &text) {
        Ok(new) => new,
        Err(Refusal::Mismatch) => {
            warn(b"", &format!("patch does not apply to {}", shown(base)));
            return Ok(1);
        }
        Err(Refusal::MultiFile) => {
            let text = "names more than one file; apply one at a time";
            warn(b"", &format!("{} {text}", shown(patch)));
            return Ok(2);
        }
        Err(Refusal::Bad) => {
            let text = "is not a readable unified patch";
            warn(b"", &format!("{} {text}", shown(patch)));
            return Ok(2);
        }
    };
    if o.check {
        return Ok(0);
    }
    let Some(path) = &o.out else {
        sys::write_all(sys::STDOUT, &new)?;
        return Ok(0);
    };
    let write = || {
        if path.is_empty() {
            return Err(libc::ENOENT);
        }
        let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC;
        let fd = sys::open(path, flags, 0o666)?;
        sys::write_all(std::os::fd::AsRawFd::as_raw_fd(&fd), &new)
    };
    let name = if path.is_empty() {
        "''".into()
    } else {
        shown(path)
    };
    write().map_err(|e| Failure::Input(name.into_bytes(), e))?;
    Ok(0)
}
