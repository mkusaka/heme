//! What the upstream tests use from Blood's `std.test` and `std.sys.MemFs`.

use super::fs::IoError;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

pub type AnyError = Box<dyn std::error::Error>;
pub type TestResult = Result<(), AnyError>;

fn fresh_dir(prefix: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // The real path: a symlinked temporary directory would hide sidecar names.
    let base = std::env::temp_dir()
        .canonicalize()
        .expect("a temporary directory");
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("heme-engine-{prefix}-{}-{n}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => return dir.into_os_string().into_string().expect("a UTF-8 path"),
            // A killed process with the same number left its directory behind.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("create a fresh test directory: {e}"),
        }
    }
}

/// A directory removed with its contents when the test ends.
#[derive(Debug)]
pub struct TempDir(String);

impl TempDir {
    pub fn with_prefix(prefix: &str) -> Result<Self, IoError> {
        Ok(Self(fresh_dir(prefix)))
    }
    pub fn path(&self) -> &str {
        &self.0
    }
    pub fn close_quiet(self) {}
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

thread_local! {
    static ROOT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Stands in for Blood's in-memory file system: while it lives, this thread's
/// absolute paths resolve inside a private temporary directory.
#[derive(Debug)]
pub struct MemRoot {
    _dir: TempDir,
    outer: Option<String>,
}

impl MemRoot {
    #[allow(clippy::new_without_default, reason = "creates a directory")]
    pub fn new() -> Self {
        let dir = TempDir(fresh_dir("mem"));
        // Blood's MemFs starts with these directories.
        std::fs::create_dir(format!("{}/tmp", dir.0)).expect("create /tmp");
        let outer = ROOT.replace(Some(dir.0.clone()));
        Self { _dir: dir, outer }
    }
}

impl Drop for MemRoot {
    fn drop(&mut self) {
        ROOT.set(self.outer.take());
    }
}

/// Whether a [`MemRoot`] is active on this thread.
pub(super) fn in_memory() -> bool {
    ROOT.with_borrow(Option::is_some)
}

/// Where `path` lives while a [`MemRoot`] may be active.
pub(super) fn real_path(path: &str) -> String {
    ROOT.with_borrow(|root| match root {
        Some(root) if path.starts_with('/') && !path.starts_with(root.as_str()) => {
            format!("{root}{path}")
        }
        Some(root) if !path.starts_with('/') => format!("{root}/{path}"),
        _ => {
            // Tests may only touch their own temporary directories.
            assert!(
                path.is_empty() || path == "." || path.contains("/heme-engine-"),
                "a test reached {path} outside its temporary directory"
            );
            path.to_string()
        }
    })
}

/// How a child process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Code(u8),
    Signal(i32),
}

/// A child process to run and capture, such as the stock `sqlite3`.
#[derive(Debug)]
pub struct Command {
    program: String,
    pub args: Vec<String>,
}

#[derive(Debug)]
pub struct ProcOutput {
    pub status: Exit,
    pub stdout: String,
    pub stderr: String,
}

pub fn command(program: &str) -> Command {
    Command {
        program: program.to_string(),
        args: Vec::new(),
    }
}

pub fn arg(c: &mut Command, a: &str) {
    c.args.push(a.to_string());
}

pub fn run_status(c: &Command) -> Result<ProcOutput, IoError> {
    use std::os::unix::process::ExitStatusExt;
    let mut args: Vec<&str> = c.args.iter().map(String::as_str).collect();
    // The build macOS ships keeps -wal and -shm when the last connection closes;
    // turn that off so it acts like stock SQLite. The setting echoes a line.
    if args.first() == Some(&"sqlite3") && !args.contains(&"-version") {
        let quiet = [
            ".output /dev/null",
            ".filectrl persist_wal 0",
            ".output stdout",
        ];
        args.splice(1..1, quiet.iter().flat_map(|cmd| ["-cmd", cmd]));
    }
    let out = std::process::Command::new(&c.program)
        .args(&args)
        .output()
        .map_err(|e| super::fs::io_of(e.raw_os_error().unwrap_or(libc::EIO), &c.program))?;
    let status = match out.status.code() {
        Some(code) => Exit::Code(code as u8),
        None => Exit::Signal(out.status.signal().unwrap_or(0)),
    };
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    Ok(ProcOutput {
        status,
        stdout: text(out.stdout),
        stderr: text(out.stderr),
    })
}
