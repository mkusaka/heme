//! Blood's own tests, one by one and under the same names.
//!
//! The standard streams of a test are in memory.
use crate::fuzzy::Matcher;
use crate::options::{self, Exit, Options};
use crate::query::{Case, Query};
use std::cell::RefCell;
use std::ffi::c_int;

mod bfzf;
mod cli_path_fidelity;
mod fuzzy;

#[derive(Default)]
struct Streams {
    stdin: Vec<u8>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    /// What a write to standard output fails with.
    broken: Option<i32>,
}

thread_local! {
    static STREAMS: RefCell<Streams> = RefCell::default();
}

fn streams<T>(f: impl FnOnce(&mut Streams) -> T) -> T {
    STREAMS.with_borrow_mut(f)
}

/// What a write to `fd` returns, or `None` when it is no standard stream.
pub fn write(fd: c_int, data: &[u8]) -> Option<Result<(), i32>> {
    streams(|s| {
        match (fd, s.broken) {
            (1, Some(errno)) => return Some(Err(errno)),
            (1, None) => s.stdout.extend_from_slice(data),
            (2, _) => s.stderr.extend_from_slice(data),
            _ => return None,
        }
        Some(Ok(()))
    })
}
/// Reads from standard input.
pub fn read(buf: &mut [u8]) -> usize {
    streams(|s| {
        let n = buf.len().min(s.stdin.len());
        buf[..n].copy_from_slice(&s.stdin[..n]);
        s.stdin.drain(..n);
        n
    })
}

fn words(args: &[&str]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.as_bytes().to_vec()).collect()
}

/// The exit code and both outputs of a run.
#[derive(Debug, PartialEq)]
struct Ran {
    code: c_int,
    stdout: Vec<u8>,
    stderr: String,
    /// How much of standard input is left.
    left: usize,
}

impl Ran {
    fn stdout(&self) -> &str {
        std::str::from_utf8(&self.stdout).unwrap()
    }
}

fn exec_raw(args: &[Vec<u8>], stdin: &[u8], broken: Option<i32>) -> Ran {
    streams(|s| {
        *s = Streams {
            stdin: stdin.into(),
            broken,
            ..Default::default()
        }
    });
    let code = crate::exec(args);
    let s = streams(std::mem::take);
    Ran {
        code,
        stdout: s.stdout,
        stderr: String::from_utf8(s.stderr).unwrap(),
        left: s.stdin.len(),
    }
}
fn exec(args: impl AsRef<[&'static str]>, stdin: impl AsRef<[u8]>) -> Ran {
    exec_raw(&words(args.as_ref()), stdin.as_ref(), None)
}

/// What a command line asks for.
#[derive(Debug, PartialEq)]
enum Task {
    Run,
    /// Help, the version or a completion script.
    Print(String),
}

/// A command line that is accepted.
struct Parsed {
    task: Task,
    query: String,
    path: String,
    has_file: bool,
    limit: Option<u64>,
    threads: usize,
    mode: Case,
    exact: bool,
    sort: bool,
    score: bool,
    color: bool,
    read0: bool,
    print0: bool,
}

fn options_of(args: &[&str]) -> Options {
    options::parse(&words(args)).unwrap_or_else(|_| panic!("{args:?}"))
}
fn parsed(args: impl AsRef<[&'static str]>) -> Option<Parsed> {
    let (task, o) = match options::parse(&words(args.as_ref())) {
        Ok(o) => (Task::Run, o),
        Err(Exit::Info(text)) => (Task::Print(text), options_of(&[])),
        Err(Exit::Usage | Exit::Bytes(_)) => return None,
    };
    Some(Parsed {
        task,
        query: o.query,
        has_file: o.file.is_some(),
        path: String::from_utf8(o.file.unwrap_or_default()).unwrap(),
        limit: o.limit,
        threads: o.threads,
        mode: o.case,
        exact: o.exact,
        sort: o.sort,
        score: o.score,
        color: o.color,
        read0: o.read0,
        print0: o.print0,
    })
}

/// What is printed for `text`.
fn run_filter<'a>(text: impl AsRef<str>, args: impl AsRef<[&'a str]>) -> String {
    let o = options_of(args.as_ref());
    streams(|s| *s = Streams::default());
    crate::filter(&o, text.as_ref().as_bytes()).unwrap();
    String::from_utf8(streams(std::mem::take).stdout).unwrap()
}

/// The lines without their ends.
fn split_lines(text: &str, separator: u8) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split(char::from(separator)).collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines
}

/// The same as [`run_filter`], line by line and without any of the ways to be fast.
fn oracle_filter<'a>(text: impl AsRef<str>, args: impl AsRef<[&'a str]>) -> String {
    let text = text.as_ref();
    let o = options_of(args.as_ref());
    let separator = if o.read0 { 0 } else { b'\n' };
    let query = Query::parse(&o.query, o.exact, o.case);
    let mut m = Matcher::new();
    let mut score = |line: &[u8]| {
        query.groups.iter().try_fold(0, |total, group| {
            let first = group.iter().find_map(|t| match t.negate {
                true => (!t.is_in(line)).then_some(0),
                false => t.score(&mut m, line),
            });
            first.map(|s| total + s)
        })
    };
    let lines = split_lines(text, separator);
    let ended = text.as_bytes().last() == Some(&separator);
    let mut ranked = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let has_end = ended || i + 1 < lines.len();
        let line = if separator == b'\n' && has_end {
            raw.strip_suffix('\r').unwrap_or(raw)
        } else {
            raw
        };
        if let Some(score) = score(line.as_bytes()) {
            ranked.push((score, line.len(), i, raw));
        }
    }
    if o.sort && !query.groups.is_empty() {
        ranked.sort_by_key(|r| (-r.0, r.1, r.2));
    }
    ranked.truncate(o.limit.map_or(usize::MAX, |n| n as usize));
    let end = if o.print0 { '\0' } else { '\n' };
    let mut out = String::new();
    for (score, _, _, raw) in ranked {
        if o.score {
            out += &format!("{score}\t");
        }
        out += raw;
        out.push(end);
    }
    out
}

/// Counts what the current thread allocates.
struct Counting;

thread_local! {
    static ALLOCATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// SAFETY: every call goes on to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
        // SAFETY: the caller keeps the promises of `alloc`.
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: `p` comes from `alloc`, which is the system allocator.
        unsafe { std::alloc::System.dealloc(p, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// How often `f` allocates.
fn allocations(f: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.get();
    f();
    ALLOCATIONS.get() - before
}
