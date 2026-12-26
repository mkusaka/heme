//! Thin wrappers over the directory syscalls: descriptor-relative opens and stats, and one
//! listing primitive with a kernel-specific backend per system.
use std::ffi::{CStr, CString};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    File,
    Dir,
    Link,
    Other,
}

/// What a bulk listing already knows about an entry, so no `fstatat` is needed for it.
#[derive(Clone, Copy, Default)]
pub struct Meta {
    pub present: bool,
    pub size: u64,
    pub mtime_ns: i64,
    pub mode: u32,
}

/// One listed entry. The name sits NUL-terminated in [`Listing::names`].
#[derive(Clone, Copy)]
pub struct Item {
    off: u32,
    len: u32,
    pub kind: Kind,
    pub meta: Meta,
}

/// A reusable directory listing.
#[derive(Default)]
pub struct Listing {
    buf: Vec<u64>,
    names: Vec<u8>,
    pub items: Vec<Item>,
}

impl Listing {
    pub fn name(&self, it: &Item) -> &[u8] {
        &self.names[it.off as usize..(it.off + it.len) as usize]
    }

    pub fn cname(&self, it: &Item) -> &CStr {
        let raw = &self.names[it.off as usize..(it.off + it.len) as usize + 1];
        CStr::from_bytes_with_nul(raw).expect("directory entry names hold no NUL")
    }

    fn push(&mut self, name: &[u8], kind: Kind, meta: Meta) {
        let off = self.names.len() as u32;
        self.names.extend_from_slice(name);
        self.names.push(0);
        self.items.push(Item {
            off,
            len: name.len() as u32,
            kind,
            meta,
        });
    }

    pub fn sort(&mut self) {
        let names = &self.names;
        self.items
            .sort_unstable_by_key(|i| &names[i.off as usize..(i.off + i.len) as usize]);
    }

    /// Lists `dir`, offering every entry to `keep` before its name is copied. `want_meta` asks
    /// for sizes, times and modes in the same pass where the system can provide them.
    pub fn read(
        &mut self,
        dir: &OwnedFd,
        want_meta: bool,
        mut keep: impl FnMut(&[u8], Kind) -> bool,
    ) -> io::Result<()> {
        self.names.clear();
        self.items.clear();
        if want_meta && backend::read_bulk(self, dir, &mut keep)? {
            return Ok(());
        }
        backend::read_plain(self, dir, &mut keep)
    }

    /// The scratch buffer, kept outside `self` while entries are pushed.
    fn take_buf(&mut self) -> Vec<u64> {
        let mut b = std::mem::take(&mut self.buf);
        b.resize(CHUNK / 8, 0);
        b
    }

    fn offer(
        &mut self,
        dir: &OwnedFd,
        name: &[u8],
        dtype: u8,
        keep: &mut dyn FnMut(&[u8], Kind) -> bool,
    ) {
        if name == b"." || name == b".." || name.is_empty() {
            return;
        }
        let kind = match dtype {
            libc::DT_REG => Kind::File,
            libc::DT_DIR => Kind::Dir,
            libc::DT_LNK => Kind::Link,
            libc::DT_UNKNOWN => CString::new(name)
                .ok()
                .and_then(|c| stat_at(dir.as_raw_fd(), &c, false).ok())
                .map_or(Kind::Other, |s| kind_of(&s)),
            _ => Kind::Other,
        };
        if keep(name, kind) {
            self.push(name, kind, Meta::default());
        }
    }
}

const CHUNK: usize = 32 * 1024;

fn as_bytes(buf: &[u64]) -> &[u8] {
    // SAFETY: a `u64` slice is always valid to view as initialized bytes of the same extent.
    unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), buf.len() * 8) }
}

/// Splits one chunk of packed `dirent` records into `(name, d_type)` pairs.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn each_dirent(
    mut raw: &[u8],
    reclen_at: usize,
    type_at: usize,
    name_at: usize,
    mut f: impl FnMut(&[u8], u8),
) -> io::Result<()> {
    let bad = || io::Error::from_raw_os_error(libc::EINVAL);
    while !raw.is_empty() {
        let len = raw.get(reclen_at..reclen_at + 2).ok_or_else(bad)?;
        let len = u16::from_ne_bytes([len[0], len[1]]) as usize;
        if len <= name_at || len > raw.len() {
            return Err(bad());
        }
        let name = &raw[name_at..len];
        let end = memchr::memchr(0, name).ok_or_else(bad)?;
        f(&name[..end], raw[type_at]);
        raw = &raw[len..];
    }
    Ok(())
}

#[cfg(target_os = "macos")]
mod backend {
    use super::*;

    unsafe extern "C" {
        /// The syscall `readdir(3)` itself is built on.
        fn __getdirentries64(
            fd: libc::c_int,
            buf: *mut libc::c_void,
            len: libc::size_t,
            base: *mut i64,
        ) -> libc::ssize_t;
    }

    /// Set by the kernel in the last word of a buffer of 1024 bytes or more once the directory
    /// has been read to its end, which saves the final empty read.
    const EOF_FLAG: u32 = 1;

    pub fn read_plain(
        l: &mut Listing,
        dir: &OwnedFd,
        keep: &mut dyn FnMut(&[u8], Kind) -> bool,
    ) -> io::Result<()> {
        let mut buf = l.take_buf();
        let mut base = 0i64;
        let res = loop {
            *buf.last_mut().unwrap() = 0;
            // SAFETY: the pointer and length describe `buf`, which outlives the call.
            let n = unsafe {
                __getdirentries64(
                    dir.as_raw_fd(),
                    buf.as_mut_ptr().cast(),
                    buf.len() * 8,
                    &mut base,
                )
            };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                break Err(e);
            }
            if n == 0 {
                break Ok(());
            }
            let raw = as_bytes(&buf);
            if let Err(e) = each_dirent(&raw[..n as usize], 16, 20, 21, |name, t| {
                l.offer(dir, name, t, keep)
            }) {
                break Err(e);
            }
            let tail = &raw[raw.len() - 4..];
            let flags = u32::from_ne_bytes(tail.try_into().unwrap());
            if n as usize <= raw.len() - 4 && flags & EOF_FLAG != 0 {
                break Ok(());
            }
        };
        l.buf = buf;
        res
    }

    /// The per-entry errno, missing from the `libc` crate.
    const ATTR_CMN_ERROR: u32 = 0x2000_0000;
    const CMN: u32 = libc::ATTR_CMN_RETURNED_ATTRS
        | libc::ATTR_CMN_NAME
        | ATTR_CMN_ERROR
        | libc::ATTR_CMN_OBJTYPE
        | libc::ATTR_CMN_MODTIME
        | libc::ATTR_CMN_ACCESSMASK;

    /// Lists with `getattrlistbulk(2)`; `false` when the volume cannot answer it.
    pub fn read_bulk(
        l: &mut Listing,
        dir: &OwnedFd,
        keep: &mut dyn FnMut(&[u8], Kind) -> bool,
    ) -> io::Result<bool> {
        let mut attrs = libc::attrlist {
            bitmapcount: libc::ATTR_BIT_MAP_COUNT,
            reserved: 0,
            commonattr: CMN,
            volattr: 0,
            dirattr: 0,
            fileattr: libc::ATTR_FILE_DATALENGTH,
            forkattr: 0,
        };
        let mut buf = l.take_buf();
        let mut first = true;
        let res = loop {
            // SAFETY: `attrs` and `buf` are live, and the size passed is that of `buf`.
            let n = unsafe {
                libc::getattrlistbulk(
                    dir.as_raw_fd(),
                    (&raw mut attrs).cast(),
                    buf.as_mut_ptr().cast(),
                    buf.len() * 8,
                    u64::from(libc::FSOPT_NOFOLLOW),
                )
            };
            if n < 0 {
                let e = io::Error::last_os_error();
                match e.raw_os_error() {
                    Some(libc::EINTR) => continue,
                    Some(libc::ENOSYS | libc::EINVAL | libc::ENOTSUP) if first => break Ok(false),
                    _ => break Err(e),
                }
            }
            first = false;
            if n == 0 {
                break Ok(true);
            }
            let mut raw = as_bytes(&buf);
            for _ in 0..n {
                let Some(len) = word(raw, 0).map(|v| v as usize) else {
                    break;
                };
                if len < 24 || len > raw.len() {
                    break;
                }
                if let Some((name, kind, meta)) = decode(&raw[..len])
                    && name != b"."
                    && name != b".."
                {
                    let (kind, meta) = if meta.present {
                        (kind, meta)
                    } else {
                        restat(dir, name, kind)
                    };
                    if keep(name, kind) {
                        l.push(name, kind, meta);
                    }
                }
                raw = &raw[len..];
            }
        };
        l.buf = buf;
        res
    }

    fn word(b: &[u8], at: usize) -> Option<u32> {
        Some(u32::from_ne_bytes(b.get(at..at + 4)?.try_into().ok()?))
    }

    fn long(b: &[u8], at: usize) -> Option<i64> {
        Some(i64::from_ne_bytes(b.get(at..at + 8)?.try_into().ok()?))
    }

    /// Decodes one record: its length, five bitmaps of returned attributes, then the attributes
    /// in ascending bit order, with the error word first.
    pub fn decode(rec: &[u8]) -> Option<(&[u8], Kind, Meta)> {
        let (cmn, file) = (word(rec, 4)?, word(rec, 16)?);
        let mut at = 24;
        let mut err = 0;
        if cmn & ATTR_CMN_ERROR != 0 {
            err = word(rec, at)?;
            at += 4;
        }
        if cmn & libc::ATTR_CMN_NAME == 0 {
            return None;
        }
        let start = at.checked_add(usize::try_from(word(rec, at)? as i32).ok()?)?;
        let name = rec.get(start..start.checked_add(word(rec, at + 4)? as usize)?)?;
        let name = &name[..memchr::memchr(0, name)?];
        if name.is_empty() {
            return None;
        }
        at += 8;
        let mut kind = None;
        if cmn & libc::ATTR_CMN_OBJTYPE != 0 {
            // `enum vtype`: VNON, VREG, VDIR, VBLK, VCHR, VLNK, VSOCK, VFIFO.
            kind = match word(rec, at)? {
                0 => None,
                1 => Some((Kind::File, libc::S_IFREG)),
                2 => Some((Kind::Dir, libc::S_IFDIR)),
                3 => Some((Kind::Other, libc::S_IFBLK)),
                4 => Some((Kind::Other, libc::S_IFCHR)),
                5 => Some((Kind::Link, libc::S_IFLNK)),
                6 => Some((Kind::Other, libc::S_IFSOCK)),
                7 => Some((Kind::Other, libc::S_IFIFO)),
                _ => Some((Kind::Other, 0)),
            };
            at += 4;
        }
        let mut meta = Meta::default();
        if cmn & libc::ATTR_CMN_MODTIME != 0 {
            meta.mtime_ns = join_ns(long(rec, at)?, long(rec, at + 8)?);
            at += 16;
        }
        if cmn & libc::ATTR_CMN_ACCESSMASK != 0 {
            meta.mode = word(rec, at)?;
            at += 4;
        }
        if file & libc::ATTR_FILE_DATALENGTH != 0 {
            meta.size = long(rec, at)?.max(0) as u64;
        }
        let Some((kind, ifmt)) = kind else {
            return Some((name, Kind::Other, meta));
        };
        let sized = !matches!(kind, Kind::File | Kind::Link);
        meta.present = err == 0
            && cmn & CMN & !ATTR_CMN_ERROR == CMN & !ATTR_CMN_ERROR
            && (sized || file & libc::ATTR_FILE_DATALENGTH != 0);
        if ifmt != 0 {
            meta.mode = meta.mode & 0o7777 | u32::from(ifmt);
        }
        Some((name, kind, meta))
    }

    fn restat(dir: &OwnedFd, name: &[u8], kind: Kind) -> (Kind, Meta) {
        let st = CString::new(name)
            .ok()
            .and_then(|c| stat_at(dir.as_raw_fd(), &c, false).ok());
        st.map_or((kind, Meta::default()), |st| {
            let meta = Meta {
                present: true,
                size: size_of(&st),
                mtime_ns: mtime_of(&st),
                mode: mode_of(&st),
            };
            (kind_of(&st), meta)
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn truncated_or_corrupt_bulk_records_never_panic() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("name.txt"), "body").unwrap();
            let fd = open_root(dir.path().as_os_str().as_encoded_bytes()).unwrap();
            let mut l = Listing::default();
            assert!(read_bulk(&mut l, &fd, &mut |_, _| true).unwrap());
            assert_eq!(l.name(&l.items[0]), b"name.txt");
            assert_eq!(l.items[0].meta.size, 4);
            let fd = open_root(dir.path().as_os_str().as_encoded_bytes()).unwrap();
            let mut keep = |_: &[u8], _| true;
            read_bulk(&mut l, &fd, &mut keep).unwrap();
            let raw = as_bytes(&l.buf).to_vec();
            let len = word(&raw, 0).unwrap() as usize;
            for cut in 0..len {
                decode(&raw[..cut]);
            }
            for at in 0..len {
                for bit in 0..8 {
                    let mut bad = raw[..len].to_vec();
                    bad[at] ^= 1 << bit;
                    decode(&bad);
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod backend {
    use super::*;

    pub fn read_plain(
        l: &mut Listing,
        dir: &OwnedFd,
        keep: &mut dyn FnMut(&[u8], Kind) -> bool,
    ) -> io::Result<()> {
        let mut buf = l.take_buf();
        let res = loop {
            // SAFETY: the pointer and length describe `buf`, which outlives the call.
            let n = unsafe {
                libc::syscall(
                    libc::SYS_getdents64,
                    dir.as_raw_fd(),
                    buf.as_mut_ptr(),
                    buf.len() * 8,
                )
            };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                break Err(e);
            }
            if n == 0 {
                break Ok(());
            }
            if let Err(e) = each_dirent(&as_bytes(&buf)[..n as usize], 16, 18, 19, |name, t| {
                l.offer(dir, name, t, keep)
            }) {
                break Err(e);
            }
        };
        l.buf = buf;
        res
    }

    pub fn read_bulk(
        _: &mut Listing,
        _: &OwnedFd,
        _: &mut dyn FnMut(&[u8], Kind) -> bool,
    ) -> io::Result<bool> {
        Ok(false)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod backend {
    use super::*;
    use std::os::fd::IntoRawFd;

    pub fn read_plain(
        l: &mut Listing,
        dir: &OwnedFd,
        keep: &mut dyn FnMut(&[u8], Kind) -> bool,
    ) -> io::Result<()> {
        let raw = dir.try_clone()?.into_raw_fd();
        // SAFETY: `raw` is an owned directory descriptor that `closedir` releases below.
        let stream = unsafe { libc::fdopendir(raw) };
        if stream.is_null() {
            return Err(io::Error::last_os_error());
        }
        loop {
            // SAFETY: `stream` is open, and the record is read before the next `readdir`.
            let name = unsafe {
                let ent = libc::readdir(stream);
                if ent.is_null() {
                    break;
                }
                CStr::from_ptr((*ent).d_name.as_ptr()).to_bytes().to_vec()
            };
            l.offer(dir, &name, libc::DT_UNKNOWN, keep);
        }
        // SAFETY: `stream` came from `fdopendir` and is not used again.
        unsafe { libc::closedir(stream) };
        Ok(())
    }

    pub fn read_bulk(
        _: &mut Listing,
        _: &OwnedFd,
        _: &mut dyn FnMut(&[u8], Kind) -> bool,
    ) -> io::Result<bool> {
        Ok(false)
    }
}

const DIR_FLAGS: i32 = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC;

pub fn open_at(at: RawFd, path: &CStr, flags: i32) -> io::Result<OwnedFd> {
    loop {
        // SAFETY: `path` is NUL-terminated and outlives the call.
        let fd = unsafe { libc::openat(at, path.as_ptr(), flags | libc::O_CLOEXEC) };
        if fd >= 0 {
            // SAFETY: `fd` was just returned open and nothing else owns it.
            return Ok(unsafe { OwnedFd::from_raw_fd(fd) });
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

pub fn open_dir_at(at: RawFd, path: &CStr, follow: bool) -> io::Result<OwnedFd> {
    let nofollow = if follow { 0 } else { libc::O_NOFOLLOW };
    open_at(at, path, DIR_FLAGS | nofollow)
}

/// Opens the directory at `path` whatever its length: past `PATH_MAX` it is reached one group of
/// components at a time.
pub fn open_dir_path(path: &[u8], follow: bool) -> io::Result<OwnedFd> {
    let mut rest = path;
    let mut at: Option<OwnedFd> = None;
    loop {
        let base = at.as_ref().map_or(libc::AT_FDCWD, |d| d.as_raw_fd());
        if rest.len() < 900 {
            return open_dir_at(base, &cstring(rest)?, follow);
        }
        let Some(cut) = memchr::memrchr(b'/', &rest[..900]).filter(|c| *c > 0) else {
            return Err(io::Error::from_raw_os_error(libc::ENAMETOOLONG));
        };
        let next = open_dir_at(base, &cstring(&rest[..cut])?, true)?;
        at = Some(next);
        rest = &rest[cut..];
        while let [b'/', tail @ ..] = rest {
            rest = tail;
        }
        if rest.is_empty() {
            rest = b".";
        }
    }
}

pub fn open_root(path: &[u8]) -> io::Result<OwnedFd> {
    open_dir_path(path, true)
}

pub fn cstring(path: &[u8]) -> io::Result<CString> {
    CString::new(path).map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))
}

pub fn stat_at(at: RawFd, path: &CStr, follow: bool) -> io::Result<libc::stat> {
    let flags = if follow { 0 } else { libc::AT_SYMLINK_NOFOLLOW };
    // SAFETY: an all-zero `stat` is a valid value to be overwritten.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `path` is NUL-terminated and `st` is a live out-parameter.
    if unsafe { libc::fstatat(at, path.as_ptr(), &mut st, flags) } == 0 {
        Ok(st)
    } else {
        Err(io::Error::last_os_error())
    }
}

pub fn stat_path(path: &[u8], follow: bool) -> io::Result<libc::stat> {
    stat_at(libc::AT_FDCWD, &cstring(path)?, follow)
}

pub fn stat_fd(fd: &OwnedFd) -> io::Result<libc::stat> {
    // SAFETY: an all-zero `stat` is a valid value to be overwritten.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `fd` is open and `st` is a live out-parameter.
    if unsafe { libc::fstat(fd.as_raw_fd(), &mut st) } == 0 {
        Ok(st)
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Whether the effective user may execute `path`, following a symlink.
pub fn can_execute(at: RawFd, path: &CStr) -> bool {
    // SAFETY: `path` is NUL-terminated and outlives the call.
    unsafe { libc::faccessat(at, path.as_ptr(), libc::X_OK, libc::AT_EACCESS) == 0 }
}

pub fn mode_of(st: &libc::stat) -> u32 {
    #[allow(clippy::unnecessary_cast, reason = "mode_t is u16 on macOS")]
    let mode = st.st_mode as u32;
    mode
}

pub fn kind_of(st: &libc::stat) -> Kind {
    match st.st_mode & libc::S_IFMT {
        libc::S_IFREG => Kind::File,
        libc::S_IFDIR => Kind::Dir,
        libc::S_IFLNK => Kind::Link,
        _ => Kind::Other,
    }
}

pub fn size_of(st: &libc::stat) -> u64 {
    st.st_size.max(0) as u64
}

fn join_ns(sec: i64, nsec: i64) -> i64 {
    sec.saturating_mul(1_000_000_000).saturating_add(nsec)
}

pub fn mtime_of(st: &libc::stat) -> i64 {
    join_ns(st.st_mtime, st.st_mtime_nsec)
}

pub fn dev_ino(st: &libc::stat) -> (u64, u64) {
    #[allow(clippy::unnecessary_cast, reason = "dev_t is i32 on macOS")]
    let id = (st.st_dev as u64, st.st_ino as u64);
    id
}

/// The soft descriptor limit.
pub fn nofile_limit() -> u64 {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `lim` is a live out-parameter.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } == 0 {
        lim.rlim_cur
    } else {
        256
    }
}

/// The operating system's text for an error, without Rust's `(os error N)` suffix.
pub fn message(e: &io::Error) -> String {
    let code = match e.raw_os_error() {
        Some(libc::EPERM) => libc::EACCES,
        Some(c) => c,
        None if e.kind() == io::ErrorKind::NotFound => libc::ENOENT,
        None if e.kind() == io::ErrorKind::PermissionDenied => libc::EACCES,
        None => libc::EINVAL,
    };
    let full = io::Error::from_raw_os_error(code).to_string();
    match full.rfind(" (os error ") {
        Some(at) => full[..at].to_string(),
        None => full,
    }
}

/// Writes all of `bytes` to standard output: `false` once the reader has gone away.
pub fn write_stdout(mut bytes: &[u8]) -> io::Result<bool> {
    while !bytes.is_empty() {
        // SAFETY: the pointer and length describe `bytes`.
        let n = unsafe { libc::write(1, bytes.as_ptr().cast(), bytes.len().min(1 << 30)) };
        if n >= 0 {
            bytes = &bytes[n as usize..];
            continue;
        }
        let e = io::Error::last_os_error();
        match e.raw_os_error() {
            Some(libc::EINTR) => {}
            Some(libc::EPIPE) => return Ok(false),
            Some(libc::EAGAIN) => std::thread::sleep(std::time::Duration::from_millis(1)),
            _ => return Err(e),
        }
    }
    Ok(true)
}
