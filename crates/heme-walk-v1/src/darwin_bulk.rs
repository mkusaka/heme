//! The one-call directory listing of macOS. `getattrlistbulk(2)` returns the name, type, mode,
//! size, link count, file id and modification time of each entry, so a directory costs one system
//! call instead of a listing and one `fstatat` per entry.
//!
//! Only `bulk_read_dir_chunk` needs macOS. The decoder is byte arithmetic, and `bulk_tests.rs`
//! runs it on made-up records on every system.

use crate::os::{DirFd, Errno, FileKind, load_u32, load_u64, saturating_ns};

pub const DARWIN_ATTR_CMN_NAME: u32 = 0x0000_0001;
pub(crate) const DARWIN_ATTR_CMN_DEVID: u32 = 0x0000_0002;
pub const DARWIN_ATTR_CMN_OBJTYPE: u32 = 0x0000_0008;
pub const DARWIN_ATTR_CMN_MODTIME: u32 = 0x0000_0400;
/// The mode of the entry. A network or FUSE volume may leave the file-type bits out;
/// `darwin_mode_with_ifmt` puts them back.
pub const DARWIN_ATTR_CMN_ACCESSMASK: u32 = 0x0002_0000;
pub(crate) const DARWIN_ATTR_CMN_FLAGS: u32 = 0x0004_0000;
pub const DARWIN_ATTR_CMN_FILEID: u32 = 0x0200_0000;
/// The error of the entry, first in its record. When it is set, only the name follows.
pub(crate) const DARWIN_ATTR_CMN_ERROR: u32 = 0x2000_0000;
#[cfg(any(target_os = "macos", test))]
pub(crate) const DARWIN_ATTR_CMN_RETURNED_ATTRS: u32 = 0x8000_0000;
pub(crate) const DARWIN_ATTR_DIR_MOUNTSTATUS: u32 = 0x0000_0004;
pub(crate) const DARWIN_ATTR_DIR_ALLOCSIZE: u32 = 0x0000_0008;
pub const DARWIN_ATTR_FILE_LINKCOUNT: u32 = 0x0000_0001;
pub const DARWIN_ATTR_FILE_ALLOCSIZE: u32 = 0x0000_0004;
pub const DARWIN_ATTR_FILE_DATALENGTH: u32 = 0x0000_0200;

/// What the record of a file must hold. Without one of these the caller asks `fstatat`.
pub const DARWIN_FILE_ATTRS_REQUIRED: u32 =
    DARWIN_ATTR_FILE_LINKCOUNT | DARWIN_ATTR_FILE_ALLOCSIZE | DARWIN_ATTR_FILE_DATALENGTH;

/// The attributes a listing asks for. The size and link count always come back, because a
/// directory scan is the only place where they are free.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BulkWant {
    Identity,
    /// Also the modification time and the mode.
    Metadata,
}

/// The attribute classes of a request, in the layout of `struct attrlist`.
#[cfg(any(target_os = "macos", test))]
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct DarwinAttrList {
    pub(crate) bitmapcount: u16,
    pub(crate) reserved: u16,
    pub(crate) commonattr: u32,
    pub(crate) volattr: u32,
    pub(crate) dirattr: u32,
    pub(crate) fileattr: u32,
    pub(crate) forkattr: u32,
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn bulk_attr_list(want: BulkWant) -> DarwinAttrList {
    let metadata = match want {
        BulkWant::Identity => 0,
        BulkWant::Metadata => DARWIN_ATTR_CMN_MODTIME | DARWIN_ATTR_CMN_ACCESSMASK,
    };
    DarwinAttrList {
        // ATTR_BIT_MAP_COUNT
        bitmapcount: 5,
        reserved: 0,
        commonattr: DARWIN_ATTR_CMN_RETURNED_ATTRS
            | DARWIN_ATTR_CMN_NAME
            | DARWIN_ATTR_CMN_DEVID
            | DARWIN_ATTR_CMN_OBJTYPE
            | metadata
            | DARWIN_ATTR_CMN_FLAGS
            | DARWIN_ATTR_CMN_FILEID
            | DARWIN_ATTR_CMN_ERROR,
        volattr: 0,
        dirattr: DARWIN_ATTR_DIR_MOUNTSTATUS | DARWIN_ATTR_DIR_ALLOCSIZE,
        fileattr: DARWIN_FILE_ATTRS_REQUIRED,
        forkattr: 0,
    }
}

/// The kind of an `objtype`, which is an `enum vtype` of `<sys/vnode.h>`.
pub fn darwin_objtype_kind(objtype: u32) -> FileKind {
    match objtype {
        1 => FileKind::File,
        2 => FileKind::Dir,
        5 => FileKind::Symlink,
        _ => FileKind::Other,
    }
}

/// `mode` with the file-type bits of `objtype`, which the kernel knows better than the volume. An
/// `objtype` without a type leaves the mode alone.
pub(crate) fn darwin_mode_with_ifmt(mode: u16, objtype: u32) -> u16 {
    // VREG, VDIR, VBLK, VCHR, VLNK, VSOCK and VFIFO as S_IF* bits.
    let ifmt = match objtype {
        1 => 0x8000,
        2 => 0x4000,
        3 => 0x6000,
        4 => 0x2000,
        5 => 0xa000,
        6 => 0xc000,
        7 => 0x1000,
        _ => return mode,
    };
    mode & 0x0fff | ifmt
}

/// Reads one chunk of records into `buf` and returns their number, 0 at the end of the directory.
#[cfg(target_os = "macos")]
pub fn bulk_read_dir_chunk(
    dir: &DirFd,
    want: BulkWant,
    buf: &mut Vec<u8>,
    chunk_bytes: usize,
) -> Result<usize, Errno> {
    use std::os::fd::AsRawFd;
    // Entries are described themselves and never followed, and the device is that of the real file
    // system behind a firmlink.
    const FSOPT_RETURN_REALDEV: u64 = 0x0000_0200;
    const OPTIONS: u64 = libc::FSOPT_NOFOLLOW as u64 | FSOPT_RETURN_REALDEV;
    if buf.len() < chunk_bytes {
        *buf = vec![0; chunk_bytes];
    }
    let mut attrs = bulk_attr_list(want);
    loop {
        // SAFETY: `attrs` has the layout of `struct attrlist`, and `buf` holds `chunk_bytes`.
        let count = unsafe {
            libc::getattrlistbulk(
                dir.as_raw_fd(),
                (&raw mut attrs).cast(),
                buf.as_mut_ptr().cast(),
                chunk_bytes,
                OPTIONS,
            )
        };
        if count >= 0 {
            return Ok(count as usize);
        }
        let errno = Errno::last();
        if errno.0 != libc::EINTR {
            return Err(errno);
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn bulk_read_dir_chunk(
    _: &DirFd,
    _: BulkWant,
    _: &mut Vec<u8>,
    _: usize,
) -> Result<usize, Errno> {
    Err(Errno(libc::ENOSYS))
}

/// The result of the first bulk read of a directory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BulkFirst {
    /// The volume cannot answer; the caller lists the directory with a cursor.
    Unsupported,
    Count(usize),
}

pub fn bulk_try_first_chunk(
    dir: &DirFd,
    want: BulkWant,
    buf: &mut Vec<u8>,
    chunk_bytes: usize,
) -> Result<BulkFirst, Errno> {
    match bulk_read_dir_chunk(dir, want, buf, chunk_bytes) {
        Ok(count) => Ok(BulkFirst::Count(count)),
        Err(Errno(libc::ENOSYS | libc::EINVAL | libc::ENOTSUP)) => Ok(BulkFirst::Unsupported),
        Err(errno) => Err(errno),
    }
}

/// The name of a record, whose reference is at `q`: an offset from there, and a length with the
/// NUL. `None` when it is empty or not inside the record.
#[inline]
fn bulk_decode_name(record: &[u8], q: usize) -> Option<(usize, usize)> {
    if q + 8 > record.len() {
        return None;
    }
    let start = q.checked_add(usize::try_from(load_u32(record, q) as i32).ok()?)?;
    let end = start.checked_add(load_u32(record, q + 4) as usize)?;
    let len = memchr::memchr(0, record.get(start..end)?)?;
    (len > 0).then_some((start, len))
}

/// Whether one of the first `count` records is named `CACHEDIR.TAG`.
pub fn bulk_chunk_has_cachedir_tag(raw: &[u8], count: usize) -> bool {
    let mut at = 0;
    for _ in 0..count {
        let Some(record) = record_at(raw, at) else {
            return false;
        };
        let returned = load_u32(record, 4);
        let mut q = 24;
        if returned & DARWIN_ATTR_CMN_ERROR != 0 {
            q += 4;
        }
        if returned & DARWIN_ATTR_CMN_NAME != 0
            && let Some((start, len)) = bulk_decode_name(record, q)
            && &record[start..start + len] == b"CACHEDIR.TAG"
        {
            return true;
        }
        at += record.len();
    }
    false
}

/// What a bulk record says about an entry, for a caller that filters on it. `present` is false
/// when an attribute is missing, and in every listing without bulk.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct BulkMeta {
    pub present: bool,
    /// The length of the file, or of the path a link holds.
    pub size: u64,
    /// The allocated bytes, 0 when the volume does not say.
    pub disk: u64,
    pub mtime_ns: i64,
    pub mode: u16,
}

impl BulkMeta {
    pub fn none() -> BulkMeta {
        BulkMeta::default()
    }
}

/// The attributes of one entry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BulkEntry {
    /// Where the name starts in the chunk.
    pub noff: usize,
    pub raw_len: usize,
    pub entry_err: i32,
    /// The attributes the record holds, to tell a missing one from a zero.
    pub ret_cmn: u32,
    pub ret_file: u32,
    pub objtype: Option<u32>,
    pub dev: u64,
    pub ino: Option<u64>,
    pub nlink: u32,
    pub mtime_sec: i64,
    pub mtime_ns: i64,
    pub st_flags: u32,
    pub mnt_status: u32,
    /// The allocated bytes.
    pub dsize: u64,
    /// The length.
    pub asize: u64,
    pub mode: Option<u16>,
}

/// One decoded record. `rec_end` is where the next one starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BulkRec {
    /// `.` or `..`.
    DotSkip {
        rec_end: usize,
    },
    /// The record has no usable name or ends too early. Its length still leads to the next one.
    Malformed {
        rec_end: usize,
    },
    /// The record runs past the chunk.
    Truncated,
    Entry {
        rec_end: usize,
        entry: BulkEntry,
    },
}

#[inline]
fn record_at(raw: &[u8], at: usize) -> Option<&[u8]> {
    let rest = raw.get(at..).filter(|rest| rest.len() >= 24)?;
    let len = load_u32(rest, 0) as usize;
    if len < 24 { None } else { rest.get(..len) }
}

/// Takes attributes from a record one after another.
struct Fields<'r> {
    record: &'r [u8],
    q: usize,
}

impl Fields<'_> {
    /// The next word when `present` is set, 0 when it is not, and `None` past the end.
    #[inline]
    fn word(&mut self, present: bool) -> Option<u32> {
        if !present {
            return Some(0);
        }
        let at = self.q;
        self.q += 4;
        (self.q <= self.record.len()).then(|| load_u32(self.record, at))
    }

    #[inline]
    fn long(&mut self, present: bool) -> Option<u64> {
        if !present {
            return Some(0);
        }
        let at = self.q;
        self.q += 8;
        (self.q <= self.record.len()).then(|| load_u64(self.record, at))
    }

    /// A size, where the kernel's negative values count as 0.
    #[inline]
    fn size(&mut self, present: bool) -> Option<u64> {
        self.long(present).map(|size| (size as i64).max(0) as u64)
    }
}

/// Decodes the record at `at`: its length and five bitmaps of the returned attributes, then the
/// error if there is one, then the attributes in the order of their bits. `cur_dev` is the device
/// of an entry whose record does not name one.
#[inline]
pub fn bulk_decode_rec(raw: &[u8], at: usize, cur_dev: u64) -> BulkRec {
    let Some(record) = record_at(raw, at) else {
        return BulkRec::Truncated;
    };
    let rec_end = at + record.len();
    match decode_fields(record, at, cur_dev) {
        None => BulkRec::Malformed { rec_end },
        Some(None) => BulkRec::DotSkip { rec_end },
        Some(Some(entry)) => BulkRec::Entry { rec_end, entry },
    }
}

/// `None` for a malformed record, `Some(None)` for a dot entry.
#[inline]
fn decode_fields(record: &[u8], at: usize, cur_dev: u64) -> Option<Option<BulkEntry>> {
    let ret_cmn = load_u32(record, 4);
    let ret_dir = load_u32(record, 12);
    let ret_file = load_u32(record, 16);
    let cmn = |attr| ret_cmn & attr != 0;
    let mut fields = Fields { record, q: 24 };
    let entry_err = fields.word(cmn(DARWIN_ATTR_CMN_ERROR))? as i32;
    if !cmn(DARWIN_ATTR_CMN_NAME) {
        return None;
    }
    let (start, raw_len) = bulk_decode_name(record, fields.q)?;
    fields.q += 8;
    if matches!(&record[start..start + raw_len], b"." | b"..") {
        return Some(None);
    }
    let has_dev = cmn(DARWIN_ATTR_CMN_DEVID);
    let dev = u64::from(fields.word(has_dev)?);
    let objtype = fields.word(cmn(DARWIN_ATTR_CMN_OBJTYPE))?;
    let has_mtime = cmn(DARWIN_ATTR_CMN_MODTIME);
    let mtime_sec = fields.long(has_mtime)? as i64;
    let mtime_nsec = fields.long(has_mtime)? as i64;
    let mode = fields.word(cmn(DARWIN_ATTR_CMN_ACCESSMASK))? as u16;
    let st_flags = fields.word(cmn(DARWIN_ATTR_CMN_FLAGS))?;
    let ino = fields.long(cmn(DARWIN_ATTR_CMN_FILEID))?;
    let mnt_status = fields.word(ret_dir & DARWIN_ATTR_DIR_MOUNTSTATUS != 0)?;
    let dir_alloc = fields.size(ret_dir & DARWIN_ATTR_DIR_ALLOCSIZE != 0)?;
    let nlink = fields.word(ret_file & DARWIN_ATTR_FILE_LINKCOUNT != 0)?;
    let file_alloc = fields.size(ret_file & DARWIN_ATTR_FILE_ALLOCSIZE != 0)?;
    let asize = fields.size(ret_file & DARWIN_ATTR_FILE_DATALENGTH != 0)?;
    Some(Some(BulkEntry {
        noff: at + start,
        raw_len,
        entry_err,
        ret_cmn,
        ret_file,
        objtype: cmn(DARWIN_ATTR_CMN_OBJTYPE).then_some(objtype),
        dev: if has_dev { dev } else { cur_dev },
        ino: cmn(DARWIN_ATTR_CMN_FILEID).then_some(ino),
        nlink: nlink.max(1),
        mtime_sec,
        mtime_ns: saturating_ns(mtime_sec, mtime_nsec),
        st_flags,
        mnt_status,
        dsize: if file_alloc > 0 {
            file_alloc
        } else {
            dir_alloc
        },
        asize,
        mode: cmn(DARWIN_ATTR_CMN_ACCESSMASK).then_some(mode),
    }))
}
