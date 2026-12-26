//! Safe wrappers over the directory system calls the scanner and the delete action need.
use std::ffi::{CStr, CString};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

pub use heme_walk::FileKind as Kind;
use heme_walk::{DirCursor, DirFd};

#[derive(Clone, Copy)]
pub struct Stat {
    pub kind: Kind,
    pub dev: u64,
    pub ino: u64,
    pub nlink: u32,
    pub size: u64,
    pub disk: u64,
    pub mtime: i64,
    /// BSD file flags; 0 on Linux.
    pub flags: u32,
}

pub const FIRMLINK: u32 = 0x0080_0000;
pub const DATALESS: u32 = 0x4000_0000;
pub const COMPRESSED: u32 = 0x20;

pub fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// `strerror` text without Rust's "(os error N)" suffix.
pub fn strerror(code: i32) -> String {
    // SAFETY: strerror returns a NUL-terminated string that is copied before any other call.
    let s = unsafe { CStr::from_ptr(libc::strerror(code)) };
    s.to_string_lossy().into_owned()
}

/// Like [`strerror`], but EPERM reads the same as EACCES, as in file open errors.
pub fn io_message(code: i32) -> String {
    strerror(if code == libc::EPERM {
        libc::EACCES
    } else {
        code
    })
}

fn retry<T: PartialEq + From<i8>>(mut f: impl FnMut() -> T) -> Result<T, i32> {
    loop {
        let r = f();
        if r != T::from(-1) {
            return Ok(r);
        }
        let e = errno();
        if e != libc::EINTR {
            return Err(e);
        }
    }
}

pub fn cstr(b: &[u8]) -> Result<CString, i32> {
    CString::new(b).map_err(|_| libc::ENOENT)
}

/// Stats `name` relative to `dir`.
#[cfg(target_os = "linux")]
pub fn stat_at(dir: RawFd, name: &CStr, follow: bool) -> Result<Stat, i32> {
    // SAFETY: `statx` is plain data for which all-zero is valid.
    let mut st: libc::statx = unsafe { std::mem::zeroed() };
    let nofollow = if follow { 0 } else { libc::AT_SYMLINK_NOFOLLOW };
    let mask = libc::STATX_TYPE
        | libc::STATX_NLINK
        | libc::STATX_INO
        | libc::STATX_SIZE
        | libc::STATX_BLOCKS
        | libc::STATX_MTIME;
    // DONT_SYNC keeps network filesystems from revalidating every entry.
    // SAFETY: `name` is NUL-terminated and `st` is a valid buffer for the whole call.
    retry(|| unsafe {
        libc::statx(
            dir,
            name.as_ptr(),
            nofollow | libc::AT_STATX_DONT_SYNC,
            mask,
            &mut st,
        )
    })?;
    Ok(Stat {
        kind: Kind::of_mode(st.stx_mode as u32),
        dev: libc::makedev(st.stx_dev_major, st.stx_dev_minor) as u64,
        ino: st.stx_ino,
        nlink: st.stx_nlink.max(1),
        size: st.stx_size,
        disk: st.stx_blocks.saturating_mul(512),
        mtime: st.stx_mtime.tv_sec,
        flags: 0,
    })
}

#[cfg(not(target_os = "linux"))]
pub fn stat_at(dir: RawFd, name: &CStr, follow: bool) -> Result<Stat, i32> {
    // Reports the real device behind a firmlink, matching FSOPT_RETURN_REALDEV.
    #[cfg(target_os = "macos")]
    const REALDEV: i32 = 0x0200;
    #[cfg(not(target_os = "macos"))]
    const REALDEV: i32 = 0;
    // SAFETY: `stat` is plain data for which all-zero is valid.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    let nofollow = if follow { 0 } else { libc::AT_SYMLINK_NOFOLLOW };
    // SAFETY: `name` is NUL-terminated and `st` is a valid buffer for the whole call.
    retry(|| unsafe { libc::fstatat(dir, name.as_ptr(), &mut st, nofollow | REALDEV) })?;
    Ok(Stat {
        kind: Kind::of_mode(st.st_mode as u32),
        dev: st.st_dev as u32 as u64,
        ino: st.st_ino as u64,
        nlink: (st.st_nlink as u32).max(1),
        size: st.st_size.max(0) as u64,
        disk: (st.st_blocks.max(0) as u64).saturating_mul(512),
        mtime: st.st_mtime as i64,
        #[cfg(target_os = "macos")]
        flags: st.st_flags,
        #[cfg(not(target_os = "macos"))]
        flags: 0,
    })
}

pub fn open_at(dir: RawFd, name: &CStr, flags: i32) -> Result<OwnedFd, i32> {
    // SAFETY: `name` is NUL-terminated; no mode is needed because O_CREAT is never passed.
    let fd = retry(|| unsafe { libc::openat(dir, name.as_ptr(), flags | libc::O_CLOEXEC) })?;
    // SAFETY: openat just returned this descriptor, so nothing else owns it.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub fn open_dir_at(dir: RawFd, name: &CStr, follow: bool) -> Result<DirFd, i32> {
    let nofollow = if follow { 0 } else { libc::O_NOFOLLOW };
    open_at(dir, name, libc::O_RDONLY | libc::O_DIRECTORY | nofollow).map(DirFd::from)
}

/// Opens a directory by path, however long the path is.
pub fn open_dir(path: &[u8], follow: bool) -> Result<DirFd, i32> {
    DirFd::open_path_bytes(path, follow).map_err(|e| e.0)
}

/// Stats a path, however long it is.
pub fn stat(path: &[u8], follow: bool) -> Result<Stat, i32> {
    if path.is_empty() {
        return Err(libc::ENOENT);
    }
    match stat_at(libc::AT_FDCWD, &cstr(path)?, follow) {
        Err(libc::ENAMETOOLONG) => {
            let cut = path.iter().rposition(|b| *b == b'/');
            let (dir, leaf) =
                cut.map_or((&b"."[..], path), |i| (&path[..i.max(1)], &path[i + 1..]));
            let dir = open_dir(dir, true)?;
            stat_at(dir.as_raw_fd(), &cstr(leaf)?, follow)
        }
        r => r,
    }
}

/// Calls `f` with each name and its type (`None` when the filesystem does not say).
fn read_names(dir: &DirFd, mut f: impl FnMut(&CStr, Option<Kind>)) -> Result<(), i32> {
    let (mut cursor, mut buf) = (DirCursor::new(), vec![]);
    while let Some(e) = cursor.next(dir, &mut buf, 32 * 1024).map_err(|e| e.0)? {
        let name = CStr::from_bytes_with_nul(&buf[e.name_off..=e.name_off + e.name_len]);
        f(name.map_err(|_| libc::EINVAL)?, Kind::of_dtype(e.dtype));
    }
    Ok(())
}

/// Removes `name` under `dir`, descending without following symlinks.
pub fn remove_tree(dir: RawFd, name: &CStr) -> Result<(), i32> {
    let unlink = |d: RawFd, n: &CStr, flags| {
        // SAFETY: `n` is NUL-terminated and `d` is an open directory.
        retry(|| unsafe { libc::unlinkat(d, n.as_ptr(), flags) }).map(drop)
    };
    if stat_at(dir, name, false)?.kind != Kind::Dir {
        return unlink(dir, name, 0);
    }
    struct Frame {
        fd: DirFd,
        name: CString,
        todo: Vec<(CString, bool)>,
    }
    let enter = |parent: RawFd, name: &CStr| -> Result<Frame, i32> {
        let fd = open_dir_at(parent, name, false)?;
        let mut todo = vec![];
        read_names(&fd, |n, k| {
            todo.push((n.to_owned(), !matches!(k, None | Some(Kind::Dir))));
        })?;
        Ok(Frame {
            fd,
            name: name.to_owned(),
            todo,
        })
    };
    let mut stack = vec![enter(dir, name)?];
    while let Some(top) = stack.last_mut() {
        let fd = top.fd.as_raw_fd();
        if let Some((n, leaf)) = top.todo.pop() {
            if leaf || stat_at(fd, &n, false)?.kind != Kind::Dir {
                unlink(fd, &n, 0)?;
            } else {
                stack.push(enter(fd, &n)?);
            }
            continue;
        }
        let done = stack.pop().ok_or(libc::EINVAL)?;
        let parent = stack.last().map_or(dir, |f| f.fd.as_raw_fd());
        unlink(parent, &done.name, libc::AT_REMOVEDIR)?;
    }
    Ok(())
}
