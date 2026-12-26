//! What the tests need from Blood's test runtime: files, processes and captured streams.
use crate::sys::capture::{STREAMS, Streams};
use std::path::Path;
use std::process::Command;

/// A directory of this process alone. Every test makes its own directories in there, and the
/// functions below remove nothing outside of it.
pub(super) fn test_tmp_root() -> String {
    /// Removes the directory once the last test has left it empty.
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir(tmp_root_path());
        }
    }
    thread_local!(static LEAVE: Leave = const { Leave });
    LEAVE.with(|_| tmp_root_path())
}
fn tmp_root_path() -> String {
    let base = std::env::temp_dir().canonicalize().unwrap();
    format!("{}/hdu-test-{}", base.display(), std::process::id())
}
fn owned(path: &str) -> &Path {
    assert!(
        path.starts_with(&test_tmp_root()),
        "not a test path: {path}"
    );
    Path::new(path)
}
pub(super) fn make_dir_all(path: &str) {
    std::fs::create_dir_all(owned(path)).unwrap();
}
pub(super) fn remove_all(path: &str) {
    let path = owned(path);
    let gone = if path.is_dir() && !path.is_symlink() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    if let Err(e) = gone {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{path:?}");
    }
}
pub(super) fn write_text(path: &str, text: impl AsRef<[u8]>) {
    std::fs::write(owned(path), text).unwrap();
}
pub(super) fn read_text(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}
pub(super) fn exists(path: &str) -> bool {
    Path::new(path).exists()
}

/// Runs a program and returns whether it succeeded.
pub(super) fn run_cmd(prog: &str, args: &[&str]) -> bool {
    let done = Command::new(prog).args(args).output();
    done.unwrap().status.success()
}

/// The standard streams of this test. They never are the real ones.
pub(super) mod capture {
    use super::*;

    pub(in super::super) fn with<R>(f: impl FnOnce(&mut Streams) -> R) -> R {
        STREAMS.with_borrow_mut(f)
    }
    pub(in super::super) fn clear_stdout() {
        with(|s| s.out.clear());
    }
    pub(in super::super) fn clear_stderr() {
        with(|s| s.err.clear());
    }
    pub(in super::super) fn stdout_bytes() -> Vec<u8> {
        with(|s| s.out.clone())
    }
    pub(in super::super) fn stdout_text() -> String {
        String::from_utf8(stdout_bytes()).unwrap()
    }
    pub(in super::super) fn stderr_text() -> String {
        with(|s| String::from_utf8(s.err.clone()).unwrap())
    }
    pub(in super::super) fn feed(bytes: &[u8]) {
        with(|s| s.input.extend_from_slice(bytes));
    }
    pub(in super::super) fn stdin_left() -> usize {
        with(|s| s.input.len())
    }
}

/// `text` and then `tail`, as an argument the system passes.
pub(super) fn raw_arg(text: &str, tail: &[u8]) -> Vec<u8> {
    [text.as_bytes(), tail].concat()
}
/// `message` must name argument `index` as the one that is not UTF-8.
pub(super) fn assert_bad_utf8_named(message: &str, index: usize) {
    let want = format!("argument {index} is not valid UTF-8 (byte ");
    assert!(
        message.contains(&want) && !message.contains('\u{fffd}'),
        "{message}"
    );
}

/// A directory that goes with the value.
pub(super) struct TempDir(String);
impl TempDir {
    pub(super) fn with_prefix(prefix: &str) -> TempDir {
        let path = format!("{}/{prefix}", test_tmp_root());
        remove_all(&path);
        make_dir_all(&path);
        TempDir(path)
    }
    pub(super) fn path(&self) -> String {
        self.0.clone()
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        remove_all(&self.0);
    }
}

/// The job of a root, with the sizes this port has.
pub(super) fn root_job(path: impl AsRef<[u8]>, dev: usize, dsize: usize) -> heme_walk::DirJob {
    heme_walk::DirJob::root(path.as_ref(), dev as u64, dsize as u64, false)
}

/// Runs its closure when the scope ends.
pub(super) struct Defer<F: FnMut()>(pub(super) F);
impl<F: FnMut()> Drop for Defer<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Runs a scenario whose result says whether it kept its time limit, and accepts the best of
/// eight runs, because other processes may take the processor at the wrong moment. Shared CI machines
/// have missed a limit three times in a row.
pub(super) fn within_time(scenario: impl Fn() -> bool) {
    assert!(
        (0..8).any(|_| scenario()),
        "over the time limit eight times"
    );
}
