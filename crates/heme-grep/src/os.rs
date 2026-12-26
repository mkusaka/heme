//! The part of Blood's `std.os` that bgrep uses: descriptors, `stat` and whole-buffer reads.
use crate::sys::CStat;
use std::ffi::CStr;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::mem::ManuallyDrop;
use std::os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;

pub use heme_walk::DirFd;
pub use libc::{
    AT_FDCWD, AT_SYMLINK_NOFOLLOW, EINTR, EINVAL, EMFILE, ENOENT, ENOTDIR, EPIPE, ESPIPE,
    O_CLOEXEC, O_NONBLOCK, O_RDONLY, SEEK_CUR, SEEK_SET,
};

#[cfg(test)]
pub use libc::{EACCES, ENOSPC, O_CREAT, O_RDWR, O_TRUNC, O_WRONLY, SEEK_END};
#[cfg(test)]
pub const NULL_DEVICE: &str = "/dev/null";

/// The most bytes one read or write asks the kernel for.
pub const IO_MAX: usize = 0x7fff_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Errno {
    pub code: i32,
}

impl Errno {
    /// The system's text for this error.
    pub fn message(self) -> String {
        // SAFETY: strerror returns a valid C string; it is copied before anything can replace it.
        let s = unsafe { CStr::from_ptr(libc::strerror(self.code)) };
        s.to_string_lossy().into_owned()
    }
}

impl From<heme_walk::Errno> for Errno {
    fn from(e: heme_walk::Errno) -> Errno {
        Errno { code: e.0 }
    }
}
impl From<std::io::Error> for Errno {
    fn from(e: std::io::Error) -> Errno {
        Errno {
            code: e.raw_os_error().unwrap_or(libc::EIO),
        }
    }
}
impl From<crate::bytes::Malformed> for Errno {
    fn from(_: crate::bytes::Malformed) -> Errno {
        Errno { code: libc::EILSEQ }
    }
}

type Res<T> = Result<T, Errno>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timespec {
    pub sec: i64,
    pub nsec: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Durability {
    Synced,
    RenameOnly,
}

/// An owned descriptor, closed when dropped.
#[derive(Debug)]
pub struct Fd(File);

/// A descriptor someone else keeps open.
#[derive(Clone, Copy, Debug)]
pub struct BorrowedFd(i32);

fn view(raw: i32) -> ManuallyDrop<File> {
    // SAFETY: the caller keeps `raw` open while the view is in use, and the view never closes it.
    ManuallyDrop::new(unsafe { File::from_raw_fd(raw) })
}

fn retry<T>(mut f: impl FnMut() -> std::io::Result<T>) -> Res<T> {
    loop {
        match f() {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            r => return r.map_err(Errno::from),
        }
    }
}

impl Fd {
    pub fn borrow(&self) -> BorrowedFd {
        BorrowedFd(self.0.as_raw_fd())
    }
    pub fn raw_fd(&self) -> i32 {
        self.0.as_raw_fd()
    }
    pub fn fstat(&self) -> Res<CStat> {
        CStat::of_fd(self.0.as_raw_fd())
    }
    pub fn lseek(&self, offset: i64, whence: i32) -> Res<usize> {
        let to = match whence {
            SEEK_SET => SeekFrom::Start(offset as u64),
            SEEK_CUR => SeekFrom::Current(offset),
            _ => SeekFrom::End(offset),
        };
        Ok((&self.0).seek(to)? as usize)
    }
    pub fn read(&self, buf: &mut [u8]) -> Res<usize> {
        retry(|| (&self.0).read(buf))
    }
    pub fn pwrite(&self, buf: &[u8], offset: usize) -> Res<usize> {
        retry(|| self.0.write_at(buf, offset as u64))
    }
}

impl BorrowedFd {
    pub fn raw_fd(self) -> i32 {
        self.0
    }
    pub fn fstat(self) -> Res<CStat> {
        CStat::of_fd(self.0)
    }
    pub fn read(self, buf: &mut [u8]) -> Res<usize> {
        retry(|| (&*view(self.0)).read(buf))
    }
}

pub fn from_raw(raw: i32) -> Fd {
    // SAFETY: the caller hands over the only owner of `raw`.
    Fd(unsafe { File::from_raw_fd(raw) })
}
pub fn into_raw(fd: Fd) -> i32 {
    fd.0.into_raw_fd()
}
pub fn close_quiet(fd: Fd) {
    drop(fd);
}

fn open_at(dir: i32, path: &CStr, flags: i32, mode: u32) -> Res<OwnedFd> {
    retry(|| {
        // SAFETY: `path` is NUL-terminated and `dir` is an open directory or AT_FDCWD.
        let fd = unsafe { libc::openat(dir, path.as_ptr(), flags | O_CLOEXEC, mode) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `fd` was just opened and nothing else owns it.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    })
}

fn cstr<T>(path: &[u8], f: impl FnOnce(&CStr) -> Res<T>) -> Res<T> {
    heme_walk::os::with_cstr(path, |c| Ok(f(c)))?
}
/// The NUL-terminated name at `off..off + len` of `buf`.
fn name_in(buf: &[u8], off: usize, len: usize) -> Res<&CStr> {
    Ok(heme_walk::os::cstr_in(buf, off, len)?)
}

pub fn open(path: &str, flags: i32, mode: u32) -> Res<Fd> {
    open_bytes(path.as_bytes(), flags, mode)
}
pub fn open_bytes(path: &[u8], flags: i32, mode: u32) -> Res<Fd> {
    cstr(path, |p| Ok(Fd(open_at(AT_FDCWD, p, flags, mode)?.into())))
}
pub fn o_nofollow() -> i32 {
    libc::O_NOFOLLOW
}
/// Where a transfer that starts at `at` stops: at `end`, or after the most one call may move.
pub fn io_end(at: usize, end: usize) -> usize {
    end.min(at + IO_MAX)
}

/// The length of a regular file, or 0 for anything else.
pub fn regular_file_size(fd: &Fd) -> usize {
    match fd.fstat() {
        Ok(st) if st.is_regular() && st.size() > 0 => st.size() as usize,
        _ => 0,
    }
}

/// Reads once into the spare room after `b`, growing it to at least `min_spare` first.
pub fn read_from_fd(b: &mut Vec<u8>, fd: &Fd, min_spare: usize) -> Res<usize> {
    crate::reserve(b, min_spare.max(1));
    read_spare(b, |p, n| {
        // SAFETY: `p` points at `n` writable spare bytes of `b`.
        unsafe { libc::read(fd.raw_fd(), p, n) }
    })
}

fn read_spare(
    b: &mut Vec<u8>,
    mut read: impl FnMut(*mut libc::c_void, usize) -> isize,
) -> Res<usize> {
    let spare = b.spare_capacity_mut();
    let n = spare.len().min(IO_MAX);
    let p = spare.as_mut_ptr().cast();
    let got = retry(|| match read(p, n) {
        -1 => Err(std::io::Error::last_os_error()),
        k => Ok(k as usize),
    })?;
    // SAFETY: the kernel initialized `got` bytes of the spare room, which holds at least `n`.
    unsafe { b.set_len(b.len() + got) };
    Ok(got)
}

/// Appends up to `len` bytes of `raw` from offset `at`; fewer only at the end of the file.
pub fn read_at(b: &mut Vec<u8>, raw: i32, at: usize, len: usize) -> Res<usize> {
    let mut total = 0;
    let mut chunk = len.min(65_536);
    while total < len {
        let want = (len - total).min(chunk);
        let spare = b.capacity() - b.len();
        if spare < want && (spare == 0 || spare < chunk / 2) {
            crate::reserve(b, want);
        }
        let mut step = 0;
        let got = read_spare(b, |p, n| {
            step = n.min(len - total);
            // SAFETY: `p` points at `n` writable spare bytes of `b`, and `step` is at most `n`.
            unsafe { libc::pread(raw, p, step, (at + total) as libc::off_t) }
        })?;
        if got == 0 {
            break;
        }
        total += got;
        if got == step {
            chunk = (chunk * 2).min(IO_MAX);
        }
    }
    Ok(total)
}

pub fn write_raw_all(raw: i32, bytes: &[u8]) -> Res<()> {
    if raw == 1 && crate::sys::stdout_was_closed() {
        return Err(Errno { code: libc::EBADF });
    }
    Ok((&*view(raw)).write_all(bytes)?)
}
#[cfg(test)]
pub fn write_all(fd: &Fd, bytes: &[u8]) -> Res<()> {
    Ok((&fd.0).write_all(bytes)?)
}

/// Methods of Blood's `DirFd` that `heme_walk::DirFd` spells differently.
pub trait DirFdExt: Sized {
    fn from_raw(raw: i32) -> DirFd;
    fn into_raw(self) -> i32;
    fn raw_fd(&self) -> i32;
    fn borrow(&self) -> BorrowedFd;
    fn close_quiet(self) {}
    fn open_dir(path: &str) -> Res<DirFd>;
    fn open_dir_bytes(path: &[u8]) -> Res<DirFd>;
    fn open_dir_nofollow(path: &str) -> Res<DirFd>;
    fn open_dir_at_in(&self, buf: &[u8], off: usize, len: usize) -> Res<DirFd>;
    fn open_dir_at_nofollow_in(&self, buf: &[u8], off: usize, len: usize) -> Res<DirFd>;
    fn open_dir_at_nofollow_bytes(&self, rel: &[u8]) -> Res<DirFd>;
    fn open_file_at_in(&self, buf: &[u8], off: usize, len: usize) -> Res<Fd>;
    fn open_at_bytes(&self, rel: &[u8], flags: i32, mode: u32) -> Res<Fd>;
    fn mkdir_at_bytes(&self, rel: &[u8], mode: u32) -> Res<()>;
    fn fstatat_bytes(&self, rel: &[u8], flags: i32) -> Res<CStat>;
    fn fstatat_in(&self, buf: &[u8], off: usize, len: usize, st: &mut CStat, flags: i32)
    -> Res<()>;
    fn linux_fs_magic(&self) -> Res<usize>;
}

const DIR: i32 = O_RDONLY | libc::O_DIRECTORY;

impl DirFdExt for DirFd {
    fn from_raw(raw: i32) -> DirFd {
        // SAFETY: the caller hands over the only owner of `raw`.
        DirFd::from(unsafe { OwnedFd::from_raw_fd(raw) })
    }
    fn into_raw(self) -> i32 {
        ManuallyDrop::new(self).as_raw_fd()
    }
    fn raw_fd(&self) -> i32 {
        self.as_raw_fd()
    }
    fn borrow(&self) -> BorrowedFd {
        BorrowedFd(self.as_raw_fd())
    }
    fn open_dir(path: &str) -> Res<DirFd> {
        Ok(DirFd::open(path.as_bytes(), true)?)
    }
    fn open_dir_bytes(path: &[u8]) -> Res<DirFd> {
        Ok(DirFd::open(path, true)?)
    }
    fn open_dir_nofollow(path: &str) -> Res<DirFd> {
        Ok(DirFd::open(path.as_bytes(), false)?)
    }
    fn open_dir_at_in(&self, buf: &[u8], off: usize, len: usize) -> Res<DirFd> {
        Ok(self.open_dir_at(name_in(buf, off, len)?, true)?)
    }
    fn open_dir_at_nofollow_in(&self, buf: &[u8], off: usize, len: usize) -> Res<DirFd> {
        Ok(self.open_dir_at(name_in(buf, off, len)?, false)?)
    }
    fn open_dir_at_nofollow_bytes(&self, rel: &[u8]) -> Res<DirFd> {
        cstr(rel, |p| {
            let fd = open_at(self.as_raw_fd(), p, DIR | libc::O_NOFOLLOW, 0)?;
            Ok(DirFd::from(fd))
        })
    }
    fn open_file_at_in(&self, buf: &[u8], off: usize, len: usize) -> Res<Fd> {
        let fd = open_at(self.as_raw_fd(), name_in(buf, off, len)?, O_RDONLY, 0)?;
        Ok(Fd(fd.into()))
    }
    fn open_at_bytes(&self, rel: &[u8], flags: i32, mode: u32) -> Res<Fd> {
        cstr(rel, |p| {
            Ok(Fd(open_at(self.as_raw_fd(), p, flags, mode)?.into()))
        })
    }
    fn mkdir_at_bytes(&self, rel: &[u8], mode: u32) -> Res<()> {
        cstr(rel, |p| {
            // SAFETY: `p` is NUL-terminated and the directory is open.
            match unsafe { libc::mkdirat(self.as_raw_fd(), p.as_ptr(), mode as libc::mode_t) } {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error().into()),
            }
        })
    }
    fn fstatat_bytes(&self, rel: &[u8], flags: i32) -> Res<CStat> {
        cstr(rel, |p| CStat::at(self.as_raw_fd(), p, flags))
    }
    fn fstatat_in(
        &self,
        buf: &[u8],
        off: usize,
        len: usize,
        st: &mut CStat,
        flags: i32,
    ) -> Res<()> {
        *st = CStat::at(self.as_raw_fd(), name_in(buf, off, len)?, flags)?;
        Ok(())
    }
    fn linux_fs_magic(&self) -> Res<usize> {
        #[cfg(target_os = "linux")]
        {
            // SAFETY: an all-zero statfs is valid, and the call only writes into it.
            let mut s: libc::statfs = unsafe { std::mem::zeroed() };
            // SAFETY: the descriptor is open and `s` is a valid destination.
            if unsafe { libc::fstatfs(self.as_raw_fd(), &mut s) } != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(s.f_type as usize)
        }
        #[cfg(not(target_os = "linux"))]
        Err(Errno { code: libc::ENOSYS })
    }
}

/// Maps the first `len` bytes of an open regular file; a zero `len` maps nothing. Fails with
/// `EINVAL` when `fd` is not a regular file or is shorter than `len`: the kernel would accept such
/// a mapping, but pages past the end of the file fault with `SIGBUS` on access.
pub fn mmap_ro_fd(fd: BorrowedFd, len: usize) -> Res<crate::ReadMap> {
    let st = fd.fstat()?;
    if !st.is_regular() || usize::try_from(st.size()).map_or(true, |size| size < len) {
        return Err(Errno { code: EINVAL });
    }
    crate::ReadMap::new(fd.0, len)
}

pub fn args_bytes() -> Vec<Vec<u8>> {
    let args = std::env::args_os().skip(1);
    args.map(|a| a.as_bytes().to_vec()).collect()
}
pub fn cpu_count() -> usize {
    heme_walk::os::cpu_count()
}
pub fn macos() -> bool {
    cfg!(target_os = "macos")
}
pub fn linux() -> bool {
    cfg!(target_os = "linux")
}
/// Tests keep the branches that Blood's have for Windows.
#[cfg(test)]
pub fn windows() -> bool {
    false
}
/// Blood's number for the system: 0 for Linux, 1 for macOS, 2 for Windows.
pub fn target_os() -> u8 {
    u8::from(macos())
}
fn dir_ok(r: std::io::Result<()>) -> Res<()> {
    Ok(r?)
}
pub fn mkdir_all(path: &str) -> Res<()> {
    dir_ok(std::fs::create_dir_all(path))
}
#[cfg(test)]
pub fn remove_all(path: &str) -> Res<()> {
    dir_ok(std::fs::remove_dir_all(path).or_else(|_| std::fs::remove_file(path)))
}
pub fn unlink_quiet(path: &str) {
    let _ = std::fs::remove_file(path);
}
#[cfg(test)]
pub fn lstat(path: &str) -> Res<CStat> {
    cstr(path.as_bytes(), |p| {
        CStat::at(AT_FDCWD, p, AT_SYMLINK_NOFOLLOW)
    })
}
#[cfg(test)]
pub fn current_euid() -> Option<u32> {
    // SAFETY: geteuid takes nothing and cannot fail.
    Some(unsafe { libc::geteuid() })
}
#[cfg(test)]
pub fn fchmod(raw: i32, mode: u32) -> Res<()> {
    use std::os::unix::fs::PermissionsExt;
    Ok(view(raw).set_permissions(std::fs::Permissions::from_mode(mode))?)
}

/// Creates a new directory named `what` and a unique suffix in `dir`, or in the system's
/// temporary directory when `dir` is empty.
pub fn temp_dir(dir: &str, what: &str) -> Res<String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let base = if dir.is_empty() {
        std::env::temp_dir()
    } else {
        dir.into()
    };
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let p = base.join(format!("{what}{}-{n}", std::process::id()));
        let mut b = std::fs::DirBuilder::new();
        match std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700).create(&p) {
            Ok(()) => return Ok(p.to_string_lossy().into_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
}

/// Replaces `path` with `bytes` through a temporary file next to it.
pub fn replace_file(path: &str, bytes: &[u8], durability: Durability) -> Res<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = format!("{path}.{}.tmp", std::process::id());
    let write = || {
        let mut f = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(bytes)?;
        if durability == Durability::Synced {
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path)
    };
    write().map_err(|e: std::io::Error| {
        unlink_quiet(&tmp);
        e.into()
    })
}

/// Reads once, at most `count` bytes.
pub fn read_from_fd_upto(b: &mut Vec<u8>, fd: &Fd, count: usize) -> Res<usize> {
    crate::reserve(b, count.max(1));
    read_spare(b, |p, n| {
        // SAFETY: `p` points at `n` writable spare bytes of `b`.
        unsafe { libc::read(fd.raw_fd(), p, n.min(count)) }
    })
}

/// The system calls that bgrep makes itself.
pub struct Libc;
impl Libc {
    #[cfg(test)]
    pub fn fcntl(fd: i32, cmd: i32, arg: i32) -> Res<i32> {
        // SAFETY: bgrep only duplicates descriptors with this, which touches no memory.
        match unsafe { libc::fcntl(fd, cmd, arg) } {
            -1 => Err(std::io::Error::last_os_error().into()),
            n => Ok(n),
        }
    }
    pub fn read(fd: i32, buf: &mut [u8]) -> Res<i64> {
        Ok((&*view(fd)).read(buf)? as i64)
    }
    pub fn fstat(fd: i32, st: &mut CStat) -> Res<i32> {
        *st = CStat::of_fd(fd)?;
        Ok(0)
    }
    #[cfg(test)]
    pub fn open(path: &str, flags: i32, mode: u32) -> Res<i32> {
        cstr(path.as_bytes(), |p| {
            Ok(open_at(AT_FDCWD, p, flags, mode)?.into_raw_fd())
        })
    }
}

/// Opens a directory whose path may be longer than the system takes in one call.
pub fn open_dir_path(path: &[u8], follow_final: bool) -> Res<DirFd> {
    Ok(DirFd::open_path_bytes(path, follow_final)?)
}

/// Standard input, which stays open when this is dropped.
pub fn stdin_fd() -> ManuallyDrop<Fd> {
    ManuallyDrop::new(from_raw(0))
}

#[cfg(test)]
#[path = "tests/os.rs"]
mod tests;
