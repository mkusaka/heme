//! `pkg/walk/bulk_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_ignore_leaf::*;
#[allow(unused_imports)]
use crate::tests_walk::*;

/// A record header: `u32` length plus the five returned-attribute bitmaps, with the length filled
/// in by `mock_finish`.
pub(crate) fn mock_begin(buf: &mut Bytes) -> u64 {
let at: u64 = buf.len() as u64;
for _i in 0..6u64 {
rt::push_bytes(buf, &0u32.to_le_bytes());
}
at
}

/// The 8-byte `attrreference_t` every record reserves for its name, returned as the offset the
/// offset/length pair is patched at.
pub(crate) fn mock_name_ref(buf: &mut Bytes) -> u64 {
let at: u64 = buf.len() as u64;
rt::push_bytes(buf, &0u32.to_le_bytes());
rt::push_bytes(buf, &0u32.to_le_bytes());
at
}

/// Writes the name last inside the record (Apple packs names at the tail), rounds up to a 4-byte
/// boundary, then patches the record length, the returned-attribute bitmaps and the name
/// reference, exactly as the kernel lays a record out.
pub(crate) fn mock_finish(buf: &mut Bytes, start: u64, name_ref_at: u64, ret_cmn: u32, ret_dir: u32, ret_file: u32, name: &str) {
let name_at: u64 = buf.len() as u64;
rt::push_bytes(buf, name.as_bytes());
rt::push_byte(buf, 0);
while (buf.len() as u64 & 3) != 0 {
rt::push_byte(buf, 0);
}
let rec_len: u32 = (buf.len() as u64 - start) as u32;
let name_off_rel: u32 = (name_at - name_ref_at) as u32;
let name_len_nul: u32 = (name.len() as u64 + 1) as u32;
store_u32_le(buf, start, rec_len);
store_u32_le(buf, start + 4, ret_cmn);
store_u32_le(buf, start + 12, ret_dir);
store_u32_le(buf, start + 16, ret_file);
store_u32_le(buf, name_ref_at, name_off_rel);
store_u32_le(buf, name_ref_at + 4, name_len_nul);
}

/// The bitmaps a complete record returns: every attribute the shared request asks for.
pub(crate) const MOCK_CMN: u32 = DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_ERROR | DARWIN_ATTR_CMN_NAME | DARWIN_ATTR_CMN_DEVID | DARWIN_ATTR_CMN_OBJTYPE | DARWIN_ATTR_CMN_MODTIME | DARWIN_ATTR_CMN_ACCESSMASK | DARWIN_ATTR_CMN_FLAGS | DARWIN_ATTR_CMN_FILEID;

pub(crate) const MOCK_DIR: u32 = DARWIN_ATTR_DIR_MOUNTSTATUS | DARWIN_ATTR_DIR_ALLOCSIZE;

pub(crate) const MOCK_FILE: u32 = DARWIN_ATTR_FILE_LINKCOUNT | DARWIN_ATTR_FILE_ALLOCSIZE | DARWIN_ATTR_FILE_DATALENGTH;

/// One synthetic record, attribute by attribute in the order the kernel returns them: the header,
/// `ATTR_CMN_ERROR` when asked for, the name reference, each returned common attribute in
/// ascending bit order, then the directory and file attributes, then the name's own bytes.
pub(crate) fn mock_rec(buf: &mut Bytes, name: &str, ret_cmn: u32, ret_dir: u32, ret_file: u32, err: u32, devid: u32, objtype: u32, mtime_sec: i64, mtime_nsec: i64, mode: u32, flags: u32, ino: u64, mnt_status: u32, dir_alloc: u64, nlink: u32, alloc: u64, dlen: u64) {
let start: u64 = mock_begin(buf);
if (ret_cmn & DARWIN_ATTR_CMN_ERROR) != 0 {
rt::push_bytes(buf, &err.to_le_bytes());
}
let ref_at: u64 = mock_name_ref(buf);
if (ret_cmn & DARWIN_ATTR_CMN_DEVID) != 0 {
rt::push_bytes(buf, &devid.to_le_bytes());
}
if (ret_cmn & DARWIN_ATTR_CMN_OBJTYPE) != 0 {
rt::push_bytes(buf, &objtype.to_le_bytes());
}
if (ret_cmn & DARWIN_ATTR_CMN_MODTIME) != 0 {
rt::push_bytes(buf, &(mtime_sec as u64).to_le_bytes());
rt::push_bytes(buf, &(mtime_nsec as u64).to_le_bytes());
}
if (ret_cmn & DARWIN_ATTR_CMN_ACCESSMASK) != 0 {
rt::push_bytes(buf, &mode.to_le_bytes());
}
if (ret_cmn & DARWIN_ATTR_CMN_FLAGS) != 0 {
rt::push_bytes(buf, &flags.to_le_bytes());
}
if (ret_cmn & DARWIN_ATTR_CMN_FILEID) != 0 {
rt::push_bytes(buf, &ino.to_le_bytes());
}
if (ret_dir & DARWIN_ATTR_DIR_MOUNTSTATUS) != 0 {
rt::push_bytes(buf, &mnt_status.to_le_bytes());
}
if (ret_dir & DARWIN_ATTR_DIR_ALLOCSIZE) != 0 {
rt::push_bytes(buf, &dir_alloc.to_le_bytes());
}
if (ret_file & DARWIN_ATTR_FILE_LINKCOUNT) != 0 {
rt::push_bytes(buf, &nlink.to_le_bytes());
}
if (ret_file & DARWIN_ATTR_FILE_ALLOCSIZE) != 0 {
rt::push_bytes(buf, &alloc.to_le_bytes());
}
if (ret_file & DARWIN_ATTR_FILE_DATALENGTH) != 0 {
rt::push_bytes(buf, &dlen.to_le_bytes());
}
mock_finish(buf, start, ref_at, ret_cmn, ret_dir, ret_file, name);
}

/// A complete regular-file record: mode `100644`, 4096 bytes of data, 8192 allocated, one link.
pub(crate) fn mock_file_rec(buf: &mut Bytes, name: &str) {
mock_rec(buf, name, MOCK_CMN, MOCK_DIR, MOCK_FILE, 0, 16777230, 1, 1_700_000_000, 500_000_000, 0x0000_81A4, 0, 424242, 0, 0, 1, 8192, 4096);
}

/// A directory record: `objtype = VDIR`, mode `40755`, the given allocation size and mount status.
pub(crate) fn mock_dir_rec(buf: &mut Bytes, name: &str, dir_alloc: u64, mount: u32) {
mock_rec(buf, name, MOCK_CMN, MOCK_DIR, MOCK_FILE, 0, 16777230, 2, 1_700_000_100, 0, 0x0000_41ED, 0, 7, mount, dir_alloc, 1, dir_alloc, 96);
}

/// A symlink record: `objtype = VLNK`, mode `120777`, and a `st_size` of the target path's length.
pub(crate) fn mock_symlink_rec(buf: &mut Bytes, name: &str, target_len: u64) {
mock_rec(buf, name, MOCK_CMN, MOCK_DIR, MOCK_FILE, 0, 16777230, 5, 1_700_000_200, 0, 0x0000_A1FF, 0, 9, 0, 0, 1, 0, target_len);
}

/// An entry the volume could not describe: `ATTR_CMN_ERROR` holds `err` and only the name follows.
pub(crate) fn mock_error_rec(buf: &mut Bytes, name: &str, err: u32) {
mock_rec(buf, name, DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_ERROR | DARWIN_ATTR_CMN_NAME, 0, 0, err, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
}

#[test]
fn bulk_attr_list_asks_for_identity_always_and_metadata_on_request() {
rt::testing::check(|| {
let plain: DarwinAttrList = bulk_attr_list(BulkWant::Identity);
assert_eq!(plain.bitmapcount, DARWIN_ATTR_BIT_MAP_COUNT);
assert!((plain.commonattr & DARWIN_ATTR_CMN_NAME) != 0);
assert!((plain.commonattr & DARWIN_ATTR_CMN_RETURNED_ATTRS) != 0);
assert!((plain.commonattr & DARWIN_ATTR_CMN_ERROR) != 0);
assert_eq!((plain.commonattr & DARWIN_ATTR_CMN_MODTIME), 0);
assert_eq!((plain.commonattr & DARWIN_ATTR_CMN_ACCESSMASK), 0);
let full: DarwinAttrList = bulk_attr_list(BulkWant::Metadata);
assert!((full.commonattr & DARWIN_ATTR_CMN_MODTIME) != 0);
assert!((full.commonattr & DARWIN_ATTR_CMN_ACCESSMASK) != 0);
assert_eq!(full.fileattr, DARWIN_FILE_ATTRS_REQUIRED);
Ok(())
});
}

#[test]
fn a_regular_file_record_decodes_to_its_name_kind_size_mode_and_mtime() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
mock_file_rec(&mut buf, "a.bin");
match bulk_decode_rec(&buf, 0, 99) {
BulkRec::Entry { noff, raw_len, entry_err, ret_cmn, objtype, dev, ino, nlink, mtime_sec, mtime_ns, dsize, asize, mode, has_mode, ret_file, .. } => {
assert!(entry_err == 0 && ret_cmn == MOCK_CMN);
assert!(&buf[noff as usize..(noff + raw_len) as usize] == b"a.bin");
assert!(matches!(darwin_objtype_kind(objtype), FileKind::File));
assert!(dev == 16777230 && ino == 424242 && nlink == 1);
assert_eq!(mtime_sec, 1_700_000_000);
assert_eq!(mtime_ns, 1_700_000_000_500_000_000);
assert!(dsize == 8192 && asize == 4096);
assert!(has_mode && mode == 0x81A4 && matches!(darwin_mode_kind(mode), FileKind::File));
assert_eq!(ret_file, DARWIN_FILE_ATTRS_REQUIRED);
Ok(())
},
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn a_symlink_record_keeps_the_link_s_own_kind_and_target_path_size() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
mock_symlink_rec(&mut buf, "link", 11);
match bulk_decode_rec(&buf, 0, 0) {
BulkRec::Entry { objtype, mode, asize, .. } => {
assert!(matches!(darwin_objtype_kind(objtype), FileKind::Symlink));
assert!(matches!(darwin_mode_kind(mode), FileKind::Symlink));
assert_eq!(asize, 11);
Ok(())
},
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn a_directory_record_carries_its_allocation_size_and_mount_status() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
mock_dir_rec(&mut buf, "sub", 512, 0);
match bulk_decode_rec(&buf, 0, 0) {
BulkRec::Entry { objtype, dsize, asize, mnt_status, mode, .. } => {
assert!(matches!(darwin_objtype_kind(objtype), FileKind::Dir));
assert!(matches!(darwin_mode_kind(mode), FileKind::Dir));
assert_eq!(dsize, 512);
assert_eq!(asize, 96);
assert_eq!(mnt_status, 0);
Ok(())
},
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn the_listing_s_own_dot_entries_are_skipped_not_yielded() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
mock_file_rec(&mut buf, ".");
mock_file_rec(&mut buf, "..");
let first: u64 = match bulk_decode_rec(&buf, 0, 0) {
BulkRec::DotSkip(rec_end) => rec_end,
_ => {
assert!(false);
0
},
};
assert!(first > 0 && first < buf.len() as u64);
match bulk_decode_rec(&buf, first, 0) {
BulkRec::DotSkip(..) => Ok(()),
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn a_record_that_runs_past_the_buffer_is_truncation_not_an_entry() {
rt::testing::check(|| {
// A whole header with no name attribute is malformed, but it still bounds the next record.
let mut bare: Bytes = Bytes::new();
for _i in 0..6u64 {
rt::push_bytes(&mut bare, &0u32.to_le_bytes());
}
store_u32_le(&mut bare, 0, 24);
assert!(matches!(bulk_decode_rec(&bare, 0, 0), BulkRec::Malformed(..)));
// Fewer than 24 bytes cannot even hold a header.
let mut tiny: Bytes = Bytes::new();
rt::push_bytes(&mut tiny, &24u32.to_le_bytes());
assert!(matches!(bulk_decode_rec(&tiny, 0, 0), BulkRec::Truncated));
// A length that claims more bytes than the buffer holds is truncation too.
let mut claim: Bytes = Bytes::new();
for _i in 0..6u64 {
rt::push_bytes(&mut claim, &0u32.to_le_bytes());
}
store_u32_le(&mut claim, 0, 4096);
assert!(matches!(bulk_decode_rec(&claim, 0, 0), BulkRec::Truncated));
Ok(())
});
}

#[test]
fn a_record_missing_its_name_is_malformed_and_still_bounds_the_next_record() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
let start: u64 = mock_begin(&mut buf);
rt::push_bytes(&mut buf, &0u32.to_le_bytes()); // ATTR_CMN_ERROR
rt::push_bytes(&mut buf, &1u32.to_le_bytes()); // ATTR_CMN_OBJTYPE
store_u32_le(&mut buf, start + 4, DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_ERROR | DARWIN_ATTR_CMN_OBJTYPE);
{ let at__ = start; let item__ = (buf.len() as u64 - start) as u32; store_u32_le(&mut buf, at__, item__) };
let want_end: u64 = buf.len() as u64;
match bulk_decode_rec(&buf, 0, 0) {
BulkRec::Malformed(rec_end) => { { assert_eq!(rec_end, want_end); }; Ok(()) },
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn an_entry_the_volume_could_not_describe_keeps_its_errno_and_no_metadata() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
mock_error_rec(&mut buf, "gone", 2);
match bulk_decode_rec(&buf, 0, 0) {
BulkRec::Entry { noff, raw_len, entry_err, has_objtype, has_mode, .. } => {
assert_eq!(entry_err, 2);
assert!(!has_objtype && !has_mode);
assert!(&buf[noff as usize..(noff + raw_len) as usize] == b"gone");
Ok(())
},
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn a_name_reference_that_overruns_its_record_is_malformed_never_a_read_past_the_record() {
rt::testing::check(|| {
let mut buf: Bytes = Bytes::new();
let start: u64 = mock_begin(&mut buf);
let ref_at: u64 = mock_name_ref(&mut buf);
store_u32_le(&mut buf, ref_at, 8); // offset from the reference itself
store_u32_le(&mut buf, ref_at + 4, 4096); // a name length that cannot fit
store_u32_le(&mut buf, start + 4, DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_NAME);
{ let at__ = start; let item__ = (buf.len() as u64 - start) as u32; store_u32_le(&mut buf, at__, item__) };
match bulk_decode_rec(&buf, 0, 0) {
BulkRec::Malformed(rec_end) => { { assert_eq!(rec_end, buf.len() as u64); }; Ok(()) },
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn a_chunk_names_cachedir_tag_before_any_second_read() {
rt::testing::check(|| {
let mut tagged: Bytes = Bytes::new();
mock_file_rec(&mut tagged, "CACHEDIR.TAG");
assert!(bulk_chunk_has_cachedir_tag(&tagged, 1));
assert!(is_cachedir_tag_bytes(b"CACHEDIR.TAG"));
assert!(!is_cachedir_tag_bytes(b"CACHEDIR.TA"));
let mut plain: Bytes = Bytes::new();
mock_file_rec(&mut plain, "cache.db");
assert!(!bulk_chunk_has_cachedir_tag(&plain, 1));
assert!(!bulk_chunk_has_cachedir_tag(&tagged, 0));
Ok(())
});
}

#[test]
fn a_bulk_mtime_clamps_exactly_as_a_stat_mtime_does() {
rt::testing::check(|| {
assert_eq!(bulk_mtime_ns(1_700_000_000, 500_000_000), 1_700_000_000_500_000_000);
assert_eq!(bulk_mtime_ns(0, 0), 0);
assert_eq!(bulk_mtime_ns(i64::MAX, 0), i64::MAX);
assert_eq!(bulk_mtime_ns(i64::MIN, 0), i64::MIN);
Ok(())
});
}

#[test]
fn every_non_darwin_listing_leaves_a_bulk_meta_empty() {
rt::testing::check(|| {
let none: BulkMeta = BulkMeta::none();
assert!(!none.present && none.size == 0 && none.disk == 0 && none.mtime_ns == 0 && none.mode == 0);
Ok(())
});
}

#[test]
fn every_darwin_vtype_maps_to_its_s_ifmt_nibble_and_a_permission_only_mode_gains_it() {
rt::testing::check(|| {
// `<sys/vnode.h>`: VNON=0, VREG=1, VDIR=2, VBLK=3, VCHR=4, VLNK=5, VSOCK=6, VFIFO=7.
assert_eq!(darwin_objtype_ifmt(1), 0x8000); // VREG  -> S_IFREG
assert_eq!(darwin_objtype_ifmt(2), 0x4000); // VDIR  -> S_IFDIR
assert_eq!(darwin_objtype_ifmt(3), 0x6000); // VBLK  -> S_IFBLK
assert_eq!(darwin_objtype_ifmt(4), 0x2000); // VCHR  -> S_IFCHR
assert_eq!(darwin_objtype_ifmt(5), 0xA000); // VLNK  -> S_IFLNK
assert_eq!(darwin_objtype_ifmt(6), 0xC000); // VSOCK -> S_IFSOCK
assert_eq!(darwin_objtype_ifmt(7), 0x1000); // VFIFO -> S_IFIFO
// VNON names no kind, and neither does anything past the end of the enum.
assert_eq!(darwin_objtype_ifmt(0), 0);
assert!(darwin_objtype_ifmt(8) == 0 && darwin_objtype_ifmt(9) == 0);
// Permission-only modes, exactly what a volume that answered no type bits returns.
assert_eq!(darwin_mode_with_ifmt(0x01A4, 1), 0x81A4);
assert_eq!(darwin_mode_with_ifmt(0x01ED, 2), 0x41ED);
assert_eq!(darwin_mode_with_ifmt(0x01A4, 3), 0x61A4);
assert_eq!(darwin_mode_with_ifmt(0x01A4, 4), 0x21A4);
assert_eq!(darwin_mode_with_ifmt(0x01FF, 5), 0xA1FF);
assert_eq!(darwin_mode_with_ifmt(0x01FF, 6), 0xC1FF);
assert_eq!(darwin_mode_with_ifmt(0x01FF, 7), 0x11FF);
// Every one of the seven survives the round trip back out through `darwin_mode_kind`.
assert!(matches!(darwin_mode_kind(darwin_mode_with_ifmt(0x01A4, 1)), FileKind::File));
assert!(matches!(darwin_mode_kind(darwin_mode_with_ifmt(0x01ED, 2)), FileKind::Dir));
assert!(matches!(darwin_mode_kind(darwin_mode_with_ifmt(0x01A4, 3)), FileKind::Other));
assert!(matches!(darwin_mode_kind(darwin_mode_with_ifmt(0x01A4, 4)), FileKind::Other));
assert!(matches!(darwin_mode_kind(darwin_mode_with_ifmt(0x01FF, 5)), FileKind::Symlink));
assert!(matches!(darwin_mode_kind(darwin_mode_with_ifmt(0x01FF, 6)), FileKind::Other));
assert!(matches!(darwin_mode_kind(darwin_mode_with_ifmt(0x01FF, 7)), FileKind::Other));
// An upper nibble the volume got wrong is corrected, never carried through.
assert_eq!(darwin_mode_with_ifmt(0xE1A4, 1), 0x81A4);
assert_eq!(darwin_mode_with_ifmt(0x81A4, 2), 0x41A4);
assert_eq!(darwin_mode_with_ifmt(0x21A4, 6), 0xC1A4);
// VNON and an unknown vtype leave the volume's own mode untouched.
assert_eq!(darwin_mode_with_ifmt(0x81A4, 0), 0x81A4);
assert_eq!(darwin_mode_with_ifmt(0x01A4, 0), 0x01A4);
assert_eq!(darwin_mode_with_ifmt(0x01A4, 9), 0x01A4);
Ok(())
});
}

#[test]
fn objtype_and_mode_agree_on_the_kinds_a_walker_names() {
rt::testing::check(|| {
assert!(matches!(darwin_objtype_kind(1), FileKind::File));
assert!(matches!(darwin_objtype_kind(2), FileKind::Dir));
assert!(matches!(darwin_objtype_kind(5), FileKind::Symlink));
assert!(matches!(darwin_objtype_kind(6), FileKind::Other));
assert!(matches!(darwin_mode_kind(0x81A4), FileKind::File));
assert!(matches!(darwin_mode_kind(0x41ED), FileKind::Dir));
assert!(matches!(darwin_mode_kind(0xA1FF), FileKind::Symlink));
assert!(matches!(darwin_mode_kind(0xC1FF), FileKind::Other));
Ok(())
});
}

#[test]
fn list_dir_bulk_preserves_decoded_inode_numbers_matching_the_cursor_path() {
rt::testing::check(|| {
{
let _layer_8 = rt::sys::SystemFs::provide();

let root: Str = fresh("bulk-ino")?;
let end_5__ = 'defer_5: {
match rt::sys::fs::write(&rt::path::join(&root, "a.bin"), &bytes("hello")) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "empty")) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let cfg: RawListConfig = RawListConfig { sort_entries: true, want_meta: false, scan_ignore_dots: true, files_and_dirs_only: false, drop_hidden: false, drop_hidden_dirs: false, nul_terminate: false, filter_files: false, follow: false };
let mut c_dent: Bytes = vec![0; RAW_DIRENT_CHUNK as usize];
let mut c_names: Bytes = Bytes::new();
let mut c_items: Vec<RawDirItem> = Vec::new();
let _ = match list_dir_cursor(dir, cfg, |_leaf| true, &mut c_dent, &mut c_names, &mut c_items) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
let mut cursor_ino: u64 = 0;
for i in 0..c_items.len() as u64 {
let it: RawDirItem = c_items[i as usize];
if &c_names[it.off as u64 as usize..(it.off as u64 + it.len as u64) as usize] == b"a.bin" {
cursor_ino = it.ino;
}
}
// `std.os.DirCursor` populates `ino` only on Linux; on macOS/Windows fall back to `stat_ino`
// (or a non-zero sentinel if the host has no POSIX inode).
let st_ino: u64 = rt::sys::stat_ino(match dir.fstatat_bytes(b"a.bin", rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) });
let want_ino: u64 = if cfg!(target_os = "linux") {
assert!(cursor_ino != 0 && cursor_ino == st_ino);
cursor_ino
} else if st_ino != 0 {
st_ino
} else {
424242
};
// Feed a synthetic bulk record carrying the expected non-zero inode.
let empty_dir: DirFd = match rt::DirFd::open_dir(&rt::path::join(&root, "empty")) { Ok(v) => v, Err(e) => break 'defer_5 Err(e.into()) };
let mut empty_dir_scope = Scoped::new(empty_dir, rt::DirFd::close_quiet);
let empty_dir = &mut *empty_dir_scope;
let mut b_dent: Bytes = Bytes::new();
mock_rec(&mut b_dent, "a.bin", MOCK_CMN, MOCK_DIR, MOCK_FILE, 0, 16777230, 1, 1_700_000_000, 0, 0x0000_81A4, 0, want_ino, 0, 0, 1, 4096, 5);
let mut b_names: Bytes = Bytes::new();
let mut b_items: Vec<RawDirItem> = Vec::new();
let bulk_err: Option<i32> = match 'try_7: {
let _ = match list_dir_bulk(empty_dir, cfg, |_leaf| true, 1, &mut b_dent, &mut b_names, &mut b_items) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Errno { code }) => Some(code), };
if cfg!(target_os = "macos") {
assert!(matches!(bulk_err, None));
} else {
assert!(matches!(bulk_err, Some(code) if code == libc::ENOSYS));
}
assert_eq!(b_items.len() as u64, 1);
let got: RawDirItem = b_items[0];
assert!(&b_names[got.off as u64 as usize..(got.off as u64 + got.len as u64) as usize] == b"a.bin");
assert!(got.ino == want_ino && got.ino != 0);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_5__
}
});
}

pub(crate) fn assert_bulk_result(res: Result<DirMeta, Errno>) {
if cfg!(target_os = "macos") {
assert!(matches!(res, Ok(_)));
} else {
assert!(matches!(res, Err(e) if e.code == libc::ENOSYS));
}
}

#[test]
fn list_dir_bulk_falls_back_to_fstatat_when_any_darwin_file_attrs_required_bit_is_missing() {
rt::testing::check(|| {
{
let _layer_11 = rt::sys::SystemFs::provide();

let root: Str = fresh("bulk-req-file")?;
let end_9__ = 'defer_9: {
match rt::sys::fs::write(&rt::path::join(&root, "a.bin"), &bytes("hello")) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
match rt::sys::fs::make_dir_all(&rt::path::join(&root, "empty")) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let dir: DirFd = match rt::DirFd::open_dir(&root) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
let dir = &mut *dir_scope;
let empty_dir: DirFd = match rt::DirFd::open_dir(&rt::path::join(&root, "empty")) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let mut empty_dir_scope = Scoped::new(empty_dir, rt::DirFd::close_quiet);
let empty_dir = &mut *empty_dir_scope;
let st: CStat = match dir.fstatat_bytes(b"a.bin", rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'defer_9 Err(e.into()) };
let sm: Stat = rt::sys::stat_meta(st);
let blocks: i64 = rt::sys::stat_blocks(st);
let want_disk: u64 = if blocks > 0 {
blocks as u64 * 512
} else {
0
};
let cfg: RawListConfig = RawListConfig { sort_entries: false, want_meta: true, scan_ignore_dots: true, files_and_dirs_only: false, drop_hidden: false, drop_hidden_dirs: false, nul_terminate: false, filter_files: false, follow: false };
// Missing any single bit of DARWIN_FILE_ATTRS_REQUIRED must fail completeness check.
let no_alloc: u32 = DARWIN_ATTR_FILE_LINKCOUNT | DARWIN_ATTR_FILE_DATALENGTH;
let no_nlink: u32 = DARWIN_ATTR_FILE_ALLOCSIZE | DARWIN_ATTR_FILE_DATALENGTH;
let no_dlen: u32 = DARWIN_ATTR_FILE_LINKCOUNT | DARWIN_ATTR_FILE_ALLOCSIZE;
for &mask in [no_alloc, no_nlink, no_dlen].iter() {
let mut e_dent: Bytes = Bytes::new();
mock_rec(&mut e_dent, "a.bin", MOCK_CMN, MOCK_DIR, mask, 0, 1, 1, 1_700_000_000, 0, 0x0000_81A4, 0, 77, 0, 0, 1, 4096, 999);
let mut e_names: Bytes = Bytes::new();
let mut e_items: Vec<RawDirItem> = Vec::new();
assert_bulk_result(list_dir_bulk(empty_dir, cfg, |_leaf| true, 1, &mut e_dent, &mut e_names, &mut e_items));
assert_eq!(e_items.len() as u64, 1);
assert!(!e_items[0].meta.present);
let mut d_dent: Bytes = Bytes::new();
mock_rec(&mut d_dent, "a.bin", MOCK_CMN, MOCK_DIR, mask, 0, 1, 1, 1_700_000_000, 0, 0x0000_81A4, 0, 77, 0, 0, 1, 4096, 999);
let mut d_names: Bytes = Bytes::new();
let mut d_items: Vec<RawDirItem> = Vec::new();
assert_bulk_result(list_dir_bulk(dir, cfg, |_leaf| true, 1, &mut d_dent, &mut d_names, &mut d_items));
assert!(d_items.len() >= 1);
assert!(d_items[0].meta.present);
assert_eq!(d_items[0].meta.size, sm.len);
assert_eq!(d_items[0].meta.disk, want_disk);
}
// Complete record keeps bulk metadata directly without falling back to fstatat.
let mut ok_dent: Bytes = Bytes::new();
mock_rec(&mut ok_dent, "a.bin", MOCK_CMN, MOCK_DIR, DARWIN_FILE_ATTRS_REQUIRED, 0, 1, 1, 1_700_000_000, 0, 0x0000_81A4, 0, 77, 0, 0, 1, 4096, 999);
let mut ok_names: Bytes = Bytes::new();
let mut ok_items: Vec<RawDirItem> = Vec::new();
assert_bulk_result(list_dir_bulk(empty_dir, cfg, |_leaf| true, 1, &mut ok_dent, &mut ok_names, &mut ok_items));
assert_eq!(ok_items.len() as u64, 1);
assert!(ok_items[0].meta.present && ok_items[0].meta.size == 999 && ok_items[0].meta.disk == 4096);
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_9__
}
});
}
