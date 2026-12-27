//! Translated from `std.tests.text_fmt`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn fmt_quoted_stays_pure_const_evaluable_and_matches_push_quoted_across_long_inputs() {
    rt::testing::check(|| {
        assert_eq!(
            &*(*rt::text_fmt_tests::FMT_QUOTED_SHORT_CONST),
            "\"123456789012345678901\""
        );
        assert_eq!(
            &*(*rt::text_fmt_tests::FMT_QUOTED_LONG_CONST),
            "\"1234567890123456789012\""
        );
        assert_eq!(
            &*(*rt::text_fmt_tests::FMT_QUOTED_ESCAPED_CONST),
            "\"plain_café_0123456789_\\\"\\\\\\n\\r\\t\\0\\x01\\x1f\\x7f_😀\""
        );
        assert_eq!(
            &*rt::text_fmt_tests::fmt_quoted_inline_budget("123456789012345678901"),
            &*(*rt::text_fmt_tests::FMT_QUOTED_SHORT_CONST)
        );
        let long22 = "1234567890123456789012";
        assert_eq!(
            &*rt::text_fmt_tests::fmt_quoted_single_alloc_budget(long22),
            &*(*rt::text_fmt_tests::FMT_QUOTED_LONG_CONST)
        );
        let long55 = rt::text::repeat("a", 55);
        assert_eq!(
            &*rt::text_fmt_tests::fmt_quoted_single_alloc_budget(&long55),
            &*rt::text(&[&"\"", &long55, &"\""])
        );
        // Leading, consecutive, and trailing escapes across the 22-byte boundary (grows past n + 2).
        // Leading, consecutive, and trailing escapes across the 22-byte boundary (grows past n + 2).
        let edge = "\"\u{0}1234567890123456789\n";
        let mut want_edge: Str = Str::new();
        rt::text::push_quoted(&mut want_edge, edge);
        assert_eq!(&*rt::text::fmt_quoted(edge), &*want_edge);
        // All 128 ASCII bytes in one string exercise the pre-sized `Bytes` path end to end.
        // All 128 ASCII bytes in one string exercise the pre-sized `Bytes` path end to end.
        let mut all_ascii: Str = Str::new();
        for b in 0u64..128 {
            rt::text::push_byte(&mut all_ascii, b as u8);
        }
        let mut want_ascii: Str = Str::new();
        rt::text::push_quoted(&mut want_ascii, &all_ascii);
        assert_eq!(&*rt::text::fmt_quoted(&all_ascii), &*want_ascii);
        Ok(())
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn fmt_quoted_keeps_23_bytes_inline_and_reserves_room_for_the_closing_quote() {
    rt::testing::check(|| {
        let before = heap_allocs();
        let short = rt::text::fmt_quoted("123456789012345678901");
        assert_eq!(heap_allocs(), before);
        assert_eq!(&*short, "\"123456789012345678901\"");
        // With only the opening quote, the input exactly fills the 56-byte class.
        // With only the opening quote, the input exactly fills the 56-byte class.
        let input = rt::text::repeat("a", 55);
        let start = heap_allocs();
        let long = rt::text::fmt_quoted(&input);
        assert_eq!(heap_allocs(), start + 1);
        assert_eq!(&*long, &*rt::text(&[&"\"", &input, &"\""]));
        Ok(())
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn push_quoted_and_fmt_quoted_match_across_empty_short_utf_8_and_all_escape_inputs() {
    rt::testing::check(|| {
        assert_eq!(
            &*(*rt::text_fmt_tests::FMT_QUOTED_SHORT_ESCAPED_CONST),
            "\"a\\\"\\\\\\n\\0\\x1f\\x7fé\""
        );
        rt::text_fmt_tests::assert_quoted_parity("");
        rt::text_fmt_tests::assert_quoted_parity("abc");
        rt::text_fmt_tests::assert_quoted_parity("123456789012345678901");
        rt::text_fmt_tests::assert_quoted_parity("1234567890123456789012");
        rt::text_fmt_tests::assert_quoted_parity("\"\\\n\r\t\u{0}\u{1}\u{1f}\u{7f}\"");
        rt::text_fmt_tests::assert_quoted_parity("café € 😀 plain_0123456789_0123456789");
        rt::text_fmt_tests::assert_quoted_parity(
            "plain_café_0123456789_\"\\\n\r\t\u{0}\u{1}\u{1f}\u{7f}_😀",
        );
        rt::text_fmt_tests::assert_quoted_parity(&rt::text::repeat("\u{1}", 24));
        Ok(())
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn write_decimal_write_i64_push_u64_and_push_i64_keep_exact_digits_at_every_boundary_and_short_buffer()
 {
    rt::testing::check(|| {
        let vals: [u64; 18] = [
            0,
            1,
            9,
            10,
            11,
            99,
            100,
            999,
            1000,
            99999999,
            100000000,
            1234567890123456,
            9999999999999999,
            10000000000000000,
            99999999999999999,
            100000000000000000,
            1000000000000000000,
            18446744073709551615,
        ];
        let mut c0: Str = Str::new();
        rt::text::push_u64(&mut c0, 0);
        assert_eq!(&*c0, "0");
        let mut c1: Str = Str::new();
        rt::text::push_u64(&mut c1, 1);
        assert_eq!(&*c1, "1");
        let mut c9: Str = Str::new();
        rt::text::push_u64(&mut c9, 9);
        assert_eq!(&*c9, "9");
        let mut c10: Str = Str::new();
        rt::text::push_u64(&mut c10, 10);
        assert_eq!(&*c10, "10");
        let mut c99: Str = Str::new();
        rt::text::push_u64(&mut c99, 99);
        assert_eq!(&*c99, "99");
        let mut c100: Str = Str::new();
        rt::text::push_u64(&mut c100, 100);
        assert_eq!(&*c100, "100");
        let mut cbig: Str = Str::new();
        rt::text::push_u64(&mut cbig, 10000000000000000);
        assert_eq!(&*cbig, "10000000000000000");
        let mut c17: Str = Str::new();
        rt::text::push_u64(&mut c17, 99999999999999999);
        assert_eq!(&*c17, "99999999999999999");
        let mut c18: Str = Str::new();
        rt::text::push_u64(&mut c18, 100000000000000000);
        assert_eq!(&*c18, "100000000000000000");
        let mut cmax: Str = Str::new();
        rt::text::push_u64(&mut cmax, 18446744073709551615);
        assert_eq!(&*cmax, "18446744073709551615");
        {
            for i in 0..18u64 {
                let x: u64 = vals[i as usize];
                let mut want: Str = Str::new();
                rt::text::push_u64(&mut want, x);
                let dlen: u64 = rt::text::decimal_len(x);
                assert_eq!(dlen, want.len() as u64);
                let mut pref: Str = Str::lit("v=");
                rt::text::push_u64(&mut pref, x);
                assert_eq!(&*pref, &*rt::str_concat("v=", &want));
                let at: u64 = 2;
                for cap_off in 0u64..(dlen + 6) {
                    let cap: u64 = at + cap_off;
                    let buf = &mut rt::filled::<u8>(170, cap)[..];
                    let end: u64 = rt::text::write_decimal(buf, at, x);
                    assert_eq!(end, at + dlen);
                    for j in 0..at {
                        assert_eq!(buf[j as usize], 170);
                    }
                    let avail: u64 = if cap_off < dlen { cap_off } else { dlen };
                    for j in 0..avail {
                        assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
                    }
                    for j in (at + avail)..cap {
                        assert_eq!(buf[j as usize], 170);
                    }
                }
            }
            let ivals: [i64; 7] = [
                0,
                1,
                0 - 1,
                9223372036854775807,
                0 - 9223372036854775807 - 1,
                0 - 1234567890123456,
                10000000000000000,
            ];
            for i in 0..7u64 {
                let v: i64 = ivals[i as usize];
                let mut want: Str = Str::new();
                rt::text::push_i64(&mut want, v);
                let mut s: Str = Str::lit("k=");
                rt::text::push_i64(&mut s, v);
                assert_eq!(&*s, &*rt::str_concat("k=", &want));
                let at: u64 = 1;
                for cap_off in 0u64..(want.len() as u64 + 4) {
                    let cap: u64 = at + cap_off;
                    let buf = &mut rt::filled::<u8>(170, cap)[..];
                    let end: u64 = rt::text::write_i64(buf, at, v);
                    assert_eq!(end, at + want.len() as u64);
                    assert_eq!(buf[0], 170);
                    let avail: u64 = if cap_off < want.len() as u64 {
                        cap_off
                    } else {
                        want.len() as u64
                    };
                    for j in 0..avail {
                        assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
                    }
                    for j in (at + avail)..cap {
                        assert_eq!(buf[j as usize], 170);
                    }
                }
            }
            let mut imin: Str = Str::new();
            rt::text::push_i64(&mut imin, 0 - 9223372036854775807 - 1);
            assert_eq!(&*imin, "-9223372036854775808");
            let mut imax: Str = Str::new();
            rt::text::push_i64(&mut imax, 9223372036854775807);
            assert_eq!(&*imax, "9223372036854775807");
            // Offset past the end of a short slice: logical end, zero writes.
            // Offset past the end of a short slice: logical end, zero writes.
            let tiny = &mut rt::filled::<u8>(170, 2)[..];
            assert_eq!(rt::text::write_decimal(tiny, 5, 1234567890123456), 21);
            assert!(tiny[0] == 170 && tiny[1] == 170);
            assert_eq!(rt::text::write_i64(tiny, 5, 0 - 1234567890123456), 22);
            assert!(tiny[0] == 170 && tiny[1] == 170);
            // A truncated negative write emits the sign and the leading digits.
            // A truncated negative write emits the sign and the leading digits.
            let neg_short = &mut rt::filled::<u8>(170, 2)[..];
            assert_eq!(rt::text::write_i64(neg_short, 0, 0 - 1234567890123456), 17);
            assert!(neg_short[0] == 45 && neg_short[1] == 49);
            Ok(())
        }
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn write_decimal_emits_independent_expected_digits_for_5_16_digits_in_exact_sized_buffers() {
    rt::testing::check(|| {
        let vals: [u64; 12] = [
            12345,
            123456,
            1234567,
            100000000,
            1234567890,
            12345678901,
            123456789012,
            1234567890123,
            12345678901234,
            123456789012345,
            1234567890123456,
            9999999999999999,
        ];
        let wants: [Str; 12] = [
            Str::lit("12345"),
            Str::lit("123456"),
            Str::lit("1234567"),
            Str::lit("100000000"),
            Str::lit("1234567890"),
            Str::lit("12345678901"),
            Str::lit("123456789012"),
            Str::lit("1234567890123"),
            Str::lit("12345678901234"),
            Str::lit("123456789012345"),
            Str::lit("1234567890123456"),
            Str::lit("9999999999999999"),
        ];
        {
            for i in 0..12u64 {
                let x: u64 = vals[i as usize];
                let want = &wants[i as usize];
                let dlen: u64 = rt::text::decimal_len(x);
                assert_eq!(dlen, want.len() as u64);
                let mut pushed: Str = Str::new();
                rt::text::push_u64(&mut pushed, x);
                assert_eq!(&*pushed, AsRef::<str>::as_ref(&want));
                for at in 0u64..3 {
                    let buf = &mut rt::filled::<u8>(170, at + dlen)[..];
                    let end: u64 = rt::text::write_decimal(buf, at, x);
                    assert_eq!(end, at + dlen);
                    for j in 0..at {
                        assert_eq!(buf[j as usize], 170);
                    }
                    for j in 0..dlen {
                        assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
                    }
                }
            }
            // Exact-sized 9-byte stack buffer, read back directly as bytes and as a string.
            // Exact-sized 9-byte stack buffer, read back directly as bytes and as a string.
            let mut exact: [u8; 9] = [170, 170, 170, 170, 170, 170, 170, 170, 170];
            assert_eq!(rt::text::write_decimal(&mut exact, 0, 100000000), 9);
            assert_eq!(exact[0], 49);
            assert_eq!(exact[1], 48);
            assert_eq!(exact[2], 48);
            assert_eq!(exact[3], 48);
            assert_eq!(exact[4], 48);
            assert_eq!(exact[5], 48);
            assert_eq!(exact[6], 48);
            assert_eq!(exact[7], 48);
            assert_eq!(exact[8], 48);
            let s_exact: Str =
                bytes_to_str(&exact[..9]).unwrap_or_else(|_| Str::lit("unexpected-non-utf8"));
            assert_eq!(&*s_exact, "100000000");
            assert_eq!(s_exact.len() as u64, 9);
            // Exact-sized 9-byte write at offset 1: leading sentinel stays untouched.
            // Exact-sized 9-byte write at offset 1: leading sentinel stays untouched.
            let tail = &mut rt::filled::<u8>(170, 10)[..];
            assert_eq!(rt::text::write_decimal(tail, 1, 100000000), 10);
            assert_eq!(tail[0], 170);
            assert_eq!(tail[1], 49);
            assert_eq!(tail[2], 48);
            assert_eq!(tail[3], 48);
            assert_eq!(tail[4], 48);
            assert_eq!(tail[5], 48);
            assert_eq!(tail[6], 48);
            assert_eq!(tail[7], 48);
            assert_eq!(tail[8], 48);
            assert_eq!(tail[9], 48);
            Ok(())
        }
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn write_decimal_preserves_non_zero_sentinels_at_rem_19_and_20_across_1_20_digit_values_b1940() {
    rt::testing::check(|| {
        let vals: [u64; 19] = [
            7,
            42,
            123,
            1234,
            12345,
            123456,
            1234567,
            12345678,
            123456789,
            1234567890,
            12345678901,
            123456789012,
            1234567890123,
            12345678901234,
            123456789012345,
            1234567890123456,
            12345678901234567,
            123456789012345678,
            1234567890123456789,
        ];
        let wants: [Str; 19] = [
            Str::lit("7"),
            Str::lit("42"),
            Str::lit("123"),
            Str::lit("1234"),
            Str::lit("12345"),
            Str::lit("123456"),
            Str::lit("1234567"),
            Str::lit("12345678"),
            Str::lit("123456789"),
            Str::lit("1234567890"),
            Str::lit("12345678901"),
            Str::lit("123456789012"),
            Str::lit("1234567890123"),
            Str::lit("12345678901234"),
            Str::lit("123456789012345"),
            Str::lit("1234567890123456"),
            Str::lit("12345678901234567"),
            Str::lit("123456789012345678"),
            Str::lit("1234567890123456789"),
        ];
        {
            for rem in 19u64..21 {
                for at in 0u64..3 {
                    for i in 0u64..19 {
                        let want = &wants[i as usize];
                        let dlen: u64 = want.len() as u64;
                        assert_eq!(dlen, i + 1);
                        let buf = &mut rt::filled::<u8>(0xaa, at + rem)[..];
                        let end: u64 = rt::text::write_decimal(buf, at, vals[i as usize]);
                        assert_eq!(end, at + dlen);
                        for j in 0u64..at {
                            assert_eq!(buf[j as usize], 0xaa);
                        }
                        for j in 0u64..dlen {
                            assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
                        }
                        for j in (at + dlen)..(at + rem) {
                            assert_eq!(buf[j as usize], 0xaa);
                        }
                    }
                    // 20-digit u64.MAX: exact at rem == 20, truncated at rem == 19 with logical end at + 20.
                    // 20-digit u64.MAX: exact at rem == 20, truncated at rem == 19 with logical end at + 20.
                    let max_want: Str = Str::lit("18446744073709551615");
                    let mbuf = &mut rt::filled::<u8>(0xaa, at + rem)[..];
                    let mend: u64 = rt::text::write_decimal(mbuf, at, u64::MAX);
                    assert_eq!(mend, at + 20);
                    for j in 0u64..at {
                        assert_eq!(mbuf[j as usize], 0xaa);
                    }
                    let fit: u64 = if rem < 20 { rem } else { 20 };
                    for j in 0u64..fit {
                        assert_eq!(mbuf[(at + j) as usize], max_want.as_bytes()[j as usize]);
                    }
                }
            }
            Ok(())
        }
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn write_decimal_and_write_i64_truncation_keeps_literal_prefixes_and_logical_end() {
    rt::testing::check(|| {
        let at: u64 = 2;
        let wants16: [Str; 9] = [
            Str::new(),
            Str::lit("1"),
            Str::lit("12"),
            Str::lit("123"),
            Str::lit("1234"),
            Str::lit("12345"),
            Str::lit("123456"),
            Str::lit("1234567"),
            Str::lit("12345678"),
        ];
        for rem in 0u64..9 {
            let buf = &mut rt::filled::<u8>(170, at + rem)[..];
            let end: u64 = rt::text::write_decimal(buf, at, 1234567890123456);
            assert_eq!(end, at + 16);
            assert!(buf[0] == 170 && buf[1] == 170);
            let want = &wants16[rem as usize];
            for j in 0..want.len() as u64 {
                assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
            }
        }
        let rems20: [u64; 5] = [1, 3, 5, 7, 8];
        let wants20: [Str; 5] = [
            Str::lit("1"),
            Str::lit("184"),
            Str::lit("18446"),
            Str::lit("1844674"),
            Str::lit("18446744"),
        ];
        for i in 0..5u64 {
            let buf = &mut rt::filled::<u8>(170, at + rems20[i as usize])[..];
            let end: u64 = rt::text::write_decimal(buf, at, 18446744073709551615);
            assert_eq!(end, at + 20);
            assert!(buf[0] == 170 && buf[1] == 170);
            let want = &wants20[i as usize];
            assert_eq!(want.len() as u64, rems20[i as usize]);
            for j in 0..want.len() as u64 {
                assert_eq!(buf[(at + j) as usize], want.as_bytes()[j as usize]);
            }
        }
        let ibuf = &mut rt::filled::<u8>(170, at + 4)[..];
        let iend: u64 = rt::text::write_i64(ibuf, at, -123456789);
        assert_eq!(iend, at + 10);
        assert!(ibuf[0] == 170 && ibuf[1] == 170);
        assert_eq!(ibuf[at as usize], 45);
        assert_eq!(ibuf[(at + 1) as usize], 49);
        assert_eq!(ibuf[(at + 2) as usize], 50);
        assert_eq!(ibuf[(at + 3) as usize], 51);
        Ok(())
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn fmt_quoted_and_push_quoted_short_stack_path_and_single_bitmask_simd_scan() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_quoted(""), "\"\"");
        let s20: Str = Str::lit("abcdefghijklmnopqrst");
        let s21: Str = Str::lit("abcdefghijklmnopqrstu");
        let s22: Str = Str::lit("abcdefghijklmnopqrstuv");
        assert_eq!(&*rt::text::fmt_quoted(&s20), "\"abcdefghijklmnopqrst\"");
        assert_eq!(&*rt::text::fmt_quoted(&s21), "\"abcdefghijklmnopqrstu\"");
        assert_eq!(&*rt::text::fmt_quoted(&s22), "\"abcdefghijklmnopqrstuv\"");
        // Escapes hitting exact 23 (SSO fit) and 24 (past SSO) output bytes, plus worst-case 21*\x01 = 86 B.
        // Escapes hitting exact 23 (SSO fit) and 24 (past SSO) output bytes, plus worst-case 21*\x01 = 86 B.
        let e23_n: Str = Str::lit("abcdefghijklmnopqrs\n"); // 1 + 19 + 2 + 1 = 23
        let e24_n: Str = Str::lit("abcdefghijklmnopqrst\n"); // 1 + 20 + 2 + 1 = 24
        let e23_x: Str = Str::lit("abcdefghijklmnopq\x01"); // 1 + 17 + 4 + 1 = 23
        let e24_x: Str = Str::lit("abcdefghijklmnopqr\x01"); // 1 + 18 + 4 + 1 = 24
        let e_del: Str = Str::lit("a\x7f\\\"\r\t\0b");
        let e_max: Str = Str::lit(
            "\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01\x01",
        );
        let e_max_exp: Str = Str::lit(
            "\"\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\\x01\"",
        );
        assert_eq!(&*rt::text::fmt_quoted(&e23_n), "\"abcdefghijklmnopqrs\\n\"");
        assert_eq!(
            &*rt::text::fmt_quoted(&e24_n),
            "\"abcdefghijklmnopqrst\\n\""
        );
        let r4: Str = rt::text::fmt_quoted(&e24_x);
        let r5: Str = rt::text::fmt_quoted(&e_max);
        assert_eq!(&*rt::text::fmt_quoted(&e23_x), "\"abcdefghijklmnopq\\x01\"");
        assert_eq!(&*r4, "\"abcdefghijklmnopqr\\x01\"");
        assert_eq!(
            &*rt::text::fmt_quoted(&e_del),
            "\"a\\x7f\\\\\\\"\\r\\t\\0b\""
        );
        assert_eq!(&*r5, &*e_max_exp);
        // Multi-byte UTF-8 preserved: both <= 23 B fit and 21-byte input spilling past 23 B (1+2+16+4+1 = 24 B).
        // Multi-byte UTF-8 preserved: both <= 23 B fit and 21-byte input spilling past 23 B (1+2+16+4+1 = 24 B).
        assert_eq!(&*rt::text::fmt_quoted("café\n"), "\"café\\n\"");
        let utf8_spill: Str = Str::lit("\nabcdefghijklmnopéé");
        assert_eq!(utf8_spill.len() as u64, 21);
        assert_eq!(
            &*rt::text::fmt_quoted(&utf8_spill),
            "\"\\nabcdefghijklmnopéé\""
        );
        // SIMD 32-byte path (single combined bitmask): each escape class plus scalar tail at offset 32.
        // SIMD 32-byte path (single combined bitmask): each escape class plus scalar tail at offset 32.
        assert_eq!(
            &*rt::text::fmt_quoted("\"0123456789012345678901234567890"),
            "\"\\\"0123456789012345678901234567890\""
        );
        assert_eq!(
            &*rt::text::fmt_quoted("012345678901234\\0123456789012345"),
            "\"012345678901234\\\\0123456789012345\""
        );
        assert_eq!(
            &*rt::text::fmt_quoted("0123456789012345678901234567890\x1f"),
            "\"0123456789012345678901234567890\\x1f\""
        );
        assert_eq!(
            &*rt::text::fmt_quoted("0123456789012345678901234567890\x7f"),
            "\"0123456789012345678901234567890\\x7f\""
        );
        assert_eq!(
            &*rt::text::fmt_quoted("0123456789012345678901234567890x\x7f"),
            "\"0123456789012345678901234567890x\\x7f\""
        );
        // push_quoted appends onto non-empty destination for both fit (<= 23 B) and spill (> 23 B).
        // push_quoted appends onto non-empty destination for both fit (<= 23 B) and spill (> 23 B).
        let mut ap: Str = Str::lit("k=");
        rt::text::push_quoted(&mut ap, "hi\n!");
        ap.push_str(",");
        rt::text::push_quoted(&mut ap, &utf8_spill);
        assert_eq!(&*ap, "k=\"hi\\n!\",\"\\nabcdefghijklmnopéé\"");
        // Zero heap allocations for <= 23-byte outputs in both fmt_quoted and push_quoted.
        // Zero heap allocations for <= 23-byte outputs in both fmt_quoted and push_quoted.
        let (r1, r2, r3, ps) =
            rt::text_fmt_tests::fmt_quoted_short_zero_alloc(&s21, &e23_n, &e23_x);
        // Intervening call exercising stack frame + heap alloc; verify both <= 23 B and > 23 B copies remain intact.
        // Intervening call exercising stack frame + heap alloc; verify both <= 23 B and > 23 B copies remain intact.
        let _clobber: Str = rt::text::fmt_quoted("ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ\x02");
        assert!(
            r1 == "\"abcdefghijklmnopqrstu\""
                && r2 == "\"abcdefghijklmnopqrs\\n\""
                && r3 == "\"abcdefghijklmnopq\\x01\""
        );
        assert!(r4 == "\"abcdefghijklmnopqr\\x01\"" && r5 == e_max_exp && ps == "p=\"hi\\n!\"");
        Ok(())
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn push_pad_start_and_push_pad_end_23_byte_ascii_fill_stack_path_covers_23_24_b_utf_8_and_non_ascii_fill()
 {
    rt::testing::check(|| {
        let sp: u32 = rt::text::Char(32);
        let zr: u32 = rt::text::Char(48);
        let dot: u32 = rt::text::Char(0x00b7); // '·' non-ASCII fill
        // Exact 23 B (stack fit) and 24 B (fallback), empty, already wide enough, and append onto non-empty str.
        // Exact 23 B (stack fit) and 24 B (fallback), empty, already wide enough, and append onto non-empty str.
        let mut s1: Str = Str::new();
        rt::text::push_pad_start(&mut s1, "42", 23, zr);
        let mut s2: Str = Str::new();
        rt::text::push_pad_start(&mut s2, "42", 24, zr);
        let mut s3: Str = Str::new();
        rt::text::push_pad_end(&mut s3, "hi", 23, sp);
        let mut s4: Str = Str::new();
        rt::text::push_pad_end(&mut s4, "hi", 24, sp);
        assert!(s1 == "00000000000000000000042" && s2 == "000000000000000000000042");
        assert!(s3 == "hi                     " && s4 == "hi                      ");
        let mut s5: Str = Str::lit("p:");
        rt::text::push_pad_start(&mut s5, "7", 4, zr);
        s5.push_str("|");
        rt::text::push_pad_end(&mut s5, "ab", 5, sp);
        assert_eq!(&*s5, "p:0007|ab   ");
        let mut s6: Str = Str::new();
        rt::text::push_pad_start(&mut s6, "", 4, zr);
        rt::text::push_pad_end(&mut s6, "", 3, sp);
        rt::text::push_pad_start(&mut s6, "abcd", 2, zr);
        assert_eq!(&*s6, "0000   abcd");
        // Multi-byte UTF-8: "café" is 4 scalars / 5 bytes -> pad=18 gives 23 B (fit), pad=19 gives 24 B (fallback).
        // Multi-byte UTF-8: "café" is 4 scalars / 5 bytes -> pad=18 gives 23 B (fit), pad=19 gives 24 B (fallback).
        let mut u23: Str = Str::new();
        rt::text::push_pad_end(&mut u23, "café", 22, zr);
        let mut u24: Str = Str::new();
        rt::text::push_pad_end(&mut u24, "café", 23, zr);
        assert!(u23 == "café000000000000000000" && u24 == "café0000000000000000000");
        let mut us: Str = Str::new();
        rt::text::push_pad_start(&mut us, "café", 7, zr);
        assert_eq!(&*us, "000café");
        // Non-ASCII fill stays on scalar-repeat fallback.
        // Non-ASCII fill stays on scalar-repeat fallback.
        let mut na: Str = Str::new();
        rt::text::push_pad_start(&mut na, "x", 3, dot);
        assert_eq!(&*na, "··x");
        // Zero heap allocations on empty SSO destinations (<= 23 B result).
        // Zero heap allocations on empty SSO destinations (<= 23 B result).
        let (r1, r2) = rt::text_fmt_tests::push_pad_sso_zero_alloc(zr, sp);
        let mut _clobber: Str = Str::new();
        rt::text::push_pad_start(&mut _clobber, "9", 40, zr);
        assert!(r1 == "00000000000000000000042" && r2 == "café                  ");
        Ok(())
    });
}

// std/text/fmt_tests.blood
#[test]
#[cfg(test)]
fn push_u64_pad_start_zero_pad_short_utf_8_pad_and_quoted_swar_chunk_boundaries_stay_exact_and_pure()
 {
    rt::testing::check(|| {
        let zr: u32 = rt::text::Char(48);
        let sp: u32 = rt::text::Char(32);
        let mut pu: Str = Str::new();
        rt::text::push_u64_pad_start(&mut pu, 0, 0, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 0, 1, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 42, 8, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 99999999, 8, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 100000000, 8, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 123456789, 9, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 7, 16, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 9999999999999999, 16, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 10000000000000000, 16, zr);
        pu.push_str("|");
        rt::text::push_u64_pad_start(&mut pu, 7, 17, zr);
        assert_eq!(
            &*pu,
            "0|0|00000042|99999999|100000000|123456789|0000000000000007|9999999999999999|10000000000000000|00000000000000007"
        );
        // Short UTF-8 char_count across 7/8/15/16-byte word boundaries (1/2/3/4-byte scalars).
        // Short UTF-8 char_count across 7/8/15/16-byte word boundaries (1/2/3/4-byte scalars).
        let u1: Str = Str::lit("aaaaaaaé"); // 9 bytes, 8 scalars
        let u2: Str = Str::lit("aaaaaaaaaaaaaaa€"); // 18 bytes, 16 scalars
        let u3: Str = Str::lit("ab😀cdé"); // 10 bytes, 6 scalars
        let mut ps: Str = Str::new();
        rt::text::push_pad_start(&mut ps, &u1, 10, sp);
        ps.push_str("|");
        rt::text::push_pad_end(&mut ps, &u2, 18, sp);
        ps.push_str("|");
        rt::text::push_pad_start(&mut ps, &u3, 8, zr);
        assert_eq!(&*ps, "  aaaaaaaé|aaaaaaaaaaaaaaa€  |00ab😀cdé");
        // Quoted SWAR edge bytes (0x20, 0x22, 0x5c, 0x7f, controls) and clean 62/63-byte boundary.
        // Quoted SWAR edge bytes (0x20, 0x22, 0x5c, 0x7f, controls) and clean 62/63-byte boundary.
        let s62: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd");
        let s63: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde");
        assert_eq!(
            &*rt::text::fmt_quoted(&s62),
            "\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd\""
        );
        assert_eq!(
            &*rt::text::fmt_quoted(&s63),
            "\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\""
        );
        assert_eq!(&*rt::text::fmt_quoted(""), "\"\"");
        let mut q_empty: Str = Str::new();
        rt::text::push_quoted(&mut q_empty, "");
        assert_eq!(&*q_empty, "\"\"");
        // UTF-8 scalars straddling byte 23 inside push_quoted's escaped <= 21-byte SSO chunker:
        // '"' + 5 * "\x01" (20 B) + 'x' (1 B) = 22 B, so 'é' (2 B) lands at 22..24 and '😀' at 22..26.
        // UTF-8 scalars straddling byte 23 inside push_quoted's escaped <= 21-byte SSO chunker:
        // '"' + 5 * "\x01" (20 B) + 'x' (1 B) = 22 B, so 'é' (2 B) lands at 22..24 and '😀' at 22..26.
        let straddle: Vec<Str> = vec![
            Str::lit("\x01\x01\x01\x01\x01xé!"),
            Str::lit("\x01\x01\x01\x01\x01x€!"),
            Str::lit("\x01\x01\x01\x01\x01x😀!"),
            Str::lit("\x01\x01\x01\x01\x01€!"),
            Str::lit("\x01\x01\x01\x01\x01😀!"),
            Str::lit("\x01\x01\x01\x01\x01😀\x01\x01\x01\x01\x01é"),
            Str::lit("       \x7f"),
            Str::lit("        \x20\x1f"),
        ];
        for i in 0u64..straddle.len() as u64 {
            let inp: Str = straddle[i as usize].clone();
            let mut pq: Str = Str::new();
            rt::text::push_quoted(&mut pq, &inp);
            let fq: Str = rt::text::fmt_quoted(&inp);
            assert_eq!(&*pq, &*fq);
            assert!(pq.len() >= 10 && pq.as_bytes()[0] == 34 && pq.as_bytes()[pq.len() - 1] == 34);
        }
        Ok(())
    });
}
