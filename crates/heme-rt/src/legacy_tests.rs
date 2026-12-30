//! Regression tests retained from Blood v0.0.25 for APIs no longer exercised by its tests.
use crate::*;

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn checks_writer_default_eq_empty_capacity_zero_alloc_budgets_and_const_eval() {
    rt::testing::check(|| {
        assert_eq!((*rt::bytes::cursor_tests::CONST_ROUNDTRIP_LEN), 35);
        let mut a: Writer = Default::default();
        let mut b = rt::Writer::with_capacity(0);
        assert!(a == b);
        assert!(a.is_empty());
        rt::bytes::cursor_tests::check_empty_writers_zero_alloc();
        a.push_u32_be(0xDEAD_BEEF);
        b.push_u16_be(0xDEAD);
        b.push_u16_be(0xBEEF);
        assert!(a == b);
        b.push_u8(0);
        assert!(!(a == b));
        let pre = rt::Writer::with_capacity(64);
        let buf = rt::bytes::cursor_tests::budget_writer_write_and_into_vec(pre);
        assert_eq!(buf.len() as u64, 35);
        let sum = rt::bytes::cursor_tests::budget_reader_walk(&buf);
        assert!(sum == Some(30));
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn reader_signed_bool_reads_and_writer_backpatch_cover_extremes_invalid_bytes_eof_const_eval_and_bounds()
 {
    rt::testing::check(|| {
        assert_eq!((*rt::bytes::cursor_tests::CONST_SIGNED_MIN), i64::MIN);
        assert_eq!(
            rt::bytes::cursor_tests::const_signed_bool_backpatch(),
            i64::MIN
        );
        // bool rejects bytes >= 2 and EOF without advancing pos.
        // bool rejects bytes >= 2 and EOF without advancing pos.
        let mut rb = rt::Reader::new(&[0, 1, 2, 255]);
        assert!(rb.bool() == Some(false) && rb.pos() == 1);
        assert!(rb.bool() == Some(true) && rb.pos() == 2);
        assert!(rb.bool().is_none() && rb.pos() == 2);
        assert!(rb.u8() == Some(2) && rb.pos() == 3);
        assert!(rb.bool().is_none() && rb.pos() == 3);
        assert!(rb.skip(1).is_some() && rb.bool().is_none() && rb.pos() == 4);
        // Truncated signed reads return .None without advancing pos.
        // Truncated signed reads return .None without advancing pos.
        let mut r0 = rt::Reader::new(b"");
        assert!(r0.i8().is_none() && r0.pos() == 0);
        let mut r1 = rt::Reader::new(&[0xFF]);
        assert!(r1.i16_le().is_none() && r1.i16_be().is_none() && r1.pos() == 0);
        let mut r3 = rt::Reader::new(&[0xFF; 3]);
        assert!(r3.i32_le().is_none() && r3.i32_be().is_none() && r3.pos() == 0);
        let mut r7 = rt::Reader::new(&[0xFF; 7]);
        assert!(r7.i64_le().is_none() && r7.i64_be().is_none() && r7.pos() == 0);
        // Signed MAX/0/-2 endian checks.
        // Signed MAX/0/-2 endian checks.
        let mut wm = rt::Writer::new();
        wm.push_u8(0x7F);
        wm.push_u16_le(0x7FFF);
        wm.push_u16_be(0xFFFE);
        wm.push_u32_le(0x7FFF_FFFF);
        wm.push_u32_be(0x8000_0000);
        wm.push_u64_le(0x7FFF_FFFF_FFFF_FFFF);
        wm.push_u64_be(0x0000_0000_0000_0000);
        let mut rm = rt::Reader::new(wm.view_of());
        assert!(rm.i8() == Some(i8::MAX));
        assert!(rm.i16_le() == Some(i16::MAX));
        assert!(rm.i16_be() == Some(-2));
        assert!(rm.i32_le() == Some(i32::MAX));
        assert!(rm.i32_be() == Some(i32::MIN));
        assert!(rm.i64_le() == Some(i64::MAX));
        assert!(rm.i64_be() == Some(0));
        assert!(rm.is_empty());
        // Writer backpatch does not change len and leaves neighboring bytes intact.
        // Writer backpatch does not change len and leaves neighboring bytes intact.
        let mut wp = rt::Writer::new();
        wp.push_bytes(&[0xAA, 0, 0, 0, 0, 0xBB]);
        wp.put_u16_le(1, 0x1234);
        wp.put_u16_be(3, 0x5678);
        assert_eq!(wp.len(), 6);
        assert!(rt::bytes::eq(
            wp.view_of(),
            &[0xAA, 0x34, 0x12, 0x56, 0x78, 0xBB]
        ));
        // Zero-allocation budget check for signed/bool reads and in-place backpatch.
        // Zero-allocation budget check for signed/bool reads and in-place backpatch.
        let mut wbuf = rt::Writer::with_capacity(8);
        wbuf.push_bytes(&[0u8; 7]);
        let mut rbuf = rt::Writer::new();
        rbuf.push_u8(1);
        rbuf.push_u8(0x80);
        rbuf.push_u16_le(0x8000);
        rbuf.push_u16_be(0xFFFF);
        rbuf.push_u32_le(0x8000_0000);
        rbuf.push_u32_be(0x7FFF_FFFF);
        rbuf.push_u64_le(0xFFFF_FFFF_FFFF_FFFF);
        rbuf.push_u64_be(0x0102_0304_0506_0708);
        let rvec = rbuf.into_vec();
        assert!(
            rt::bytes::cursor_tests::budget_signed_bool_and_patch(&mut wbuf, &rvec)
                == Some(0x0102_0304_0506_0708)
        );
        assert!(rt::bytes::eq(
            wbuf.view_of(),
            &[1, 0x00, 0x80, 0xFF, 0xFF, 0xFF, 0xFF]
        ));
        Ok(())
    });
}

// std/bytes/cursor_tests.blood
#[test]
#[cfg(test)]
fn writer_resize_grows_with_fill_truncates_in_place_and_writer_put_bytes_overwrites_in_range() {
    rt::testing::check(|| {
        assert!((*rt::bytes::cursor_tests::CONST_SEEK_RESIZE_PUT_OK));
        assert!(rt::bytes::cursor_tests::const_seek_resize_put());
        let mut w = rt::Writer::new();
        w.put_bytes(0, b"");
        assert!(w.is_empty());
        w.resize(0, 0xFF);
        assert!(w.is_empty());
        w.resize(3, 0);
        assert!(rt::bytes::eq(w.view_of(), &[0, 0, 0]));
        w.resize(6, 0xAB);
        assert!(rt::bytes::eq(w.view_of(), &[0, 0, 0, 0xAB, 0xAB, 0xAB]));
        // Same-length resize is a no-op; truncate then re-grow overwrites old tail bytes.
        // Same-length resize is a no-op; truncate then re-grow overwrites old tail bytes.
        w.resize(6, 0xEE);
        assert!(rt::bytes::eq(w.view_of(), &[0, 0, 0, 0xAB, 0xAB, 0xAB]));
        w.resize(2, 0x99);
        assert!(w.len() == 2 && rt::bytes::eq(w.view_of(), &[0, 0]));
        w.resize(40, 0x5A);
        assert_eq!(w.len(), 40);
        assert!(w.view_of()[0] == 0 && w.view_of()[1] == 0);
        for i in 2u64..40 {
            assert_eq!(w.view_of()[i as usize], 0x5A);
        }
        // put_bytes at start, middle, end, and empty slice at EOF.
        // put_bytes at start, middle, end, and empty slice at EOF.
        w.resize(6, 0);
        w.put_bytes(0, b"AB");
        w.put_bytes(2, b"cd");
        w.put_bytes(4, b"EF");
        w.put_bytes(3, b"");
        w.put_bytes(6, b"");
        assert!(w.len() == 6 && rt::bytes::eq(w.view_of(), b"ABcdEF"));
        w.resize(0, 0);
        assert!(w.is_empty());
        let mut pre = rt::Writer::with_capacity(16);
        assert!(rt::bytes::cursor_tests::budget_seek_resize_put(&mut pre));
        assert!(rt::bytes::eq(
            pre.view_of(),
            &[0xCC, 0xCC, b'h', b'i', 0xCC, 0xCC, 0xDD, 0xDD]
        ));
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_pack_dir_info_win_decode_reparse_target_win_nt_rel_wide_and_win_join_wide_path_handle_junctions_symlinks_appexeclink()
 {
    rt::testing::check(|| {
        // 1. Build a synthetic FILE_ID_BOTH_DIR_INFO stream with 3 entries:
        //    entry 0: "alpha.txt" (regular, 0x80)
        //    entry 1: "junc" (reparse mount point 0x410, tag IO_REPARSE_TAG_MOUNT_POINT -> DT_LNK 10)
        //    entry 2: "alias.exe" (reparse APPEXECLINK 0x400, tag 0x8000001B -> DT_REG 8)
        // 1. Build a synthetic FILE_ID_BOTH_DIR_INFO stream with 3 entries:
        //    entry 0: "alpha.txt" (regular, 0x80)
        //    entry 1: "junc" (reparse mount point 0x410, tag IO_REPARSE_TAG_MOUNT_POINT -> DT_LNK 10)
        //    entry 2: "alias.exe" (reparse APPEXECLINK 0x400, tag 0x8000001B -> DT_REG 8)
        let mut raw_dir: Bytes = vec![0; 512];
        {
            let s = &mut raw_dir[..512];
            store_u32_le(s, 0, 128);
            store_u32_le(s, 56, 0x80);
            store_u32_le(s, 60, 18);
            store_u64_le(s, 96, 101);
            let n0: Vec<u16> = rt::sys::utf8_to_utf16_nul("alpha.txt");
            for i in 0u64..9 {
                s[(104 + (i * 2)) as usize] = (n0[i as usize] & 255) as u8;
                s[(105 + (i * 2)) as usize] = (n0[i as usize] >> 8u16) as u8;
            }
            store_u32_le(s, 128, 128);
            store_u32_le(s, 128 + 56, 0x410);
            store_u32_le(s, 128 + 60, 8);
            store_u32_le(s, 128 + 64, rt::sys::WIN_REPARSE_TAG_MOUNT_POINT);
            store_u64_le(s, 128 + 96, 202);
            let n1: Vec<u16> = rt::sys::utf8_to_utf16_nul("junc");
            for i in 0u64..4 {
                s[(128 + 104 + (i * 2)) as usize] = (n1[i as usize] & 255) as u8;
                s[(128 + 105 + (i * 2)) as usize] = (n1[i as usize] >> 8u16) as u8;
            }
            store_u32_le(s, 256, 0);
            store_u32_le(s, 256 + 56, 0x400);
            store_u32_le(s, 256 + 60, 18);
            store_u32_le(s, 256 + 64, rt::sys::WIN_REPARSE_TAG_APPEXECLINK);
            store_u64_le(s, 256 + 96, 303);
            let n2: Vec<u16> = rt::sys::utf8_to_utf16_nul("alias.exe");
            for i in 0u64..9 {
                s[(256 + 104 + (i * 2)) as usize] = (n2[i as usize] & 255) as u8;
                s[(256 + 105 + (i * 2)) as usize] = (n2[i as usize] >> 8u16) as u8;
            }
        }
        let mut packed_buf: Bytes = vec![0; 1024];
        let packed_n: u64 = {
            let dst = &mut packed_buf[..1024];
            rt::sys::win_pack_dir_info(&raw_dir, 512, dst)
        };
        assert!(packed_n > 0);
        let mut names: Vec<Str> = Vec::new();
        let mut types: Vec<u8> = Vec::new();
        let layout: DirentLayout = rt::sys::dirent_layout();
        let mut at: u64 = 0;
        while at < packed_n {
            assert_eq!(load_u64_le(&packed_buf, at), 0);
            let reclen: u64 = packed_buf[(at + layout.rec_at) as usize] as u64
                | ((packed_buf[(at + layout.rec_at + 1) as usize] as u64) << 8u64);
            let dtype: u8 = packed_buf[(at + layout.type_at) as usize];
            let nstart: u64 = at + layout.name_at;
            let nend: u64 = rt::bytes::find_byte(
                &packed_buf[..(at + reclen) as usize],
                nstart,
                at + reclen,
                0,
            );
            let nm: Str = bytes_to_str(&packed_buf[nstart as usize..nend as usize])?.clone();
            names.push(nm);
            types.push(dtype);
            at += reclen;
        }
        assert_eq!(names.len() as u64, 3);
        assert!(names[0] == "alpha.txt" && types[0] == 8);
        assert!(names[1] == "junc" && types[1] == 10);
        assert!(names[2] == "alias.exe" && types[2] == 8);
        // 2. Decode REPARSE_DATA_BUFFER for symlink, mount point (\??\ stripped), and APPEXECLINK (None).
        // 2. Decode REPARSE_DATA_BUFFER for symlink, mount point (\??\ stripped), and APPEXECLINK (None).
        let mut rep_sym: Bytes = vec![0; 64];
        let sym_tgt: Vec<u16> = rt::sys::utf8_to_utf16_nul("target.txt");
        {
            let s = &mut rep_sym[..64];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_SYMLINK);
            s[12] = 0;
            s[13] = 0;
            s[14] = 20;
            s[15] = 0;
            for i in 0u64..10 {
                s[(20 + (i * 2)) as usize] = (sym_tgt[i as usize] & 255) as u8;
                s[(21 + (i * 2)) as usize] = (sym_tgt[i as usize] >> 8u16) as u8;
            }
        }
        assert!(rt::sys::win_decode_reparse_target(&rep_sym, 64) == Some(Str::lit("target.txt")));
        let mut rep_mp: Bytes = vec![0; 64];
        let mp_tgt: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\??\\C:\\real");
        {
            let s = &mut rep_mp[..64];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_MOUNT_POINT);
            s[8] = 0;
            s[9] = 0;
            s[10] = 22;
            s[11] = 0;
            for i in 0u64..11 {
                s[(16 + (i * 2)) as usize] = (mp_tgt[i as usize] & 255) as u8;
                s[(17 + (i * 2)) as usize] = (mp_tgt[i as usize] >> 8u16) as u8;
            }
        }
        assert!(rt::sys::win_decode_reparse_target(&rep_mp, 64) == Some(Str::lit("C:\\real")));
        let mut rep_app: Bytes = vec![0; 32];
        {
            let s = &mut rep_app[..32];
            store_u32_le(s, 0, rt::sys::WIN_REPARSE_TAG_APPEXECLINK);
        }
        assert!(rt::sys::win_decode_reparse_target(&rep_app, 32).is_none());
        // 3. NtCreateFile relative path normalization (clean relative -> Some, dot -> empty Some, .. / abs -> None).
        let nt1: Vec<u16> = rt::sys::win_nt_rel_wide("sub/./leaf.txt").unwrap_or_default();
        assert_eq!(&*rt::sys::utf16_to_utf8(&nt1)?, "sub\\leaf.txt");
        let nt_dot: Option<Vec<u16>> = rt::sys::win_nt_rel_wide(".");
        assert!(matches!(&nt_dot, Some(v) if v.is_empty()));
        assert!(rt::sys::win_nt_rel_wide("../escape").is_none());
        assert!(rt::sys::win_nt_rel_wide("C:\\abs").is_none());
        assert!(rt::sys::win_nt_rel_wide("\\leading").is_none());
        // 4. Verbatim wide-path joining with . and .. normalization and root clamping.
        // 4. Verbatim wide-path joining with . and .. normalization and root clamping.
        let base: Vec<u16> = rt::sys::utf8_to_utf16_nul("\\\\?\\C:\\work\\sub");
        let j1: Vec<u16> = rt::sys::win_join_wide_path(&base, "a/./b/../c.txt");
        assert_eq!(
            &*rt::sys::utf16_to_utf8(&j1)?,
            "\\\\?\\C:\\work\\sub\\a\\c.txt"
        );
        let j2: Vec<u16> = rt::sys::win_join_wide_path(&base, "../../../../etc");
        assert_eq!(&*rt::sys::utf16_to_utf8(&j2)?, "\\\\?\\C:\\etc");
        let j3: Vec<u16> = rt::sys::win_join_wide_path(&base, "D:/abs/file.txt");
        assert_eq!(&*rt::sys::utf16_to_utf8(&j3)?, "D:\\abs\\file.txt");
        Ok(())
    });
}

// std/sys/fs_tests.blood
#[test]
#[cfg(test)]
fn win_join_wide_path_clamps_volume_guid_device_unc_drive_and_degenerate_roots() {
    rt::testing::check(|| {
        let vol: Str = Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}");
        let vol_root: Str = Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\");
        let vol_sub: Str = Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\a\\b");
        // Verbatim volume-GUID roots (with and without trailing backslash) never climb to `\\?`.
        // Verbatim volume-GUID roots (with and without trailing backslash) never climb to `\\?`.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "..")?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "../../..")?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_root, "../foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8(&vol, "..")?, &*vol);
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol, "foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8(&vol, "foo/..")?, &*vol);
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_sub, "../../..")?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(&vol_sub, "../../../foo")?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(
                "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\\\",
                ".."
            )?,
            &*vol_root
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\.\\PhysicalDrive0", "..")?,
            "\\\\.\\PhysicalDrive0"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\.\\PhysicalDrive0", "child")?,
            "\\\\.\\PhysicalDrive0\\child"
        );
        // Ordinary UNC and verbatim UNC roots.
        // Ordinary UNC and verbatim UNC roots.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\", "..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\", "../../..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\", "child")?,
            "\\\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share", "..")?,
            "\\\\srv\\share"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share", "child")?,
            "\\\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv\\share\\a\\b", "../../..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share\\", "..")?,
            "\\\\?\\UNC\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share\\", "child")?,
            "\\\\?\\UNC\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share", "..")?,
            "\\\\?\\UNC\\srv\\share"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\UNC\\srv\\share\\a\\b", "../../..")?,
            "\\\\?\\UNC\\srv\\share\\"
        );
        // Mixed-case verbatim UNC roots fold ASCII `UNC` (matching `std.path.parse_win_prefix`) while preserving prefix casing.
        // Mixed-case verbatim UNC roots fold ASCII `UNC` (matching `std.path.parse_win_prefix`) while preserving prefix casing.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share\\", "..")?,
            "\\\\?\\unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share\\", "..\\..")?,
            "\\\\?\\unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share\\", "..\\..\\child")?,
            "\\\\?\\unc\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share", "..")?,
            "\\\\?\\unc\\srv\\share"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share", "child")?,
            "\\\\?\\unc\\srv\\share\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv\\share", "a\\..\\b")?,
            "\\\\?\\unc\\srv\\share\\b"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\Unc\\srv\\share\\a\\b", "..\\..\\..")?,
            "\\\\?\\Unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\Unc\\srv\\share\\a\\b", "../../..")?,
            "\\\\?\\Unc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\uNc\\srv\\share\\", "../../..")?,
            "\\\\?\\uNc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\uNc\\srv\\share\\", "..\\..\\..")?,
            "\\\\?\\uNc\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unC\\srv\\share\\", "..")?,
            "\\\\?\\unC\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv", "..")?,
            "\\\\?\\unc\\srv"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\srv", "..\\..")?,
            "\\\\?\\unc\\srv"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\", "..")?,
            "\\\\?\\unc\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\unc\\", "child")?,
            "\\\\?\\unc\\child"
        );
        // Verbatim drive, drive-absolute, bare drive-relative, and single leading separator.
        // Verbatim drive, drive-absolute, bare drive-relative, and single leading separator.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:\\", "..")?,
            "\\\\?\\C:\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:\\", "child")?,
            "\\\\?\\C:\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:", "..")?,
            "\\\\?\\C:"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\C:", "child")?,
            "\\\\?\\C:\\child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:\\", "..")?, "C:\\");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:\\", "child")?,
            "C:\\child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:", "..")?, "C:");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:", "child")?,
            "C:child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:", "a/b")?, "C:a\\b");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "..")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "../..")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "child")?,
            "C:relative\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("C:relative", "../child")?,
            "C:child"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("C:a\\b", "..")?, "C:a");
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("\\", "..")?, "\\");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\", "child")?,
            "\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\a\\b", "../../..")?,
            "\\"
        );
        // Forward-slash normalization, repeated `.`/`..`, degenerate short inputs, and embedded NUL in base.
        // Forward-slash normalization, repeated `.`/`..`, degenerate short inputs, and embedded NUL in base.
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8(
                "//?/Volume{11111111-2222-3333-4444-555555555555}/a/b",
                "../.././../x//y/./z/../w"
            )?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\x\\y\\w"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("//srv/share/a", "../../..")?,
            "\\\\srv\\share\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\", "..")?,
            "\\\\?\\"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\?\\", "child")?,
            "\\\\?\\child"
        );
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\.\\", "..")?,
            "\\\\.\\"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("\\\\", "..")?, "\\\\");
        assert_eq!(
            &*rt::sys::fs_tests::win_join_utf8("\\\\srv", "..")?,
            "\\\\srv"
        );
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("", "..")?, "");
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("", "child")?, "child");
        assert_eq!(&*rt::sys::fs_tests::win_join_utf8("", "a/..")?, "");
        let mut nul_base: Vec<u16> = rt::sys::utf8_to_utf16_nul(&vol_root);
        let tail_w: Vec<u16> = rt::sys::utf8_to_utf16_nul("ignored\\sub");
        for &u in &tail_w {
            nul_base.push(u);
        }
        let nul_up: Vec<u16> = rt::sys::win_join_wide_path(&nul_base, "..");
        assert!(nul_up.len() as u64 == vol_root.len() as u64 + 1 && nul_up[vol_root.len()] == 0);
        assert_eq!(&*rt::sys::utf16_to_utf8(&nul_up)?, &*vol_root);
        let nul_child_want: Str =
            Str::lit("\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\child");
        let nul_child: Vec<u16> = rt::sys::win_join_wide_path(&nul_base, "../child");
        assert!(
            nul_child.len() as u64 == nul_child_want.len() as u64 + 1
                && nul_child[nul_child_want.len()] == 0
        );
        assert_eq!(&*rt::sys::utf16_to_utf8(&nul_child)?, &*nul_child_want);
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn win_nt_rel_wide_and_win_join_wide_path_preserve_trailing_directory_suffixes() {
    rt::testing::check(|| {
        for &rel in ["file/", "file\\", "file//", "file/.", "file\\.", "file/./"].iter() {
            let got = rt::sys::win_nt_rel_wide(rel);
            assert!(matches!(&got, Some(v) if rt::sys::utf16_to_utf8(v)? == "file\\"));
            assert_eq!(
                &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", rel)?,
                "C:\\dir\\file\\"
            );
            assert_eq!(
                &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", rel)?,
                "\\\\?\\C:\\dir\\file\\"
            );
        }
        let sub = rt::sys::win_nt_rel_wide("sub/file/.");
        assert!(matches!(&sub, Some(v) if rt::sys::utf16_to_utf8(v)? == "sub\\file\\"));
        let sym = rt::sys::win_nt_rel_wide("sym/");
        assert!(matches!(&sym, Some(v) if rt::sys::utf16_to_utf8(v)? == "sym\\"));
        let dot_leaf = rt::sys::win_nt_rel_wide("file.");
        assert!(matches!(&dot_leaf, Some(v) if rt::sys::utf16_to_utf8(v)? == "file."));
        for &cur in [".", "./", ".\\", "./."].iter() {
            let got = rt::sys::win_nt_rel_wide(cur);
            assert!(matches!(&got, Some(v) if v.is_empty()));
        }
        assert!(rt::sys::win_nt_rel_wide("").is_none());
        // Fallback joins keep a trailing backslash only past the immutable root prefix.
        // Fallback joins keep a trailing backslash only past the immutable root prefix.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", "sub/../file/")?,
            "\\\\?\\C:\\dir\\file\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", "sub/../file/.")?,
            "\\\\?\\C:\\dir\\file\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "/file/")?,
            "C:\\file\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "file.")?,
            "C:\\dir\\file."
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", ".")?,
            "C:\\dir\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "")?,
            "C:\\dir"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:", ".")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:", "./")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:a", "../")?,
            "C:"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:a\\b", "../")?,
            "C:a\\"
        );
        assert_eq!(&*rt::sys::pal_win_paths_tests::join_wide_utf8("", ".")?, "");
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\dir", "/")?,
            "\\\\?\\C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\dir", "D:/abs/file/")?,
            "D:\\abs\\file\\"
        );
        // The 65534-byte UNICODE_STRING cap includes the preserved trailing backslash.
        // The 65534-byte UNICODE_STRING cap includes the preserved trailing backslash.
        let mut edge = Str::new();
        for _ in 0u64..32766 {
            edge.push_str("a");
        }
        let edge_ok = rt::sys::win_nt_rel_wide(&rt::str_concat(&edge, "/"));
        assert!(matches!(&edge_ok, Some(v) if v.len() == 32767));
        edge.push_str("a");
        assert!(rt::sys::win_nt_rel_wide(&edge).is_some());
        edge.push_str("/");
        assert!(rt::sys::win_nt_rel_wide(&edge).is_none());
        Ok(())
    });
}

// std/sys/pal/win/paths_tests.blood
#[test]
#[cfg(test)]
fn win_join_wide_path_anchors_root_relative_paths_to_base_root_while_preserving_unc_verbatim_and_drive_relative()
 {
    rt::testing::check(|| {
        // Verbatim drive, ordinary drive, UNC, verbatim UNC, and volume GUID roots.
        // Verbatim drive, ordinary drive, UNC, verbatim UNC, and volume GUID roots.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work\\sub", "/foo")?,
            "\\\\?\\C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work\\sub", "\\foo")?,
            "\\\\?\\C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work\\sub", "/")?,
            "\\\\?\\C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8(
                "\\\\?\\C:\\work\\sub",
                "/../../a/../b"
            )?,
            "\\\\?\\C:\\b"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\work\\sub", "/foo")?,
            "C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:\\work\\sub", "\\foo\\bar")?,
            "C:\\foo\\bar"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\UNC\\srv\\share\\a\\b", "/foo")?,
            "\\\\?\\UNC\\srv\\share\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\srv\\share\\a\\b", "\\foo")?,
            "\\\\srv\\share\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8(
                "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\a\\b",
                "/foo"
            )?,
            "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\foo"
        );
        // Drive-relative and rootless bases get a root backslash and clamp `..` at it.
        // Drive-relative and rootless bases get a root backslash and clamp `..` at it.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:relative", "/foo")?,
            "C:\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:relative", "/..")?,
            "C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:", "/")?,
            "C:\\"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("rel\\dir", "/foo")?,
            "\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("", "/foo")?,
            "\\foo"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\a\\b", "/foo")?,
            "\\foo"
        );
        // Existing drive-absolute, UNC, verbatim, and drive-relative semantics remain unchanged.
        // Existing drive-absolute, UNC, verbatim, and drive-relative semantics remain unchanged.
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "D:/other")?,
            "D:\\other"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "\\\\srv\\share\\x")?,
            "\\\\srv\\share\\x"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "//srv/share/x")?,
            "\\\\srv\\share\\x"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("\\\\?\\C:\\work", "\\\\?\\E:\\x")?,
            "\\\\?\\E:\\x"
        );
        assert_eq!(
            &*rt::sys::pal_win_paths_tests::join_wide_utf8("C:relative", "child")?,
            "C:relative\\child"
        );
        Ok(())
    });
}
