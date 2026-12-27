//! Translated from `std.tests.bytes_set`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/set_tests.blood
#[test]
#[cfg(test)]
fn const_byteset_builders_select_exact_modes_canonical_equality_and_256_byte_lut_parity() {
    rt::testing::check(|| {
        assert!((*rt::bytes_set_tests::SET_EMPTY).mode() == ByteSetMode::Empty);
        assert!((*rt::bytes_set_tests::SET_SINGLE).mode() == ByteSetMode::Single);
        assert!((*rt::bytes_set_tests::SET_DUAL).mode() == ByteSetMode::Dual);
        assert!((*rt::bytes_set_tests::SET_WIN_PATH_INVALID).mode() == ByteSetMode::NibbleLut);
        assert!((*rt::bytes_set_tests::SET_JSON_ESCAPE).mode() == ByteSetMode::NibbleLut);
        assert!((*rt::bytes_set_tests::SET_HTTP_DELIM).mode() == ByteSetMode::NibbleLut);
        assert!((*rt::bytes_set_tests::SET_ASCII_DIGIT).mode() == ByteSetMode::NibbleLut);
        assert!((*rt::bytes_set_tests::SET_ASCII_ALPHA_NUM).mode() == ByteSetMode::NibbleLut);
        assert!((*rt::bytes_set_tests::SET_ALL).mode() == ByteSetMode::NibbleLut);
        assert!((*rt::bytes_set_tests::SET_COL_PACKED).mode() == ByteSetMode::NibbleLut);
        assert!((*rt::bytes_set_tests::SET_DIAGONAL).mode() == ByteSetMode::Bitmap);
        // Canonical equality independent of input order, duplicates, or builder path.
        // Canonical equality independent of input order, duplicates, or builder path.
        assert!(rt::ByteSet::of(&[]) == (*rt::bytes_set_tests::SET_EMPTY));
        assert!(rt::ByteSet::range(90, 65) == (*rt::bytes_set_tests::SET_EMPTY));
        assert!(rt::ByteSet::of(b"\n\r\n") == (*rt::bytes_set_tests::SET_DUAL));
        assert!(rt::ByteSet::range(b'\n', b'\n') == (*rt::bytes_set_tests::SET_SINGLE));
        assert!(
            rt::ByteSet::union(rt::ByteSet::range(0, 31), rt::ByteSet::of(b"\"\\"))
                == (*rt::bytes_set_tests::SET_JSON_ESCAPE)
        );
        assert!(
            rt::ByteSet::from_bitmap((*rt::bytes_set_tests::SET_WIN_PATH_INVALID).bitmap())
                == (*rt::bytes_set_tests::SET_WIN_PATH_INVALID)
        );
        assert!(rt::bytes_set_tests::zero_alloc_builders());
        // Exact cardinalities across all 256 bytes.
        // Exact cardinalities across all 256 bytes.
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_EMPTY)),
            0
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_SINGLE)),
            1
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_DUAL)),
            2
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_WIN_PATH_INVALID)),
            41
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_JSON_ESCAPE)),
            34
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_ASCII_DIGIT)),
            10
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_ASCII_ALPHA_NUM)),
            62
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_ALL)),
            256
        );
        assert_eq!(
            rt::bytes_set_tests::count_members((*rt::bytes_set_tests::SET_DIAGONAL)),
            16
        );
        // Verify nibble LUT exactness over all 256 bytes for every non-Bitmap set.
        // Verify nibble LUT exactness over all 256 bytes for every non-Bitmap set.
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_EMPTY)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_SINGLE)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_DUAL)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_WIN_PATH_INVALID)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_JSON_ESCAPE)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_HTTP_DELIM)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_ASCII_DIGIT)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_ASCII_ALPHA_NUM)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_ALL)
        ));
        assert!(rt::bytes_set_tests::lut_matches_all_256(
            (*rt::bytes_set_tests::SET_COL_PACKED)
        ));
        // Spot-check Windows invalid path characters and ASCII control boundary.
        // Spot-check Windows invalid path characters and ASCII control boundary.
        for b in 0u64..256 {
            let c: u8 = b as u8;
            let want: bool = c < b' '
                || c == b'<'
                || c == b'>'
                || c == b':'
                || c == b'"'
                || c == b'/'
                || c == b'\\'
                || c == b'|'
                || c == b'?'
                || c == b'*';
            assert!((*rt::bytes_set_tests::SET_WIN_PATH_INVALID).contains(c) == want);
        }
        Ok(())
    });
}

// std/bytes/set_tests.blood
#[test]
#[cfg(test)]
fn all_five_byteset_modes_match_scalar_oracle_across_empty_short_unaligned_and_simd_boundary_slices()
 {
    rt::testing::check(|| {
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_EMPTY),
            b'a',
            b'a',
            SetKind::Empty,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_SINGLE),
            b'a',
            b'\n',
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_DUAL),
            b'a',
            b'\r',
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_DUAL),
            b'a',
            b'\n',
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_WIN_PATH_INVALID),
            b'a',
            b'?',
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_WIN_PATH_INVALID),
            b'Z',
            0x07,
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_JSON_ESCAPE),
            b'x',
            b'"',
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_HTTP_DELIM),
            b'a',
            b':',
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_ASCII_ALPHA_NUM),
            b' ',
            b'7',
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_ALL),
            b'a',
            b'a',
            SetKind::Full,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_COL_PACKED),
            0x05,
            0xf1,
            SetKind::Partial,
        );
        rt::bytes_set_tests::check_set_against_oracle(
            (*rt::bytes_set_tests::SET_DIAGONAL),
            0x12,
            0xee,
            SetKind::Partial,
        );
        Ok(())
    });
}

// std/bytes/set_tests.blood
#[test]
#[cfg(test)]
fn every_byteset_mode_matches_scalar_oracle_across_all_from_offsets_0_256_over_byte_values_0_255() {
    rt::testing::check(|| {
        let mut seq: [u8; 256] = [0u8; 256];
        for i in 0u64..256 {
            seq[i as usize] = i as u8;
        }
        let sets: [ByteSet; 10] = [
            (*rt::bytes_set_tests::SET_EMPTY),
            (*rt::bytes_set_tests::SET_SINGLE),
            (*rt::bytes_set_tests::SET_DUAL),
            (*rt::bytes_set_tests::SET_WIN_PATH_INVALID),
            (*rt::bytes_set_tests::SET_JSON_ESCAPE),
            (*rt::bytes_set_tests::SET_HTTP_DELIM),
            (*rt::bytes_set_tests::SET_ASCII_ALPHA_NUM),
            (*rt::bytes_set_tests::SET_ALL),
            (*rt::bytes_set_tests::SET_COL_PACKED),
            (*rt::bytes_set_tests::SET_DIAGONAL),
        ];
        for si in 0..sets.len() as u64 {
            let set: ByteSet = sets[si as usize];
            // Walk every `from` in 0..=256 across `[0..=255]`, testing every unaligned start offset and tail.
            // Walk every `from` in 0..=256 across `[0..=255]`, testing every unaligned start offset and tail.
            for from in 0u64..257 {
                let (f, fn_, any) = rt::bytes_set_tests::zero_alloc_queries(set, &seq, from);
                assert!(f == rt::bytes_set_tests::oracle_find_first(set, &seq, from));
                assert!(fn_ == rt::bytes_set_tests::oracle_find_first_not(set, &seq, from));
                assert!(any == rt::bytes_set_tests::oracle_contains_any(set, &seq));
            }
        }
        Ok(())
    });
}

// std/bytes/set_tests.blood
#[test]
#[cfg(test)]
fn t_64_kib_buffer_zero_alloc_scans_match_scalar_oracle_across_all_simd_and_fallback_modes() {
    rt::testing::check(|| {
        let n: u64 = 65_536;
        let mut clean: Bytes = vec![0; n as usize];
        // Fill with printable ASCII `'a'` (not in Win invalid, JSON escape, Single `\n`, Dual `\r\n`, Diagonal, ColPacked).
        // Fill with printable ASCII `'a'` (not in Win invalid, JSON escape, Single `\n`, Dual `\r\n`, Diagonal, ColPacked).
        clean.resize(0, 0);
        clean.resize(n as usize, b'a');
        let probes: [u64; 11] = [0, 15, 16, 31, 32, 63, 64, 4095, 32_767, 65_534, 65_535];
        // 1. Clean 64 KiB buffer: no matches across all sets.
        // 1. Clean 64 KiB buffer: no matches across all sets.
        assert!(!(*rt::bytes_set_tests::SET_WIN_PATH_INVALID).contains_any(&clean));
        assert!(!(*rt::bytes_set_tests::SET_JSON_ESCAPE).contains_any(&clean));
        assert!(!(*rt::bytes_set_tests::SET_SINGLE).contains_any(&clean));
        assert!(!(*rt::bytes_set_tests::SET_DUAL).contains_any(&clean));
        assert!(!(*rt::bytes_set_tests::SET_COL_PACKED).contains_any(&clean));
        assert!(!(*rt::bytes_set_tests::SET_DIAGONAL).contains_any(&clean));
        // 2. Plant a single hit at each boundary offset and verify `find_first` + `contains_any`.
        // 2. Plant a single hit at each boundary offset and verify `find_first` + `contains_any`.
        for pi in 0..probes.len() as u64 {
            let pos: u64 = probes[pi as usize];
            let buf = &mut clean[..n as usize];
            // NibbleLut (Windows invalid path)
            // NibbleLut (Windows invalid path)
            buf[pos as usize] = b'|';
            let (f1, _, a1) = rt::bytes_set_tests::zero_alloc_queries(
                (*rt::bytes_set_tests::SET_WIN_PATH_INVALID),
                buf,
                0,
            );
            assert!(f1 == Some(pos) && a1);
            // NibbleLut (Column-packed non-ASCII)
            // NibbleLut (Column-packed non-ASCII)
            buf[pos as usize] = 0xb1;
            let (f2, _, a2) = rt::bytes_set_tests::zero_alloc_queries(
                (*rt::bytes_set_tests::SET_COL_PACKED),
                buf,
                0,
            );
            assert!(f2 == Some(pos) && a2);
            // Bitmap (Diagonal >8 classes)
            // Bitmap (Diagonal >8 classes)
            buf[pos as usize] = 0xcc;
            let (f3, _, a3) = rt::bytes_set_tests::zero_alloc_queries(
                (*rt::bytes_set_tests::SET_DIAGONAL),
                buf,
                0,
            );
            assert!(f3 == Some(pos) && a3);
            // Single
            // Single
            buf[pos as usize] = b'\n';
            let (f4, _, a4) =
                rt::bytes_set_tests::zero_alloc_queries((*rt::bytes_set_tests::SET_SINGLE), buf, 0);
            assert!(f4 == Some(pos) && a4);
            // Dual
            // Dual
            buf[pos as usize] = b'\r';
            let (f5, _, a5) =
                rt::bytes_set_tests::zero_alloc_queries((*rt::bytes_set_tests::SET_DUAL), buf, 0);
            assert!(f5 == Some(pos) && a5);
            buf[pos as usize] = b'a';
        }
        // 3. 64 KiB `find_first_not` check on `SET_ASCII_ALPHA_NUM` (`NibbleLut`), `SET_SINGLE`, `SET_DUAL`, and `SET_ALL`.
        // 3. 64 KiB `find_first_not` check on `SET_ASCII_ALPHA_NUM` (`NibbleLut`), `SET_SINGLE`, `SET_DUAL`, and `SET_ALL`.
        for pi in 0..probes.len() as u64 {
            let pos: u64 = probes[pi as usize];
            let buf = &mut clean[..n as usize];
            buf[pos as usize] = b' ';
            let (_, fn_lut, _) = rt::bytes_set_tests::zero_alloc_queries(
                (*rt::bytes_set_tests::SET_ASCII_ALPHA_NUM),
                buf,
                0,
            );
            assert!(fn_lut == Some(pos));
            let (f_all, fn_all, any_all) =
                rt::bytes_set_tests::zero_alloc_queries((*rt::bytes_set_tests::SET_ALL), buf, pos);
            assert!(f_all == Some(pos) && fn_all == None && any_all);
            buf[pos as usize] = b'a';
        }
        let mut nl_buf: Bytes = Bytes::new();
        nl_buf.resize(n as usize, b'\n');
        for pi in 0..probes.len() as u64 {
            let pos: u64 = probes[pi as usize];
            let s = &mut nl_buf[..n as usize];
            s[pos as usize] = b'!';
            let (_, fn_single, _) =
                rt::bytes_set_tests::zero_alloc_queries((*rt::bytes_set_tests::SET_SINGLE), s, 0);
            let (_, fn_dual, _) =
                rt::bytes_set_tests::zero_alloc_queries((*rt::bytes_set_tests::SET_DUAL), s, 0);
            assert!(fn_single == Some(pos) && fn_dual == Some(pos));
            s[pos as usize] = b'\n';
        }
        Ok(())
    });
}

// std/bytes/set_tests.blood
#[test]
#[cfg(test)]
fn bytes_set_exact_lo_exhaustive_and_sentinels() {
    rt::testing::check(|| {
        let html_arr: [u8; 5] = [34, 38, 39, 60, 62];
        let csv_arr: [u8; 4] = [34, 44, 13, 10];
        let ws_arr: [u8; 4] = [32, 9, 13, 10];
        let nul_arr: [u8; 4] = [0, 0x11, 0x22, 0xFF];
        let dup_lo_arr: [u8; 3] = [0x22, 0x32, 0x43];
        let s_html: ByteSet = rt::ByteSet::of(&html_arr[..5]);
        let s_csv: ByteSet = rt::ByteSet::of(&csv_arr[..4]);
        let s_ws: ByteSet = rt::ByteSet::of(&ws_arr[..4]);
        let s_nul: ByteSet = rt::ByteSet::of(&nul_arr[..4]);
        let s_dup: ByteSet = rt::ByteSet::of(&dup_lo_arr[..3]);
        // Public mode contract unchanged
        // Public mode contract unchanged
        assert!(s_html.mode() == ByteSetMode::NibbleLut);
        assert!(s_ws.mode() == ByteSetMode::NibbleLut);
        assert!(s_dup.mode() == ByteSetMode::NibbleLut);
        // Every offset 0..270 for find_first (128B x 2 + 14B tail; 64/32/16B tails covered with from=30 below)
        // Every offset 0..270 for find_first (128B x 2 + 14B tail; 64/32/16B tails covered with from=30 below)
        let mut b: Bytes = Bytes::new();
        b.resize(270, 120);
        for off in 0u64..270 {
            let s = &mut b[..270];
            s[off as usize] = 60;
            assert!(s_html.find_first(s, 0) == Some(off));
            s[off as usize] = 44;
            assert!(s_csv.find_first(s, 0) == Some(off));
            s[off as usize] = 0;
            // 0x00 must match when in set, and must NOT match when slot 0 holds sentinel (html) or 0x20 (ws)
            // 0x00 must match when in set, and must NOT match when slot 0 holds sentinel (html) or 0x20 (ws)
            assert!(s_nul.find_first(s, 0) == Some(off));
            assert!(s_html.find_first(s, 0) == None);
            assert!(s_ws.find_first(s, 0) == None);
            s[off as usize] = 0x32;
            assert!(s_dup.find_first(s, 0) == Some(off));
            s[off as usize] = 120;
        }
        // Every offset 0..270 for find_first_not on whitespace (catches m1/m2/m3 merge bugs)
        // Every offset 0..270 for find_first_not on whitespace (catches m1/m2/m3 merge bugs)
        let mut wb: Bytes = Bytes::new();
        wb.resize(270, 32);
        for off in 0u64..270 {
            let s = &mut wb[..270];
            s[off as usize] = 0;
            assert!(s_ws.find_first_not(s, 0) == Some(off));
            s[off as usize] = 65;
            assert!(s_ws.find_first_not(s, 0) == Some(off));
            s[off as usize] = 32;
        }
        // Two simultaneous hits across SIMD lane boundaries: must always return the FIRST offset
        // Two simultaneous hits across SIMD lane boundaries: must always return the FIRST offset
        for off in 0u64..230 {
            let s = &mut b[..270];
            s[off as usize] = 34;
            s[(off + 33) as usize] = 62;
            assert!(s_html.find_first(s, 0) == Some(off));
            s[off as usize] = 120;
            s[(off + 33) as usize] = 120;
            let sw = &mut wb[..270];
            sw[off as usize] = 65;
            sw[(off + 33) as usize] = 66;
            assert!(s_ws.find_first_not(sw, 0) == Some(off));
            sw[off as usize] = 32;
            sw[(off + 33) as usize] = 32;
        }
        // Every offset 0..270 on SET_DIAGONAL (16 distinct low nibbles, mode == Bitmap)
        // Every offset 0..270 on SET_DIAGONAL (16 distinct low nibbles, mode == Bitmap)
        for off in 0u64..270 {
            let s = &mut b[..270];
            s[off as usize] = 0xAA;
            assert!((*rt::bytes_set_tests::SET_DIAGONAL).find_first(s, 0) == Some(off));
            s[off as usize] = 120;
        }
        // Remainder-tail coverage: from = 30 leaves 240 = 128 + 64 + 32 + 16, with a competing hit at 29
        // Remainder-tail coverage: from = 30 leaves 240 = 128 + 64 + 32 + 16, with a competing hit at 29
        let s_rem = &mut b[..270];
        s_rem[29] = 60;
        assert!(s_html.find_first(s_rem, 270) == None);
        for off in 30u64..270 {
            s_rem[off as usize] = 60;
            assert!(s_html.find_first(s_rem, 30) == Some(off));
            s_rem[off as usize] = 120;
        }
        s_rem[29] = 120;
        let sw_rem = &mut wb[..270];
        sw_rem[29] = 65;
        assert!(s_ws.find_first_not(sw_rem, 270) == None);
        for off in 30u64..270 {
            sw_rem[off as usize] = 65;
            assert!(s_ws.find_first_not(sw_rem, 30) == Some(off));
            sw_rem[off as usize] = 32;
        }
        sw_rem[29] = 32;
        // Empty slot-0 sentinel collision checks: 0x01 and 0x10..0xF0 must NOT match s_html or s_csv
        // Empty slot-0 sentinel collision checks: 0x01 and 0x10..0xF0 must NOT match s_html or s_csv
        let s_sent = &mut b[..270];
        s_sent[64] = 0x01;
        assert!(s_html.find_first(s_sent, 0) == None);
        assert!(s_csv.find_first(s_sent, 0) == None);
        for hi in 1u64..16 {
            s_sent[64] = (hi * 16) as u8;
            assert!(s_html.find_first(s_sent, 0) == None);
            assert!(s_csv.find_first(s_sent, 0) == None);
        }
        s_sent[64] = 120;
        // find_first_not with 0x00 in-set and 0x01 out-of-set
        // find_first_not with 0x00 in-set and 0x01 out-of-set
        let mut nb: Bytes = Bytes::new();
        nb.resize(270, 0);
        let sn = &mut nb[..270];
        sn[29] = 0x01;
        sn[195] = 0x01;
        assert!(s_nul.find_first_not(sn, 0) == Some(29));
        assert!(s_nul.find_first_not(sn, 30) == Some(195));
        // 17-member Bitmap fixture (SET_DIAGONAL | {0x01}) so find_first_bitmap / find_first_not_bitmap stay covered
        // 17-member Bitmap fixture (SET_DIAGONAL | {0x01}) so find_first_bitmap / find_first_not_bitmap stay covered
        let diag17_arr: [u8; 17] = [
            0x00, 0x01, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc,
            0xdd, 0xee, 0xff,
        ];
        let s_bm: ByteSet = rt::ByteSet::of(&diag17_arr[..17]);
        assert!(s_bm.mode() == ByteSetMode::Bitmap);
        for off in 0u64..270 {
            let s = &mut b[..270];
            s[off as usize] = 0x01;
            assert!(s_bm.find_first(s, 0) == Some(off));
            s[off as usize] = 120;
        }
        let mut bm_in: Bytes = Bytes::new();
        bm_in.resize(270, 0x01);
        let sbi = &mut bm_in[..270];
        sbi[140] = 0x02;
        assert!(s_bm.find_first_not(sbi, 0) == Some(140));
        assert!(s_bm.find_first_not(sbi, 141) == None);
        Ok(())
    });
}

// std/bytes/set_tests.blood
#[test]
#[cfg(test)]
fn byteset_find_first_and_find_first_not_across_all_modes_on_0_18_byte_inputs() {
    rt::testing::check(|| {
        let diag17: [u8; 17] = [
            0x01, 0x12, 0x23, 0x34, 0x45, 0x56, 0x67, 0x78, 0x89, 0x9a, 0xab, 0xbc, 0xcd, 0xde,
            0xef, 0xf0, 0x11,
        ];
        let sets: [ByteSet; 5] = [
            rt::ByteSet::new(),
            rt::ByteSet::of(b","),
            rt::ByteSet::of(b",;"),
            rt::ByteSet::of(b",\"\\<>&\n\r"),
            rt::ByteSet::of(&diag17[..17]),
        ];
        let hits: [u8; 5] = [0, b',', b';', b'&', 0x01];
        for si in 0u64..5 {
            let bs = sets[si as usize];
            let hb = hits[si as usize];
            for len in 0u64..19 {
                let mut buf: Bytes = Bytes::new();
                buf.resize(len as usize, b'y');
                assert!(bs.find_first(&buf, 0) == None);
                assert!(bs.find_first_not(&buf, 0) == (if len == 0 { None } else { Some(0) }));
                if si > 0 {
                    for pos in 0u64..len {
                        let sl = &mut buf[..len as usize];
                        sl[pos as usize] = hb;
                        assert!(bs.find_first(sl, 0) == Some(pos));
                        assert!(bs.find_first(sl, pos) == Some(pos));
                        assert!(bs.find_first(sl, pos + 1) == None);
                        sl[pos as usize] = b'y';
                    }
                    let mut all_hit: Bytes = Bytes::new();
                    all_hit.resize(len as usize, hb);
                    assert!(bs.find_first_not(&all_hit, 0) == None);
                    if len > 0 {
                        let sl = &mut all_hit[..len as usize];
                        sl[(len - 1) as usize] = b'y';
                        assert!(bs.find_first_not(sl, 0) == Some(len - 1));
                    }
                }
            }
        }
        Ok(())
    });
}
