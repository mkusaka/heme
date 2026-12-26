//! Safe wrappers over the directory system calls the scanner and the delete action need.
use std::ffi::{CStr, CString};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

impl Kind {
    fn from_mode(mode: u32) -> Kind {
        match mode & libc::S_IFMT as u32 {
            m if m == libc::S_IFREG as u32 => Kind::File,
            m if m == libc::S_IFDIR as u32 => Kind::Dir,
            m if m == libc::S_IFLNK as u32 => Kind::Symlink,
            _ => Kind::Other,
        }
    }

    fn from_dtype(t: u8) -> Kind {
        match t {
            libc::DT_REG => Kind::File,
            libc::DT_DIR => Kind::Dir,
            libc::DT_LNK => Kind::Symlink,
            _ => Kind::Other,
        }
    }
}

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
        kind: Kind::from_mode(st.stx_mode as u32),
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
        kind: Kind::from_mode(st.st_mode as u32),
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

pub fn open_dir_at(dir: RawFd, name: &CStr, follow: bool) -> Result<OwnedFd, i32> {
    let nofollow = if follow { 0 } else { libc::O_NOFOLLOW };
    open_at(dir, name, libc::O_RDONLY | libc::O_DIRECTORY | nofollow)
}

/// Splits a path that is too long for one call into its opened parent and its last component.
fn long_parent(path: &[u8]) -> Result<(OwnedFd, CString), i32> {
    let mut dir: Option<OwnedFd> = None;
    let mut rest = path;
    loop {
        let base = dir.as_ref().map_or(libc::AT_FDCWD, AsRawFd::as_raw_fd);
        let window = &rest[..rest.len().min(1000)];
        let whole = window.len() == rest.len();
        let Some(cut) = window.iter().rposition(|b| *b == b'/') else {
            return match (dir, whole) {
                (Some(d), true) => Ok((d, cstr(rest)?)),
                _ => Err(libc::ENAMETOOLONG),
            };
        };
        dir = Some(open_dir_at(base, &cstr(&rest[..cut.max(1)])?, true)?);
        rest = &rest[cut + 1..];
    }
}

/// Opens a directory by path, however long the path is.
pub fn open_dir(path: &[u8], follow: bool) -> Result<OwnedFd, i32> {
    match open_dir_at(libc::AT_FDCWD, &cstr(path)?, follow) {
        Err(libc::ENAMETOOLONG) => {
            let (dir, leaf) = long_parent(path)?;
            open_dir_at(dir.as_raw_fd(), &leaf, follow)
        }
        r => r,
    }
}

/// Stats a path, however long it is.
pub fn stat(path: &[u8], follow: bool) -> Result<Stat, i32> {
    if path.is_empty() {
        return Err(libc::ENOENT);
    }
    match stat_at(libc::AT_FDCWD, &cstr(path)?, follow) {
        Err(libc::ENAMETOOLONG) => {
            let (dir, leaf) = long_parent(path)?;
            stat_at(dir.as_raw_fd(), &leaf, follow)
        }
        r => r,
    }
}

/// Raises the soft descriptor limit toward `want` and returns the resulting limit.
pub fn raise_nofile(want: u64) -> u64 {
    // SAFETY: `lim` is a valid rlimit that both calls only read or fill.
    unsafe {
        let mut lim: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) != 0 {
            return 64;
        }
        let soft = lim.rlim_cur;
        lim.rlim_cur = (want as libc::rlim_t).min(lim.rlim_max);
        if lim.rlim_cur > soft && libc::setrlimit(libc::RLIMIT_NOFILE, &lim) == 0 {
            return lim.rlim_cur as u64;
        }
        soft as u64
    }
}

/// Calls `f` with each name and its type (`None` when the filesystem does not say).
#[cfg(target_os = "linux")]
pub fn read_names(
    fd: &OwnedFd,
    buf: &mut Vec<u8>,
    mut f: impl FnMut(&CStr, Option<Kind>),
) -> Result<(), i32> {
    buf.resize(buf.len().max(256 * 1024), 0);
    loop {
        // SAFETY: the kernel writes at most `buf.len()` bytes into `buf`.
        let n = retry(|| unsafe {
            libc::syscall(
                libc::SYS_getdents64,
                fd.as_raw_fd(),
                buf.as_mut_ptr(),
                buf.len(),
            )
        })? as usize;
        if n == 0 {
            return Ok(());
        }
        let mut at = 0;
        // Each record is u64 ino, i64 off, u16 reclen, u8 type, then the name.
        while at + 19 < n {
            let len = u16::from_ne_bytes([buf[at + 16], buf[at + 17]]) as usize;
            let rec = buf.get(at..at + len).ok_or(libc::EINVAL)?;
            let name = rec
                .get(19..)
                .and_then(|r| CStr::from_bytes_until_nul(r).ok())
                .ok_or(libc::EINVAL)?;
            if !matches!(name.to_bytes(), b"." | b"..") {
                f(
                    name,
                    (rec[18] != libc::DT_UNKNOWN).then(|| Kind::from_dtype(rec[18])),
                );
            }
            at += len;
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn read_names(
    fd: &OwnedFd,
    _buf: &mut Vec<u8>,
    mut f: impl FnMut(&CStr, Option<Kind>),
) -> Result<(), i32> {
    use std::os::fd::IntoRawFd;
    let dup = fd
        .try_clone()
        .map_err(|e| e.raw_os_error().unwrap_or(libc::EMFILE))?
        .into_raw_fd();
    // SAFETY: `dup` is an open directory descriptor whose ownership moves to the DIR stream,
    // or stays here to be closed when fdopendir fails.
    let dir = unsafe {
        let d = libc::fdopendir(dup);
        if d.is_null() {
            let e = errno();
            libc::close(dup);
            return Err(e);
        }
        d
    };
    let r = loop {
        // SAFETY: `dir` is open, and errno is cleared to tell the end from an error.
        let ent = unsafe {
            clear_errno();
            libc::readdir(dir)
        };
        if ent.is_null() {
            break match errno() {
                0 => Ok(()),
                e => Err(e),
            };
        }
        // SAFETY: readdir returned a valid entry whose d_name is NUL-terminated and stays
        // valid until the next readdir call.
        let (name, t) = unsafe { (CStr::from_ptr((*ent).d_name.as_ptr()), (*ent).d_type) };
        if !matches!(name.to_bytes(), b"." | b"..") {
            f(name, (t != libc::DT_UNKNOWN).then(|| Kind::from_dtype(t)));
        }
    };
    // SAFETY: `dir` came from fdopendir and is closed exactly once.
    unsafe { libc::closedir(dir) };
    r
}

#[cfg(not(target_os = "linux"))]
fn clear_errno() {
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    // SAFETY: __error returns the calling thread's errno location.
    unsafe {
        *libc::__error() = 0
    };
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
        fd: OwnedFd,
        name: CString,
        todo: Vec<(CString, bool)>,
    }
    let enter = |parent: RawFd, name: &CStr| -> Result<Frame, i32> {
        let fd = open_dir_at(parent, name, false)?;
        let mut todo = vec![];
        read_names(&fd, &mut vec![], |n, k| {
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

/// Missing from the libc crate.
#[cfg(target_os = "macos")]
const ATTR_CMN_ERROR: u32 = 0x2000_0000;

/// One entry of a bulk listing.
#[cfg(target_os = "macos")]
pub struct Bulk<'a> {
    pub name: &'a CStr,
    /// `None` when the kernel left out something the scanner reads, so it must stat instead.
    pub stat: Option<Stat>,
    pub kind: Option<Kind>,
    pub flags: u32,
}

#[cfg(target_os = "macos")]
pub enum BulkEnd {
    Done,
    /// The volume cannot answer bulk requests and nothing was reported yet.
    Unsupported,
}

/// Lists a directory with getattrlistbulk, which returns names and attributes together and so
/// replaces one stat per entry. `f` receives `Err` for a record that cannot be decoded.
#[cfg(target_os = "macos")]
pub fn read_bulk(
    fd: &OwnedFd,
    buf: &mut Vec<u8>,
    mut f: impl FnMut(Result<Bulk, i32>),
) -> Result<BulkEnd, i32> {
    const CMN: u32 = libc::ATTR_CMN_RETURNED_ATTRS
        | libc::ATTR_CMN_NAME
        | libc::ATTR_CMN_DEVID
        | libc::ATTR_CMN_OBJTYPE
        | libc::ATTR_CMN_MODTIME
        | libc::ATTR_CMN_FLAGS
        | libc::ATTR_CMN_FILEID
        | ATTR_CMN_ERROR;
    const DIR: u32 = libc::ATTR_DIR_MOUNTSTATUS | libc::ATTR_DIR_ALLOCSIZE;
    const FILE: u32 =
        libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE | libc::ATTR_FILE_DATALENGTH;
    const OPTS: u64 = 0x1 /* FSOPT_NOFOLLOW */ | 0x200 /* FSOPT_RETURN_REALDEV */;
    let mut al = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: CMN,
        volattr: 0,
        dirattr: DIR,
        fileattr: FILE,
        forkattr: 0,
    };
    buf.resize(buf.len().max(64 * 1024), 0);
    let mut first = true;
    loop {
        // SAFETY: `al` is a valid request and the kernel writes at most `buf.len()` bytes.
        let r = retry(|| unsafe {
            libc::getattrlistbulk(
                fd.as_raw_fd(),
                (&raw mut al).cast(),
                buf.as_mut_ptr().cast(),
                buf.len(),
                OPTS,
            )
        });
        let n = match r {
            Err(libc::ENOTSUP | libc::EINVAL | libc::ENOSYS) if first => {
                return Ok(BulkEnd::Unsupported);
            }
            r => r?,
        };
        if n == 0 {
            return Ok(BulkEnd::Done);
        }
        first = false;
        let mut at = 0;
        for _ in 0..n {
            let len = u32_at(buf, at).ok_or(libc::EINVAL)? as usize;
            let rec = buf.get(at..at + len).ok_or(libc::EINVAL)?;
            at += len;
            f(decode(rec).ok_or(libc::EINVAL));
        }
    }
}

#[cfg(target_os = "macos")]
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4)?.try_into().ok().map(u32::from_ne_bytes)
}

/// Decodes one record: a length, five returned-attribute masks, then each returned attribute in
/// bit order. The name is stored as an offset from its own position.
#[cfg(target_os = "macos")]
fn decode(rec: &[u8]) -> Option<Bulk<'_>> {
    let (cmn, dir, file) = (u32_at(rec, 4)?, u32_at(rec, 12)?, u32_at(rec, 16)?);
    let mut q = 24;
    let mut take = |mask: u32, bit: u32, n: usize| -> Option<Option<u64>> {
        if mask & bit == 0 {
            return Some(None);
        }
        let mut v = [0u8; 8];
        let m = n.min(8);
        v[..m].copy_from_slice(rec.get(q..q + n)?.get(..m)?);
        q += n;
        Some(Some(u64::from_ne_bytes(v)))
    };
    let err = take(cmn, ATTR_CMN_ERROR, 4)?.unwrap_or(0);
    let name = take(cmn, libc::ATTR_CMN_NAME, 8)??;
    let name_ref = if cmn & ATTR_CMN_ERROR != 0 { 28 } else { 24 };
    let dev = take(cmn, libc::ATTR_CMN_DEVID, 4)?;
    let objtype = take(cmn, libc::ATTR_CMN_OBJTYPE, 4)?.unwrap_or(0);
    let mtime = take(cmn, libc::ATTR_CMN_MODTIME, 16)?;
    let flags = take(cmn, libc::ATTR_CMN_FLAGS, 4)?.unwrap_or(0) as u32;
    let ino = take(cmn, libc::ATTR_CMN_FILEID, 8)?;
    let mount = take(dir, libc::ATTR_DIR_MOUNTSTATUS, 4)?.unwrap_or(0);
    let dir_disk = take(dir, libc::ATTR_DIR_ALLOCSIZE, 8)?;
    let nlink = take(file, libc::ATTR_FILE_LINKCOUNT, 4)?;
    let file_disk = take(file, libc::ATTR_FILE_ALLOCSIZE, 8)?;
    let size = take(file, libc::ATTR_FILE_DATALENGTH, 8)?;

    let off = name_ref + name as u32 as usize;
    let name = CStr::from_bytes_until_nul(rec.get(off..)?).ok()?;
    if name.is_empty() {
        return None;
    }
    let kind = match objtype {
        0 => None,
        1 => Some(Kind::File),
        2 => Some(Kind::Dir),
        5 => Some(Kind::Symlink),
        _ => Some(Kind::Other),
    };
    let sized = nlink.is_some() && file_disk.is_some() && size.is_some();
    let stat = match (kind, ino, mtime) {
        (Some(k), Some(ino), Some(mtime))
            if err == 0
                && match k {
                    // A mount point or firmlink hides another volume's root directory.
                    Kind::Dir => mount == 0 && flags & FIRMLINK == 0,
                    Kind::Other => true,
                    _ => sized,
                } =>
        {
            let pos = |v: Option<u64>| (v.unwrap_or(0) as i64).max(0) as u64;
            Some(Stat {
                kind: k,
                dev: dev?,
                ino,
                nlink: (nlink.unwrap_or(1) as u32).max(1),
                size: pos(size),
                disk: pos(file_disk.or(dir_disk)),
                mtime: mtime as i64,
                flags,
            })
        }
        _ => None,
    };
    Some(Bulk {
        name,
        stat,
        kind,
        flags,
    })
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn truncated_records_are_rejected() {
        let mut rec = vec![0u8; 24];
        rec[..4].copy_from_slice(&24u32.to_ne_bytes());
        assert!(decode(&rec).is_none(), "a record without a name");
        rec[4..8].copy_from_slice(&libc::ATTR_CMN_NAME.to_ne_bytes());
        assert!(decode(&rec).is_none(), "a name past the end");
        rec.extend_from_slice(&8u32.to_ne_bytes());
        rec.extend_from_slice(&2u32.to_ne_bytes());
        rec.extend_from_slice(b"a\0");
        let b = decode(&rec).unwrap();
        assert_eq!(b.name.to_bytes(), b"a");
        assert!(b.stat.is_none(), "missing attributes need a stat");
    }
}
