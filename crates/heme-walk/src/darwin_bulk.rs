//! `pkg/walk/darwin_bulk.blood`.
use crate::*;

/// `ATTR_BIT_MAP_COUNT`: the attribute-set struct's bitmap count for every Darwin request.
pub(crate) const DARWIN_ATTR_BIT_MAP_COUNT: u16 = 5;

/// `FSOPT_NOFOLLOW`: describe the entry itself, never the target of a symlink.
pub(crate) const DARWIN_FSOPT_NOFOLLOW: u64 = 0x0000_0001;

/// `FSOPT_RETURN_REALDEV`: `st_dev` of the underlying file system across firmlinks.
pub(crate) const DARWIN_FSOPT_RETURN_REALDEV: u64 = 0x0000_0200;

/// The options every bulk scan here opens with: an entry is never silently followed.
pub(crate) const DARWIN_BULK_OPTS: u64 = DARWIN_FSOPT_NOFOLLOW | DARWIN_FSOPT_RETURN_REALDEV;

/// `ENOTSUP`: the volume cannot answer a bulk request (some FUSE and network mounts).
pub(crate) const DARWIN_ENOTSUP: i32 = 45;

pub const DARWIN_ATTR_CMN_NAME: u32 = 0x0000_0001;

pub(crate) const DARWIN_ATTR_CMN_DEVID: u32 = 0x0000_0002;

pub const DARWIN_ATTR_CMN_OBJTYPE: u32 = 0x0000_0008;

pub const DARWIN_ATTR_CMN_MODTIME: u32 = 0x0000_0400;

/// `ATTR_CMN_ACCESSMASK`: the entry's `st_mode` as a `u32`. APFS includes the `S_IFMT` nibble;
/// a network or FUSE volume may answer only the permission bits, so `darwin_mode_with_ifmt` puts
/// the kind back from `objtype`.
pub const DARWIN_ATTR_CMN_ACCESSMASK: u32 = 0x0002_0000;

pub(crate) const DARWIN_ATTR_CMN_FLAGS: u32 = 0x0004_0000;

pub const DARWIN_ATTR_CMN_FILEID: u32 = 0x0200_0000;

/// `ATTR_CMN_ERROR`: the per-entry errno, returned right after the record header. When it is
/// set the volume could not describe the entry and only `NAME` follows it.
pub(crate) const DARWIN_ATTR_CMN_ERROR: u32 = 0x2000_0000;

pub(crate) const DARWIN_ATTR_CMN_RETURNED_ATTRS: u32 = 0x8000_0000;

pub(crate) const DARWIN_ATTR_DIR_MOUNTSTATUS: u32 = 0x0000_0004;

pub(crate) const DARWIN_ATTR_DIR_ALLOCSIZE: u32 = 0x0000_0008;

pub const DARWIN_ATTR_FILE_LINKCOUNT: u32 = 0x0000_0001;

pub const DARWIN_ATTR_FILE_ALLOCSIZE: u32 = 0x0000_0004;

pub const DARWIN_ATTR_FILE_DATALENGTH: u32 = 0x0000_0200;

/// Every `ATTR_FILE_*` bit a bulk record must carry for a regular file to be fully described
/// (its `st_size`, allocated size and link count), so a caller can tell an incomplete record from
/// a complete one and fall back to `fstatat` for the entry it could not trust.
pub const DARWIN_FILE_ATTRS_REQUIRED: u32 = DARWIN_ATTR_FILE_LINKCOUNT | DARWIN_ATTR_FILE_ALLOCSIZE | DARWIN_ATTR_FILE_DATALENGTH;

/// The `attrlist` a bulk request hands `getattrlistbulk(2)`: which attribute classes to return.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct DarwinAttrList {
pub(crate) bitmapcount: u16,
pub(crate) reserved: u16,
pub(crate) commonattr: u32,
pub(crate) volattr: u32,
pub(crate) dirattr: u32,
pub(crate) fileattr: u32,
pub(crate) forkattr: u32,
}

/// `getattrlistbulk(2)` itself. One syscall per directory; thread-safe, so whole-tree scanners
/// may reach it from `fork`/worker threads.
pub mod darwin_bulk_sys {
use super::*;
pub fn getattrlistbulk(dirfd: i32, attr_list: &mut DarwinAttrList, buf: &mut [u8], options: u64) -> Result<i32, Errno> {
crate::raw::darwin_bulk_sys::getattrlistbulk(dirfd, attr_list, buf, options)
}
}

/// What one bulk pass must return beyond every entry's identity: the size and link count always
/// come back, because a directory scan is the only place they are free, and `Metadata` adds the
/// mtime and `st_mode` a filter on them needs.
#[derive(Clone, Copy, Debug)]
pub enum BulkWant {
Identity,
Metadata,
}

/// The attributes `want` asks for: identity and kind always, mtime and mode when a filter reads
/// them.
pub(crate) fn bulk_attr_list(want: BulkWant) -> DarwinAttrList {
let cmn: u32 = DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_NAME | DARWIN_ATTR_CMN_DEVID | DARWIN_ATTR_CMN_OBJTYPE | (if matches!(want, BulkWant::Metadata) {
DARWIN_ATTR_CMN_MODTIME
} else {
0
}) | (if matches!(want, BulkWant::Metadata) {
DARWIN_ATTR_CMN_ACCESSMASK
} else {
0
}) | DARWIN_ATTR_CMN_FLAGS | DARWIN_ATTR_CMN_FILEID | DARWIN_ATTR_CMN_ERROR;
DarwinAttrList { bitmapcount: DARWIN_ATTR_BIT_MAP_COUNT, reserved: 0, commonattr: cmn, volattr: 0, dirattr: DARWIN_ATTR_DIR_MOUNTSTATUS | DARWIN_ATTR_DIR_ALLOCSIZE, fileattr: DARWIN_FILE_ATTRS_REQUIRED, forkattr: 0 }
}

/// A Darwin `objtype` as the kind every walker names: `VREG`, `VDIR`, `VLNK`, anything else
/// (`VSOCK`, `VBLK`, `VCHR`, `VFIFO`) is `Other`.
pub fn darwin_objtype_kind(objtype: u32) -> FileKind {
if objtype == 1 {
FileKind::File
} else if objtype == 2 {
FileKind::Dir
} else if objtype == 5 {
FileKind::Symlink
} else {
FileKind::Other
}
}

/// The `S_IFMT` bits a Darwin `objtype` names, straight from `<sys/vnode.h>`'s
/// `enum vtype`: `VNON=0`, `VREG=1`, `VDIR=2`, `VBLK=3`, `VCHR=4`, `VLNK=5`, `VSOCK=6`,
/// `VFIFO=7` onto `S_IFREG`, `S_IFDIR`, `S_IFBLK`, `S_IFCHR`, `S_IFLNK`, `S_IFSOCK`,
/// `S_IFIFO`. A volume that answered `ATTR_CMN_ACCESSMASK` without a file-type nibble
/// still names block devices, character devices, sockets and pipes for `-t b|c|s|p` once these
/// are laid onto the mode.
pub(crate) fn darwin_objtype_ifmt(objtype: u32) -> u16 {
if objtype == 1 {
0x8000
} else if objtype == 2 {
0x4000
} else if objtype == 3 {
0x6000
} else if objtype == 4 {
0x2000
} else if objtype == 5 {
0xA000
} else if objtype == 6 {
0xC000
} else if objtype == 7 {
0x1000
} else {
0
}
}

/// `mode` with the `S_IFMT` bits `objtype` names laid on, keeping only the permission bits the
/// volume stated: an upper nibble that disagrees with the kernel's `objtype` (or holds bits that
/// are no file type at all) is corrected, never trusted. An `objtype` naming no kind (`VNON`,
/// or a value outside `enum vtype`) leaves the mode exactly as the volume stated it.
pub(crate) fn darwin_mode_with_ifmt(mode: u16, objtype: u32) -> u16 {
let ifmt: u16 = darwin_objtype_ifmt(objtype);
if ifmt != 0 {
(mode & 0x0FFF) | ifmt
} else {
mode
}
}

/// A mode's `S_IFMT` nibble as the same kind: the non-darwin fallback when a volume returns no
/// `objtype`, and how a bulk listing names sockets and pipes.
pub(crate) fn darwin_mode_kind(mode: u16) -> FileKind {
let ft: u16 = mode & 0xF000;
if ft == 0x8000 {
FileKind::File
} else if ft == 0x4000 {
FileKind::Dir
} else if ft == 0xA000 {
FileKind::Symlink
} else {
FileKind::Other
}
}

/// `CACHEDIR.TAG`'s 12-byte signature, as the directory listing sees it.
pub(crate) fn is_cachedir_tag_bytes(raw: &[u8]) -> bool {
if raw.len() != 12 {
return false;
}
for i in 0..12u64 {
if raw[i as usize] != "CACHEDIR.TAG".as_bytes()[i as usize] {
return false;
}
}
true
}

/// One `getattrlistbulk(2)` call into `buf`; the record count, or the errno. `EINTR` is retried
/// here so a signal never turns into a half-read directory. Zero means the directory is done.
pub fn bulk_read_dir_chunk(dir: &DirFd, want: BulkWant, buf: &mut Bytes, chunk_bytes: u64) -> Result<i32, Errno> {
if (buf.len() as u64) < chunk_bytes {
*buf = vec![0; chunk_bytes as usize];
}
let raw_fd: i32 = dir.borrow().raw_fd();
let mut al: DarwinAttrList = bulk_attr_list(want);
loop {
let attempt: Result<i32, i32> = match 'try_3: {
let n: i32 = if cfg!(target_os = "macos") {
let slice = &mut buf[..chunk_bytes as usize];
match darwin_bulk_sys::getattrlistbulk(raw_fd, &mut al, slice, DARWIN_BULK_OPTS) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }
} else {
break 'try_3 Err(Errno { code: libc::ENOSYS });
};
Ok(Ok(n))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match attempt {
Ok(n) => return Ok(n),
Err(code) => if code == libc::EINTR {
continue;
} else {
return Err(Errno { code });
},
}
}
}

/// The first chunk's outcome: a count, or `Unsupported` when this volume cannot answer a bulk
/// request and the caller should fall back to the `getdirentries64` cursor.
#[derive(Clone, Copy, Debug)]
pub enum BulkFirst {
Unsupported,
Count(i32),
}

/// The first bulk read of a directory, with "this volume cannot do bulk" folded into the result so
/// a caller keeps one fallback path.
pub fn bulk_try_first_chunk(dir: &DirFd, want: BulkWant, buf: &mut Bytes, chunk_bytes: u64) -> Result<BulkFirst, Errno> {
Ok(match 'try_4: {
Ok(BulkFirst::Count(match bulk_read_dir_chunk(dir, want, buf, chunk_bytes) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => {
if code == libc::ENOSYS || code == libc::EINVAL || code == DARWIN_ENOTSUP {
BulkFirst::Unsupported
} else {
return Err(Errno { code });
}
}, })
}

/// A bulk record's `attrreference_t` name, decoded to `(offset, length)` inside the record: the
/// kernel packs names at the record's tail, so every name is a relative offset, not a pointer.
pub(crate) fn bulk_decode_name(raw: &[u8], rec_at: u64, rec_end: u64, q: u64) -> Result<(u64, u64), Errno> {
if q + 8 > rec_end {
return Err(Errno { code: libc::EINVAL });
}
let off_i32: i32 = load_u32_le(raw, q) as i32;
let attr_len: u64 = load_u32_le(raw, q + 4) as u64;
if off_i32 < 0 || attr_len == 0 {
return Err(Errno { code: libc::EINVAL });
}
let off_u64: u64 = off_i32 as u64;
if off_u64 > rec_end - q {
return Err(Errno { code: libc::EINVAL });
}
let noff: u64 = q + off_u64;
if noff < rec_at || attr_len > rec_end - noff {
return Err(Errno { code: libc::EINVAL });
}
let nul_at: u64 = rt::bytes::find_byte(raw, noff, noff + attr_len, 0);
if nul_at >= noff + attr_len || nul_at == noff {
return Err(Errno { code: libc::EINVAL });
}
Ok((noff, nul_at - noff))
}

/// Whether one chunk's records name `CACHEDIR.TAG`, so `--exclude-caches` can decide before a
/// second read: `bdu` only ever needs the flag, not which entry carried it.
pub(crate) fn bulk_chunk_has_cachedir_tag(buf: &Bytes, count: i32) -> bool {
if count <= 0 {
return false;
}
let raw = buf;
let mut rec_at: u64 = 0;
for _idx in 0..count as u64 {
if rec_at + 24 > raw.len() as u64 {
return false;
}
let rec_len: u64 = load_u32_le(raw, rec_at) as u64;
if rec_len < 24 || rec_len > raw.len() as u64 - rec_at {
return false;
}
let rec_end: u64 = rec_at + rec_len;
let ret_cmn: u32 = load_u32_le(raw, rec_at + 4);
let mut q: u64 = rec_at + 24;
if (ret_cmn & DARWIN_ATTR_CMN_ERROR) != 0 {
if q + 4 > rec_end {
return false;
}
q += 4;
}
if (ret_cmn & DARWIN_ATTR_CMN_NAME) != 0 {
let name_res: Option<(u64, u64)> = bulk_decode_name(raw, rec_at, rec_end, q).ok();
if let Some(pair) = name_res {
if pair.1 == 12 && is_cachedir_tag_bytes(&raw[pair.0 as usize..(pair.0 + 12) as usize]) {
return true;
}
}
}
rec_at = rec_end;
}
false
}

/// What one bulk record's attributes already say about an entry, so a caller that filters on size,
/// mtime or mode never stats it again. `present` is false wherever the volume left an attribute
/// out, and every non-Darwin listing leaves it false.
#[derive(Clone, Copy, Debug)]
pub struct BulkMeta {
pub present: bool,
/// `st_size`: the file's data length, or a symlink's target-path length.
pub size: u64,
/// Allocated bytes (`st_blocks * 512`), `0` when the volume returned no allocation size.
pub disk: u64,
pub mtime_ns: i64,
pub mode: u16,
}

impl BulkMeta {
pub fn none() -> BulkMeta {
BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 }
}
}

/// A record's `seconds + nanoseconds` as nanosecond precision, clamped exactly as
/// `std.sys.stat_meta` clamps `st_mtime`, so a bulk mtime and a stat mtime compare equal.
pub(crate) fn bulk_mtime_ns(sec: i64, nsec: i64) -> i64 {
let base: i64 = match sec.checked_mul(1_000_000_000).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return if sec > 0 {
i64::MAX
} else {
i64::MIN
}, };
match base.checked_add(nsec).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => if nsec > 0 {
i64::MAX
} else {
i64::MIN
}, }
}

/// One decoded record of a bulk chunk.
#[derive(Clone, Copy, Debug)]
pub enum BulkRec {
/// `.` or `..`: the listing never yields them.
DotSkip(u64),
/// A record this decoder cannot trust (a missing name, a truncated attribute). The record's
/// own length still bounds it, so a chunk with one bad record keeps every other entry.
Malformed(u64),
/// The record runs past the buffer: the chunk itself is not a whole set of records.
Truncated,
Entry { rec_end: u64, noff: u64, raw_len: u64, entry_err: i32, ret_cmn: u32, has_objtype: bool, objtype: u32, has_fileid: bool, ret_file: u32, dev: u64, ino: u64, nlink: u32, mtime_sec: i64, mtime_ns: i64, st_fl: u32, mnt_status: u32, dsize: u64, asize: u64, mode: u16, has_mode: bool },
}

/// Decodes one record starting at `rec_at`: Apple's header is `u32 length` plus five `u32`
/// returned-attribute bitmaps, then `ATTR_CMN_ERROR` when asked for, then every returned attribute
/// in ascending bit order, names last as offsets into the record.
pub fn bulk_decode_rec(raw: &[u8], rec_at: u64, cur_dev: u64) -> BulkRec {
if rec_at + 24 > raw.len() as u64 {
return BulkRec::Truncated;
}
let rec_len: u64 = load_u32_le(raw, rec_at) as u64;
if rec_len < 24 || rec_len > raw.len() as u64 - rec_at {
return BulkRec::Truncated;
}
let r_end: u64 = rec_at + rec_len;
let ret_cmn: u32 = load_u32_le(raw, rec_at + 4);
let ret_dir: u32 = load_u32_le(raw, rec_at + 12);
let ret_file: u32 = load_u32_le(raw, rec_at + 16);
let mut q: u64 = rec_at + 24;
let mut e_err: i32 = 0;
if (ret_cmn & DARWIN_ATTR_CMN_ERROR) != 0 {
if q + 4 > r_end {
return BulkRec::Malformed(r_end);
}
e_err = load_u32_le(raw, q) as i32;
q += 4;
}
if (ret_cmn & DARWIN_ATTR_CMN_NAME) == 0 {
return BulkRec::Malformed(r_end);
}
let (n_off, r_len) = match bulk_decode_name(raw, rec_at, r_end, q) { Ok(v) => v, Err(Errno { .. }) => return BulkRec::Malformed(r_end), };
q += 8;
if raw[n_off as usize] == b'.' && (r_len == 1 || (r_len == 2 && raw[(n_off + 1) as usize] == b'.')) {
return BulkRec::DotSkip(r_end);
}
let mut e_dev: u64 = cur_dev;
if (ret_cmn & DARWIN_ATTR_CMN_DEVID) != 0 {
if q + 4 > r_end {
return BulkRec::Malformed(r_end);
}
e_dev = load_u32_le(raw, q) as u64;
q += 4;
}
let has_ot: bool = (ret_cmn & DARWIN_ATTR_CMN_OBJTYPE) != 0;
let mut ot: u32 = 0;
if has_ot {
if q + 4 > r_end {
return BulkRec::Malformed(r_end);
}
ot = load_u32_le(raw, q);
q += 4;
}
let mut e_mtime_sec: i64 = 0;
let mut e_mtime_ns: i64 = 0;
if (ret_cmn & DARWIN_ATTR_CMN_MODTIME) != 0 {
if q + 16 > r_end {
return BulkRec::Malformed(r_end);
}
let sec: i64 = load_u64_le(raw, q) as i64;
let nsec: i64 = load_u64_le(raw, q + 8) as i64;
e_mtime_sec = sec;
e_mtime_ns = bulk_mtime_ns(sec, nsec);
q += 16;
}
let has_mode: bool = (ret_cmn & DARWIN_ATTR_CMN_ACCESSMASK) != 0;
let mut e_mode: u16 = 0;
if has_mode {
if q + 4 > r_end {
return BulkRec::Malformed(r_end);
}
e_mode = load_u32_le(raw, q) as u16;
q += 4;
}
let mut e_fl: u32 = 0;
if (ret_cmn & DARWIN_ATTR_CMN_FLAGS) != 0 {
if q + 4 > r_end {
return BulkRec::Malformed(r_end);
}
e_fl = load_u32_le(raw, q);
q += 4;
}
let has_fid: bool = (ret_cmn & DARWIN_ATTR_CMN_FILEID) != 0;
let mut e_ino: u64 = 0;
if has_fid {
if q + 8 > r_end {
return BulkRec::Malformed(r_end);
}
e_ino = load_u64_le(raw, q);
q += 8;
}
let mut mnt_st: u32 = 0;
if (ret_dir & DARWIN_ATTR_DIR_MOUNTSTATUS) != 0 {
if q + 4 > r_end {
return BulkRec::Malformed(r_end);
}
mnt_st = load_u32_le(raw, q);
q += 4;
}
let mut e_dsize: u64 = 0;
if (ret_dir & DARWIN_ATTR_DIR_ALLOCSIZE) != 0 {
if q + 8 > r_end {
return BulkRec::Malformed(r_end);
}
let da: i64 = load_u64_le(raw, q) as i64;
if da > 0 {
e_dsize = da as u64;
}
q += 8;
}
let mut e_nlink: u32 = 1;
if (ret_file & DARWIN_ATTR_FILE_LINKCOUNT) != 0 {
if q + 4 > r_end {
return BulkRec::Malformed(r_end);
}
e_nlink = load_u32_le(raw, q);
if e_nlink == 0 {
e_nlink = 1;
}
q += 4;
}
if (ret_file & DARWIN_ATTR_FILE_ALLOCSIZE) != 0 {
if q + 8 > r_end {
return BulkRec::Malformed(r_end);
}
let fa: i64 = load_u64_le(raw, q) as i64;
if fa > 0 {
e_dsize = fa as u64;
}
q += 8;
}
let mut e_asize: u64 = 0;
if (ret_file & DARWIN_ATTR_FILE_DATALENGTH) != 0 {
if q + 8 > r_end {
return BulkRec::Malformed(r_end);
}
let fd_len: i64 = load_u64_le(raw, q) as i64;
if fd_len > 0 {
e_asize = fd_len as u64;
}
}
BulkRec::Entry { rec_end: r_end, noff: n_off, raw_len: r_len, entry_err: e_err, ret_cmn, has_objtype: has_ot, objtype: ot, has_fileid: has_fid, ret_file, dev: e_dev, ino: e_ino, nlink: e_nlink, mtime_sec: e_mtime_sec, mtime_ns: e_mtime_ns, st_fl: e_fl, mnt_status: mnt_st, dsize: e_dsize, asize: e_asize, mode: e_mode, has_mode }
}
