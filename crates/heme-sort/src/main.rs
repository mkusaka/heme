//! `hsort`: a Rust port of Blood's `bsort`. See docs/tools/hsort.md.
mod check;
mod cli;
mod external;
mod general;
mod io;
mod key;
mod simd;
mod sort;
mod sys;

use cli::{Action, Fault, Options, Res};
use external::Limits;
use io::{Input, Sink, Temps};
use key::Plan;
use memmap2::Mmap;
use std::ffi::OsString;
use std::process::ExitCode;

/// Single files at least this large are mapped instead of read.
const MAP_MIN: u64 = 1 << 20;
/// More records than this never count as "a few huge records".
const SPARSE_ROWS: usize = 1 << 15;

fn workers(o: &Options) -> usize {
    match o.parallel {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get().min(8)),
        n => n.min(32) as usize,
    }
}

/// Sorts one large file in place in the page cache. False when it does not fit
/// the budget, before any output was opened.
fn sort_mapped(o: &Options, plan: &Plan, limits: Limits) -> Res<bool> {
    let [path] = &o.files[..] else {
        return Ok(false);
    };
    if io::is_stdin(path) {
        return Ok(false);
    }
    let Ok(Input::File(file)) = Input::open(path) else {
        return Ok(false);
    };
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() >= MAP_MIN)
        || io::output_is_input(o)
    {
        return Ok(false);
    }
    // SAFETY: the mapping is private and read-only, and `-o` was checked not to
    // truncate it. Other processes truncating the input is outside this tool's
    // contract, as upstream.
    let Ok(data) = (unsafe { Mmap::map(&file) }) else {
        return Ok(false);
    };
    let delim = o.delim();
    let mut rows = limits.work.saturating_sub(data.len()) / limits.per_line;
    if rows == 0 {
        if memchr::memchr(delim, &data).is_none_or(|end| end + 1 == data.len()) {
            let mut sink = Sink::output(o);
            sort::emit(&sort::Sorted::Input, &data, delim, 1, &mut sink)?;
            return sink.finish().map(|()| true);
        }
        if o.buffer != 0 || data.len() >= u32::MAX as usize {
            return Ok(false);
        }
        // Everything but the longest record still has to fit.
        let (mut n, mut lo, mut longest) = (0, 0, 0);
        for end in memchr::memchr_iter(delim, &data).chain([data.len()]) {
            (n, longest) = (n + 1, longest.max(end - lo));
            lo = end + 1;
            if n > SPARSE_ROWS {
                return Ok(false);
            }
        }
        if data.len() - longest + n * limits.per_line > limits.work {
            return Ok(false);
        }
        rows = SPARSE_ROWS;
    }
    let Some(sorted) = sort::sort(&data, o, plan, limits.workers, rows) else {
        return Ok(false);
    };
    let mut sink = Sink::output(o);
    sort::emit(&sorted, &data, delim, limits.workers, &mut sink)?;
    sink.finish().map(|()| true)
}

fn run(o: &Options) -> Res<u8> {
    let plan = Plan::new(o);
    let workers = workers(o);
    if o.check != cli::Check::No {
        return Ok(u8::from(!check::run(o, &plan, workers)?));
    }
    if o.merge {
        sys::watch_signals();
        let mut temps = Temps::new(o);
        if let Some(out) = o.output.as_ref().filter(|_| io::output_is_input(o)) {
            // Stage the result, then copy it over the original in place, which
            // keeps the inode, links and permissions.
            let (staged, mut sink) = temps.create()?;
            external::merge_files(o, &plan, Temps::new(o), &mut sink)?;
            sink.finish()?;
            let mut input = Input::open(&staged).map_err(|e| {
                Fault::Io(format!(
                    "cannot open {} ({})",
                    cli::shown(&staged),
                    io::reason(&e)
                ))
            })?;
            let (mut sink, mut buf) = (Sink::file(out), Vec::new());
            while input.read(&mut buf, 1 << 18)? > 0 {
                sink.write(&buf)?;
                buf.clear();
            }
            return sink.finish().map(|()| 0);
        }
        let mut sink = Sink::output(o);
        external::merge_files(o, &plan, temps, &mut sink)?;
        return sink.finish().map(|()| 0);
    }
    let limits = Limits::new(o, workers);
    if sort_mapped(o, &plan, limits)? {
        return Ok(0);
    }
    sys::watch_signals();
    let mut sink = Sink::output(o);
    external::sort_stream(o, &plan, limits, &mut sink)?;
    sink.finish().map(|()| 0)
}

fn print(text: &str) -> Res<u8> {
    let mut sink = Sink::stdout();
    sink.write(text.as_bytes())?;
    sink.finish().map(|()| 0)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let result = cli::parse(&args, sys::nofile(), sys::physical_memory).and_then(|a| match a {
        Action::Help => print(cli::HELP),
        Action::Version => print(cli::VERSION),
        Action::Run(o) => run(&o),
    });
    let hint = "Try 'hsort --help' for more information.";
    let code = match result {
        Ok(code) => code,
        Err(Fault::Usage(msg) | Fault::Io(msg)) => {
            eprintln!("hsort: {msg}");
            2
        }
        Err(Fault::Option(msg)) => {
            eprintln!("hsort: {msg}\n{hint}");
            2
        }
        Err(Fault::Choice { msg, valid }) => {
            eprintln!("hsort: {msg}\nValid arguments are:\n{valid}\n{hint}");
            1
        }
        Err(Fault::Interrupted(signal)) => {
            sys::die_of(signal);
            128 + signal as u8
        }
        Err(Fault::BrokenPipe) => {
            if !sys::sigpipe_was_ignored() {
                sys::die_of(libc::SIGPIPE);
            }
            eprintln!("hsort: write error: Broken pipe");
            2
        }
    };
    ExitCode::from(code)
}
