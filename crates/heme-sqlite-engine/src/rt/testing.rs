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
    // Vendor builds change defaults: some keep -wal and -shm on close, or create
    // databases with auto-vacuum or the old schema format, which this engine
    // refuses as Blood does. Ask for stock behaviour; the settings echo lines.
    let sqlite = args.first() == Some(&"sqlite3") && !args.contains(&"-version");
    if sqlite {
        let setup = [
            ".output /dev/null",
            ".filectrl persist_wal 0",
            ".dbconfig legacy_file_format off",
            "PRAGMA auto_vacuum=0",
            ".output stdout",
        ];
        args.splice(1..1, setup.iter().flat_map(|cmd| ["-cmd", cmd]));
    }
    // Files, not pipes: a child left running in the background would keep a
    // pipe open, and Blood waits only for the program itself.
    let dir = TempDir(fresh_dir("run"));
    let file = |name: &str| std::fs::File::create(format!("{}/{name}", dir.0));
    let (out, err) = (format!("{}/out", dir.0), format!("{}/err", dir.0));
    let status = file("out")
        .and_then(|o| Ok((o, file("err")?)))
        .and_then(|(o, e)| {
            std::process::Command::new(&c.program)
                .args(&args)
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
    if sqlite {
        describe_sqlite(&c.args);
    }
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

/// wyhash v4, which one test uses to pick colliding keys.
pub fn wyhash(b: &[u8], seed: u64) -> u64 {
    const P: [u64; 4] = [
        0xa076_1d64_78bd_642f,
        0xe703_7ed1_a0b4_28db,
        0x8ebc_6af0_9c88_c6e3,
        0x5899_65cc_7537_4cc3,
    ];
    let mix = |a: u64, b: u64| {
        let wide = u128::from(a) * u128::from(b);
        wide as u64 ^ (wide >> 64) as u64
    };
    let (words, tail) = b.as_chunks::<8>();
    let mut acc = seed ^ mix(seed ^ P[0], P[1]);
    for w in words {
        acc = mix(u64::from_le_bytes(*w) ^ P[1], acc);
    }
    let mut last = acc ^ (b.len() as u64).wrapping_mul(P[3]);
    if !tail.is_empty() {
        let mut word = [0; 8];
        word[..tail.len()].copy_from_slice(tail);
        last = mix(u64::from_le_bytes(word) ^ P[2], last);
    }
    mix(last ^ P[0], P[1])
}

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

/// Counts this thread's heap allocations for the budget tests.
struct Counting;

thread_local! {
    static ALLOCS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn count() {
    // The allocator outlives thread locals; late calls go uncounted.
    let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
}

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        count();
        // SAFETY: the caller upholds the contract.
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: std::alloc::Layout) -> *mut u8 {
        count();
        // SAFETY: the caller upholds the contract.
        unsafe { std::alloc::System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, n: usize) -> *mut u8 {
        count();
        // SAFETY: the caller upholds the contract.
        unsafe { std::alloc::System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        // SAFETY: the caller upholds the contract.
        unsafe { std::alloc::System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

pub fn heap_allocs() -> u64 {
    ALLOCS.get()
}

/// A file identity from Blood's parts. Unix file numbers have no upper word.
pub fn file_number(dev: u64, inode: u64, inode_hi: u64) -> Option<super::fs::FileId> {
    assert_eq!(inode_hi, 0, "128-bit file numbers exist only on Windows");
    (inode != 0).then_some(super::fs::FileId { dev, ino: inode })
}

/// Tell what wrote the database. The test runner shows this only on failure.
fn describe_sqlite(args: &[String]) {
    let version = std::process::Command::new("sqlite3")
        .arg("-version")
        .output();
    let version = version.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    eprintln!("sqlite3 {}", version.unwrap_or_default());
    for path in args.iter().filter(|a| a.starts_with('/')) {
        if let Ok(bytes) = std::fs::read(path) {
            eprintln!("{path} header {:02x?}", &bytes[..bytes.len().min(100)]);
        }
    }
}

/// Blood's `@budget(max_heap_allocs: n)`: fails when the function it guards
/// allocates more.
#[derive(Debug)]
pub struct AllocBudget {
    start: u64,
    max: u64,
}

impl AllocBudget {
    pub fn new(max: u64) -> Self {
        Self {
            start: heap_allocs(),
            max,
        }
    }
}

impl Drop for AllocBudget {
    fn drop(&mut self) {
        let used = heap_allocs() - self.start;
        if !std::thread::panicking() {
            assert!(
                used <= self.max,
                "{used} allocations, the budget is {}",
                self.max
            );
        }
    }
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
