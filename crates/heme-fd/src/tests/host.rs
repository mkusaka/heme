//! What Blood's tests replace in the system: the environment, the standard streams, the zone of
//! the clock, and the right to start a process. Every setting belongs to the test's own thread.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// How standard output answers a write.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stdout {
    Tape,
    /// The error of every write, such as `EPIPE` or `ENOSPC`.
    Fails(i32),
}

/// The seconds east of UTC at an instant, both in seconds.
type Zone = fn(i64) -> i64;

struct Tape {
    out: Vec<u8>,
    err: Vec<u8>,
    stdout: Stdout,
    stderr_fails: bool,
}

/// The streams of the run in progress. Its threads share them, so there is one run at a time.
static TAPE: Mutex<Option<Tape>> = Mutex::new(None);
static RUN: Mutex<()> = Mutex::new(());

thread_local! {
    static ENV: RefCell<HashMap<String, Vec<u8>>> = RefCell::default();
    static TTY: Cell<bool> = const { Cell::new(false) };
    static ZONE: Cell<Option<Zone>> = const { Cell::new(None) };
    static STDOUT: Cell<Stdout> = const { Cell::new(Stdout::Tape) };
    static STDERR_FAILS: Cell<bool> = const { Cell::new(false) };
    static NO_PROCESS: Cell<bool> = const { Cell::new(false) };
    static OUT: RefCell<Vec<u8>> = RefCell::default();
    static ERR: RefCell<Vec<u8>> = RefCell::default();
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A failed test must not fail the others.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `f` and adds what it writes to the tapes of this test.
pub(crate) fn captured<T>(f: impl FnOnce() -> T) -> T {
    let _run = lock(&RUN);
    *lock(&TAPE) = Some(Tape {
        out: Vec::new(),
        err: Vec::new(),
        stdout: STDOUT.get(),
        stderr_fails: STDERR_FAILS.get(),
    });
    let result = f();
    let tape = lock(&TAPE).take().expect("only this run holds the tape");
    OUT.with_borrow_mut(|out| out.extend(tape.out));
    ERR.with_borrow_mut(|err| err.extend(tape.err));
    result
}

pub(crate) fn write_stdout(bytes: &[u8]) -> Option<io::Result<bool>> {
    let mut tape = lock(&TAPE);
    let tape = tape.as_mut()?;
    Some(match tape.stdout {
        Stdout::Tape => {
            tape.out.extend_from_slice(bytes);
            Ok(true)
        }
        _ if bytes.is_empty() => Ok(true),
        Stdout::Fails(libc::EPIPE) => Ok(false),
        Stdout::Fails(code) => Err(io::Error::from_raw_os_error(code)),
    })
}

/// Whether the tape took the bytes.
pub(crate) fn write_stderr(bytes: &[u8]) -> bool {
    match lock(&TAPE).as_mut() {
        Some(tape) => {
            if !tape.stderr_fails {
                tape.err.extend_from_slice(bytes);
            }
            true
        }
        None => false,
    }
}

pub(crate) fn env_var(key: &str) -> Option<Vec<u8>> {
    ENV.with_borrow(|env| env.get(key).cloned())
}

pub(crate) fn is_tty() -> bool {
    TTY.get()
}

pub(crate) fn zone_offset(utc: i64) -> Option<i64> {
    ZONE.get().map(|zone| zone(utc))
}

pub(crate) fn check_process_allowed() {
    assert!(!NO_PROCESS.get(), "unexpected process");
}

pub(super) fn set_env(key: &str, value: impl AsRef<[u8]>) {
    ENV.with_borrow_mut(|env| env.insert(key.into(), value.as_ref().to_vec()));
}

pub(super) fn unset_env(key: &str) {
    ENV.with_borrow_mut(|env| env.remove(key));
}

pub(super) fn set_tty(tty: bool) {
    TTY.set(tty);
}

pub(super) fn set_zone(zone: Zone) {
    ZONE.set(Some(zone));
}

pub(super) fn set_stdout(stdout: Stdout) {
    STDOUT.set(stdout);
}

/// Makes every write to standard error fail, which nothing reports.
pub(super) fn set_stderr_fails(fails: bool) {
    STDERR_FAILS.set(fails);
}

pub(super) fn deny_processes() {
    NO_PROCESS.set(true);
}

pub(super) fn stdout_bytes() -> Vec<u8> {
    OUT.with_borrow(Clone::clone)
}

pub(super) fn stderr_bytes() -> Vec<u8> {
    ERR.with_borrow(Clone::clone)
}

pub(super) fn stdout_text() -> String {
    String::from_utf8(stdout_bytes()).unwrap()
}

pub(super) fn stderr_text() -> String {
    String::from_utf8(stderr_bytes()).unwrap()
}

pub(super) fn clear_stdout() {
    OUT.with_borrow_mut(Vec::clear);
}

pub(super) fn clear_stderr() {
    ERR.with_borrow_mut(Vec::clear);
}
