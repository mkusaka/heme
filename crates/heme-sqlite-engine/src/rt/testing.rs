//! What the upstream tests use from Blood's `std.test` and `std.sys.MemFs`.

use super::fs::IoError;
pub use super::layers::*;
pub use super::sim::*;
pub use super::tape::*;
pub use std::cell::RefCell;
pub use std::rc::Rc;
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

/// A child process to run and capture.
#[derive(Clone, Debug)]
pub struct Command {
    pub program: String,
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

/// Run the program and wait for it, and only for it.
pub fn run_command(c: &Command) -> Result<ProcOutput, IoError> {
    use std::os::unix::process::ExitStatusExt;
    // Files, not pipes: a child left running in the background would keep a
    // pipe open, and Blood waits only for the program itself.
    let dir = TempDir(fresh_dir("run"));
    let file = |name: &str| std::fs::File::create(format!("{}/{name}", dir.0));
    let (out, err) = (format!("{}/out", dir.0), format!("{}/err", dir.0));
    let status = file("out")
        .and_then(|o| Ok((o, file("err")?)))
        .and_then(|(o, e)| {
            std::process::Command::new(&c.program)
                .args(&c.args)
                .stdin(std::process::Stdio::null())
                .stdout(o)
                .stderr(e)
                .status()
        })
        .map_err(std_io(&c.program))?;
    let status = match status.code() {
        Some(code) => Exit::Code(code as u8),
        None => Exit::Signal(status.signal().unwrap_or(0)),
    };
    let text =
        |p: &str| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
    Ok(ProcOutput {
        status,
        stdout: text(&out),
        stderr: text(&err),
    })
}

/// The environment, except that a test's `TMPDIR` is a directory of its own.
pub fn env_var(name: &str) -> Option<String> {
    if name == "TMPDIR" {
        Some(fresh_dir("env"))
    } else {
        std::env::var(name).ok()
    }
}

/// Standard output as the tests replace it (`std.sys.Stdio`).
pub trait Stdio {
    fn write_out(&self, src: &[u8]) -> Result<(), IoError>;
    fn written(&self) -> Vec<u8> {
        Vec::new()
    }
    fn written_text(&self) -> Result<String, super::Malformed> {
        String::from_utf8(self.written()).map_err(|_| super::Malformed)
    }
    fn clear(&self) {}
}

pub static STDIO: Service<dyn Stdio> = Service::new();

#[derive(Debug, Default)]
pub struct Capture(RefCell<Vec<u8>>);

impl Capture {
    pub fn provide() -> Rc<Self> {
        Rc::default()
    }
}

impl Stdio for Capture {
    fn write_out(&self, src: &[u8]) -> Result<(), IoError> {
        self.0.borrow_mut().extend_from_slice(src);
        Ok(())
    }
    fn written(&self) -> Vec<u8> {
        self.0.borrow().clone()
    }
    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// Standard output whose reader has gone.
#[derive(Debug)]
pub struct BrokenPipe;

impl BrokenPipe {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self)
    }
}

impl Stdio for BrokenPipe {
    fn write_out(&self, _src: &[u8]) -> Result<(), IoError> {
        Err(super::fs::io_of(libc::EPIPE, ""))
    }
}

/// A file system with nothing open: closing a made-up descriptor succeeds.
#[derive(Debug)]
pub struct EmptyFs;

impl EmptyFs {
    pub fn provide() -> Rc<Self> {
        Rc::new(Self)
    }
}

impl FsLayer for EmptyFs {
    fn close(&self, _fd: super::fs::Fd) -> Result<(), IoError> {
        Ok(())
    }
}

pub use heme_rt::hash::wyhash;

pub fn parse_u64_text(s: &str) -> Result<u64, super::ParseError> {
    s.parse().map_err(|_| super::ParseError::Malformed)
}

fn std_io(path: &str) -> impl Fn(std::io::Error) -> IoError + '_ {
    move |e| super::fs::io_of(e.raw_os_error().unwrap_or(libc::EIO), path)
}

pub fn remove_tree(path: &str) -> Result<(), IoError> {
    std::fs::remove_dir_all(real_path(path)).map_err(std_io(path))
}

pub fn set_file_mode(fd: super::fs::Fd, mode: u32) -> Result<(), IoError> {
    // SAFETY: the call takes no pointer.
    if unsafe { libc::fchmod(fd.0, mode as libc::mode_t) } != 0 {
        return Err(std_io("")(std::io::Error::last_os_error()));
    }
    Ok(())
}

/// The path with every link followed.
pub fn real_name(path: &str) -> Result<String, IoError> {
    let real = std::fs::canonicalize(real_path(path)).map_err(std_io(path))?;
    Ok(real.to_string_lossy().into_owned())
}

pub use heme_rt::testing::{AllocBudget, Counting, heap_allocs};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// A file identity from Blood's parts. Unix file numbers have no upper word.
pub fn file_number(dev: u64, inode: u64, inode_hi: u64) -> Option<super::fs::FileId> {
    assert_eq!(inode_hi, 0, "128-bit file numbers exist only on Windows");
    (inode != 0).then_some(super::fs::FileId { dev, ino: inode })
}

/// The wall clock as the tests replace it (`std.sys.Clock`).
pub trait Clock {
    fn wall_ns(&self) -> i64;
}

pub static CLOCK: Service<dyn Clock> = Service::new();

/// A wall clock that stands still.
#[derive(Debug)]
pub struct ClockAt(i64);

impl ClockAt {
    pub fn provide(ns: i64) -> Rc<Self> {
        Rc::new(Self(ns))
    }
}

impl Clock for ClockAt {
    fn wall_ns(&self) -> i64 {
        self.0
    }
}
