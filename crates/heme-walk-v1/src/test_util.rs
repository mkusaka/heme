//! What the ported tests take from Blood's `std`: temporary trees, a serial walk over them, and a
//! count of allocations.

use crate::{FileKind, RawOptions, RawWalk};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::OsStr;
use std::ops::Deref;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

/// Counts the allocations of each thread.
struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

fn count() {
    // The counter is gone while a thread ends, and nothing is measured then.
    let _ = ALLOCS.try_with(|allocs| allocs.set(allocs.get() + 1));
}

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller keeps the contract of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System` with `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        // SAFETY: `ptr` came from `System` with `layout`, and the caller checked `new_size`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The allocations of this thread so far.
pub(crate) fn heap_allocs() -> u64 {
    ALLOCS.with(Cell::get)
}

/// The path of a temporary directory, without links, which is removed at the end.
pub(crate) struct TestDir {
    path: Vec<u8>,
    _dir: tempfile::TempDir,
}

impl Deref for TestDir {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.path
    }
}

impl AsRef<[u8]> for TestDir {
    fn as_ref(&self) -> &[u8] {
        &self.path
    }
}

/// An empty directory under `/tmp`, so that no repository of the machine is above it.
pub(crate) fn fresh(name: &str) -> TestDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("heme-walk-{name}-"))
        .tempdir_in("/tmp")
        .unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap();
    TestDir {
        path: path.into_os_string().into_vec(),
        _dir: dir,
    }
}

pub(crate) fn join(dir: impl AsRef<[u8]>, name: impl AsRef<[u8]>) -> Vec<u8> {
    [dir.as_ref(), b"/", name.as_ref()].concat()
}

pub(crate) fn to_path(path: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(path))
}

pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The file calls of Blood's tests, on raw paths.
pub(crate) mod fs {
    use super::to_path;

    pub(crate) fn write(path: impl AsRef<[u8]>, data: impl AsRef<[u8]>) {
        std::fs::write(to_path(path.as_ref()), data).unwrap();
    }

    pub(crate) fn make_dir_all(path: impl AsRef<[u8]>) {
        std::fs::create_dir_all(to_path(path.as_ref())).unwrap();
    }

    pub(crate) fn create_dir(path: impl AsRef<[u8]>) {
        std::fs::create_dir(to_path(path.as_ref())).unwrap();
    }

    pub(crate) fn symlink(target: impl AsRef<[u8]>, link: impl AsRef<[u8]>) {
        std::os::unix::fs::symlink(to_path(target.as_ref()), to_path(link.as_ref())).unwrap();
    }
}

pub(crate) fn one_root(root: impl AsRef<[u8]>) -> RawOptions {
    RawOptions::new([root.as_ref()])
}

/// The relative path of every file the walk still yields.
pub(crate) fn rels_of_files(walk: &mut RawWalk) -> Vec<Vec<u8>> {
    walk.filter(|entry| entry.kind == FileKind::File)
        .map(|entry| entry.rel)
        .collect()
}

/// The relative path of every file, sorted.
pub(crate) fn files(opts: RawOptions) -> Vec<Vec<u8>> {
    let mut rels = rels_of_files(&mut RawWalk::new(opts));
    rels.sort();
    rels
}

/// Fails when the paths are not `want`.
#[track_caller]
pub(crate) fn assert_same(got: &[Vec<u8>], want: &[&str]) {
    let got: Vec<String> = got.iter().map(|path| text(path)).collect();
    assert_eq!(got, want);
}

pub(crate) fn has(paths: &[Vec<u8>], path: &str) -> bool {
    paths.iter().any(|p| p == path.as_bytes())
}

/// The first path that could not be read.
pub(crate) fn bad(walk: &RawWalk) -> Option<Vec<u8>> {
    errors(walk).into_iter().next()
}

/// Every path that could not be read.
pub(crate) fn errors(walk: &RawWalk) -> Vec<Vec<u8>> {
    let errors = walk.all_errors().iter();
    errors.map(|path| path.as_bytes().to_vec()).collect()
}

pub(crate) fn bytes_eq(a: impl AsRef<[u8]>, b: impl AsRef<[u8]>) -> bool {
    a.as_ref() == b.as_ref()
}
