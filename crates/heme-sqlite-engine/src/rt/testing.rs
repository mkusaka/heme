//! What the upstream tests use from Blood's `std.test` and `std.sys.MemFs`.

use super::ToText;
use super::fs::IoError;
use super::fs::{FileKind, Stat};
pub use super::layers::*;
pub use super::sim::*;
use heme_rt::Str;
pub use heme_rt::Tape;
pub use heme_rt::hash::mix64;
pub use heme_rt::sim::disk;
pub use heme_rt::sys::stdio::capture_control as stdout;
pub use heme_rt::testing::property;
pub use std::cell::RefCell;
pub use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

pub type AnyError = Box<dyn std::error::Error>;
pub type TestResult = Result<(), AnyError>;

fn fresh_dir(prefix: &str) -> Str {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // The real path: a symlinked temporary directory would hide sidecar names.
    let base = std::env::temp_dir()
        .canonicalize()
        .expect("a temporary directory");
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(Str::from(format!(
            "heme-engine-{prefix}-{}-{n}",
            std::process::id()
        )));
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                return dir
                    .into_os_string()
                    .into_string()
                    .expect("a UTF-8 path")
                    .into();
            }
            // A killed process with the same number left its directory behind.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("create a fresh test directory: {e}"),
        }
    }
}

/// A directory removed with its contents when the test ends.
#[derive(Debug)]
pub struct TempDir(Str);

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

/// Blood's in-memory file system (`std.sys.MemFs`), while it lives.
pub struct MemRoot {
    _layers: (heme_rt::service::Provided, heme_rt::service::Provided),
}

impl MemRoot {
    #[allow(clippy::new_without_default, reason = "puts a layer in scope")]
    pub fn new() -> Self {
        Self {
            _layers: heme_rt::sys::MemFs::provide(),
        }
    }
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
    pub program: Str,
    pub args: Vec<Str>,
}

#[derive(Debug)]
pub struct ProcOutput {
    pub status: Exit,
    pub stdout: Str,
    pub stderr: Str,
}

pub fn command(program: &str) -> Command {
    Command {
        program: program.to_text(),
        args: Vec::new(),
    }
}

pub fn arg(c: &mut Command, a: &str) {
    c.args.push(a.to_text());
}

/// Run the program and wait for it, and only for it.
pub fn run_command(c: &Command) -> Result<ProcOutput, IoError> {
    use std::os::unix::process::ExitStatusExt;
    // Files, not pipes: a child left running in the background would keep a
    // pipe open, and Blood waits only for the program itself.
    let dir = TempDir(fresh_dir("run"));
    let file = |name: &str| std::fs::File::create(Str::from(format!("{}/{name}", dir.0)));
    let (out, err) = (
        Str::from(format!("{}/out", dir.0)),
        Str::from(format!("{}/err", dir.0)),
    );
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
        .map_err(|e| super::fs::io_of(e.raw_os_error().unwrap_or(libc::EIO), &c.program))?;
    let status = match status.code() {
        Some(code) => Exit::Code(code as u8),
        None => Exit::Signal(status.signal().unwrap_or(0)),
    };
    let text =
        |p: &str| String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
    Ok(ProcOutput {
        status,
        stdout: text(&out).into(),
        stderr: text(&err).into(),
    })
}

/// The environment, except that a test's `TMPDIR` is a directory of its own.
pub fn env_var(name: &str) -> Option<Str> {
    if name == "TMPDIR" {
        Some(fresh_dir("env"))
    } else {
        std::env::var(name).ok().map(Str::from)
    }
}

/// Standard output as the tests replace it (`std.sys.Stdio`).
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

pub fn parse_u64_text(s: &str) -> Result<u64, super::Malformed> {
    s.parse().map_err(|_| super::Malformed { at: 0 })
}

pub fn remove_tree(path: &str) -> Result<(), IoError> {
    heme_rt::sys::fs::remove_tree(path)
}

pub fn set_file_mode(fd: super::fs::Fd, mode: u32) -> Result<(), IoError> {
    heme_rt::os::fchmod(fd.raw, mode).map_err(|e| super::fs::io_of(e.code, ""))
}

/// The path with every link followed.
pub fn real_name(path: &str) -> Result<Str, IoError> {
    heme_rt::sys::fs::resolve(path).map(|p| p.to_text())
}

pub use heme_rt::testing::{AllocBudget, Counting, heap_allocs, heap_bytes};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Another number, and another volume, for a file.
pub trait OtherNumber {
    fn with(self, inode: u64, dev: Option<u64>) -> Self;
}
impl OtherNumber for Stat {
    fn with(self, inode: u64, dev: Option<u64>) -> Self {
        let dev = dev.unwrap_or(self.dev);
        Stat {
            inode,
            inode_hi: 0,
            dev,
            ..self
        }
    }
}
/// The state of a file that a test makes up.
pub fn made_stat(kind: FileKind, len: u64, nlink: u64, mode: u16, id: (u64, u64, u64)) -> Stat {
    let none = heme_rt::Timestamp { ns: 0 };
    Stat {
        kind,
        len,
        modified: none,
        inode: id.1,
        inode_hi: id.2,
        mode,
        dev: id.0,
        changed: none,
        nlink,
    }
}
/// The numbers of a file: its volume, and the lower and the upper word of its own.
pub fn file_number(dev: u64, inode: u64, inode_hi: u64) -> (u64, u64, u64) {
    (dev, inode, inode_hi)
}
