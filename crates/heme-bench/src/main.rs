//! hbench: a Rust port of Blood's bbench, a statistical benchmark runner for command lines.
mod binary;
mod binfmt;
#[cfg(target_arch = "aarch64")]
mod blake;
mod cli;
mod compare;
mod exec;
mod fmt;
mod host;
mod hw;
mod ingest;
mod inspect;
mod isa;
mod judge;
mod ldd;
mod lock;
mod opt;
mod parity;
mod report;
mod rng;
mod schedule;
mod shell;
mod startup;
mod stats;
mod suite;
#[cfg(test)]
mod tests;
mod types;
mod welch;

use crate::binary::os_text;
use crate::cli::Color;
use crate::opt::Stop;
use std::io::{ErrorKind, IsTerminal, Write};
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Arguments as UTF-8, or a message naming the first bad byte.
fn words() -> Result<Vec<String>, String> {
    let mut out = vec![];
    for (i, a) in std::env::args_os().skip(1).enumerate() {
        out.push(String::from_utf8(a.into_vec()).map_err(|e| {
            let (at, b) = (e.utf8_error().valid_up_to(), e.as_bytes());
            // The offending byte is the one that breaks the sequence, not its lead byte.
            let at = at
                + match e.utf8_error().error_len() {
                    Some(n) if n > 1 => n,
                    Some(_) if b.len() > at + 1 && matches!(b[at], 0xc2..=0xf4) => 1,
                    Some(_) => 0,
                    None => b.len() - at,
                };
            let bad = b.get(at).copied().unwrap_or(0);
            format!(
                "argument {} is not valid UTF-8 (byte {at}: 0x{bad:02x})",
                i + 1
            )
        })?);
    }
    Ok(out)
}

/// Writes to stdout. A reader that hung up is a quiet success.
fn print(text: &str) -> Result<(), u8> {
    match startup::stdout().and_then(|mut o| o.write_all(text.as_bytes())) {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => {
            eprintln!("hbench: <stdout>: {}", os_text(&e));
            Err(2)
        }
        _ => Ok(()),
    }
}

/// Replaces `path` atomically, creating its parent directories.
fn write_file(path: &str, text: &str, flag: &str) -> Result<(), u8> {
    let p = Path::new(path);
    let write = || -> std::io::Result<()> {
        if let Some(d) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d)?;
        }
        let mut tmp = p.as_os_str().to_owned();
        tmp.push(format!(".{}.tmp", std::process::id()));
        let tmp = PathBuf::from(tmp);
        let done = std::fs::File::create_new(&tmp)
            .and_then(|mut f| {
                f.write_all(text.as_bytes())?;
                f.sync_all()
            })
            .and_then(|()| std::fs::rename(&tmp, p));
        if done.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        done
    };
    write().map_err(|e| {
        eprintln!("hbench: failed writing {flag} '{path}': {}", os_text(&e));
        2
    })
}

fn use_color(c: Color) -> bool {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let forced = |k: &str| !matches!(var(k).as_str(), "" | "0");
    match c {
        Color::Never => false,
        Color::Always => true,
        Color::Auto if !var("NO_COLOR").is_empty() => false,
        Color::Auto if forced("FORCE_COLOR") || forced("CLICOLOR_FORCE") => true,
        Color::Auto => {
            var("CLICOLOR") != "0" && var("TERM") != "dumb" && std::io::stdout().is_terminal()
        }
    }
}

/// Runs one command line and returns its exit code.
fn exec_words(words: &[String]) -> u8 {
    run(words).unwrap_or_else(|code| code)
}

fn run(words: &[String]) -> Result<u8, u8> {
    let fail = |code: u8, msg: &str| {
        eprintln!("hbench: {msg}");
        code
    };
    let o = match cli::parse(words) {
        Ok(o) => o,
        Err(Stop::Info(t)) => return print(&t).map(|()| 0),
        Err(Stop::Error(m)) => return Err(fail(2, &m)),
    };
    let (r, code) = suite::run(&o).map_err(|e| fail(e.exit_code(), &e.message))?;
    for n in r.notes.iter().filter(|n| n.starts_with("--hw:")) {
        eprintln!("hbench: {n}");
    }
    if let Some(p) = &o.json {
        let text = serde_json::to_string_pretty(&r).expect("a report always serializes");
        write_file(p, &(text + "\n"), "--json")?;
    }
    if let Some(p) = &o.markdown {
        write_file(p, &report::markdown(&r), "--markdown")?;
    }
    print(&report::terminal(&r, use_color(o.color), o.quiet))?;
    Ok(code)
}

fn main() -> ExitCode {
    ExitCode::from(match words() {
        Ok(w) => exec_words(&w),
        Err(m) => {
            eprintln!("hbench: {m}");
            2
        }
    })
}
