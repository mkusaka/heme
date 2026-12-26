//! `hsort`: a Rust port of Blood's `bsort`. See docs/tools/hsort.md.
mod cli;
mod compare;
mod engine;
mod external;
mod general;
mod io;
mod key;
mod pool;
mod pow5;
mod radix;
mod simd;
mod stdio;
mod sys;

use cli::{Action, Fault, Options, Res};
use external::Limits;
use io::{Input, Sink, Temps};
use memmap2::Mmap;
use radix::Sorted;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

/// Single files at least this large are mapped instead of read.
const MAP_MIN: u64 = 1 << 20;
/// More records than this never count as "a few huge records".
const SPARSE_ROWS: usize = 1 << 15;

/// Sorts one large file in place in the page cache. False when it does not fit
/// the budget, before any output was opened.
fn sort_mapped(o: &Options, limits: Limits) -> Res<bool> {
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
            engine::emit(&data, &Sorted::Input, o, &mut sink)?;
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
    let Some(sorted) = radix::sort(&data, o, limits.workers, rows) else {
        return Ok(false);
    };
    let mut sink = Sink::output(o);
    engine::emit(&data, &sorted, o, &mut sink)?;
    sink.finish().map(|()| true)
}

/// Rewrites `target` with the bytes of `staged`, without replacing the file.
fn copy_in_place(staged: &Path, target: &Path) -> Res<()> {
    let mut input = Input::open(staged).map_err(|e| {
        let staged = cli::shown(staged);
        Fault::Io(format!("cannot open {staged} ({})", io::reason(&e)))
    })?;
    let (mut sink, mut buf) = (Sink::file(target), Vec::new());
    while input.read(&mut buf, 1 << 18)? > 0 {
        sink.write(&buf)?;
        buf.clear();
    }
    sink.finish()
}

fn run(o: &Options) -> Res<u8> {
    let workers = engine::set_workers(o);
    if o.check != cli::Check::No {
        return Ok(u8::from(!engine::check(o, workers)?));
    }
    if o.merge {
        sys::watch_signals();
        let mut temps = Temps::new(o);
        if let Some(out) = o.output.as_ref().filter(|_| io::output_is_input(o)) {
            // Stage the result, then copy it over the original in place, which
            // keeps the inode, links and permissions.
            let (staged, mut sink) = temps.create()?;
            external::merge_files(o, &mut Temps::new(o), &mut sink)?;
            sink.finish()?;
            copy_in_place(&staged, out)?;
            return Ok(0);
        }
        let mut sink = Sink::output(o);
        external::merge_files(o, &mut temps, &mut sink)?;
        return sink.finish().map(|()| 0);
    }
    let limits = Limits::new(o, workers);
    if sort_mapped(o, limits)? {
        return Ok(0);
    }
    sys::watch_signals();
    let mut sink = Sink::output(o);
    external::sort_stream(o, limits, &mut sink)?;
    sink.finish().map(|()| 0)
}

fn print(text: &str) -> Res<u8> {
    let mut sink = Sink::stdout();
    sink.write(text.as_bytes())?;
    sink.finish().map(|()| 0)
}

/// Runs the command line. Returns the exit code, and the signal to die of.
fn execute(args: &[OsString]) -> (u8, Option<i32>) {
    let result = cli::parse(args, sys::nofile(), sys::physical_memory).and_then(|a| match a {
        Action::Help => print(cli::HELP),
        Action::Version => print(cli::VERSION),
        Action::Run(o) => run(&o),
    });
    let hint = "Try 'hsort --help' for more information.\n";
    let say = |msg: &str| stdio::complain(format!("hsort: {msg}\n").as_bytes());
    match result {
        Ok(code) => (code, None),
        Err(Fault::Usage(msg) | Fault::Io(msg)) => {
            say(&msg);
            (2, None)
        }
        Err(Fault::Option(msg)) => {
            say(&msg);
            stdio::complain(hint.as_bytes());
            (2, None)
        }
        Err(Fault::Choice { msg, valid }) => {
            say(&format!("{msg}\nValid arguments are:\n{valid}"));
            stdio::complain(hint.as_bytes());
            (1, None)
        }
        Err(Fault::Interrupted(signal)) => (128 + signal as u8, Some(signal)),
        Err(Fault::BrokenPipe) if !sys::sigpipe_was_ignored() => (0, Some(libc::SIGPIPE)),
        Err(Fault::BrokenPipe) => {
            say("write error: Broken pipe");
            (2, None)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let (code, signal) = execute(&args);
    if let Some(signal) = signal {
        sys::die_of(signal);
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests;
