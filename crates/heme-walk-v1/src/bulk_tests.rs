//! Blood's `pkg/walk/bulk_tests.blood`, test by test: the record layout of `getattrlistbulk`, on
//! made-up buffers, so that every system checks the decoder.

use crate::darwin_bulk::*;
use crate::os::{DirFd, Errno, FileKind, saturating_ns};
use crate::raw_walk::{Lister, RawListConfig};
use crate::test_util::{fresh, fs, join};
use crate::walk::RawDirItem;

type Bytes = Vec<u8>;

fn put_u32(buf: &mut Bytes, at: usize, value: u32) {
    buf[at..at + 4].copy_from_slice(&value.to_ne_bytes());
}

/// The attributes of a complete record: all that a request asks for.
const MOCK_CMN: u32 = DARWIN_ATTR_CMN_RETURNED_ATTRS
    | DARWIN_ATTR_CMN_ERROR
    | DARWIN_ATTR_CMN_NAME
    | DARWIN_ATTR_CMN_DEVID
    | DARWIN_ATTR_CMN_OBJTYPE
    | DARWIN_ATTR_CMN_MODTIME
    | DARWIN_ATTR_CMN_ACCESSMASK
    | DARWIN_ATTR_CMN_FLAGS
    | DARWIN_ATTR_CMN_FILEID;
const MOCK_DIR: u32 = DARWIN_ATTR_DIR_MOUNTSTATUS | DARWIN_ATTR_DIR_ALLOCSIZE;
const MOCK_FILE: u32 = DARWIN_FILE_ATTRS_REQUIRED;

/// One record, with its attributes in the order of the kernel.
#[derive(Clone, Copy)]
struct Mock<'n> {
    name: &'n str,
    ret_cmn: u32,
    ret_dir: u32,
    ret_file: u32,
    err: u32,
    dev: u32,
    objtype: u32,
    mtime: (i64, i64),
    mode: u32,
    flags: u32,
    ino: u64,
    mount: u32,
    dir_alloc: u64,
    nlink: u32,
    alloc: u64,
    len: u64,
}

impl Mock<'_> {
    /// Appends the record: a length, five bitmaps, the attributes, and the name at its end.
    fn push(&self, buf: &mut Bytes) {
        let start = buf.len();
        buf.extend_from_slice(&[0; 24]);
        let mut name_ref = 0;
        let sec = self.mtime.0.to_ne_bytes();
        let nsec = self.mtime.1.to_ne_bytes();
        let cmn = self.ret_cmn;
        for (set, value) in [
            (cmn & DARWIN_ATTR_CMN_ERROR, &self.err.to_ne_bytes()[..]),
            (DARWIN_ATTR_CMN_NAME, &[0; 8]),
            (cmn & DARWIN_ATTR_CMN_DEVID, &self.dev.to_ne_bytes()),
            (cmn & DARWIN_ATTR_CMN_OBJTYPE, &self.objtype.to_ne_bytes()),
            (cmn & DARWIN_ATTR_CMN_MODTIME, &sec),
            (cmn & DARWIN_ATTR_CMN_MODTIME, &nsec),
            (cmn & DARWIN_ATTR_CMN_ACCESSMASK, &self.mode.to_ne_bytes()),
            (cmn & DARWIN_ATTR_CMN_FLAGS, &self.flags.to_ne_bytes()),
            (cmn & DARWIN_ATTR_CMN_FILEID, &self.ino.to_ne_bytes()),
            (
                self.ret_dir & DARWIN_ATTR_DIR_MOUNTSTATUS,
                &self.mount.to_ne_bytes(),
            ),
            (
                self.ret_dir & DARWIN_ATTR_DIR_ALLOCSIZE,
                &self.dir_alloc.to_ne_bytes(),
            ),
            (
                self.ret_file & DARWIN_ATTR_FILE_LINKCOUNT,
                &self.nlink.to_ne_bytes(),
            ),
            (
                self.ret_file & DARWIN_ATTR_FILE_ALLOCSIZE,
                &self.alloc.to_ne_bytes(),
            ),
            (
                self.ret_file & DARWIN_ATTR_FILE_DATALENGTH,
                &self.len.to_ne_bytes(),
            ),
        ] {
            if set == DARWIN_ATTR_CMN_NAME && name_ref == 0 {
                name_ref = buf.len();
            }
            if set != 0 {
                buf.extend_from_slice(value);
            }
        }
        let name_at = buf.len();
        buf.extend_from_slice(self.name.as_bytes());
        buf.push(0);
        while !buf.len().is_multiple_of(4) {
            buf.push(0);
        }
        let len = (buf.len() - start) as u32;
        put_u32(buf, start, len);
        put_u32(buf, start + 4, cmn);
        put_u32(buf, start + 12, self.ret_dir);
        put_u32(buf, start + 16, self.ret_file);
        put_u32(buf, name_ref, (name_at - name_ref) as u32);
        put_u32(buf, name_ref + 4, self.name.len() as u32 + 1);
    }
}

/// A complete record of a file: mode 100644, 4096 bytes, 8192 allocated, one link.
fn mock_file(name: &str) -> Mock<'_> {
    Mock {
        name,
        ret_cmn: MOCK_CMN,
        ret_dir: MOCK_DIR,
        ret_file: MOCK_FILE,
        err: 0,
        dev: 16_777_230,
        objtype: 1,
        mtime: (1_700_000_000, 500_000_000),
        mode: 0x81a4,
        flags: 0,
        ino: 424_242,
        mount: 0,
        dir_alloc: 0,
        nlink: 1,
        alloc: 8192,
        len: 4096,
    }
}

fn decode(buf: &[u8], at: usize, dev: u64) -> BulkEntry {
    match bulk_decode_rec(buf, at, dev) {
        BulkRec::Entry { entry, .. } => entry,
        other => panic!("{other:?}"),
    }
}

fn mode_kind(mode: u16) -> FileKind {
    FileKind::of_mode(u32::from(mode))
}

/// Runs the bulk listing on one record that is already in the buffer.
fn list_bulk(dir: &DirFd, cfg: RawListConfig, record: &Mock<'_>) -> (Bytes, Vec<RawDirItem>) {
    let mut dent = Vec::new();
    record.push(&mut dent);
    let (mut names, mut items) = (Vec::new(), Vec::new());
    let mut lister = Lister::new(dir, cfg, |_: &[u8]| true, &mut names, &mut items);
    let result = lister.by_bulk(1, &mut dent);
    if cfg!(target_os = "macos") {
        assert_eq!(result, Ok(()));
    } else {
        assert_eq!(result, Err(Errno(libc::ENOSYS)));
    }
    (names, items)
}

fn mock_file_rec(buf: &mut Bytes, name: &str) {
    mock_file(name).push(buf);
}

/// A record of a directory: mode 40755, with its allocation and mount status.
fn mock_dir_rec(buf: &mut Bytes, name: &str, dir_alloc: u64, mount: u32) {
    Mock {
        objtype: 2,
        mode: 0x41ed,
        ino: 7,
        mount,
        dir_alloc,
        alloc: dir_alloc,
        len: 96,
        ..mock_file(name)
    }
    .push(buf);
}

/// A record of a link: mode 120777, with the length of the path it holds.
fn mock_symlink_rec(buf: &mut Bytes, name: &str, target_len: u64) {
    Mock {
        objtype: 5,
        mode: 0xa1ff,
        ino: 9,
        alloc: 0,
        len: target_len,
        ..mock_file(name)
    }
    .push(buf);
}

/// A record of an entry that the volume could not describe: only an error and a name.
fn mock_error_rec(buf: &mut Bytes, name: &str, err: u32) {
    Mock {
        ret_cmn: DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_ERROR | DARWIN_ATTR_CMN_NAME,
        ret_dir: 0,
        ret_file: 0,
        err,
        ..mock_file(name)
    }
    .push(buf);
}

/// bulk_attr_list asks for identity always and metadata on request
#[test]
fn bulk_attr_list_asks_for_identity_always_and_metadata_on_request() {
    let plain = bulk_attr_list(BulkWant::Identity);
    assert_eq!(plain.bitmapcount, 5);
    assert_ne!(plain.commonattr & DARWIN_ATTR_CMN_NAME, 0);
    assert_ne!(plain.commonattr & DARWIN_ATTR_CMN_RETURNED_ATTRS, 0);
    assert_ne!(plain.commonattr & DARWIN_ATTR_CMN_ERROR, 0);
    assert_eq!(plain.commonattr & DARWIN_ATTR_CMN_MODTIME, 0);
    assert_eq!(plain.commonattr & DARWIN_ATTR_CMN_ACCESSMASK, 0);
    let full = bulk_attr_list(BulkWant::Metadata);
    assert_ne!(full.commonattr & DARWIN_ATTR_CMN_MODTIME, 0);
    assert_ne!(full.commonattr & DARWIN_ATTR_CMN_ACCESSMASK, 0);
    assert_eq!(full.fileattr, DARWIN_FILE_ATTRS_REQUIRED);
}

/// a regular file record decodes to its name, kind, size, mode and mtime
#[test]
fn a_regular_file_record_decodes_to_its_name_kind_size_mode_and_mtime() {
    let mut buf = Vec::new();
    mock_file_rec(&mut buf, "a.bin");
    let entry = decode(&buf, 0, 99);
    assert!(entry.entry_err == 0 && entry.ret_cmn == MOCK_CMN);
    assert_eq!(&buf[entry.noff..entry.noff + entry.raw_len], b"a.bin");
    assert_eq!(entry.objtype.map(darwin_objtype_kind), Some(FileKind::File));
    assert_eq!(
        (entry.dev, entry.ino, entry.nlink),
        (16_777_230, Some(424_242), 1)
    );
    assert_eq!(entry.mtime_sec, 1_700_000_000);
    assert_eq!(entry.mtime_ns, 1_700_000_000_500_000_000);
    assert_eq!((entry.dsize, entry.asize), (8192, 4096));
    assert_eq!(entry.mode, Some(0x81a4));
    assert_eq!(mode_kind(0x81a4), FileKind::File);
    assert_eq!(entry.ret_file, DARWIN_FILE_ATTRS_REQUIRED);
}

/// a symlink record keeps the link's own kind and target-path size
#[test]
fn a_symlink_record_keeps_the_links_own_kind_and_target_path_size() {
    let mut buf = Vec::new();
    mock_symlink_rec(&mut buf, "link", 11);
    let entry = decode(&buf, 0, 0);
    assert_eq!(
        entry.objtype.map(darwin_objtype_kind),
        Some(FileKind::Symlink)
    );
    assert_eq!(entry.mode.map(mode_kind), Some(FileKind::Symlink));
    assert_eq!(entry.asize, 11);
}

/// a directory record carries its allocation size and mount status
#[test]
fn a_directory_record_carries_its_allocation_size_and_mount_status() {
    let mut buf = Vec::new();
    mock_dir_rec(&mut buf, "sub", 512, 0);
    let entry = decode(&buf, 0, 0);
    assert_eq!(entry.objtype.map(darwin_objtype_kind), Some(FileKind::Dir));
    assert_eq!(entry.mode.map(mode_kind), Some(FileKind::Dir));
    assert_eq!((entry.dsize, entry.asize, entry.mnt_status), (512, 96, 0));
}

/// the listing's own dot entries are skipped, not yielded
#[test]
fn the_listings_own_dot_entries_are_skipped_not_yielded() {
    let mut buf = Vec::new();
    mock_file_rec(&mut buf, ".");
    mock_file_rec(&mut buf, "..");
    let BulkRec::DotSkip { rec_end: first } = bulk_decode_rec(&buf, 0, 0) else {
        panic!();
    };
    assert!(first > 0 && first < buf.len());
    let second = bulk_decode_rec(&buf, first, 0);
    assert!(matches!(second, BulkRec::DotSkip { .. }));
}

/// a record that runs past the buffer is truncation, not an entry
#[test]
fn a_record_that_runs_past_the_buffer_is_truncation_not_an_entry() {
    // A header without a name is malformed, but it still leads to the next record.
    let mut bare = vec![0; 24];
    put_u32(&mut bare, 0, 24);
    let malformed = BulkRec::Malformed { rec_end: 24 };
    assert_eq!(bulk_decode_rec(&bare, 0, 0), malformed);
    // Fewer than 24 bytes hold no header.
    assert_eq!(
        bulk_decode_rec(&24u32.to_ne_bytes(), 0, 0),
        BulkRec::Truncated
    );
    // Nor may the length pass the end of the buffer.
    let mut claim = vec![0; 24];
    put_u32(&mut claim, 0, 4096);
    assert_eq!(bulk_decode_rec(&claim, 0, 0), BulkRec::Truncated);
}

/// a record missing its name is malformed and still bounds the next record
#[test]
fn a_record_missing_its_name_is_malformed_and_still_bounds_the_next_record() {
    // An error word and an object type.
    let mut buf = vec![0; 24 + 8];
    put_u32(&mut buf, 28, 1);
    let attrs = DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_ERROR | DARWIN_ATTR_CMN_OBJTYPE;
    put_u32(&mut buf, 4, attrs);
    put_u32(&mut buf, 0, 32);
    assert_eq!(
        bulk_decode_rec(&buf, 0, 0),
        BulkRec::Malformed { rec_end: 32 }
    );
}

/// an entry the volume could not describe keeps its errno and no metadata
#[test]
fn an_entry_the_volume_could_not_describe_keeps_its_errno_and_no_metadata() {
    let mut buf = Vec::new();
    mock_error_rec(&mut buf, "gone", 2);
    let entry = decode(&buf, 0, 0);
    assert_eq!(entry.entry_err, 2);
    assert!(entry.objtype.is_none() && entry.mode.is_none());
    assert_eq!(&buf[entry.noff..entry.noff + entry.raw_len], b"gone");
}

/// a name reference that overruns its record is malformed, never a read past the record
#[test]
fn a_name_reference_that_overruns_its_record_is_malformed_never_a_read_past_the_record() {
    let mut buf = vec![0; 24 + 8];
    put_u32(&mut buf, 24, 8); // the offset counts from the reference itself
    put_u32(&mut buf, 28, 4096); // a length that cannot fit
    put_u32(
        &mut buf,
        4,
        DARWIN_ATTR_CMN_RETURNED_ATTRS | DARWIN_ATTR_CMN_NAME,
    );
    put_u32(&mut buf, 0, 32);
    assert_eq!(
        bulk_decode_rec(&buf, 0, 0),
        BulkRec::Malformed { rec_end: 32 }
    );
}

/// a chunk names CACHEDIR.TAG before any second read
#[test]
fn a_chunk_names_cachedir_tag_before_any_second_read() {
    let mut tagged = Vec::new();
    mock_file_rec(&mut tagged, "CACHEDIR.TAG");
    assert!(bulk_chunk_has_cachedir_tag(&tagged, 1));
    for name in ["CACHEDIR.TA", "cache.db"] {
        let mut plain = Vec::new();
        mock_file_rec(&mut plain, name);
        assert!(!bulk_chunk_has_cachedir_tag(&plain, 1));
    }
    assert!(!bulk_chunk_has_cachedir_tag(&tagged, 0));
}

/// a bulk mtime clamps exactly as a stat mtime does
#[test]
fn a_bulk_mtime_clamps_exactly_as_a_stat_mtime_does() {
    assert_eq!(
        saturating_ns(1_700_000_000, 500_000_000),
        1_700_000_000_500_000_000
    );
    assert_eq!(saturating_ns(0, 0), 0);
    assert_eq!(saturating_ns(i64::MAX, 0), i64::MAX);
    assert_eq!(saturating_ns(i64::MIN, 0), i64::MIN);
}

/// every non-darwin listing leaves a bulk meta empty
#[test]
fn every_non_darwin_listing_leaves_a_bulk_meta_empty() {
    let none = BulkMeta::none();
    assert!(
        !none.present && none.size == 0 && none.disk == 0 && none.mtime_ns == 0 && none.mode == 0
    );
}

/// every Darwin vtype maps to its S_IFMT nibble and a permission-only mode gains it
#[test]
fn every_darwin_vtype_maps_to_its_s_ifmt_nibble_and_a_permission_only_mode_gains_it() {
    // `<sys/vnode.h>`: VREG=1, VDIR=2, VBLK=3, VCHR=4, VLNK=5, VSOCK=6, VFIFO=7.
    use FileKind::{Dir, File, Other, Symlink};
    for (objtype, ifmt, perm, kind) in [
        (1, 0x8000, 0x01a4, File),
        (2, 0x4000, 0x01ed, Dir),
        (3, 0x6000, 0x01a4, Other),
        (4, 0x2000, 0x01a4, Other),
        (5, 0xa000, 0x01ff, Symlink),
        (6, 0xc000, 0x01ff, Other),
        (7, 0x1000, 0x01ff, Other),
    ] {
        assert_eq!(darwin_mode_with_ifmt(0, objtype), ifmt);
        assert_eq!(darwin_mode_with_ifmt(perm, objtype), ifmt | perm);
        assert_eq!(mode_kind(ifmt | perm), kind);
    }
    // Wrong type bits of the volume are corrected.
    assert_eq!(darwin_mode_with_ifmt(0xe1a4, 1), 0x81a4);
    assert_eq!(darwin_mode_with_ifmt(0x81a4, 2), 0x41a4);
    assert_eq!(darwin_mode_with_ifmt(0x21a4, 6), 0xc1a4);
    // VNON (0) and numbers past the enum name no type, so the mode stays.
    for objtype in [0, 8, 9] {
        assert_eq!(darwin_mode_with_ifmt(0, objtype), 0);
        assert_eq!(darwin_mode_with_ifmt(0x81a4, objtype), 0x81a4);
        assert_eq!(darwin_mode_with_ifmt(0x01a4, objtype), 0x01a4);
    }
}

/// objtype and mode agree on the kinds a walker names
#[test]
fn objtype_and_mode_agree_on_the_kinds_a_walker_names() {
    use FileKind::{Dir, File, Other, Symlink};
    for (objtype, mode, kind) in [
        (1, 0x81a4, File),
        (2, 0x41ed, Dir),
        (5, 0xa1ff, Symlink),
        (6, 0xc1ff, Other),
    ] {
        assert_eq!(darwin_objtype_kind(objtype), kind);
        assert_eq!(mode_kind(mode), kind);
    }
}

/// list_dir_bulk preserves decoded inode numbers matching the cursor path
#[test]
fn list_dir_bulk_preserves_decoded_inode_numbers_matching_the_cursor_path() {
    let root = fresh("bulk-ino");
    fs::write(join(&root, "a.bin"), "hello");
    fs::make_dir_all(join(&root, "empty"));
    let dir = DirFd::open(&root, true).unwrap();
    let cfg = RawListConfig {
        sort_entries: true,
        ..Default::default()
    };
    let (mut dent, mut names, mut items) = (Vec::new(), Vec::new(), Vec::new());
    let mut lister = Lister::new(&dir, cfg, |_: &[u8]| true, &mut names, &mut items);
    lister.by_cursor(&mut dent).unwrap();
    let cursor = items.iter().find(|item| item.name(&names) == b"a.bin");
    let ino = dir.fstatat(c"a.bin", false).unwrap().ino();
    assert!(ino != 0 && cursor.unwrap().ino == ino);

    let empty = DirFd::open(&join(&root, "empty"), true).unwrap();
    let record = Mock {
        ino,
        ..mock_file("a.bin")
    };
    let (names, items) = list_bulk(&empty, cfg, &record);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name(&names), b"a.bin");
    assert_eq!(items[0].ino, ino);
}

/// list_dir_bulk falls back to fstatat when any DARWIN_FILE_ATTRS_REQUIRED bit is missing
#[test]
fn list_dir_bulk_falls_back_to_fstatat_when_any_darwin_file_attrs_required_bit_is_missing() {
    let root = fresh("bulk-req-file");
    fs::write(join(&root, "a.bin"), "hello");
    fs::make_dir_all(join(&root, "empty"));
    let dir = DirFd::open(&root, true).unwrap();
    let empty = DirFd::open(&join(&root, "empty"), true).unwrap();
    let st = dir.fstatat(c"a.bin", false).unwrap();
    let cfg = RawListConfig {
        sort_entries: false,
        want_meta: true,
        ..Default::default()
    };
    let record = Mock {
        dev: 1,
        ino: 77,
        alloc: 4096,
        len: 999,
        ..mock_file("a.bin")
    };
    // Without one of the attributes the record is not complete.
    for missing in [
        DARWIN_ATTR_FILE_ALLOCSIZE,
        DARWIN_ATTR_FILE_LINKCOUNT,
        DARWIN_ATTR_FILE_DATALENGTH,
    ] {
        let partial = Mock {
            ret_file: DARWIN_FILE_ATTRS_REQUIRED & !missing,
            ..record
        };
        // The file is not in this directory, so `fstatat` has no answer either.
        let (_, items) = list_bulk(&empty, cfg, &partial);
        assert_eq!(items.len(), 1);
        assert!(!items[0].meta.present);

        let (_, items) = list_bulk(&dir, cfg, &partial);
        let meta = items[0].meta;
        assert!(meta.present);
        assert_eq!((meta.size, meta.disk), (st.len(), st.disk()));
    }
    // A complete record needs no `fstatat`.
    let (_, items) = list_bulk(&empty, cfg, &record);
    assert_eq!(items.len(), 1);
    let meta = items[0].meta;
    assert!(meta.present && meta.size == 999 && meta.disk == 4096);
}
