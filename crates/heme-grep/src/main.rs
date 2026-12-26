//! `hgrep`: a recursive line searcher with ripgrep's flags and output, ported from Blood's bgrep.
mod cache;
mod cli;
mod decode;
mod engine;
mod glob;
mod ignore;
mod multiline;
mod os;
mod output;
mod parallel;
mod regex;
mod search;
mod sink;
mod types;
mod walk;
mod zip;

use cli::{Buffering, ColorWhen, Mmap, Mode, Options, SortKey, Stop};
use engine::Engine;
use output::Totals;
use search::{Carry, Env, Origin};
use sink::{Fail, Flush, Sink};
use std::io::Read;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::MetadataExt;
use std::process::ExitCode;
use std::time::Instant;
use walk::{Found, Run, Walker};

const VERSION: &str = concat!("hgrep ", env!("CARGO_PKG_VERSION"));
const HELP: &str = include_str!("help.txt");

fn fail(text: &str) -> ExitCode {
    eprintln!("hgrep: {text}");
    ExitCode::from(2)
}

/// Prints a finished text, treating a failed standard output as an error.
fn info(text: &str) -> ExitCode {
    match sink::write_stdout(format!("{text}\n").as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&os::error_text(&e)),
    }
}

/// Reads `-f` files into the pattern list; returns whether one of them was stdin.
fn load_patterns(o: &mut Options) -> Result<bool, String> {
    let mut used_stdin = false;
    for f in std::mem::take(&mut o.pattern_files) {
        let mut data = vec![];
        let dash = f == b"-";
        let shown = if dash { &b"<stdin>"[..] } else { &f };
        let read = if dash {
            used_stdin = true;
            std::io::stdin().read_to_end(&mut data).map(|_| ())
        } else {
            std::fs::read(os::path(&f)).map(|d| data = d)
        };
        read.map_err(|e| os::path_error(shown, &e))?;
        let body = data.strip_suffix(b"\n").unwrap_or(&data);
        if data.is_empty() {
            continue;
        }
        for line in body.split(|b| *b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let p = std::str::from_utf8(line).map_err(|_| {
                let shown = String::from_utf8_lossy(shown);
                format!("{shown}: found invalid UTF-8 in pattern")
            })?;
            o.patterns.push(p.to_string());
        }
    }
    o.resolve_case();
    Ok(used_stdin)
}

fn color_enabled(o: &Options, tty: bool) -> bool {
    match o.color {
        ColorWhen::Never => false,
        ColorWhen::Always => true,
        ColorWhen::Auto => {
            tty && std::env::var_os("NO_COLOR").is_none()
                && std::env::var_os("CLICOLOR").is_none_or(|v| v != "0")
                && std::env::var_os("TERM").is_some_and(|v| v != "dumb")
        }
    }
}

/// ripgrep memory-maps named files unless it is given many paths; it never does on macOS.
fn resolve_mmap(o: &Options) -> Mmap {
    if cfg!(target_os = "macos") {
        return Mmap::Never;
    }
    let regular = |r: &Vec<u8>| std::fs::metadata(os::path(r)).is_ok_and(|m| m.is_file());
    match o.mmap {
        Mmap::Auto if !o.implicit_root && o.roots.len() <= 10 && o.roots.iter().all(regular) => {
            Mmap::Always
        }
        Mmap::Auto => Mmap::Never,
        m => m,
    }
}

fn main() -> ExitCode {
    os::reset_sigpipe();
    let args = std::env::args_os().skip(1).map(OsStringExt::into_vec);
    let mut o = match cli::parse(args.collect()) {
        Ok(o) => o,
        Err(Stop::Help) => return info(&format!("{VERSION}\n{HELP}")),
        Err(Stop::Version) => return info(VERSION),
        Err(Stop::TypeList(t)) => return info(&t),
        Err(Stop::Usage(m)) if m.is_empty() => {
            eprintln!("usage: hgrep [OPTIONS] PATTERN [PATH ...]");
            return ExitCode::from(2);
        }
        Err(Stop::Usage(m)) => return fail(&m),
    };
    let from_files = !o.pattern_files.is_empty();
    let stdin_patterns = match load_patterns(&mut o) {
        Ok(b) => b,
        Err(m) => return fail(&m),
    };
    let no_patterns = o.patterns.is_empty() && from_files && !o.invert;
    if o.mode != Mode::Files && (o.limit == Some(0) || no_patterns) {
        return ExitCode::from(1);
    }
    let start = Instant::now();
    let e = match Engine::new(&o) {
        Ok(e) => e,
        Err(r) => return fail(&format!("regex: {} (bytes {}..{})", r.why, r.from, r.to)),
    };
    engine::normalize_multiline(&mut o);
    let tty = os::is_tty(1);
    let color = color_enabled(&o, tty);
    let flush = match o.buffering {
        Buffering::Line => Flush::Eager,
        Buffering::Auto if tty => Flush::Eager,
        _ => Flush::Full,
    };
    let searching = o.mode != Mode::Files;
    let implicit_stdin = o.implicit_root && !stdin_patterns && searching && os::stdin_is_readable();
    let sole_stdin = implicit_stdin || (searching && o.roots == [b"-"]);
    let single = sole_stdin
        || (!o.implicit_root
            && o.roots.len() == 1
            && (o.roots[0] == b"-"
                || std::fs::metadata(os::path(&o.roots[0])).is_ok_and(|m| !m.is_dir())));
    o.resolve_output(tty, single, sole_stdin);
    o.mmap = resolve_mmap(&o);
    let env = Env {
        o: &o,
        e: &e,
        color,
        extends: engine::extends_after_matches(&o),
    };
    let mut run = Run {
        env,
        sink: Sink::new(flush),
        carry: Carry::default(),
        totals: Totals::default(),
        matched: false,
        failed: false,
        workers: parallel::threads(o.threads),
        cache: None,
        held: None,
    };
    if !sole_stdin {
        run.cache = cache::open(&env);
    }
    let result = search_all(&mut run, sole_stdin).and_then(|()| {
        let total = start.elapsed().as_nanos() as u64;
        run.totals.summary(&o, total, &mut run.sink.buf);
        run.sink.flush()
    });
    if let Some(c) = run.cache.take() {
        c.save();
    }
    if let Err(Fail::Write(e)) = result {
        return fail(&os::error_text(&e));
    }
    ExitCode::from(match (run.matched, run.failed) {
        (true, true) if o.quiet => 0,
        (_, true) => 2,
        (true, false) => 0,
        (false, false) => 1,
    })
}

fn search_all(run: &mut Run, sole_stdin: bool) -> sink::Res<()> {
    let o = run.env.o;
    if sole_stdin {
        return run.stdin();
    }
    if o.sorts_by_time() {
        sorted_by_time(run)?;
    } else {
        let mut dirs: Vec<Vec<u8>> = vec![];
        // Runs of directories are walked together; everything else keeps its place.
        let batch = o.sort == SortKey::None && run.workers > 1;
        for r in &o.roots {
            if run.done() {
                break;
            }
            let stdin = r == b"-" && o.mode != Mode::Files;
            let is_dir = if stdin {
                false
            } else {
                match std::fs::metadata(os::path(r)) {
                    Ok(m) => m.is_dir(),
                    Err(e) => {
                        run.failed = true;
                        o.message(&os::path_error(r, &e));
                        continue;
                    }
                }
            };
            if is_dir && batch {
                dirs.push(r.clone());
                continue;
            }
            if !dirs.is_empty() {
                run.dirs(&std::mem::take(&mut dirs))?;
                if run.done() {
                    break;
                }
            }
            if is_dir {
                run.dirs(std::slice::from_ref(r))?;
            } else if stdin {
                run.stdin()?;
            } else {
                run.file(r, Origin::Explicit)?;
            }
        }
        if !dirs.is_empty() && !run.done() {
            run.dirs(&dirs)?;
        }
    }
    if o.implicit_root && o.mode != Mode::Files && run.totals.searches == 0 {
        run.failed = true;
        o.message(
            "No files were searched, which means hgrep probably applied a filter you didn't \
             expect.\nTry running with --no-ignore or --hidden.",
        );
    }
    Ok(())
}

/// `--sort modified|accessed|created`: every path is collected first, because a time is only known
/// after a stat. Equal times fall back to path order.
fn sorted_by_time(run: &mut Run) -> sink::Res<()> {
    let o = run.env.o;
    let time = |m: &std::fs::Metadata| match o.sort {
        SortKey::Accessed => (m.atime(), m.atime_nsec()),
        #[cfg(target_os = "macos")]
        SortKey::Created => {
            use std::os::macos::fs::MetadataExt;
            (m.st_birthtime(), m.st_birthtime_nsec())
        }
        #[cfg(not(target_os = "macos"))]
        SortKey::Created => (m.ctime(), m.ctime_nsec()),
        _ => (m.mtime(), m.mtime_nsec()),
    };
    let mut entries = vec![];
    let mut stdin = false;
    for r in &o.roots {
        if r == b"-" {
            stdin = true;
            continue;
        }
        let meta = match std::fs::metadata(os::path(r)) {
            Ok(m) => m,
            Err(e) => {
                run.failed = true;
                o.message(&os::path_error(r, &e));
                continue;
            }
        };
        if !meta.is_dir() {
            entries.push((time(&meta), r.clone(), Origin::Explicit));
            continue;
        }
        let w = Walker::new(run.env, false);
        for p in w.collect(r) {
            match std::fs::metadata(os::path(&p)) {
                Ok(m) => entries.push((time(&m), p, Origin::Walked)),
                Err(e) => {
                    run.failed = true;
                    o.message(&os::path_error(&p, &e));
                }
            }
        }
        run.failed |= w.failed();
    }
    entries.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    if o.sort_reverse {
        entries.reverse();
    }
    if stdin {
        run.stdin()?;
    }
    run.ordered(move |push| {
        for (_, path, origin) in entries {
            if !push(Found { path, origin }) {
                break;
            }
        }
    })
}
