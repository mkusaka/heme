//! Translated from `std.tests.text_case`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/case_tests.blood
#[test]
#[cfg(test)]
fn lower_and_upper_reuse_the_ascii_prefix_buffer_across_utf_8_transitions_and_growth() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::lower(""), "");
        assert_eq!(&*rt::text::upper(""), "");
        assert_eq!(&*rt::text::lower("AÉ"), "aé");
        assert_eq!(&*rt::text::upper("aé"), "AÉ");
        assert_eq!(&*rt::text::lower("AÉBC"), "aébc");
        assert_eq!(&*rt::text::upper("aébc"), "AÉBC");
        assert_eq!(&*rt::text::lower("Aİ"), "ai");
        // U+023A (2 bytes) lowercases to U+2C65 (3 bytes), forcing growth past `s.len`.
        // U+023A (2 bytes) lowercases to U+2C65 (3 bytes), forcing growth past `s.len`.
        assert_eq!(
            &*rt::text::lower("A\u{023A}\u{023A}\u{023A}"),
            "a\u{2C65}\u{2C65}\u{2C65}"
        );
        assert_eq!(&*rt::text::lower("\u{00C9}ABC"), "\u{00E9}abc");
        let prefix: Str = rt::text::repeat("A", 70);
        let tail: Str = rt::text::repeat("B", 24);
        let mixed: Str = rt::text(&[&prefix, &"É", &tail]);
        let want: Str = rt::text(&[&rt::text::repeat("a", 70), &"é", &rt::text::repeat("b", 24)]);
        let got: Str = rt::text_case_tests::lower_at_most_one_alloc(&mixed);
        assert_eq!(&*got, &*want);
        Ok(())
    });
}

// std/text/case_tests.blood
#[test]
#[cfg(test)]
fn find_fold_from_covers_16_and_32_byte_simd_boundaries_and_non_alpha_neighbors() {
    rt::testing::check(|| {
        let lens: [u64; 10] = [15, 16, 17, 24, 31, 32, 33, 47, 48, 49];
        for li in 0u64..10 {
            let len: u64 = lens[li as usize];
            let miss: Str = rt::text_case_tests::fold_hay(len, len, "");
            assert_eq!(miss.len() as u64, len);
            assert_eq!(rt::text_case_tests::fold_pos(&miss, "a", 0), 999);
            assert_eq!(rt::text_case_tests::fold_pos(&miss, "A", 0), 999);
            assert_eq!(rt::text_case_tests::fold_pos(&miss, "z", 0), 999);
            assert_eq!(rt::text_case_tests::fold_pos(&miss, "Z", 0), 999);
            assert_eq!(rt::text_case_tests::fold_pos(&miss, "m", 0), 999);
            assert_eq!(rt::text_case_tests::fold_pos(&miss, "az", 0), 999);
            let offs: [u64; 6] = [0, 15, 16, 31, 32, len - 1];
            for oi in 0u64..6 {
                let off: u64 = offs[oi as usize];
                if off < len {
                    let ha: Str = rt::text_case_tests::fold_hay(len, off, "A");
                    assert_eq!(rt::text_case_tests::fold_pos(&ha, "a", 0), off);
                    assert_eq!(rt::text_case_tests::fold_pos(&ha, "A", 0), off);
                    assert_eq!(rt::text_case_tests::fold_pos(&ha, "a", off), off);
                    assert_eq!(rt::text_case_tests::fold_pos(&ha, "a", off + 1), 999);
                    if off >= 1 {
                        assert_eq!(rt::text_case_tests::fold_pos(&ha, "a", 1), off);
                    }
                    let hz: Str = rt::text_case_tests::fold_hay(len, off, "z");
                    assert_eq!(rt::text_case_tests::fold_pos(&hz, "Z", 0), off);
                    assert_eq!(rt::text_case_tests::fold_pos(&hz, "z", 0), off);
                }
                if off + 2 <= len {
                    let hm: Str = rt::text_case_tests::fold_hay(len, off, "aZ");
                    assert_eq!(rt::text_case_tests::fold_pos(&hm, "Az", 0), off);
                    assert_eq!(rt::text_case_tests::fold_pos(&hm, "Az", off + 1), 999);
                }
            }
        }
        // Multiple hits in one u8x16 chunk return the lowest lane, and resumption finds the second.
        // Multiple hits in one u8x16 chunk return the lowest lane, and resumption finds the second.
        let two: Str = rt::text_case_tests::fold_hay(24, 3, "A@[_`{]09a");
        assert_eq!(rt::text_case_tests::fold_pos(&two, "a", 0), 3);
        assert_eq!(rt::text_case_tests::fold_pos(&two, "a", 4), 12);
        assert_eq!(rt::text_case_tests::fold_pos(&two, "a", 13), 999);
        // A false first-byte match inside the u8x16 step resumes at pos + 1 and finds a later hit.
        // A false first-byte match inside the u8x16 step resumes at pos + 1 and finds a later hit.
        let retry: Str = rt::text_case_tests::fold_hay(24, 2, "Ax@[_`{]09aZ");
        assert_eq!(rt::text_case_tests::fold_pos(&retry, "Az", 0), 12);
        assert_eq!(rt::text_case_tests::fold_pos(&retry, "Az", 13), 999);
        // Non-alpha neighbors from 0x40..=0x7e never alias ASCII letters under `| 32`.
        // Non-alpha neighbors from 0x40..=0x7e never alias ASCII letters under `| 32`.
        let neighbors16: Str = Str::lit("@[\\]^_`{|}~01234");
        assert_eq!(neighbors16.len() as u64, 16);
        assert_eq!(rt::text_case_tests::fold_pos(&neighbors16, "a", 0), 999);
        assert_eq!(rt::text_case_tests::fold_pos(&neighbors16, "A", 0), 999);
        assert_eq!(rt::text_case_tests::fold_pos(&neighbors16, "z", 0), 999);
        assert_eq!(rt::text_case_tests::fold_pos(&neighbors16, "Z", 0), 999);
        assert_eq!(
            rt::text_case_tests::fold_pos(&rt::text::repeat(&neighbors16, 3), "a", 0),
            999
        );
        assert_eq!(
            rt::text_case_tests::fold_pos(&rt::text::repeat(&neighbors16, 3), "Z", 0),
            999
        );
        // Exact 16-byte slice starting after offset 16 hits u8x16; offset 17 falls through to scalar.
        // Exact 16-byte slice starting after offset 16 hits u8x16; offset 17 falls through to scalar.
        let at31: Str = rt::text_case_tests::fold_hay(32, 31, "Q");
        assert_eq!(rt::text_case_tests::fold_pos(&at31, "q", 16), 31);
        assert_eq!(rt::text_case_tests::fold_pos(&at31, "q", 17), 31);
        assert_eq!(rt::text_case_tests::fold_pos(&at31, "q", 31), 31);
        Ok(())
    });
}

// std/text/case_tests.blood
#[test]
#[cfg(test)]
fn sso_text_transforms_allocate_zero_heap_blocks_and_64b_simd_paths_match_edge_cases() {
    rt::testing::check(|| {
        let parts: Vec<Str> = vec![Str::lit("foo"), Str::lit("bar"), Str::lit("baz")];
        assert!(rt::text_case_tests::text_sso_zero_alloc_ok(
            "Hello, World! 123",
            &parts
        ));
        // find_fold_from 64B pair scan + non-alpha first-probe + false-positive switch.
        // find_fold_from 64B pair scan + non-alpha first-probe + false-positive switch.
        let hay: Str = rt::text(&[
            &rt::text::repeat("9x", 40),
            &"9Z",
            &rt::text::repeat("tx", 40),
            &"tAbC!",
        ]);
        assert_eq!(rt::text_case_tests::fold_pos(&hay, "9z", 0), 80);
        assert_eq!(rt::text_case_tests::fold_pos(&hay, "9!", 0), 999);
        assert_eq!(rt::text_case_tests::fold_pos(&hay, "tabc!", 0), 162);
        assert_eq!(rt::text_case_tests::fold_pos(&hay, "9q", 0), 999);
        // words_views / split_whitespace treat vertical tab (0x0b) as non-whitespace across 64B blocks.
        // words_views / split_whitespace treat vertical tab (0x0b) as non-whitespace across 64B blocks.
        let ws: Str = rt::text(&[
            &rt::text::repeat(" ", 64),
            &"\u{b}hi\u{b}",
            &rt::text::repeat("\t", 64),
        ]);
        assert!(rt::text::split_whitespace(&ws) == vec![Str::lit("\u{b}hi\u{b}")]);
        assert_eq!(rt::text::words_views(&ws).len() as u64, 1);
        // push_pad_start non-space/zero 23-byte SSO chunking across > 64 bytes.
        // push_pad_start non-space/zero 23-byte SSO chunking across > 64 bytes.
        let mut padded: Str = Str::new();
        rt::text::push_pad_start(&mut padded, "x", 70, rt::text::Char(45));
        assert_eq!(&*padded, &*rt::text(&[&rt::text::repeat("-", 69), &"x"]));
        Ok(())
    });
}

// std/text/case_tests.blood
#[test]
#[cfg(test)]
fn text_ascii_upper_str_folds_ascii_letters_only_across_sso_simd_and_utf_8_boundaries() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::ascii_upper_str(""), "");
        assert_eq!(&*rt::text::ascii_upper_str("ABC"), "ABC");
        assert_eq!(&*rt::text::ascii_upper_str("a"), "A");
        assert_eq!(&*rt::text::ascii_upper_str("MiXeD"), "MIXED");
        assert_eq!(&*rt::text::ascii_upper_str("hello"), "HELLO");
        // Exact ASCII boundary neighbors around 'A'..'Z' and 'a'..'z', plus NUL and DEL.
        // Exact ASCII boundary neighbors around 'A'..'Z' and 'a'..'z', plus NUL and DEL.
        assert_eq!(
            &*rt::text::ascii_upper_str("@AZ[`az{~\x00\x7f"),
            "@AZ[`AZ{~\x00\x7f"
        );
        // 15, 16, 23, and 24-byte strings straddling u8x16 (16B) and SSO (23B) thresholds.
        // 15, 16, 23, and 24-byte strings straddling u8x16 (16B) and SSO (23B) thresholds.
        assert_eq!(
            &*rt::text::ascii_upper_str("0123456789abcde"),
            "0123456789ABCDE"
        );
        assert_eq!(
            &*rt::text::ascii_upper_str("0123456789abcdef"),
            "0123456789ABCDEF"
        );
        assert_eq!(
            &*rt::text::ascii_upper_str("x-custom-header-key-123"),
            "X-CUSTOM-HEADER-KEY-123"
        );
        assert_eq!(
            &*rt::text::ascii_upper_str("x-custom-header-key-1234"),
            "X-CUSTOM-HEADER-KEY-1234"
        );
        assert_eq!(
            &*rt::text::ascii_upper_str("0123456789abcdefé"),
            "0123456789ABCDEFé"
        );
        assert_eq!(&*rt::text::ascii_upper_str("café"), "CAFé");
        assert_eq!(
            &*rt::text::ascii_upper_str("日本語/cafÉ/ß/🔥/bar"),
            "日本語/CAFÉ/ß/🔥/BAR"
        );
        assert_eq!(
            &*rt::text::ascii_upper_str("0123456789abcdef\u{2C65}\u{2C65}"),
            "0123456789ABCDEF\u{2C65}\u{2C65}"
        );
        // Already-uppercase strings across SIMD thresholds (no-change fast path).
        // Already-uppercase strings across SIMD thresholds (no-change fast path).
        for &n in [
            15u64, 16u64, 23u64, 24u64, 31u64, 32u64, 33u64, 63u64, 64u64, 65u64, 127u64, 128u64,
            129u64, 200u64,
        ]
        .iter()
        {
            let up: Str = rt::text::repeat("A", n);
            let lo: Str = rt::text::repeat("a", n);
            assert_eq!(&*rt::text::ascii_upper_str(&up), &*up);
            assert_eq!(&*rt::text::ascii_upper_str(&lo), &*up);
            assert_eq!(&*rt::text::ascii_lower_str(&lo), &*lo);
            assert_eq!(&*rt::text::ascii_lower_str(&up), &*lo);
        }
        // Single lowercase byte positioned at every SIMD boundary (testing find_ascii_in_range + tail overlap).
        // Single lowercase byte positioned at every SIMD boundary (testing find_ascii_in_range + tail overlap).
        let n: u64 = 160;
        for &pos in [
            0u64, 15u64, 16u64, 23u64, 24u64, 31u64, 32u64, 63u64, 64u64, 95u64, 96u64, 127u64,
            128u64, 159u64,
        ]
        .iter()
        {
            let input: Str = rt::text(&[
                &rt::text::repeat("X", pos),
                &"z",
                &rt::text::repeat("Y", n - pos - 1),
            ]);
            let want: Str = rt::text(&[
                &rt::text::repeat("X", pos),
                &"Z",
                &rt::text::repeat("Y", n - pos - 1),
            ]);
            assert_eq!(&*rt::text::ascii_upper_str(&input), &*want);
        }
        // Single lowercase byte at end of 24-byte (u8x16 tail) and 33-byte (u8x32 tail) heap strings.
        // Single lowercase byte at end of 24-byte (u8x16 tail) and 33-byte (u8x32 tail) heap strings.
        assert_eq!(
            &*rt::text::ascii_upper_str(&rt::text(&[&rt::text::repeat("X", 23), &"z"])),
            &*rt::text(&[&rt::text::repeat("X", 23), &"Z"])
        );
        assert_eq!(
            &*rt::text::ascii_upper_str(&rt::text(&[&rt::text::repeat("X", 32), &"z"])),
            &*rt::text(&[&rt::text::repeat("X", 32), &"Z"])
        );
        // Non-ASCII bytes survive on > 23-byte SIMD paths too.
        // Non-ASCII bytes survive on > 23-byte SIMD paths too.
        let long_utf8: Str = rt::text(&[&rt::text::repeat("café-", 16), &"end"]);
        let long_want: Str = rt::text(&[&rt::text::repeat("CAFé-", 16), &"END"]);
        assert_eq!(&*rt::text::ascii_upper_str(&long_utf8), &*long_want);
        assert!(rt::text_case_tests::check_ascii_upper_sso_zero_alloc());
        Ok(())
    });
}
