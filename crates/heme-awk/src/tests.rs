//! Shared parts of the tests ported from Blood's `apps/bawk2`.
//!
//! Each `<name>_tests.blood` file has its counterpart in `tests/<name>.rs`, which is a child
//! of the module it looks into. Programs run against `sys`'s stand-ins for the operating
//! system, as Blood's tests run against its in-memory service layers.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::code::Program;
use crate::{bstr, parser, scan, sys, utf};

mod spine;
mod value_parity;

pub const UTF8: bool = true;
pub const SINGLE: bool = false;

// ---- Heap budgets ----

struct Counting;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

fn count_alloc() {
    // The slot is gone while a thread shuts down; nothing is measured then.
    let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
}

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count_alloc();
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.dealloc(p, l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count_alloc();
        // SAFETY: the caller's guarantees are passed on.
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static HEAP: Counting = Counting;

/// Blood's `@budget(max_heap_allocs: 0)`: runs `f` and checks that it never allocates.
pub fn without_heap<T>(f: impl FnOnce() -> T) -> T {
    let before = ALLOCS.get();
    let r = f();
    assert_eq!(ALLOCS.get(), before, "heap allocations");
    r
}

// ---- Bytes ----

/// The parts of Blood's `Bytes` that the tests build their input with.
pub trait Blob {
    fn push_str(&mut self, s: &str);
    fn push_bytes(&mut self, s: &[u8]);
    fn push_u64(&mut self, n: u64);
}

impl Blob for Vec<u8> {
    fn push_str(&mut self, s: &str) {
        self.extend_from_slice(s.as_bytes());
    }

    fn push_bytes(&mut self, s: &[u8]) {
        self.extend_from_slice(s);
    }

    fn push_u64(&mut self, n: u64) {
        self.push_str(&n.to_string());
    }
}

pub fn lossy(s: impl AsRef<[u8]>) -> String {
    String::from_utf8_lossy(s.as_ref()).into_owned()
}

pub fn eq(a: impl AsRef<[u8]>, b: impl AsRef<[u8]>) -> bool {
    a.as_ref() == b.as_ref()
}

// ---- Files and command lines ----

/// Blood's `MemFs`: a private directory that absolute paths are looked up in.
pub struct MemFs(std::path::PathBuf);

impl MemFs {
    pub fn new() -> MemFs {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("hawk-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("test directory");
        sys::with(|w| {
            *w = sys::World {
                root: Some(dir.clone()),
                ..Default::default()
            };
        });
        MemFs(dir)
    }

    pub fn place(&self, path: &str) -> std::path::PathBuf {
        self.0.join(path.trim_start_matches('/'))
    }

    pub fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        std::fs::write(self.place(path), text).expect("test file");
    }

    pub fn read(&self, path: &str) -> Vec<u8> {
        std::fs::read(self.place(path)).expect("test file")
    }

    pub fn exists(&self, path: &str) -> bool {
        self.place(path).exists()
    }

    pub fn feed(&self, stdin: impl AsRef<[u8]>) {
        let s = stdin.as_ref();
        sys::with(|w| {
            w.stdin = if s.is_empty() {
                vec![]
            } else {
                vec![s.to_vec()]
            }
        });
    }

    /// Runs a whole command line and returns its exit status.
    pub fn exec<A: AsRef<[u8]>>(&self, args: &[A]) -> u8 {
        self.exec_as("bawk2", args)
    }

    pub fn exec_as<A: AsRef<[u8]>>(&self, name: impl AsRef<[u8]>, args: &[A]) -> u8 {
        let args = args.iter().map(|a| a.as_ref().to_vec()).collect();
        crate::run(name.as_ref().to_vec(), args)
    }

    pub fn stdout(&self) -> Vec<u8> {
        sys::with(|w| w.stdout.clone())
    }

    pub fn stderr(&self) -> Vec<u8> {
        sys::with(|w| w.stderr.clone())
    }
}

impl Drop for MemFs {
    fn drop(&mut self) {
        sys::with(|w| *w = sys::World::default());
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs a command line on `stdin`: exit status, standard output and standard error.
pub fn vt_cli<A: AsRef<[u8]>>(
    args: impl AsRef<[A]>,
    stdin: impl AsRef<[u8]>,
) -> (u8, String, String) {
    let fs = MemFs::new();
    fs.feed(stdin);
    let code = fs.exec(args.as_ref());
    (code, lossy(fs.stdout()), lossy(fs.stderr()))
}

// ---- Programs ----

/// Parses and compiles, or returns the message.
pub fn compile_src(src: impl AsRef<[u8]>, utf8: bool, posix: bool) -> Result<Program, String> {
    let (ast, _) = parser::parse(src.as_ref(), posix, utf8, false).map_err(|e| e.msg)?;
    crate::compile(&ast, utf8, posix).map_err(|e| e.msg)
}

/// Runs `src` on `stdin` and returns the exit status, standard output and the error.
///
/// Blood also compares each string slot's count with the references it can reach, and
/// checks that no call frame or iterator is left. Here a string frees itself with its last
/// reference, so a wrong count would show as a string still alive after the run.
pub fn vt_run_balanced(
    src: impl AsRef<[u8]>,
    stdin: impl AsRef<[u8]>,
    posix: bool,
    safe: bool,
) -> (u8, String, Option<String>) {
    vt_run_balanced_enc(src, stdin, UTF8, posix, safe)
}

pub fn vt_run_balanced_enc(
    src: impl AsRef<[u8]>,
    stdin: impl AsRef<[u8]>,
    utf8: bool,
    posix: bool,
    safe: bool,
) -> (u8, String, Option<String>) {
    let live = bstr::live();
    let fs = MemFs::new();
    fs.feed(stdin);
    let r = crate::vm::ported::run_source(src.as_ref(), utf8, posix, safe);
    let out = lossy(fs.stdout());
    assert_eq!(bstr::live(), live, "strings still alive");
    match r {
        Ok(code) => (code, out, None),
        Err(msg) => (2, out, Some(msg)),
    }
}

// ---- Text functions, under their names in Blood ----

pub fn utf_index(hay: impl AsRef<[u8]>, needle: impl AsRef<[u8]>, utf8: bool) -> usize {
    utf::index(hay.as_ref(), needle.as_ref(), utf8)
}

pub fn utf_tolower_into(s: impl AsRef<[u8]>, utf8: bool, out: &mut Vec<u8>) {
    utf::map_case(s.as_ref(), false, utf8, out);
}

pub fn utf_toupper_into(s: impl AsRef<[u8]>, utf8: bool, out: &mut Vec<u8>) {
    utf::map_case(s.as_ref(), true, utf8, out);
}

/// Blood's search takes the positions and values of the two bytes to look for first. `scan`
/// chooses them itself, so they are only checked here.
pub fn find_bytes_from_pair(
    hay: &[u8],
    from: usize,
    needle: impl AsRef<[u8]>,
    p0: usize,
    p1: usize,
    b0: u8,
    b1: u8,
) -> Option<usize> {
    let needle = needle.as_ref();
    let hay = hay.get(from..)?;
    if needle.is_empty() {
        return Some(from);
    }
    assert!(needle[p0] == b0 && needle[p1] == b1);
    let found = if needle.len() == 1 {
        memchr::memchr(needle[0], hay)
    } else {
        scan::Pairs::new(hay, needle).next()
    };
    found.map(|n| from + n)
}
