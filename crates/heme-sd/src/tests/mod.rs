//! Blood's own tests, one Rust test for each, with the same inputs and assertions.
mod class;
mod cli_path_fidelity;
mod literal;
mod pivot;
mod preview;
mod regex;
mod sd;
mod stream;

use crate::buf::Buf;
use crate::compile::compile_engine;
use crate::replace::{Engine, Error, Flags, Found, Scratch, StreamRes};
use crate::stream::Stdio;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::io;
use std::path::Path;

/// Counts the allocations of each thread, for the tests with an allocation budget.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

fn count_one() {
    // The counter is gone while a thread shuts down.
    let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
}

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_one();
        // SAFETY: the caller upholds the contract of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        // SAFETY: `p` came from `System` with this layout.
        unsafe { System.dealloc(p, layout) }
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count_one();
        // SAFETY: `p` came from `System` with this layout.
        unsafe { System.realloc(p, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations(f: impl FnOnce()) -> u64 {
    let before = ALLOCATIONS.get();
    f();
    ALLOCATIONS.get() - before
}

/// `Flags` from the letters of `-f`.
fn flags(letters: &str) -> Flags {
    crate::cli::parse_flags(&[letters.into()]).unwrap()
}

fn try_engine(find: &str, repl: &str, fixed: bool, flags: Flags) -> Result<Engine, Error> {
    compile_engine(find, repl, fixed, flags)
}

fn engine_with(find: &str, repl: &str, fixed: bool, flags: Flags) -> Engine {
    match try_engine(find, repl, fixed, flags) {
        Ok(e) => e,
        Err(Error::Regex(r) | Error::Template(r)) => panic!("{find:?} {repl:?}: {r:?}"),
    }
}

/// The engine for a regex with the default flags.
fn engine(find: &str, repl: &str) -> Engine {
    engine_with(find, repl, false, Flags::default())
}

fn rejects_template(find: &str, repl: &str) -> bool {
    matches!(
        try_engine(find, repl, false, Flags::default()),
        Err(Error::Template(_))
    )
}

fn rejects_regex(find: &str, repl: &str) -> bool {
    matches!(
        try_engine(find, repl, false, Flags::default()),
        Err(Error::Regex(_))
    )
}

/// The rewritten text, empty without a match, and the number of replacements.
fn replace_bytes(e: &Engine, input: impl AsRef<[u8]>, max: u64) -> (Vec<u8>, u64) {
    let mut work = Scratch::default();
    let n = e.replace_bytes(input.as_ref(), max, &mut work);
    (work.buf.text().to_vec(), n)
}

fn run_fixed(
    find: &str,
    repl: &str,
    input: &str,
    fixed: bool,
    flags: Flags,
    max: u64,
) -> (String, u64) {
    let e = engine_with(find, repl, fixed, flags);
    match replace_bytes(&e, input, max) {
        (_, 0) => (input.into(), 0),
        (out, n) => (String::from_utf8(out).unwrap(), n),
    }
}

/// Blood's `run_str` for a regex with the default flags.
fn run_str(find: &str, repl: &str, input: &str, max: u64) -> (String, u64) {
    run_fixed(find, repl, input, false, Flags::default(), max)
}

#[track_caller]
fn assert_run(find: &str, repl: &str, input: &str, count: u64, want: &str) {
    assert_eq!(run_str(find, repl, input, 0), (want.into(), count));
}

fn preview(e: &Engine, input: impl AsRef<[u8]>, max: u64) -> (Found, String) {
    let mut found = Found::default();
    e.preview(input.as_ref(), max, &mut Scratch::default(), &mut found);
    let mut out = vec![];
    crate::preview::append_preview(
        &mut out,
        b"f.txt",
        input.as_ref(),
        &found,
        e,
        &mut crate::preview::Parts::default(),
    );
    (found, String::from_utf8_lossy(&out).into_owned())
}

/// A chunk of a stream: the step and the text it produced.
fn step(
    e: &Engine,
    input: &mut Buf,
    eof: bool,
    max: u64,
    work: &mut Scratch,
) -> (StreamRes, Vec<u8>) {
    let r = e.step_stream_chunk(input.text_mut(), eof, 0, max, work);
    let text = if r.used_out {
        work.buf.text()
    } else {
        &input.text()[..r.consumed]
    };
    (r, text.to_vec())
}

fn buf(data: impl AsRef<[u8]>) -> Buf {
    Buf::from(data.as_ref())
}

fn put_bytes_at(dst: &mut [u8], at: usize, src: impl AsRef<[u8]>) {
    for (d, s) in dst.iter_mut().skip(at).zip(src.as_ref()) {
        *d = *s;
    }
}

/// Standard streams in memory. Reads hand out at most `max_read` bytes.
struct Tape {
    stdin: Vec<u8>,
    pos: usize,
    max_read: usize,
    stdout: Vec<u8>,
    stderr: String,
    read_calls: u64,
    write_calls: u64,
    /// The call from which on reads or writes fail, 0 for never.
    fail_read_at: u64,
    fail_write_at: u64,
    write_error: i32,
}

impl Tape {
    fn new(stdin: impl AsRef<[u8]>, max_read: usize) -> Self {
        Self {
            stdin: stdin.as_ref().to_vec(),
            pos: 0,
            max_read,
            stdout: vec![],
            stderr: String::new(),
            read_calls: 0,
            write_calls: 0,
            fail_read_at: 0,
            fail_write_at: 0,
            write_error: 0,
        }
    }

    /// Every write finds the pipe closed.
    fn epipe() -> Self {
        Self {
            fail_write_at: 1,
            write_error: libc::EPIPE,
            ..Self::new("aaa\n", 4096)
        }
    }

    fn run(&mut self, words: &[&str]) -> u8 {
        crate::run_raw(words.iter().map(|w| w.as_bytes().to_vec()).collect(), self)
    }
}

impl Stdio for Tape {
    fn read_in(&mut self, into: &mut Buf) -> io::Result<usize> {
        self.read_calls += 1;
        if self.fail_read_at > 0 && self.read_calls >= self.fail_read_at {
            return Err(io::Error::from_raw_os_error(libc::EIO));
        }
        let rest = &self.stdin[self.pos..];
        let n = rest.len().min(self.max_read);
        into.push(&rest[..n]);
        self.pos += n;
        Ok(n)
    }

    fn write_out(&mut self, data: &[u8]) -> io::Result<()> {
        self.write_calls += 1;
        if self.fail_write_at > 0 && self.write_calls >= self.fail_write_at {
            return Err(io::Error::from_raw_os_error(self.write_error));
        }
        self.stdout.extend_from_slice(data);
        Ok(())
    }

    fn eprintln(&mut self, line: &str) {
        self.stderr += line;
        self.stderr.push('\n');
    }
}

/// Runs the program in this process: exit code, standard output and standard error.
fn run_cap(words: &[&str], stdin: &str) -> (u8, String, String) {
    let mut t = Tape::new(stdin, 4096);
    let code = t.run(words);
    (code, String::from_utf8(t.stdout).unwrap(), t.stderr)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}
