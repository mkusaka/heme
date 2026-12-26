//! The part of Blood's `std.os` that bdu uses: descriptors, directory calls and `stat`.
use crate::sys::CStat;
use std::ffi::{CStr, CString};
use std::fs::File;
use std::io::Write;
use std::mem::ManuallyDrop;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::FileExt;

pub use heme_walk::{DirCursor, DirFd, DirPinPool};
pub use libc::{
    AT_FDCWD, AT_SYMLINK_NOFOLLOW, EACCES, EINTR, EINVAL, EIO, ELOOP, EMFILE, ENAMETOOLONG, ENOENT,
    ENOTDIR, EPERM, O_RDONLY, POLLIN,
};

/// Reports the real device behind a firmlink, as the bulk listing of macOS does.
pub const AT_REALDEV: i32 = 0x0200;
pub const AT_STATX_DONT_SYNC: i32 = 0x4000;
pub const STATX_TYPE: u32 = 0x0001;
pub const STATX_NLINK: u32 = 0x0004;
pub const STATX_MTIME: u32 = 0x0040;
pub const STATX_INO: u32 = 0x0100;
pub const STATX_SIZE: u32 = 0x0200;
pub const STATX_BLOCKS: u32 = 0x0400;
pub const STATX_LITE: u32 = STATX_TYPE | STATX_NLINK | STATX_INO | STATX_SIZE | STATX_BLOCKS;
pub const STATX_LITE_MTIME: u32 = STATX_LITE | STATX_MTIME;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Errno {
    pub code: i32,
}

impl Errno {
    pub fn last() -> Errno {
        std::io::Error::last_os_error().into()
    }
    /// The C name of the errors a deletion can meet, or nothing for any other.
    pub fn name(self) -> &'static str {
        match self.code {
            EPERM => "EPERM",
            ENOENT => "ENOENT",
            EINTR => "EINTR",
            EIO => "EIO",
            libc::ENOMEM => "ENOMEM",
            EACCES => "EACCES",
            libc::EBUSY => "EBUSY",
            libc::ENOTDIR => "ENOTDIR",
            libc::EISDIR => "EISDIR",
            EINVAL => "EINVAL",
            libc::ENFILE => "ENFILE",
            EMFILE => "EMFILE",
            libc::EROFS => "EROFS",
            libc::ENOSYS => "ENOSYS",
            libc::ENOTSUP => "ENOTSUP",
            ELOOP => "ELOOP",
            ENAMETOOLONG => "ENAMETOOLONG",
            libc::ENOTEMPTY => "ENOTEMPTY",
            libc::ESTALE => "ESTALE",
            _ => "",
        }
    }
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
            code: e.raw_os_error().unwrap_or(EIO),
        }
    }
}

type Res<T> = Result<T, Errno>;

/// Repeats a system call that a signal interrupted.
fn retry<T: PartialEq + From<i8>>(mut call: impl FnMut() -> T) -> Res<T> {
    loop {
        let got = call();
        if got != T::from(-1) {
            return Ok(got);
        }
        let e = Errno::last();
        if e.code != EINTR {
            return Err(e);
        }
    }
}

fn cstr(b: &[u8]) -> Res<CString> {
    CString::new(b).map_err(|_| Errno { code: ENOENT })
}

/// `buf[off..off + len]`, which a NUL follows.
fn cstr_in(buf: &[u8], off: usize, len: usize) -> Res<&CStr> {
    Ok(heme_walk::os::cstr_in(buf, off, len)?)
}

/// An owned descriptor, closed when dropped.
#[derive(Debug)]
pub struct Fd(pub File);

impl Fd {
    pub fn pread(&self, buf: &mut [u8], offset: usize) -> Res<usize> {
        Ok(self.0.read_at(buf, offset as u64)?)
    }
}

/// The part of `struct statx` a scan reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatxBuf {
    pub mode: u16,
    pub nlink: u32,
    pub ino: usize,
    pub size: usize,
    pub blocks: usize,
    pub mtime_sec: i64,
    pub dev_major: u32,
    pub dev_minor: u32,
}

impl StatxBuf {
    pub fn dev(&self) -> usize {
        linux_makedev(self.dev_major, self.dev_minor)
    }
}
pub fn zero_statx() -> StatxBuf {
    StatxBuf::default()
}
/// The device number Linux makes of its two halves.
pub fn linux_makedev(major: u32, minor: u32) -> usize {
    let (maj, min) = (major as usize, minor as usize);
    (min & 0xff) | ((maj & 0xfff) << 8) | ((min & !0xff) << 12) | ((maj & !0xfff) << 32)
}

#[cfg(target_os = "linux")]
fn statx(dir: RawFd, name: &CStr, flags: i32, mask: u32, stx: &mut StatxBuf) -> Res<()> {
    let mut st = std::mem::MaybeUninit::<libc::statx>::uninit();
    // SAFETY: `name` is NUL-terminated and `st` has room for the whole structure.
    retry(|| unsafe { libc::statx(dir, name.as_ptr(), flags, mask, st.as_mut_ptr()) })?;
    // SAFETY: the kernel fills every byte of the structure when the call succeeds.
    let st = unsafe { st.assume_init() };
    *stx = StatxBuf {
        mode: st.stx_mode,
        nlink: st.stx_nlink,
        ino: st.stx_ino as usize,
        size: st.stx_size as usize,
        blocks: st.stx_blocks as usize,
        mtime_sec: st.stx_mtime.tv_sec,
        dev_major: st.stx_dev_major,
        dev_minor: st.stx_dev_minor,
    };
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn statx(_: RawFd, _: &CStr, _: i32, _: u32, _: &mut StatxBuf) -> Res<()> {
    Err(Errno { code: libc::ENOSYS })
}

/// Stats `path`, which is relative to the working directory unless it is absolute.
pub fn stat_path(path: &[u8], flags: i32) -> Res<CStat> {
    let mut st = crate::sys::zero_stat();
    fstatat(AT_FDCWD, &cstr(path)?, &mut st, flags)?;
    Ok(st)
}
fn fstatat(dir: RawFd, name: &CStr, st: &mut CStat, flags: i32) -> Res<()> {
    // SAFETY: `name` is NUL-terminated and `st` is a whole `struct stat`.
    retry(|| unsafe { libc::fstatat(dir, name.as_ptr(), &mut st.0, flags) })?;
    Ok(())
}
fn openat(dir: RawFd, name: &CStr, flags: i32, mode: u32) -> Res<OwnedFd> {
    // SAFETY: `name` is NUL-terminated, and `mode` is what `openat` reads with `O_CREAT`.
    let fd = retry(|| unsafe { libc::openat(dir, name.as_ptr(), flags | libc::O_CLOEXEC, mode) })?;
    // SAFETY: openat just returned this descriptor, so nothing else owns it.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}
fn unlinkat(dir: RawFd, name: &CStr, flags: i32) -> Res<()> {
    // SAFETY: `name` is NUL-terminated.
    retry(|| unsafe { libc::unlinkat(dir, name.as_ptr(), flags) }).map(drop)
}

/// A directory descriptor someone else keeps open.
#[derive(Clone, Copy, Debug)]
pub struct BorrowedDirFd(RawFd);

impl BorrowedDirFd {
    #[inline]
    pub fn statx_in(
        self,
        buf: &[u8],
        off: usize,
        len: usize,
        flags: i32,
        mask: u32,
        stx: &mut StatxBuf,
    ) -> Res<()> {
        statx(self.0, cstr_in(buf, off, len)?, flags, mask, stx)
    }
}

/// Blood's calls on an open directory, for the type `heme-walk` has. The `_in` calls take a name
/// that lies in a buffer with a NUL after it.
pub trait DirCalls: Sized {
    fn raw_fd(&self) -> i32;
    fn borrow_dir(&self) -> BorrowedDirFd {
        BorrowedDirFd(self.raw_fd())
    }
    fn open_dir_bytes(path: &[u8]) -> Res<DirFd> {
        Ok(DirFd::open_path_bytes(path, true)?)
    }
    fn open_dir_nofollow_bytes(path: &[u8]) -> Res<DirFd> {
        Ok(DirFd::open_path_bytes(path, false)?)
    }
    fn cstat(&self) -> Res<CStat> {
        let mut st = crate::sys::zero_stat();
        // SAFETY: `st` is a whole `struct stat`.
        retry(|| unsafe { libc::fstat(self.raw_fd(), &mut st.0) })?;
        Ok(st)
    }
    #[inline]
    fn fstatat_in(
        &self,
        buf: &[u8],
        off: usize,
        len: usize,
        st: &mut CStat,
        flags: i32,
    ) -> Res<()> {
        fstatat(self.raw_fd(), cstr_in(buf, off, len)?, st, flags)
    }
    fn fstatat_bytes(&self, rel: &[u8], flags: i32) -> Res<CStat> {
        let mut st = crate::sys::zero_stat();
        fstatat(self.raw_fd(), &cstr(rel)?, &mut st, flags)?;
        Ok(st)
    }
    #[inline]
    fn statx_in(
        &self,
        buf: &[u8],
        off: usize,
        len: usize,
        flags: i32,
        mask: u32,
        stx: &mut StatxBuf,
    ) -> Res<()> {
        statx(self.raw_fd(), cstr_in(buf, off, len)?, flags, mask, stx)
    }
    /// Stats the directory itself.
    fn statx_self(&self, mask: u32, stx: &mut StatxBuf) -> Res<()> {
        const AT_EMPTY_PATH: i32 = 0x1000;
        statx(
            self.raw_fd(),
            c"",
            AT_EMPTY_PATH | AT_STATX_DONT_SYNC,
            mask,
            stx,
        )
    }
    fn open_at_bytes(&self, rel: &[u8], flags: i32, mode: u32) -> Res<Fd> {
        openat(self.raw_fd(), &cstr(rel)?, flags, mode).map(|fd| Fd(fd.into()))
    }
    fn open_dir_at_in(&self, buf: &[u8], off: usize, len: usize) -> Res<DirFd> {
        open_dir_at(self.raw_fd(), cstr_in(buf, off, len)?, true)
    }
    fn open_dir_at_nofollow_in(&self, buf: &[u8], off: usize, len: usize) -> Res<DirFd> {
        open_dir_at(self.raw_fd(), cstr_in(buf, off, len)?, false)
    }
    fn open_dir_at_nofollow_bytes(&self, rel: &[u8]) -> Res<DirFd> {
        open_dir_at(self.raw_fd(), &cstr(rel)?, false)
    }
    fn unlink_at_bytes(&self, rel: &[u8], flags: i32) -> Res<()> {
        unlinkat(self.raw_fd(), &cstr(rel)?, flags)
    }
    #[cfg(test)]
    fn mkdir_at_bytes(&self, rel: &[u8], mode: u32) -> Res<()> {
        // SAFETY: the name is NUL-terminated.
        let made = unsafe { libc::mkdirat(self.raw_fd(), cstr(rel)?.as_ptr(), mode as _) };
        if made == 0 {
            Ok(())
        } else {
            Err(Errno::last())
        }
    }
    /// Removes the directory `leaf` and all it holds, without following links.
    fn remove_tree_at_bytes(&self, leaf: &[u8]) -> Res<()> {
        remove_tree(self.raw_fd(), &cstr(leaf)?)
    }
    /// Whether the directory is on a file system the kernel makes up, such as `/proc`.
    fn is_linux_kernfs(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            let mut fs = std::mem::MaybeUninit::<libc::statfs>::uninit();
            // SAFETY: `fs` has room for the whole structure.
            if unsafe { libc::fstatfs(self.raw_fd(), fs.as_mut_ptr()) } != 0 {
                return false;
            }
            // SAFETY: the call succeeded, so the structure is filled.
            let magic = unsafe { fs.assume_init() }.f_type;
            is_linux_kernfs_magic(magic as usize)
        }
        #[cfg(not(target_os = "linux"))]
        false
    }
}
impl DirCalls for DirFd {
    #[inline]
    fn raw_fd(&self) -> i32 {
        self.as_raw_fd()
    }
}

fn open_dir_at(dir: RawFd, name: &CStr, follow: bool) -> Res<DirFd> {
    let nofollow = if follow { 0 } else { libc::O_NOFOLLOW };
    openat(dir, name, O_RDONLY | libc::O_DIRECTORY | nofollow, 0).map(DirFd::from)
}

fn is_dir(dir: RawFd, name: &CStr) -> Res<bool> {
    let mut st = crate::sys::zero_stat();
    fstatat(dir, name, &mut st, AT_SYMLINK_NOFOLLOW)?;
    Ok(crate::sys::stat_mode(&st) & 0xf000 == 0x4000)
}

fn remove_tree(dir: RawFd, name: &CStr) -> Res<()> {
    struct Frame {
        fd: DirFd,
        name: CString,
        todo: Vec<CString>,
    }
    fn enter(parent: RawFd, name: &CStr) -> Res<Frame> {
        let fd = open_dir_at(parent, name, false)?;
        let (mut cursor, mut buf, mut todo) = (DirCursor::new(), vec![], vec![]);
        while let Some(e) = cursor.next(&fd, &mut buf, 32 * 1024)? {
            todo.push(cstr_in(&buf, e.name_off, e.name_len)?.to_owned());
        }
        let name = name.to_owned();
        Ok(Frame { fd, name, todo })
    }
    let mut stack = vec![enter(dir, name)?];
    while let Some(top) = stack.last_mut() {
        let fd = top.fd.as_raw_fd();
        if let Some(name) = top.todo.pop() {
            if is_dir(fd, &name)? {
                stack.push(enter(fd, &name)?);
            } else {
                unlinkat(fd, &name, 0)?;
            }
            continue;
        }
        let name = std::mem::take(&mut top.name);
        stack.pop();
        let parent = stack.last().map_or(dir, |f| f.fd.as_raw_fd());
        unlinkat(parent, &name, libc::AT_REMOVEDIR)?;
    }
    Ok(())
}

/// Whether `magic` is the type of a file system that the kernel makes up.
#[cfg(any(target_os = "linux", test))]
pub fn is_linux_kernfs_magic(magic: usize) -> bool {
    const PROC: usize = 0x9fa0;
    const SYSFS: usize = 0x6265_6572;
    const CGROUP: usize = 0x27_e0eb;
    const CGROUP2: usize = 0x6367_7270;
    const DEBUGFS: usize = 0x6462_6720;
    const TRACEFS: usize = 0x7472_6163;
    const SECURITYFS: usize = 0x7363_6673;
    const SELINUX: usize = 0xf97c_ff8c;
    const SMACK: usize = 0x4341_5d53;
    const DEVFS: usize = 0x1373;
    const DEVPTS: usize = 0x1cd1;
    const PSTORE: usize = 0x6165_676c;
    const EFIVARFS: usize = 0xde5e_81e4;
    const BPF: usize = 0xcafe_4a11;
    const BINFMT_MISC: usize = 0x4249_4e4d;
    const CONFIGFS: usize = 0x6265_6570;
    const FUSECTL: usize = 0x6573_5543;
    const NSFS: usize = 0x6e73_6673;
    matches!(
        magic,
        PROC | SYSFS
            | CGROUP
            | CGROUP2
            | DEBUGFS
            | TRACEFS
            | SECURITYFS
            | SELINUX
            | SMACK
            | DEVFS
            | DEVPTS
            | PSTORE
            | EFIVARFS
            | BPF
            | BINFMT_MISC
            | CONFIGFS
            | FUSECTL
            | NSFS
    )
}

pub fn o_nofollow() -> i32 {
    libc::O_NOFOLLOW
}
/// Blood's number of the system: 0 for Linux, 1 for macOS.
#[inline(always)]
pub const fn target_os() -> u8 {
    if cfg!(target_os = "macos") { 1 } else { 0 }
}
/// The processors this process may use, asked once and kept, as Blood does: the scan asks for each
/// directory, and one answer costs about 20 system calls on Linux, where it reads the cgroup files.
pub fn cpu_count() -> usize {
    static CPUS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *CPUS.get_or_init(heme_walk::os::cpu_count)
}

fn std_err(raw: i32) -> ManuallyDrop<File> {
    // SAFETY: the file is never dropped, so the descriptor stays with its owner.
    ManuallyDrop::new(unsafe { File::from_raw_fd(raw) })
}
/// Writes to standard error past every buffer, from any thread. A failure is of no interest.
pub fn write_stderr(bytes: &[u8]) {
    let _ = std_err(2).write_all(bytes);
}
/// The events that are ready within `timeout_ms`: 0 for none, negative for an error.
pub fn term_poll(fd: i32, events: i16, timeout_ms: i32) -> i32 {
    let mut one = libc::pollfd {
        fd,
        events,
        revents: 0,
    };
    // SAFETY: `one` is one valid pollfd.
    match unsafe { libc::poll(&mut one, 1, timeout_ms) } {
        n if n <= 0 => n,
        _ => i32::from(one.revents),
    }
}

/// System calls that a test may want to see fail.
pub struct Libc;

impl Libc {
    pub fn read(fd: i32, buf: &mut [u8]) -> Res<i64> {
        // SAFETY: the pointer and length describe `buf`.
        let got = retry(|| unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) })?;
        Ok(got as i64)
    }
}
