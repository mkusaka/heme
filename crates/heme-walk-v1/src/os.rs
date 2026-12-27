//! The part of Blood's `std.os` that the walk needs: directory descriptors, the raw directory
//! cursor, and the pool of pinned parent directories.

use std::ffi::CStr;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicU64, Ordering};

/// An error number of the operating system.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Errno(pub i32);

impl Errno {
    /// The error of the last system call of this thread.
    pub fn last() -> Errno {
        Errno(
            std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or(libc::EIO),
        )
    }
}

impl From<Errno> for std::io::Error {
    fn from(errno: Errno) -> Self {
        std::io::Error::from_raw_os_error(errno.0)
    }
}

impl std::fmt::Display for Errno {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::io::Error::from(*self).fmt(f)
    }
}

impl std::error::Error for Errno {}

type Result<T> = std::result::Result<T, Errno>;

/// Runs a system call until a signal no longer interrupts it.
fn retry(mut call: impl FnMut() -> isize) -> Result<isize> {
    loop {
        let result = call();
        if result >= 0 {
            return Ok(result);
        }
        let errno = Errno::last();
        if errno.0 != libc::EINTR {
            return Err(errno);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    File,
    Dir,
    Symlink,
    /// A pipe, a socket, a device, or an entry the system could not describe.
    Other,
}

impl FileKind {
    /// The kind in the file-type bits of a mode.
    pub fn of_mode(mode: u32) -> FileKind {
        match mode & libc::S_IFMT as u32 {
            m if m == libc::S_IFREG as u32 => FileKind::File,
            m if m == libc::S_IFDIR as u32 => FileKind::Dir,
            m if m == libc::S_IFLNK as u32 => FileKind::Symlink,
            _ => FileKind::Other,
        }
    }

    /// The kind of a `d_type`, or `None` for `DT_UNKNOWN`.
    #[inline]
    pub fn of_dtype(dtype: u8) -> Option<FileKind> {
        match dtype {
            libc::DT_REG => Some(FileKind::File),
            libc::DT_DIR => Some(FileKind::Dir),
            libc::DT_LNK => Some(FileKind::Symlink),
            libc::DT_UNKNOWN => None,
            _ => Some(FileKind::Other),
        }
    }
}

/// The metadata of a file.
#[derive(Clone, Copy)]
pub struct Stat(libc::stat);

impl Stat {
    pub fn kind(&self) -> FileKind {
        FileKind::of_mode(self.mode())
    }

    pub fn mode(&self) -> u32 {
        self.0.st_mode as u32
    }

    pub fn len(&self) -> u64 {
        self.0.st_size.max(0) as u64
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn mtime_sec(&self) -> i64 {
        self.0.st_mtime as i64
    }

    /// The modification time in nanoseconds, saturated.
    pub fn mtime_ns(&self) -> i64 {
        saturating_ns(self.mtime_sec(), self.0.st_mtime_nsec as i64)
    }

    pub fn dev(&self) -> u64 {
        self.0.st_dev as u64
    }

    pub fn ino(&self) -> u64 {
        self.0.st_ino as u64
    }

    pub fn nlink(&self) -> u64 {
        self.0.st_nlink as u64
    }

    pub fn uid(&self) -> u32 {
        self.0.st_uid
    }

    pub fn gid(&self) -> u32 {
        self.0.st_gid
    }

    /// The allocated bytes.
    pub fn disk(&self) -> u64 {
        (self.0.st_blocks.max(0) as u64).saturating_mul(512)
    }

    pub fn raw(&self) -> &libc::stat {
        &self.0
    }
}

pub(crate) fn saturating_ns(sec: i64, nsec: i64) -> i64 {
    // A product out of range decides the sign of the result whatever the nanoseconds are.
    match sec.checked_mul(1_000_000_000) {
        Some(ns) => ns.saturating_add(nsec),
        None if sec > 0 => i64::MAX,
        None => i64::MIN,
    }
}

/// `buf[off..off + len]` as the C string that the NUL after it makes it. `EINVAL` when the NUL is
/// missing or not the first.
#[inline]
pub fn cstr_in(buf: &[u8], off: usize, len: usize) -> Result<&CStr> {
    buf.get(off..=off + len)
        .and_then(|bytes| CStr::from_bytes_with_nul(bytes).ok())
        .ok_or(Errno(libc::EINVAL))
}

/// Calls `f` with `path` as a C string. `EINVAL` when it holds a NUL.
pub fn with_cstr<T>(path: &[u8], f: impl FnOnce(&CStr) -> Result<T>) -> Result<T> {
    let mut stack = [0u8; 512];
    if let Some(buf) = stack.get_mut(..=path.len()) {
        buf[..path.len()].copy_from_slice(path);
        return f(cstr_in(buf, 0, path.len())?);
    }
    let mut heap = Vec::with_capacity(path.len() + 1);
    heap.extend_from_slice(path);
    heap.push(0);
    f(cstr_in(&heap, 0, path.len())?)
}

fn open_raw(at: RawFd, path: &CStr, flags: i32) -> Result<OwnedFd> {
    let fd = retry(|| {
        // SAFETY: `path` is a C string that outlives the call, and no flag asks for a mode.
        unsafe { libc::openat(at, path.as_ptr(), flags | libc::O_CLOEXEC) as isize }
    })?;
    // SAFETY: the call just returned this descriptor, and nothing else owns it.
    Ok(unsafe { OwnedFd::from_raw_fd(fd as RawFd) })
}

fn stat_raw(at: RawFd, path: &CStr, follow: bool) -> Result<Stat> {
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    let flags = if follow { 0 } else { libc::AT_SYMLINK_NOFOLLOW };
    // SAFETY: `path` is a C string that outlives the call, and `st` has room for the result.
    retry(|| unsafe { libc::fstatat(at, path.as_ptr(), st.as_mut_ptr(), flags) as isize })?;
    // SAFETY: the call succeeded and filled `st`.
    Ok(Stat(unsafe { st.assume_init() }))
}

/// The metadata of `path`, which may be relative to the current directory.
pub fn stat_path(path: &[u8], follow: bool) -> Result<Stat> {
    if path.is_empty() {
        return Err(Errno(libc::ENOENT));
    }
    with_cstr(path, |path| stat_raw(libc::AT_FDCWD, path, follow))
}

/// The metadata of an open file.
pub fn stat_fd(fd: &impl AsRawFd) -> Result<Stat> {
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `st` has room for the result.
    retry(|| unsafe { libc::fstat(fd.as_raw_fd(), st.as_mut_ptr()) as isize })?;
    // SAFETY: the call succeeded and filled `st`.
    Ok(Stat(unsafe { st.assume_init() }))
}

/// Opens the file `path` for reading, with `flags` besides `O_RDONLY`.
pub fn open_path(path: &[u8], flags: i32) -> Result<OwnedFd> {
    with_cstr(path, |path| {
        open_raw(libc::AT_FDCWD, path, libc::O_RDONLY | flags)
    })
}

/// Appends at most `max` bytes from `fd` to `buf` and returns how many were read.
pub fn read_some(fd: &impl AsRawFd, buf: &mut Vec<u8>, max: usize) -> Result<usize> {
    buf.reserve(max);
    let got = retry(|| {
        let spare = buf.spare_capacity_mut();
        // SAFETY: `spare` is writable memory of at least `max` bytes.
        unsafe { libc::read(fd.as_raw_fd(), spare.as_mut_ptr().cast(), max) }
    })? as usize;
    // SAFETY: the kernel filled `got` bytes, no more than `max`, after the current length.
    unsafe { buf.set_len(buf.len() + got) };
    Ok(got)
}

const DIR_FLAGS: i32 = libc::O_RDONLY | libc::O_DIRECTORY;

/// The longest path handed to the kernel whole. A longer one is opened piece by piece.
pub(crate) const FAST_PATH_LIMIT: usize = if cfg!(target_os = "linux") { 3500 } else { 900 };
const PATH_CHUNK_LIMIT: usize = if cfg!(target_os = "linux") { 3000 } else { 768 };

/// An open directory.
#[derive(Debug)]
pub struct DirFd(OwnedFd);

impl AsRawFd for DirFd {
    fn as_raw_fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
}

impl From<OwnedFd> for DirFd {
    fn from(fd: OwnedFd) -> Self {
        DirFd(fd)
    }
}

fn dir_flags(follow: bool) -> i32 {
    if follow {
        DIR_FLAGS
    } else {
        DIR_FLAGS | libc::O_NOFOLLOW
    }
}

impl DirFd {
    /// Opens the directory `path`, following a link at its end when `follow` is set.
    pub fn open(path: &[u8], follow: bool) -> Result<DirFd> {
        with_cstr(path, |path| {
            open_raw(libc::AT_FDCWD, path, dir_flags(follow)).map(DirFd)
        })
    }

    /// Opens the directory `path` below this one.
    #[inline]
    pub fn open_dir_at(&self, path: &CStr, follow: bool) -> Result<DirFd> {
        open_raw(self.as_raw_fd(), path, dir_flags(follow)).map(DirFd)
    }

    /// Opens the file `name` in this directory for reading, with `flags` besides `O_RDONLY`.
    pub fn open_at(&self, name: &CStr, flags: i32) -> Result<OwnedFd> {
        open_raw(self.as_raw_fd(), name, libc::O_RDONLY | flags)
    }

    pub fn fstat(&self) -> Result<Stat> {
        stat_fd(self)
    }

    #[inline]
    pub fn fstatat(&self, name: &CStr, follow: bool) -> Result<Stat> {
        stat_raw(self.as_raw_fd(), name, follow)
    }

    /// Opens the directory `path` whatever its length. Beyond the limit of the kernel it walks
    /// there in pieces, one descriptor at a time.
    pub fn open_path_bytes(path: &[u8], follow_final: bool) -> Result<DirFd> {
        if path.is_empty() {
            return Err(Errno(libc::ENOENT));
        }
        if path.len() < FAST_PATH_LIMIT {
            return DirFd::open(path, follow_final);
        }
        let follow_last = follow_final || path.ends_with(b"/");
        let mut cur = DirFd::open(if path[0] == b'/' { b"/" } else { b"." }, true)?;
        let skip_slashes = |mut at: usize| {
            while path.get(at) == Some(&b'/') {
                at += 1;
            }
            at
        };
        let mut at = skip_slashes(0);
        while at < path.len() {
            let window = &path[at..path.len().min(at + PATH_CHUNK_LIMIT)];
            let cut = if at + window.len() == path.len() {
                path.len()
            } else {
                match memchr::memrchr(b'/', window) {
                    Some(slash) if slash > 0 => at + slash,
                    _ => {
                        let from = at + window.len();
                        memchr::memchr(b'/', &path[from..]).map_or(path.len(), |at| from + at)
                    }
                }
            };
            let next = skip_slashes(cut);
            let follow = next < path.len() || follow_last;
            cur = with_cstr(&path[at..cut], |piece| cur.open_dir_at(piece, follow))?;
            at = next;
        }
        Ok(cur)
    }
}

/// One entry in the buffer of a [`DirCursor`]. A NUL follows the name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RawDirent {
    pub name_off: usize,
    pub name_len: usize,
    /// The `DT_*` type.
    pub dtype: u8,
    pub ino: u64,
}

/// Where the fields of a kernel directory record are.
pub(crate) struct DirentLayout {
    pub(crate) reclen_at: usize,
    /// The length of the name, which Linux leaves out.
    pub(crate) namlen_at: Option<usize>,
    pub(crate) type_at: usize,
    pub(crate) name_at: usize,
}

pub(crate) const LINUX_DIRENT: DirentLayout = DirentLayout {
    reclen_at: 16,
    namlen_at: None,
    type_at: 18,
    name_at: 19,
};
pub(crate) const DARWIN_DIRENT: DirentLayout = DirentLayout {
    reclen_at: 16,
    namlen_at: Some(18),
    type_at: 20,
    name_at: 21,
};
pub(crate) const DIRENT: DirentLayout = if cfg!(target_os = "macos") {
    DARWIN_DIRENT
} else {
    LINUX_DIRENT
};

/// Reads a directory in chunks of kernel records into a buffer of the caller, and steps over them
/// without copying. `.` and `..` are skipped, and every record is checked.
#[derive(Clone, Default)]
pub struct DirCursor {
    #[cfg(target_os = "macos")]
    seek: i64,
    filled: usize,
    at: usize,
    /// The kernel has said that nothing follows the current chunk.
    at_end: bool,
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    /// The call under `readdir(3)`.
    fn __getdirentries64(
        fd: libc::c_int,
        buf: *mut libc::c_void,
        len: libc::size_t,
        base: *mut i64,
    ) -> libc::ssize_t;
}

impl DirCursor {
    pub fn new() -> DirCursor {
        DirCursor::default()
    }

    /// The bytes of the current chunk in the buffer.
    pub fn chunk_bytes(&self) -> usize {
        self.filled
    }

    /// Whether the kernel has said that the current chunk is the last. Only macOS does.
    pub fn is_last_chunk(&self) -> bool {
        self.at_end
    }

    /// Goes back to the start of the current chunk.
    pub fn rewind_chunk(&mut self) {
        self.at = 0;
    }

    /// A cursor over records that are already in a buffer.
    pub fn over(filled: usize, at: usize) -> DirCursor {
        DirCursor {
            filled,
            at,
            ..DirCursor::default()
        }
    }

    /// Reads the next chunk into `buf`, or returns `false` at the end of the directory.
    pub fn read_chunk(&mut self, dir: &DirFd, buf: &mut Vec<u8>, chunk_cap: usize) -> Result<bool> {
        self.at = 0;
        self.filled = 0;
        if self.at_end {
            return Ok(false);
        }
        let cap = chunk_cap.clamp(4096, i32::MAX as usize);
        if buf.len() < cap {
            *buf = vec![0; cap];
        }
        self.filled = self.fill(dir, &mut buf[..cap])?;
        Ok(self.filled > 0)
    }

    /// The kernel writes flags to the last word of a buffer of at least 1024 bytes. One of them
    /// says that the directory has ended, which saves the final empty read.
    #[cfg(target_os = "macos")]
    fn fill(&mut self, dir: &DirFd, buf: &mut [u8]) -> Result<usize> {
        const GETDIRENTRIES64_EOF: u32 = 1;
        let flags_at = buf.len() - 4;
        buf[flags_at..].fill(0);
        let got = retry(|| {
            // SAFETY: the pointer and length describe `buf`, and `seek` is a live out-parameter.
            unsafe {
                __getdirentries64(
                    dir.as_raw_fd(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    &raw mut self.seek,
                )
            }
        })? as usize;
        let flags = u32::from_ne_bytes(*buf.last_chunk().expect("the buffer has 4096 bytes"));
        self.at_end = got <= flags_at && flags & GETDIRENTRIES64_EOF != 0;
        Ok(got)
    }

    #[cfg(target_os = "linux")]
    fn fill(&mut self, dir: &DirFd, buf: &mut [u8]) -> Result<usize> {
        let got = retry(|| {
            // SAFETY: the pointer and length describe `buf`.
            unsafe {
                libc::syscall(
                    libc::SYS_getdents64,
                    dir.as_raw_fd(),
                    buf.as_mut_ptr(),
                    buf.len(),
                ) as isize
            }
        })?;
        Ok(got as usize)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn fill(&mut self, _: &DirFd, _: &mut [u8]) -> Result<usize> {
        Err(Errno(libc::ENOSYS))
    }

    /// The next entry of the current chunk, or `None` at its end. `EINVAL` for a bad record.
    #[inline]
    pub fn next_in_chunk(&mut self, buf: &[u8]) -> Result<Option<RawDirent>> {
        let chunk = buf.get(..self.filled).ok_or(Errno(libc::EINVAL))?;
        while self.at < chunk.len() {
            let at = self.at;
            let (record, name_len) = dirent_at(chunk, at, &DIRENT)?;
            self.at = at + record.len();
            let name = &record[DIRENT.name_at..][..name_len];
            if name != b"." && name != b".." {
                return Ok(Some(RawDirent {
                    name_off: at + DIRENT.name_at,
                    name_len,
                    dtype: record[DIRENT.type_at],
                    ino: load_u64(record, 0),
                }));
            }
        }
        Ok(None)
    }

    /// The next entry of `dir`, reading another chunk into `buf` when needed.
    pub fn next(
        &mut self,
        dir: &DirFd,
        buf: &mut Vec<u8>,
        chunk_cap: usize,
    ) -> Result<Option<RawDirent>> {
        loop {
            if let Some(entry) = self.next_in_chunk(buf)? {
                return Ok(Some(entry));
            }
            if !self.read_chunk(dir, buf, chunk_cap)? {
                return Ok(None);
            }
        }
    }
}

#[inline]
pub(crate) fn load_u32(bytes: &[u8], at: usize) -> u32 {
    let mut word = [0; 4];
    word.copy_from_slice(&bytes[at..at + 4]);
    u32::from_ne_bytes(word)
}

#[inline]
pub(crate) fn load_u64(bytes: &[u8], at: usize) -> u64 {
    let mut word = [0; 8];
    word.copy_from_slice(&bytes[at..at + 8]);
    u64::from_ne_bytes(word)
}

/// The record at `at` and the length of its name. `EINVAL` when it overruns `chunk` or when its
/// name is empty or not terminated.
#[inline]
pub(crate) fn dirent_at<'b>(
    chunk: &'b [u8],
    at: usize,
    layout: &DirentLayout,
) -> Result<(&'b [u8], usize)> {
    let bad = Errno(libc::EINVAL);
    let rest = &chunk[at..];
    if rest.len() < layout.name_at + 2 {
        return Err(bad);
    }
    let half = |at: usize| usize::from(u16::from_ne_bytes([rest[at], rest[at + 1]]));
    let len = half(layout.reclen_at);
    if len < layout.name_at + 2 || len > rest.len() {
        return Err(bad);
    }
    let record = &rest[..len];
    let name = &record[layout.name_at..];
    let name_len = match layout.namlen_at {
        Some(at) => Some(half(at)).filter(|&len| name.get(len) == Some(&0)),
        None => memchr::memchr(0, name),
    };
    match name_len {
        None | Some(0) => Err(bad),
        Some(name_len) => Ok((record, name_len)),
    }
}

/// Names one directory pinned in a [`DirPinPool`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DirPin {
    pool_id: u64,
    slot: u32,
    generation: u32,
}

struct DirPinSlot {
    dir: Option<DirFd>,
    refs: u32,
    generation: u32,
}

/// A bounded pool of open parent directories, each closed when its last child is done with it. A
/// worker owns its pool, so a pin only works there.
pub struct DirPinPool {
    pool_id: u64,
    slots: Vec<DirPinSlot>,
    free: Vec<u32>,
    pinned: u32,
    budget: u32,
}

impl DirPinPool {
    /// A pool of at most `budget` open directories.
    pub fn new(budget: u32) -> DirPinPool {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        DirPinPool {
            pool_id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            slots: Vec::new(),
            free: Vec::new(),
            pinned: 0,
            budget,
        }
    }

    pub fn pinned_count(&self) -> u32 {
        self.pinned
    }

    /// Pins `dir` for `refs` children, or closes it when there are none or the budget is used up.
    pub fn pin_or_close(&mut self, dir: DirFd, refs: u32) -> Option<DirPin> {
        if refs == 0 || self.pinned >= self.budget {
            return None;
        }
        self.pinned += 1;
        let slot = self.free.pop().unwrap_or_else(|| {
            self.slots.push(DirPinSlot {
                dir: None,
                refs: 0,
                generation: 1,
            });
            self.slots.len() as u32 - 1
        });
        let entry = &mut self.slots[slot as usize];
        entry.dir = Some(dir);
        entry.refs = refs;
        Some(DirPin {
            pool_id: self.pool_id,
            slot,
            generation: entry.generation,
        })
    }

    /// The directory of `pin`, or `EBADF` when it is of another pool or was released.
    pub fn get(&self, pin: DirPin) -> Result<&DirFd> {
        self.slots
            .get(pin.slot as usize)
            .filter(|slot| pin.pool_id == self.pool_id && slot.generation == pin.generation)
            .and_then(|slot| slot.dir.as_ref())
            .ok_or(Errno(libc::EBADF))
    }

    /// Gives one reference back. The last one closes the directory. A stale pin is ignored.
    pub fn release(&mut self, pin: DirPin) {
        if self.get(pin).is_err() {
            return;
        }
        let slot = &mut self.slots[pin.slot as usize];
        slot.refs -= 1;
        if slot.refs == 0 {
            slot.dir = None;
            slot.generation = slot.generation.checked_add(1).unwrap_or(1);
            self.free.push(pin.slot);
            self.pinned -= 1;
        }
    }
}

/// The processors this process may run on. Asked once, as in Blood: on Linux the answer costs several
/// file reads, because the standard library looks at the limits of the control group every time.
pub fn cpu_count() -> usize {
    static COUNT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *COUNT.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from))
}

/// The soft limit of open descriptors.
pub fn nofile_soft_limit() -> u64 {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `limit` is a live out-parameter.
    let ok = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } == 0;
    if ok && limit.rlim_cur > 0 {
        limit.rlim_cur
    } else {
        256
    }
}
