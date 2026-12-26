//! File calls on raw descriptors, retried on `EINTR` (`std.sys.Fs`).

use super::Bytes;
use std::ffi::CString;
use std::sync::atomic::{AtomicU64, Ordering};

/// No offset or length may pass the signed 64-bit range.
pub const MAX_FILE_LEN: u64 = i64::MAX as u64;

/// The most one call asks for: macOS refuses transfers above `i32::MAX`.
const MAX_TRANSFER: usize = 0x7fff_f000;

/// A borrowed or owned descriptor number. It never closes itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fd(pub i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    File,
    Dir,
    Symlink,
    Other,
}

/// Identity of a file while it is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileId {
    pub dev: u64,
    pub ino: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Stat {
    pub kind: FileKind,
    pub len: u64,
    pub nlink: u64,
    pub mode: u32,
    id: Option<FileId>,
}

impl Stat {
    #[cfg(test)]
    pub fn new(kind: FileKind, len: u64, nlink: u64, mode: u32, id: Option<FileId>) -> Self {
        Self {
            kind,
            len,
            nlink,
            mode,
            id,
        }
    }
    #[cfg(test)]
    pub fn with_nlink(self, nlink: u64) -> Self {
        Self { nlink, ..self }
    }
    /// Zero names no inode.
    #[cfg(test)]
    pub fn with_inode(self, ino: u64) -> Self {
        let id = self.id.filter(|_| ino != 0).map(|id| FileId { ino, ..id });
        Self { id, ..self }
    }
    #[cfg(test)]
    pub fn with_dev(self, dev: u64) -> Self {
        Self {
            id: self.id.map(|id| FileId { dev, ..id }),
            ..self
        }
    }
    #[inline]
    pub fn file_id(&self) -> Option<FileId> {
        self.id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoKind {
    NotFound,
    Denied,
    Exists,
    NotDir,
    IsDir,
    Invalid,
    Other(i32),
    NotEmpty,
    TimedOut,
    BrokenPipe,
    UnexpectedEof,
    WouldBlock,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoError {
    pub kind: IoKind,
    pub path: String,
}

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.path)
    }
}
impl std::error::Error for IoError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenHow {
    Read,
    ReadWrite,
    ReadWriteCreate,
    Truncate,
    /// Write-only, and fails when the name exists.
    CreateNew,
}

/// Whole-file (`flock`) and byte-range (`fcntl`) asks that never wait. Both
/// belong to the open file description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlockMode {
    SharedNonBlocking,
    ExclusiveNonBlocking,
    Unlock,
    RangeShared { start: u64, len: u64 },
    RangeExclusive { start: u64, len: u64 },
    RangeTestExclusive { start: u64, len: u64 },
    RangeUnlock { start: u64, len: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncMode {
    /// Data in a crash-consistent order: `fdatasync`, or `F_BARRIERFSYNC` on macOS.
    Ordered,
    /// Through the drive's cache: `fsync`, or `F_FULLFSYNC` on macOS.
    Stable,
}

/// In tests, hand the call to the provided file system, if there is one.
macro_rules! layered {
    ($call:ident($($arg:expr),*)) => {
        #[cfg(test)]
        if let Some(layer) = super::layers::fs_layer() {
            return layer.$call($($arg),*);
        }
    };
}

/// Whether descriptors belong to the kernel rather than a test's file system.
#[cfg(test)]
pub fn native() -> bool {
    layered!(native());
    true
}

fn io_kind(code: i32) -> IoKind {
    match code {
        libc::ENOENT => IoKind::NotFound,
        libc::EPERM | libc::EACCES => IoKind::Denied,
        libc::EEXIST => IoKind::Exists,
        libc::ENOTDIR => IoKind::NotDir,
        libc::EISDIR => IoKind::IsDir,
        libc::ENOTEMPTY => IoKind::NotEmpty,
        libc::EINVAL => IoKind::Invalid,
        libc::ETIMEDOUT => IoKind::TimedOut,
        libc::EPIPE => IoKind::BrokenPipe,
        libc::EAGAIN => IoKind::WouldBlock,
        _ => IoKind::Other(code),
    }
}

pub fn io_error(kind: IoKind, path: &str) -> IoError {
    IoError {
        kind,
        path: path.to_string(),
    }
}

pub fn io_of(code: i32, path: &str) -> IoError {
    IoError {
        kind: io_kind(code),
        path: path.to_string(),
    }
}

fn errno() -> i32 {
    std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or(libc::EIO)
}

/// Run a call that answers -1 on failure, again after `EINTR`.
fn retry(path: &str, mut call: impl FnMut() -> i64) -> Result<u64, IoError> {
    loop {
        let got = call();
        if got >= 0 {
            return Ok(got as u64);
        }
        let code = errno();
        if code != libc::EINTR {
            return Err(io_of(code, path));
        }
    }
}

fn c_path(path: &str) -> Result<CString, IoError> {
    #[cfg(test)]
    let path = &super::testing::real_path(path);
    CString::new(path.as_bytes()).map_err(|_| io_of(libc::EINVAL, path))
}

pub fn open(path: &str, how: OpenHow) -> Result<Fd, IoError> {
    layered!(open(path, how));
    open_mode_os(path, how, 0o644)
}

pub fn open_mode_os(path: &str, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
    layered!(open_mode_os(path, how, mode));
    let name = c_path(path)?;
    let flags = match how {
        OpenHow::Read => libc::O_RDONLY,
        OpenHow::ReadWrite => libc::O_RDWR,
        OpenHow::ReadWriteCreate => libc::O_RDWR | libc::O_CREAT,
        OpenHow::Truncate => libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
        OpenHow::CreateNew => libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
    } | libc::O_CLOEXEC;
    let fd = retry(path, || {
        // SAFETY: `name` is a live NUL-terminated string and `mode` is the
        // variadic argument O_CREAT reads.
        i64::from(unsafe { libc::open(name.as_ptr(), flags, mode as libc::c_uint) })
    })?;
    Ok(Fd(fd as i32))
}

pub fn close(fd: Fd) -> Result<(), IoError> {
    layered!(close(fd));
    // SAFETY: closing a descriptor number reads no memory of ours.
    if unsafe { libc::close(fd.0) } != 0 {
        let code = errno();
        // The descriptor is gone even when the call was interrupted.
        if code != libc::EINTR {
            return Err(io_of(code, ""));
        }
    }
    Ok(())
}

pub fn close_quiet(fd: Fd) {
    let _ = close(fd);
}

#[allow(
    clippy::unnecessary_cast,
    reason = "field widths differ between systems"
)]
fn stat_of(st: &libc::stat) -> Stat {
    let kind = match st.st_mode & libc::S_IFMT {
        libc::S_IFREG => FileKind::File,
        libc::S_IFDIR => FileKind::Dir,
        libc::S_IFLNK => FileKind::Symlink,
        _ => FileKind::Other,
    };
    let id = FileId {
        dev: st.st_dev as u64,
        ino: st.st_ino as u64,
    };
    Stat {
        kind,
        len: st.st_size.max(0) as u64,
        nlink: st.st_nlink as u64,
        mode: st.st_mode as u32 & 0o7777,
        // Zero names no inode.
        id: (id.ino != 0).then_some(id),
    }
}

/// `lstat`: a symlink answers for itself.
pub fn stat(path: &str) -> Result<Stat, IoError> {
    layered!(stat(path));
    let name = c_path(path)?;
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    retry(path, || {
        // SAFETY: `name` is NUL-terminated and `st` has room for one `stat`.
        i64::from(unsafe { libc::lstat(name.as_ptr(), st.as_mut_ptr()) })
    })?;
    // SAFETY: the call succeeded, so it filled `st`.
    Ok(stat_of(&unsafe { st.assume_init() }))
}

/// `stat`: a symlink answers for its target.
pub fn stat_follow(path: &str) -> Result<Stat, IoError> {
    layered!(stat_follow_os(path));
    let name = c_path(path)?;
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    retry(path, || {
        // SAFETY: `name` is NUL-terminated and `st` has room for one `stat`.
        i64::from(unsafe { libc::stat(name.as_ptr(), st.as_mut_ptr()) })
    })?;
    // SAFETY: the call succeeded, so it filled `st`.
    Ok(stat_of(&unsafe { st.assume_init() }))
}

/// Write all of `src` to standard output.
pub fn write_out(src: &[u8]) -> Result<(), IoError> {
    #[cfg(test)]
    if let Some(out) = super::layers::active(&super::testing::STDIO) {
        return out.write_out(src);
    }
    write_all(Fd(libc::STDOUT_FILENO), src)
}

pub fn stat_fd(fd: Fd) -> Result<Stat, IoError> {
    layered!(stat_fd(fd));
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    retry("", || {
        // SAFETY: `st` has room for one `stat`.
        i64::from(unsafe { libc::fstat(fd.0, st.as_mut_ptr()) })
    })?;
    // SAFETY: the call succeeded, so it filled `st`.
    Ok(stat_of(&unsafe { st.assume_init() }))
}

/// Append up to `n` bytes from offset `at` to `dst`; zero means end of file.
pub fn read_at(fd: Fd, at: u64, n: u64, dst: &mut Bytes) -> Result<u64, IoError> {
    layered!(read_at(fd, at, n, dst));
    if at > MAX_FILE_LEN || n > MAX_FILE_LEN - at {
        return Err(io_of(libc::EINVAL, ""));
    }
    let want = (n as usize).min(MAX_TRANSFER);
    dst.reserve(want);
    let spare = dst.spare_capacity_mut();
    let got = retry("", || {
        // SAFETY: `reserve` left at least `want` spare bytes at this pointer.
        unsafe { libc::pread(fd.0, spare.as_mut_ptr().cast(), want, at as libc::off_t) as i64 }
    })?;
    // SAFETY: the kernel initialized the first `got` spare bytes, `got <= want`.
    unsafe { dst.set_len(dst.len() + got as usize) };
    Ok(got)
}

/// Write all of `src` at offset `at` and answer its length.
pub fn write_at(fd: Fd, at: u64, src: &[u8]) -> Result<u64, IoError> {
    layered!(write_at(fd, at, src));
    if at > MAX_FILE_LEN || src.len() as u64 > MAX_FILE_LEN - at {
        return Err(io_of(libc::EINVAL, ""));
    }
    let mut done = 0;
    while done < src.len() {
        let rest = &src[done..];
        let want = rest.len().min(MAX_TRANSFER);
        let off = at + done as u64;
        // SAFETY: `rest` holds at least `want` readable bytes.
        let got = retry("", || unsafe {
            libc::pwrite(fd.0, rest.as_ptr().cast(), want, off as libc::off_t) as i64
        })?;
        if got == 0 {
            return Err(io_of(libc::EIO, ""));
        }
        done += got as usize;
    }
    Ok(done as u64)
}

/// Write all of `src` at the descriptor's own position.
pub fn write_all(fd: Fd, src: &[u8]) -> Result<(), IoError> {
    layered!(write_all(fd, src));
    let mut rest = src;
    while !rest.is_empty() {
        let want = rest.len().min(MAX_TRANSFER);
        // SAFETY: `rest` holds at least `want` readable bytes.
        let got = retry("", || unsafe {
            libc::write(fd.0, rest.as_ptr().cast(), want) as i64
        })?;
        if got == 0 {
            return Err(io_of(libc::EIO, ""));
        }
        rest = &rest[got as usize..];
    }
    Ok(())
}

pub fn truncate(fd: Fd, len: u64) -> Result<(), IoError> {
    layered!(truncate(fd, len));
    if len > MAX_FILE_LEN {
        return Err(io_of(libc::EINVAL, ""));
    }
    retry("", || {
        // SAFETY: the call takes no pointer.
        i64::from(unsafe { libc::ftruncate(fd.0, len as libc::off_t) })
    })?;
    Ok(())
}

fn fsync(fd: Fd) -> Result<(), IoError> {
    // SAFETY: the call takes no pointer.
    retry("", || i64::from(unsafe { libc::fsync(fd.0) }))?;
    Ok(())
}

/// The macOS flush `cmd`, or a plain `fsync` where the volume has no such call.
#[cfg(target_os = "macos")]
fn fcntl_or_fsync(fd: Fd, cmd: i32) -> Result<(), IoError> {
    // SAFETY: neither flush command reads its argument.
    match retry("", || i64::from(unsafe { libc::fcntl(fd.0, cmd, 0) })) {
        Err(e) if e.kind == IoKind::Invalid || e.kind == IoKind::Other(libc::ENOTSUP) => fsync(fd),
        got => got.map(|_| ()),
    }
}

pub fn sync(fd: Fd, how: SyncMode) -> Result<(), IoError> {
    layered!(sync(fd, how));
    #[cfg(target_os = "macos")]
    {
        fcntl_or_fsync(
            fd,
            match how {
                SyncMode::Ordered => libc::F_BARRIERFSYNC,
                SyncMode::Stable => libc::F_FULLFSYNC,
            },
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        match how {
            SyncMode::Ordered => {
                // SAFETY: the call takes no pointer.
                retry("", || i64::from(unsafe { libc::fdatasync(fd.0) }))?;
                Ok(())
            }
            SyncMode::Stable => fsync(fd),
        }
    }
}

/// Flush a directory's entries. A file system that cannot counts as done.
pub fn sync_dir_os(dir: &str) -> Result<(), IoError> {
    layered!(sync_dir_os(dir));
    let at = if dir.is_empty() { "." } else { dir };
    let name = c_path(at)?;
    let fd = retry(at, || {
        // SAFETY: `name` is a live NUL-terminated string.
        i64::from(unsafe {
            libc::open(
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        })
    })?;
    let fd = Fd(fd as i32);
    match sync(fd, SyncMode::Stable) {
        Err(e) if e.kind != IoKind::Invalid && e.kind != IoKind::Other(libc::ENOTSUP) => {
            close_quiet(fd);
            Err(e)
        }
        _ => close(fd),
    }
}

/// Take, test or drop a byte-range lock without waiting. Contention is `WouldBlock`.
pub fn lock(fd: Fd, how: FlockMode) -> Result<(), IoError> {
    layered!(lock(fd, how));
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        // `fcntl.h` on macOS 10.12 and later; the libc crate does not name them all.
        #[cfg(target_os = "macos")]
        const COMMANDS: (i32, i32) = (92, 90);
        #[cfg(target_os = "linux")]
        const COMMANDS: (i32, i32) = (libc::F_OFD_GETLK, libc::F_OFD_SETLK);
        let whole = match how {
            FlockMode::SharedNonBlocking => Some(libc::LOCK_SH | libc::LOCK_NB),
            FlockMode::ExclusiveNonBlocking => Some(libc::LOCK_EX | libc::LOCK_NB),
            FlockMode::Unlock => Some(libc::LOCK_UN),
            _ => None,
        };
        if let Some(op) = whole {
            // SAFETY: the call takes no pointer.
            retry("", || i64::from(unsafe { libc::flock(fd.0, op) }))?;
            return Ok(());
        }
        let (get, set) = COMMANDS;
        let (cmd, kind, start, len) = match how {
            FlockMode::RangeShared { start, len } => (set, libc::F_RDLCK, start, len),
            FlockMode::RangeExclusive { start, len } => (set, libc::F_WRLCK, start, len),
            FlockMode::RangeTestExclusive { start, len } => (get, libc::F_WRLCK, start, len),
            FlockMode::RangeUnlock { start, len } => (set, libc::F_UNLCK, start, len),
            _ => return Err(io_of(libc::EINVAL, "")),
        };
        if start > MAX_FILE_LEN || len == 0 || len > MAX_FILE_LEN - start {
            return Err(io_of(libc::EINVAL, ""));
        }
        // SAFETY: `flock` is plain integers, for which zero is a valid value;
        // open-file-description locks require a zero `l_pid`.
        let mut fl: libc::flock = unsafe { std::mem::zeroed() };
        fl.l_type = kind as _;
        fl.l_whence = libc::SEEK_SET as _;
        fl.l_start = start as _;
        fl.l_len = len as _;
        let got = retry("", || {
            // SAFETY: `fl` outlives the call, which reads and may rewrite it.
            i64::from(unsafe { libc::fcntl(fd.0, cmd, &raw mut fl) })
        });
        if let Err(e) = got {
            // The kernel spells contention as either code.
            return Err(if e.kind == IoKind::Denied {
                io_of(libc::EAGAIN, "")
            } else {
                e
            });
        }
        if cmd == get && fl.l_type != libc::F_UNLCK as libc::c_short {
            return Err(io_of(libc::EAGAIN, ""));
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (fd, how);
        Err(io_of(libc::ENOSYS, ""))
    }
}

pub fn remove(path: &str) -> Result<(), IoError> {
    layered!(remove(path));
    let name = c_path(path)?;
    // SAFETY: `name` is a live NUL-terminated string.
    retry(path, || i64::from(unsafe { libc::unlink(name.as_ptr()) }))?;
    Ok(())
}

pub fn rename(from: &str, to: &str) -> Result<(), IoError> {
    layered!(rename(from, to));
    let (a, b) = (c_path(from)?, c_path(to)?);
    retry(from, || {
        // SAFETY: both names are live NUL-terminated strings.
        i64::from(unsafe { libc::rename(a.as_ptr(), b.as_ptr()) })
    })?;
    Ok(())
}

pub fn exists(path: &str) -> Result<bool, IoError> {
    layered!(exists(path));
    match stat(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind == IoKind::NotFound || e.kind == IoKind::NotDir => Ok(false),
        Err(e) => Err(e),
    }
}

/// The whole file.
pub fn read(path: &str) -> Result<Vec<u8>, IoError> {
    layered!(read(path));
    let fd = open(path, OpenHow::Read)?;
    let mut out = Vec::new();
    let got = loop {
        match read_at(fd, out.len() as u64, 1 << 20, &mut out) {
            Ok(0) => break Ok(out),
            Ok(_) => {}
            Err(e) => break Err(e),
        }
    };
    close_quiet(fd);
    got
}

/// Create or replace the whole file.
pub fn write(path: &str, bytes: &[u8]) -> Result<(), IoError> {
    layered!(write(path, bytes));
    // Blood's in-memory file system gives the name a new file here.
    #[cfg(test)]
    if super::testing::in_memory() && stat(path).is_ok_and(|st| st.kind == FileKind::File) {
        remove(path)?;
    }
    let fd = open(path, OpenHow::Truncate)?;
    let got = write_all(fd, bytes);
    close(fd)?;
    got
}

/// This process and a number unlikely to repeat, for temporary names.
pub fn temp_seed(leaf: &str) -> (i32, u64) {
    layered!(temp_seed(leaf));
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id() as i32;
    let clock = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut h = super::FNV_BASIS;
    for b in leaf.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(super::FNV_PRIME);
    }
    let n = NEXT
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (pid, clock ^ h ^ n)
}

/// The `n`th temporary name for `leaf` in `dir`.
pub fn temp_name(dir: &str, leaf: &str, pid: i32, n: u64) -> String {
    let slash = if dir.is_empty() || dir.ends_with('/') {
        ""
    } else {
        "/"
    };
    format!("{dir}{slash}.{leaf}.blood-tmp-{pid}-{n}")
}

/// The directory part of `path`, or `None` for a bare name.
pub fn parent(path: &str) -> Option<&str> {
    let end = path.trim_end_matches('/').len();
    let cut = path[..end].rfind('/')?;
    let dir = path[..cut].trim_end_matches('/');
    Some(if dir.is_empty() { "/" } else { dir })
}

/// Create `path` and every missing parent.
pub fn make_dir_all(path: &str) -> Result<(), IoError> {
    layered!(make_dir_all(path));
    #[cfg(test)]
    let path = &super::testing::real_path(path);
    std::fs::create_dir_all(path).map_err(|e| io_of(e.raw_os_error().unwrap_or(libc::EIO), path))
}

/// A second name for the file at `from`.
pub fn link_os(from: &str, to: &str) -> Result<(), IoError> {
    layered!(link_os(from, to));
    let (a, b) = (c_path(from)?, c_path(to)?);
    retry(from, || {
        // SAFETY: both names are live NUL-terminated strings.
        i64::from(unsafe { libc::link(a.as_ptr(), b.as_ptr()) })
    })?;
    Ok(())
}

/// The whole file as text.
pub fn read_text(path: &str) -> Result<String, IoError> {
    String::from_utf8(read(path)?).map_err(|_| io_of(libc::EINVAL, path))
}

/// Create a symbolic link at `at` that points to `target`.
pub fn symlink(target: &str, at: &str) -> Result<(), IoError> {
    let (a, b) = (c_path(target)?, c_path(at)?);
    retry(at, || {
        // SAFETY: both names are live NUL-terminated strings.
        i64::from(unsafe { libc::symlink(a.as_ptr(), b.as_ptr()) })
    })?;
    Ok(())
}

/// The names in `dir`, sorted.
#[cfg(test)]
pub fn list(dir: &str) -> Result<Vec<DirEntry>, IoError> {
    layered!(list(dir));
    let io = |e: std::io::Error| io_of(e.raw_os_error().unwrap_or(libc::EIO), dir);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(super::testing::real_path(dir)).map_err(io)? {
        let name = entry.map_err(io)?.file_name();
        out.push(DirEntry {
            name: name.to_string_lossy().into_owned(),
        });
    }
    // Blood's in-memory root does not list the directory made for it.
    if super::testing::in_memory() && dir == "/" {
        out.retain(|e| e.name != "tmp");
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[cfg(test)]
#[derive(Clone, Debug)]
pub struct DirEntry {
    pub name: String,
}
