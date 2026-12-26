//! `hpm`: a process list to sort, filter, and signal, or one plain or JSON snapshot of it.
#![cfg_attr(not(test), no_main)]

mod cli;
mod procs;
mod sys;
mod text;
mod tui;
mod view;

use cli::{Opt, Stop, flag, value};
use procs::{ReadError, Reading, Row, Users};
use std::ffi::{CStr, c_char, c_int};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, ErrorKind, IsTerminal, Write};
use std::os::fd::FromRawFd;
use std::time::Duration;
use text::{bytes, elapsed, json_string, tenths, visible, width};
use view::{Line, SORTS, Sort, View};

const VERSION: &str = concat!("hpm ", env!("CARGO_PKG_VERSION"), "\n");
const HELP: &str = include_str!("help.txt");

const OPTS: &[Opt] = &[
    value("sort", "KEY"),
    flag("reverse"),
    value("filter", "TEXT"),
    flag("tree"),
    flag("json"),
    flag("once"),
    flag("tui"),
    value("interval", "MS"),
    flag("kernel"),
    flag("no-kernel"),
];

/// Time between the two readings of a snapshot, over which CPU use is measured.
const GAP: Duration = Duration::from_millis(200);
const MIN_INTERVAL: u64 = 100;
const MAX_INTERVAL: u64 = 86_400_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Output {
    /// The list on a terminal, a plain snapshot elsewhere.
    Auto,
    Plain,
    Json,
    Tui,
}

/// What a command line asks for.
struct Plan {
    view: View,
    out: Output,
    /// In milliseconds.
    interval: u64,
}

fn plan(args: &[String]) -> Result<Plan, Stop> {
    let hits = cli::parse(OPTS, args)?;
    let interval = cli::number(&hits, "interval", "MS")?.unwrap_or(1500);
    let has = |n: &str| hits.iter().any(|h| h.0 == n);
    let get = |n: &str| hits.iter().rfind(|h| h.0 == n).map(|h| &h.1[..]);
    let key = get("sort").unwrap_or("cpu");
    let sort: Option<Sort> = SORTS.iter().find(|s| s.0 == key).map(|s| s.1);
    let conflict = (has("tui") && (has("json") || has("once")))
        || (has("kernel") && has("no-kernel"))
        || !(1..=MAX_INTERVAL).contains(&interval);
    let Some(sort) = sort.filter(|_| !conflict) else {
        return Err(Stop::Error(format!(
            "hpm: --sort takes cpu, mem, pid, name or start; --json and --once can't go with \
             --tui; --kernel can't go with --no-kernel; --interval must be 1..={MAX_INTERVAL} ms"
        )));
    };
    Ok(Plan {
        view: View {
            sort,
            reverse: has("reverse"),
            filter: get("filter").unwrap_or("").into(),
            tree: has("tree"),
            kernel: has("kernel"),
            own: 0,
        },
        out: if has("json") {
            Output::Json
        } else if has("tui") {
            Output::Tui
        } else if has("once") {
            Output::Plain
        } else {
            Output::Auto
        },
        // Faster refreshes would mostly measure this program.
        interval: interval.max(MIN_INTERVAL),
    })
}

fn plain(rows: &[Row], lines: &[Line]) -> String {
    let widest = |f: &dyn Fn(&Row) -> usize, min: usize| {
        let w = lines.iter().map(|l| f(&rows[l.row]));
        w.max().unwrap_or(0).max(min)
    };
    let pid_w = widest(&|r| r.p.pid.to_string().len(), 3);
    let user_w = widest(&|r| width(&visible(&r.user)), 4);
    let mut out = format!(
        "{:>pid_w$} {:<user_w$}   CPU%  MEM%   RSS  THR S     ELAPSED COMMAND\n",
        "PID", "USER"
    );
    for l in lines {
        let r = &rows[l.row];
        let user = visible(&r.user);
        let pad = user_w - width(&user);
        let _ = writeln!(
            out,
            "{:>pid_w$} {user}{:pad$} {:>6} {:>5} {:>5} {:>4} {} {:>11} {}{}",
            r.p.pid,
            "",
            tenths(r.cpu),
            tenths(r.mem),
            bytes(r.p.rss),
            r.p.threads,
            r.p.state.letter(),
            elapsed(r.elapsed),
            l.guide,
            visible(&r.command())
        );
    }
    out
}

fn json(rows: &[Row], lines: &[Line]) -> String {
    let mut out = String::from("[");
    for (i, l) in lines.iter().enumerate() {
        let r = &rows[l.row];
        out += if i > 0 { ",\n  " } else { "\n  " };
        let _ = write!(out, "{{\"pid\":{},\"ppid\":{},\"user\":", r.p.pid, r.p.ppid);
        json_string(&mut out, &r.user);
        let _ = write!(
            out,
            ",\"uid\":{},\"ruid\":{},\"kernel\":{},\"state\":\"{}\",\"threads\":{},\
             \"cpu_percent\":{},\"rss_bytes\":{},\"mem_percent\":{},\"start_time\":{},\
             \"elapsed_secs\":{},\"depth\":{},\"name\":",
            r.p.uid,
            r.p.ruid,
            r.p.kernel,
            r.p.state.name(),
            r.p.threads,
            tenths(r.cpu),
            r.p.rss,
            tenths(r.mem),
            r.p.start.0,
            r.elapsed,
            l.depth
        );
        json_string(&mut out, &r.p.name);
        out += ",\"command\":";
        json_string(&mut out, &r.command());
        out += ",\"args\":[";
        for (i, a) in r.p.args.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json_string(&mut out, a);
        }
        out += "]}";
    }
    out += if lines.is_empty() { "]\n" } else { "\n]\n" };
    out
}

/// Standard output without a buffer. `std::io::stdout` reports success when the descriptor is
/// closed.
fn stdout() -> io::Result<File> {
    // SAFETY: descriptor 1 is duplicated, so the File owns its own copy.
    unsafe {
        match libc::dup(1) {
            -1 => Err(io::Error::last_os_error()),
            fd => Ok(File::from_raw_fd(fd)),
        }
    }
}

/// Writes all of `s` and returns the exit code and what to say about a failure. A reader that
/// went away is not an error.
fn print_to(out: io::Result<impl Write>, s: &str) -> (u8, Option<String>) {
    match out.and_then(|mut f| f.write_all(s.as_bytes())) {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => {
            let code = e.raw_os_error().unwrap_or(libc::EIO);
            (1, Some(format!("hpm: <stdout>: {}", sys::strerror(code))))
        }
        _ => (0, None),
    }
}

fn print(s: &str) -> u8 {
    let (code, message) = print_to(stdout(), s);
    if let Some(m) = message {
        eprintln!("{m}");
    }
    code
}

fn read_error((code, what): ReadError) -> String {
    format!("hpm: {what}: {}", sys::strerror(code))
}

fn read_failed(e: ReadError) -> u8 {
    eprintln!("{}", read_error(e));
    1
}

/// Runs the interactive view. A failure is the exit code and the message.
fn run_tui(view: View, interval: u64, ops: &tui::Ops) -> Result<(), (u8, String)> {
    tui::run(view, interval, ops).map_err(|e| match e {
        tui::Fail::Read(e) => (1, read_error(e)),
        tui::Fail::NoTerminal => {
            let what = "the interactive view needs a terminal; try --once or --json";
            (2, format!("hpm: {what}"))
        }
    })
}

/// A snapshot of the second reading, with rates since the first.
fn snapshot(view: &View, as_json: bool, first: &Reading, second: &Reading, users: Users) -> String {
    let mut users = users;
    let rows = procs::rows(first, second, &mut users);
    let lines = view::arrange(&rows, view);
    if as_json {
        json(&rows, &lines)
    } else {
        plain(&rows, &lines)
    }
}

fn run_snapshot(view: &View, as_json: bool) -> Result<u8, ReadError> {
    // Only the second reading is shown, so only it needs arguments.
    let first = sys::read(false)?;
    std::thread::sleep(GAP);
    let second = sys::read(true)?;
    let text = snapshot(view, as_json, &first, &second, Users::load());
    Ok(print(&text))
}

fn run(args: &[String]) -> u8 {
    let mut p = match plan(args) {
        Ok(p) => p,
        Err(Stop::Help) => return print(HELP),
        Err(Stop::Version) => return print(VERSION),
        Err(Stop::Completions(s)) => return print(s),
        Err(Stop::Error(e)) => {
            eprintln!("{e}");
            return 2;
        }
    };
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        eprintln!("hpm: only Linux and macOS are supported");
        return 2;
    }
    p.view.own = std::process::id();
    let interactive = match p.out {
        Output::Tui => true,
        Output::Auto => io::stdout().is_terminal(),
        _ => false,
    };
    if !interactive {
        return run_snapshot(&p.view, p.out == Output::Json).unwrap_or_else(read_failed);
    }
    match run_tui(p.view, p.interval, &tui::LIVE) {
        Ok(()) => 0,
        Err((code, message)) => {
            eprintln!("{message}");
            code
        }
    }
}

/// Rust's own startup would open /dev/null in place of a closed stdout and hide the lost output.
#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: the C runtime passes `argc` valid strings, and signal only changes a disposition.
    let args: Vec<String> = unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        (1..argc.max(1) as usize)
            .map(|i| CStr::from_ptr(*argv.add(i)).to_string_lossy().into_owned())
            .collect()
    };
    std::process::exit(run(&args) as i32)
}

#[cfg(test)]
#[path = "main_tests.rs"]
pub mod blood;
