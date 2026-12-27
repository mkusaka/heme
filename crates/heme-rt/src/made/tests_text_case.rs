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
fn is_ascii_hexdigit_matches_all_256_bytes() {
    rt::testing::check(|| {
        for i in 0u64..256 {
            let b: u8 = i as u8;
            let want: bool =
                (b >= b'0' && b <= b'9') || (b >= b'a' && b <= b'f') || (b >= b'A' && b <= b'F');
            assert!(rt::text::is_ascii_hexdigit(b) == want);
        }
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
fn text_lower_upper_and_ascii_lower_str_sso_23_byte_boundaries_and_utf_8_fallback() {
    rt::testing::check(|| {
        // 15, 16, 23, and 24-byte ASCII strings straddling both u8x16 (16B) and SSO (23B) thresholds.
        // 15, 16, 23, and 24-byte ASCII strings straddling both u8x16 (16B) and SSO (23B) thresholds.
        assert!(rt::text::lower("A") == "a" && rt::text::upper("a") == "A");
        assert_eq!(&*rt::text::lower("0123456789ABCDE"), "0123456789abcde");
        assert_eq!(&*rt::text::lower("0123456789ABCDEF"), "0123456789abcdef");
        assert_eq!(
            &*rt::text::lower("X-Custom-Header-Key-123"),
            "x-custom-header-key-123"
        );
        assert_eq!(
            &*rt::text::lower("X-Custom-Header-Key-1234"),
            "x-custom-header-key-1234"
        );
        assert_eq!(&*rt::text::upper("0123456789abcde"), "0123456789ABCDE");
        assert_eq!(&*rt::text::upper("0123456789abcdef"), "0123456789ABCDEF");
        assert_eq!(
            &*rt::text::upper("x-custom-header-key-123"),
            "X-CUSTOM-HEADER-KEY-123"
        );
        assert_eq!(
            &*rt::text::upper("x-custom-header-key-1234"),
            "X-CUSTOM-HEADER-KEY-1234"
        );
        assert_eq!(&*rt::text::ascii_lower_str("A"), "a");
        assert_eq!(
            &*rt::text::ascii_lower_str("0123456789ABCDE"),
            "0123456789abcde"
        );
        assert_eq!(
            &*rt::text::ascii_lower_str("0123456789ABCDEF"),
            "0123456789abcdef"
        );
        assert_eq!(
            &*rt::text::ascii_lower_str("X-Custom-Header-Key-123"),
            "x-custom-header-key-123"
        );
        assert_eq!(
            &*rt::text::ascii_lower_str("X-Custom-Header-Key-1234"),
            "x-custom-header-key-1234"
        );
        // Non-ASCII <= 23 bytes: map_case falls back cleanly; ascii_lower_str keeps non-ASCII bytes intact.
        // Non-ASCII <= 23 bytes: map_case falls back cleanly; ascii_lower_str keeps non-ASCII bytes intact.
        assert_eq!(&*rt::text::lower("0123456789ABCDEFÉ"), "0123456789abcdefé");
        assert_eq!(&*rt::text::upper("0123456789abcdefé"), "0123456789ABCDEFÉ");
        assert_eq!(
            &*rt::text::ascii_lower_str("0123456789ABCDEFÉ"),
            "0123456789abcdefÉ"
        );
        assert_eq!(&*rt::text::ascii_lower_str("CAFÉ"), "cafÉ");
        assert_eq!(
            &*rt::text::lower("0123456789ABCDEF\u{023A}\u{023A}"),
            "0123456789abcdef\u{2C65}\u{2C65}"
        );
        // Zero heap allocations on <= 23-byte pure-ASCII lower/upper and <= 23-byte ascii_lower_str.
        // Zero heap allocations on <= 23-byte pure-ASCII lower/upper and <= 23-byte ascii_lower_str.
        rt::text_case_tests::check_short_case_zero_alloc();
        Ok(())
    });
}

// std/text/case_tests.blood
#[test]
#[cfg(test)]
fn text_camel_case_23_byte_sso_fast_path_expansion_spillover_and_non_ascii_sep_input() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::camel_case("ByteSlice", b'_'), "byte_slice");
        assert_eq!(&*rt::text::camel_case("DeckLive", b'-'), "deck-live");
        assert_eq!(
            &*rt::text::camel_case("already_snake", b'-'),
            "already-snake"
        );
        assert_eq!(&*rt::text::camel_case("A", b'_'), "a");
        // Exact 23-byte plain (no-expansion) fit and 24-byte else-branch boundary.
        // Exact 23-byte plain (no-expansion) fit and 24-byte else-branch boundary.
        assert_eq!(
            &*rt::text::camel_case("abcdefghijklmnopqrstuvw", b'_'),
            "abcdefghijklmnopqrstuvw"
        );
        assert_eq!(
            &*rt::text::camel_case("abcdefghijklmnopqrstuvwx", b'_'),
            "abcdefghijklmnopqrstuvwx"
        );
        // Expands from 12 to 23 bytes (fits SSO) vs 13 to 25 bytes (spills to heap Bytes).
        // Expands from 12 to 23 bytes (fits SSO) vs 13 to 25 bytes (spills to heap Bytes).
        assert_eq!(
            &*rt::text::camel_case("ABCDEFGHIJKL", b'_'),
            "a_b_c_d_e_f_g_h_i_j_k_l"
        );
        assert_eq!(
            &*rt::text::camel_case("ABCDEFGHIJKLM", b'_'),
            "a_b_c_d_e_f_g_h_i_j_k_l_m"
        );
        // Expands past 23 on trailing uppercase (w=22 + 2 > 23), trailing lowercase (w=23), and trailing underscore (w=23).
        // Expands past 23 on trailing uppercase (w=22 + 2 > 23), trailing lowercase (w=23), and trailing underscore (w=23).
        assert_eq!(
            &*rt::text::camel_case("0123456789012345678901A", b'_'),
            "0123456789012345678901_a"
        );
        assert_eq!(
            &*rt::text::camel_case("ABCDEFGHIJKLx", b'_'),
            "a_b_c_d_e_f_g_h_i_j_k_lx"
        );
        assert_eq!(
            &*rt::text::camel_case("ABCDEFGHIJKL_", b'-'),
            "a-b-c-d-e-f-g-h-i-j-k-l-"
        );
        // Acronyms, leading underscore, and double underscores on fast path (<= 23B) and padded > 23B fallback.
        // Acronyms, leading underscore, and double underscores on fast path (<= 23B) and padded > 23B fallback.
        assert_eq!(&*rt::text::camel_case("HTTPServer", b'_'), "h_t_t_p_server");
        assert_eq!(
            &*rt::text::camel_case("HTTPServer_01234567890123", b'_'),
            "h_t_t_p_server_01234567890123"
        );
        assert_eq!(&*rt::text::camel_case("_Foo__Bar", b'-'), "--foo---bar");
        assert_eq!(
            &*rt::text::camel_case("_Foo__Bar_012345678901234", b'-'),
            "--foo---bar-012345678901234"
        );
        // Non-ASCII separator (>= 128) encodes as UTF-8 scalar U+00B7 (two bytes) via fallback.
        // Non-ASCII separator (>= 128) encodes as UTF-8 scalar U+00B7 (two bytes) via fallback.
        assert_eq!(&*rt::text::camel_case("FooBar", 0xb7), "foo\u{00B7}bar");
        // Non-ASCII input spills cleanly.
        // Non-ASCII input spills cleanly.
        assert_eq!(&*rt::text::camel_case("CaféName", b'_'), "café_name");
        // Zero heap allocations on <= 23-byte ASCII outputs.
        // Zero heap allocations on <= 23-byte ASCII outputs.
        let (r1, r2, r3) = rt::text_case_tests::camel_case_inline_zero_alloc();
        // Intervening call reuses stack frame to confirm r1..r3 are owned inline copies.
        // Intervening call reuses stack frame to confirm r1..r3 are owned inline copies.
        let _clobber: Str = rt::text::camel_case("ABCDEFGHIJKLM", b'_');
        assert!(
            r1 == "byte_slice"
                && r2 == "a_b_c_d_e_f_g_h_i_j_k_l"
                && r3 == "abcdefghijklmnopqrstuvw"
        );
        Ok(())
    });
}

// std/text/case_tests.blood
#[test]
#[cfg(test)]
fn std_text_join_23_byte_sso_stack_path_for_empty_and_multi_byte_separators() {
    rt::testing::check(|| {
        let emp: Vec<Str> = Vec::new();
        let one: Vec<Str> = vec![Str::lit("only")];
        let blanks: Vec<Str> = vec![Str::new(), Str::new(), Str::new()];
        assert_eq!(&*rt::text::join(&emp, "::"), "");
        assert_eq!(&*rt::text::join(&one, "::"), "only");
        assert_eq!(&*rt::text::join(&blanks, ""), "");
        assert_eq!(&*rt::text::join(&blanks, "::"), "::::");
        let p2: Vec<Str> = vec![Str::lit("std"), Str::lit("text")];
        let p4: Vec<Str> = vec![
            Str::lit("a"),
            Str::lit("bb"),
            Str::lit("ccc"),
            Str::lit("dd"),
        ];
        let p23: Vec<Str> = vec![Str::lit("0123456789"), Str::lit("01234567890")]; // 10 + 2 + 11 = 23 B
        let p24: Vec<Str> = vec![Str::lit("0123456789"), Str::lit("012345678901")]; // 10 + 2 + 12 = 24 B
        let pu: Vec<Str> = vec![Str::lit("café"), Str::lit("thé")]; // 5 + 4 + 4 = 13 B UTF-8
        assert_eq!(&*rt::text::join(&p2, "::"), "std::text");
        assert_eq!(&*rt::text::join(&p4, ""), "abbcccdd");
        assert_eq!(&*rt::text::join(&p4, ", "), "a, bb, ccc, dd");
        assert_eq!(&*rt::text::join(&p23, "::"), "0123456789::01234567890");
        assert_eq!(&*rt::text::join(&p24, "::"), "0123456789::012345678901");
        assert_eq!(&*rt::text::join(&pu, " -> "), "café -> thé");
        let (r1, r2, r3, r4) = rt::text_case_tests::join_inline_zero_alloc(&p2, &p4, &p23);
        let _clobber: Str = rt::text::join(&p24, " :: ");
        assert!(
            r1 == "std::text"
                && r2 == "abbcccdd"
                && r3 == "a, bb, ccc, dd"
                && r4 == "0123456789::01234567890"
        );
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
