//! Translated from `std.tests.text_ops`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/ops_tests.blood
#[test]
#[cfg(test)]
fn push_hex_u64_preserves_pre_reserved_heap_capacity_across_empty_and_cleared_buffers() {
    rt::testing::check(|| {
        let mut buf: Str = Str::with_capacity(64);
        let cap_before: u64 = rt::str_cap(&buf);
        assert!(cap_before >= 64);
        let allocs_before: u64 = heap_allocs();
        rt::text::push_hex_u64(&mut buf, 0x0123_4567_89ab_cdef, 16);
        assert!(buf == "0123456789abcdef" && rt::str_cap(&buf) == cap_before);
        buf.clear();
        rt::text::push_hex_u64(&mut buf, 0x1f, 4);
        assert!(buf == "001f" && rt::str_cap(&buf) == cap_before);
        buf.clear();
        rt::text::push_hex_u64(&mut buf, 0x1f, 20);
        assert!(buf == "0000000000000000001f" && rt::str_cap(&buf) == cap_before);
        buf.clear();
        buf.push_str("0x");
        rt::text::push_hex_u64(&mut buf, 0xabc, 0);
        assert!(buf == "0xabc" && rt::str_cap(&buf) == cap_before);
        assert_eq!(heap_allocs(), allocs_before);
        // Empty inline/static destinations still avoid heap allocations for <= 16 digits.
        // Empty inline/static destinations still avoid heap allocations for <= 16 digits.
        let mut empty16: Str = Str::new();
        let mut empty4: Str = Str::new();
        let h0: u64 = heap_allocs();
        rt::text::push_hex_u64(&mut empty16, 0xfedc_ba98_7654_3210, 16);
        rt::text::push_hex_u64(&mut empty4, 0x7, 4);
        assert!(empty16 == "fedcba9876543210" && empty4 == "0007" && heap_allocs() == h0);
        Ok(())
    });
}

// std/text/ops_tests.blood
#[test]
#[cfg(test)]
fn push_row_pads_boundaries_across_64_byte_chunks_multibyte_scalars_and_missing_widths() {
    rt::testing::check(|| {
        let mut r: Str = Str::new();
        rt::text::push_row(&mut r, &vec![Str::lit("é"), Str::lit("b")], &vec![63]);
        assert_eq!(r.len() as u64, 2 + 64 + 1 + 1);
        let mut r2: Str = Str::new();
        rt::text::push_row(
            &mut r2,
            &vec![Str::lit("abcd"), Str::lit("x"), Str::lit("z")],
            &vec![2],
        );
        assert_eq!(&*r2, "abcd  x  z\n");
        let mut r3: Str = Str::new();
        rt::text::push_row(&mut r3, &vec![Str::lit("a"), Str::lit("b")], &vec![65]);
        assert_eq!(r3.len() as u64, 1 + 66 + 1 + 1);
        Ok(())
    });
}

// std/text/ops_tests.blood
#[test]
#[cfg(test)]
fn split_splitn_replace_and_lines_handle_empty_and_overlapping_pathological_inputs() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::replace("aaa", "aa", "b"), "ba");
        assert_eq!(&*rt::text::replace("aaa", "", "x"), "aaa");
        assert_eq!(&*rt::text::replace("", "a", "b"), "");
        assert_eq!(&*rt::text::replace("abab", "ab", ""), "");
        assert_eq!(&*rt::text::repeat("a", 0), "");
        assert_eq!(&*rt::text::repeat("", 1000), "");
        let s0: Vec<Str> = rt::text::splitn("a,b,c", ",", 0);
        assert_eq!(s0.len() as u64, 0);
        let s1: Vec<Str> = rt::text::splitn("a,b,c", ",", 1);
        assert!(s1.len() == 1 && s1[0] == "a,b,c");
        let se: Vec<Str> = rt::text::split("a,,b,", ",");
        assert!(se.len() == 4 && se[0] == "a" && se[1] == "" && se[2] == "b" && se[3] == "");
        let sempty: Vec<Str> = rt::text::split("", "");
        assert!(sempty.len() == 1 && sempty[0] == "");
        let ls: Vec<Str> = rt::text::lines("a\r\nb\r\nc\r");
        assert!(ls.len() == 3 && ls[0] == "a" && ls[1] == "b" && ls[2] == "c");
        assert_eq!(rt::text::lines("").len() as u64, 0);
        Ok(())
    });
}

// std/text/ops_tests.blood
#[test]
#[cfg(test)]
fn push_hex_u64_upper_fmt_hex_u64_and_fmt_hex_u64_upper_cover_edges_with_zero_temp_allocs() {
    rt::testing::check(|| {
        let mut buf: Str = Str::with_capacity(64);
        let cap_before: u64 = rt::str_cap(&buf);
        let a0: u64 = heap_allocs();
        rt::text::push_hex_u64_upper(&mut buf, 0, 0);
        assert_eq!(&*buf, "0");
        buf.clear();
        rt::text::push_hex_u64_upper(&mut buf, 0, 4);
        assert_eq!(&*buf, "0000");
        buf.clear();
        rt::text::push_hex_u64_upper(&mut buf, 0x0123_4567_89ab_cdef, 16);
        assert_eq!(&*buf, "0123456789ABCDEF");
        buf.clear();
        rt::text::push_hex_u64_upper(&mut buf, u64::MAX, 0);
        assert_eq!(&*buf, "FFFFFFFFFFFFFFFF");
        buf.clear();
        rt::text::push_hex_u64_upper(&mut buf, 0x1f, 20);
        assert_eq!(&*buf, "0000000000000000001F");
        buf.clear();
        buf.push_str("0x");
        rt::text::push_hex_u64_upper(&mut buf, 0xabc, 2);
        assert!(buf == "0xABC" && rt::str_cap(&buf) == cap_before);
        assert_eq!(heap_allocs(), a0);
        let h0: u64 = heap_allocs();
        let e_lo: Str = rt::text::fmt_hex_u64(31, 4);
        let e_hi: Str = rt::text::fmt_hex_u64_upper(31, 4);
        let z_lo: Str = rt::text::fmt_hex_u64(0, 0);
        let z_hi: Str = rt::text::fmt_hex_u64_upper(0, 0);
        let m_lo: Str = rt::text::fmt_hex_u64(u64::MAX, 0);
        let m_hi: Str = rt::text::fmt_hex_u64_upper(u64::MAX, 0);
        let m_all: Str = rt::text::fmt_hex_u64_upper(0xfedc_ba98_7654_3210, 0);
        assert!(e_lo == "001f" && e_hi == "001F" && z_lo == "0" && z_hi == "0");
        assert!(m_lo == "ffffffffffffffff" && m_hi == "FFFFFFFFFFFFFFFF");
        assert!(m_all == "FEDCBA9876543210" && heap_allocs() == h0);
        assert_eq!(&*rt::text::fmt_hex_u64(1, 20), "00000000000000000001");
        assert_eq!(
            &*rt::text::fmt_hex_u64_upper(0xabc, 20),
            "00000000000000000ABC"
        );
        Ok(())
    });
}

// std/text/ops_tests.blood
#[test]
#[cfg(test)]
fn push_row_traps_integer_overflow_before_padding_when_column_width_plus_2_overflows() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut out: Str = Str::new();
            rt::text::push_row(&mut out, &vec![Str::new(), Str::lit("b")], &vec![u64::MAX]);
        });
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut out: Str = Str::new();
            rt::text::push_row(
                &mut out,
                &vec![Str::new(), Str::lit("b")],
                &vec![u64::MAX - 1],
            );
        });
        rt::testing::expect_trap_msg("integer_overflow", || {
            let mut out: Str = Str::new();
            rt::text::push_row(
                &mut out,
                &vec![Str::lit("a"), Str::lit("b")],
                &vec![u64::MAX],
            );
        });
        Ok(())
    });
}

// std/text/ops_tests.blood
#[test]
#[cfg(test)]
fn text_lines_views_and_split_views_64_byte_simd_boundaries_seam_crlf_and_comma_sep() {
    rt::testing::check(|| {
        // Exact 64-byte input: 62*'a' + "\r\n" (\r at 62, \n at 63).
        // Exact 64-byte input: 62*'a' + "\r\n" (\r at 62, \n at 63).
        let mut b64 = Bytes::with_capacity(64);
        for _ in 0u64..62 {
            rt::push_byte(&mut b64, b'a');
        }
        rt::push_bytes(&mut b64, "\r\n".as_bytes());
        let s64: Str = rt::bytes::bytes_::to_str_ascii(&b64).unwrap_or_default();
        assert_eq!(s64.len() as u64, 64);
        let lv64 = rt::text::lines_views(&s64);
        assert!(lv64.len() == 1 && lv64[0].len() == 62);
        let sv64 = rt::text::split_views(&s64, Str::lit("\n"));
        assert!(sv64.len() == 2 && sv64[0].len() == 63 && sv64[1].is_empty());
        // Exact 65-byte input: 63*'a' + "\r\n" (\r at 63 inside SIMD chunk, \n at 64 in scalar tail).
        // Exact 65-byte input: 63*'a' + "\r\n" (\r at 63 inside SIMD chunk, \n at 64 in scalar tail).
        let mut b65 = Bytes::with_capacity(65);
        for _ in 0u64..63 {
            rt::push_byte(&mut b65, b'a');
        }
        rt::push_bytes(&mut b65, "\r\n".as_bytes());
        let s65: Str = rt::bytes::bytes_::to_str_ascii(&b65).unwrap_or_default();
        assert_eq!(s65.len() as u64, 65);
        let lv65 = rt::text::lines_views(&s65);
        assert!(lv65.len() == 1 && lv65[0].len() == 63);
        let sv65 = rt::text::split_views(&s65, Str::lit("\n"));
        assert!(sv65.len() == 2 && sv65[0].len() == 64 && sv65[1].is_empty());
        // 139-byte input (>= 128, two full SIMD chunks) with CRLF straddling the 64-byte seam (\r at 63, \n at 64)
        // plus an empty CRLF line and a lone CR at EOF.
        // 139-byte input (>= 128, two full SIMD chunks) with CRLF straddling the 64-byte seam (\r at 63, \n at 64)
        // plus an empty CRLF line and a lone CR at EOF.
        let mut b140 = Bytes::with_capacity(139);
        for _ in 0u64..63 {
            rt::push_byte(&mut b140, b'b');
        }
        rt::push_bytes(&mut b140, "\r\n\r\n".as_bytes());
        for _ in 0u64..70 {
            rt::push_byte(&mut b140, b'c');
        }
        rt::push_bytes(&mut b140, "z\r".as_bytes());
        let s140: Str = rt::bytes::bytes_::to_str_ascii(&b140).unwrap_or_default();
        assert_eq!(s140.len() as u64, 139);
        let lv140 = rt::text::lines_views(&s140);
        assert!(
            lv140.len() == 3 && lv140[0].len() == 63 && lv140[1].is_empty() && lv140[2].len() == 71
        );
        // Single-byte non-newline separator (',') across >= 128 bytes with hits at 0, 63, 64, and tail.
        // Single-byte non-newline separator (',') across >= 128 bytes with hits at 0, 63, 64, and tail.
        let mut bcsv = Bytes::with_capacity(140);
        rt::push_byte(&mut bcsv, b',');
        for _ in 0u64..62 {
            rt::push_byte(&mut bcsv, b'k');
        }
        rt::push_bytes(&mut bcsv, ",,".as_bytes());
        for _ in 0u64..70 {
            rt::push_byte(&mut bcsv, b'v');
        }
        rt::push_bytes(&mut bcsv, ",end".as_bytes());
        let scsv: Str = rt::bytes::bytes_::to_str_ascii(&bcsv).unwrap_or_default();
        let svcsv = rt::text::split_views(&scsv, Str::lit(","));
        assert!(
            svcsv.len() == 5
                && svcsv[0].is_empty()
                && svcsv[1].len() == 62
                && svcsv[2].is_empty()
                && svcsv[3].len() == 70
                && svcsv[4] == "end"
        );
        // Empty, CR-only, consecutive LF, and consecutive separator edges.
        // Empty, CR-only, consecutive LF, and consecutive separator edges.
        assert_eq!(rt::text::split_views("", Str::lit(",")).len() as u64, 1);
        assert_eq!(rt::text::split_views(",,", Str::lit(",")).len() as u64, 3);
        assert_eq!(rt::text::lines_views("").len() as u64, 0);
        assert!(
            rt::text::lines_views("\r").len() == 1 && rt::text::lines_views("\r")[0].is_empty()
        );
        assert_eq!(rt::text::lines_views("\n\n").len() as u64, 2);
        // >= 256-byte line with no newline and with trailing CRLF (exercises count_byte pre-reserve & non-rescan tail).
        // >= 256-byte line with no newline and with trailing CRLF (exercises count_byte pre-reserve & non-rescan tail).
        let mut b300 = Bytes::with_capacity(302);
        for _ in 0u64..300 {
            rt::push_byte(&mut b300, b'x');
        }
        let s300: Str = rt::bytes::bytes_::to_str_ascii(&b300).unwrap_or_default();
        assert!(
            rt::text::lines_views(&s300).len() == 1 && rt::text::lines_views(&s300)[0].len() == 300
        );
        assert_eq!(rt::text::split_views(&s300, Str::lit(",")).len() as u64, 1);
        rt::push_bytes(&mut b300, "\r\n".as_bytes());
        let s302: Str = rt::bytes::bytes_::to_str_ascii(&b300).unwrap_or_default();
        assert!(
            rt::text::lines_views(&s302).len() == 1 && rt::text::lines_views(&s302)[0].len() == 300
        );
        // Multi-byte UTF-8 line spanning > 64 bytes.
        // Multi-byte UTF-8 line spanning > 64 bytes.
        let u = "東京-日本語-0123456789-東京-日本語-0123456789-東京-日本語-0123456789\r\n東京\n";
        let lvu = rt::text::lines_views(u);
        assert!(lvu.len() == 2 && lvu[1] == "東京");
        Ok(())
    });
}
