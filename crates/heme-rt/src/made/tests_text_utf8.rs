//! Translated from `std.tests.text_utf8`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/utf8_tests.blood
#[test]
fn is_term_hazard_and_term_hazard_at_match_c0_del_c1_separators_and_bidi_controls() {
    use rt::text::{is_term_hazard, term_hazard_at};
    rt::testing::check(|| {
        for cp in [0, 0x1b, 0x1f, 0x7f, 0x80, 0x9f, 0x61c, 0x200e, 0x200f]
            .into_iter()
            .chain(0x2028..0x202f)
            .chain(0x2066..0x206a)
        {
            assert!(is_term_hazard(cp));
        }
        for cp in [
            0x20, 0x7e, 0xa0, 0x61b, 0x200d, 0x2010, 0x2027, 0x202f, 0x2065, 0x206a, 0x1f600,
        ] {
            assert!(!is_term_hazard(cp));
        }
        let at = |b: &[u8], i| term_hazard_at(b, i).map(|d| (d.len, d.c));
        assert_eq!(at(b"a\x1b\x7f", 0), None);
        assert_eq!(at(b"a\x1b\x7f", 1), Some((1, 0x1b)));
        assert_eq!(at(b"a\x1b\x7f", 2), Some((1, 0x7f)));
        assert_eq!(at(b"a\x1b\x7f", 3), None);
        assert_eq!(at(b"\xc2\x9b", 0), Some((2, 0x9b)));
        assert_eq!(at(b"\xc2\xa0", 0), None);
        assert_eq!(at(b"\xd8\x9c", 0), Some((2, 0x61c)));
        assert_eq!(at(b"\xe2\x80\xae", 0), Some((3, 0x202e)));
        assert_eq!(at(b"\xe2\x81\xa6", 0), Some((3, 0x2066)));
        assert_eq!(at(b"\xe2\x80\x94", 0), None);
        assert_eq!(at(b"\xc2", 0), None);
        assert_eq!(at(b"\xe2\x80", 0), None);
        assert_eq!(at(b"\xff", 0), None);
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
fn escape_term_hazards_replaces_c0_del_c1_separators_and_bidi_scalars_with_visible_escapes() {
    use rt::text::escape_term_hazards;
    rt::testing::check(|| {
        assert_eq!(escape_term_hazards(""), "");
        let plain = "plain/dir\\file-caf\u{e9}-\u{00a0}-\u{2014}";
        assert_eq!(escape_term_hazards(plain), plain);
        assert_eq!(
            escape_term_hazards("a\nb\rc\td\0e\x1b[31m\x7f"),
            r"a\nb\rc\td\0e\x1b[31m\x7f"
        );
        assert_eq!(
            escape_term_hazards("x\u{009b}y\u{2028}\u{2029}\u{061c}\u{200e}\u{202e}\u{2066}z"),
            r"x\u{009b}y\u{2028}\u{2029}\u{061c}\u{200e}\u{202e}\u{2066}z"
        );
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn scalar_char_answers_u_fffd_for_a_utf_16_surrogate() {
    rt::testing::check(|| {
        assert_eq!(
            rt::text::scalar_char(3, 3, 55296, true),
            rt::text::Char(65533)
        );
        assert_eq!(
            rt::text::scalar_char(3, 3, 57343, true),
            rt::text::Char(65533)
        );
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn scalar_char_answers_u_fffd_for_an_overlong_two_three_and_four_byte_sequence() {
    rt::testing::check(|| {
        assert_eq!(rt::text::scalar_char(2, 2, 47, true), rt::text::Char(65533));
        assert_eq!(rt::text::scalar_char(3, 3, 47, true), rt::text::Char(65533));
        assert_eq!(rt::text::scalar_char(4, 4, 47, true), rt::text::Char(65533));
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn scalar_char_answers_u_fffd_for_a_bad_continuation_and_a_code_point_past_u_10ffff() {
    rt::testing::check(|| {
        assert_eq!(
            rt::text::scalar_char(3, 3, 8364, false),
            rt::text::Char(65533)
        );
        assert_eq!(
            rt::text::scalar_char(4, 4, 2097151, true),
            rt::text::Char(65533)
        );
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn scalar_char_answers_a_whole_scalar_and_u_fffd_for_a_truncated_one() {
    rt::testing::check(|| {
        assert_eq!(rt::text::scalar_char(2, 2, 233, true), rt::text::Char(233));
        assert_eq!(
            rt::text::scalar_char(3, 3, 8364, true),
            rt::text::Char(8364)
        );
        assert_eq!(
            rt::text::scalar_char(4, 4, 128512, true),
            rt::text::Char(128512)
        );
        assert_eq!(
            rt::text::scalar_char(3, 2, 130, true),
            rt::text::Char(65533)
        );
        assert_eq!(rt::text::scalar_char(2, 1, 2, true), rt::text::Char(65533));
        assert_eq!(rt::text::scalar_char(3, 2, 32, true), rt::text::Char(65533));
        assert_eq!(rt::text::scalar_char(4, 1, 0, true), rt::text::Char(65533));
        assert_eq!(
            rt::text::scalar_char(4, 3, 1024, true),
            rt::text::Char(65533)
        );
        assert_eq!(rt::text::scalar_char(1, 0, 0, true), rt::text::Char(65533));
        assert_eq!(
            rt::text::scalar_char(2, 3, 233, true),
            rt::text::Char(65533)
        );
        // Exact scalar, overlong, surrogate, and upper-bound edges.
        // Exact scalar, overlong, surrogate, and upper-bound edges.
        assert_eq!(rt::text::scalar_char(1, 1, 0, true), rt::text::Char(0));
        assert_eq!(rt::text::scalar_char(1, 1, 127, true), rt::text::Char(127));
        assert_eq!(
            rt::text::scalar_char(2, 2, 127, true),
            rt::text::Char(65533)
        );
        assert_eq!(rt::text::scalar_char(2, 2, 128, true), rt::text::Char(128));
        assert_eq!(
            rt::text::scalar_char(3, 3, 2047, true),
            rt::text::Char(65533)
        );
        assert_eq!(
            rt::text::scalar_char(3, 3, 2048, true),
            rt::text::Char(2048)
        );
        assert_eq!(
            rt::text::scalar_char(3, 3, 55295, true),
            rt::text::Char(55295)
        );
        assert_eq!(
            rt::text::scalar_char(3, 3, 57344, true),
            rt::text::Char(57344)
        );
        assert_eq!(
            rt::text::scalar_char(4, 4, 65535, true),
            rt::text::Char(65533)
        );
        assert_eq!(
            rt::text::scalar_char(4, 4, 65536, true),
            rt::text::Char(65536)
        );
        assert_eq!(
            rt::text::scalar_char(4, 4, 1114111, true),
            rt::text::Char(1114111)
        );
        assert_eq!(
            rt::text::scalar_char(4, 4, 1114112, true),
            rt::text::Char(65533)
        );
        Ok(())
    });
}

// std/text/utf8_tests.blood
/// The decoder still answers a whole scalar as itself, so the rule above trims only what is no
/// scalar.
#[test]
#[cfg(test)]
fn decode_char_answers_a_whole_two_three_and_four_byte_scalar() {
    rt::testing::check(|| {
        assert_eq!(rt::text::decode_char("é", 0).c, rt::text::Char(233));
        assert!(
            rt::text::decode_char("€", 0).c == rt::text::Char(8364)
                && rt::text::decode_char("€", 0).len == 3
        );
        assert!(
            rt::text::decode_char("😀", 0).c == rt::text::Char(128512)
                && rt::text::decode_char("😀", 0).len == 4
        );
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn utf_8_validation_decoding_and_counting_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut long_utf8: Str = Str::with_capacity(64);
        for _i in 0u64..4 {
            long_utf8.push_str("aé€😀");
        }
        assert_eq!(long_utf8.len() as u64, 40);
        assert!(rt::text_utf8_tests::utf8_zero_alloc_check(&long_utf8));
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn chars_borrows_a_long_heap_string_view_slice_and_literal_with_zero_heap_allocations() {
    rt::testing::check(|| {
        let chunk: Str = Str::lit("aé€😀");
        let mut s: Str = Str::with_capacity(128);
        for _i in 0u64..8 {
            s.push_str(&chunk);
        }
        assert_eq!(s.len() as u64, 80);
        let allocs0: u64 = heap_allocs();
        let bytes0: u64 = rt::perf::heap_bytes();
        let mut count: u64 = 0;
        let mut ok: bool = true;
        for c in rt::text::chars(&s) {
            let want: u32 = match count % 4 {
                0 => 97,
                1 => 233,
                2 => 8364,
                _ => 128512,
            };
            if c != want {
                ok = false;
            }
            count = count + 1;
        }
        let sub = &s[..10];
        let mut sub_count: u64 = 0;
        for c in rt::text::chars(sub) {
            let want: u32 = match sub_count {
                0 => 97,
                1 => 233,
                2 => 8364,
                _ => 128512,
            };
            if c != want {
                ok = false;
            }
            sub_count = sub_count + 1;
        }
        let mut lit_count: u64 = 0;
        for c in rt::text::chars("aé€😀") {
            let want: u32 = match lit_count {
                0 => 97,
                1 => 233,
                2 => 8364,
                _ => 128512,
            };
            if c != want {
                ok = false;
            }
            lit_count = lit_count + 1;
        }
        let mut empty_count: u64 = 0;
        for _c in rt::text::chars("") {
            empty_count = empty_count + 1;
        }
        let allocs1: u64 = heap_allocs();
        let bytes1: u64 = rt::perf::heap_bytes();
        assert!(allocs1 == allocs0 && bytes1 == bytes0);
        assert!(ok && count == 32 && sub_count == 4 && lit_count == 4 && empty_count == 0);
        // `s` is borrowed rather than moved, so it remains readable afterward.
        // `s` is borrowed rather than moved, so it remains readable afterward.
        assert!(s.len() == 80 && s.starts_with(&*chunk) && s.ends_with(&*chunk));
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn get_view_returns_borrowed_slices_on_valid_utf_8_boundaries_and_none_otherwise() {
    rt::testing::check(|| {
        // Empty string and endpoints.
        // Empty string and endpoints.
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view("", 0, 0),
            ""
        ));
        assert!(matches!(rt::text::get_view("", 0, 1), None));
        assert!(matches!(rt::text::get_view("", 1, 0), None));
        assert!(matches!(rt::text::get_view("", u64::MAX, u64::MAX), None));
        // ASCII.
        // ASCII.
        let ascii: Str = Str::lit("abcdef");
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&ascii, 0, 6),
            "abcdef"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&ascii, 2, 5),
            "cde"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&ascii, 6, 6),
            ""
        ));
        assert!(matches!(rt::text::get_view(&ascii, 4, 2), None));
        assert!(matches!(rt::text::get_view(&ascii, 0, 7), None));
        assert!(matches!(rt::text::get_view(&ascii, 7, 7), None));
        assert!(matches!(rt::text::get_view(&ascii, 0, u64::MAX), None));
        // Multi-byte UTF-8: right single quote (U+2019, 3B at 2..5), ü (U+00FC, 2B at 16..18).
        // Multi-byte UTF-8: right single quote (U+2019, 3B at 2..5), ü (U+00FC, 2B at 16..18).
        let sample: Str = Str::lit("It\u{2019}s fine in Zürich");
        assert_eq!(sample.len() as u64, 22);
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&sample, 0, 2),
            "It"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&sample, 2, 5),
            "\u{2019}"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&sample, 0, 6),
            "It\u{2019}s"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&sample, 15, 22),
            "Zürich"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&sample, 16, 18),
            "ü"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&sample, 22, 22),
            ""
        ));
        assert!(matches!(rt::text::get_view(&sample, 0, 3), None));
        assert!(matches!(rt::text::get_view(&sample, 3, 6), None));
        assert!(matches!(rt::text::get_view(&sample, 4, 5), None));
        assert!(matches!(rt::text::get_view(&sample, 15, 17), None));
        assert!(matches!(rt::text::get_view(&sample, 17, 22), None));
        assert!(matches!(rt::text::get_view(&sample, 18, 16), None));
        assert!(matches!(rt::text::get_view(&sample, 15, 23), None));
        // 1-, 2-, 3-, and 4-byte scalars (emoji U+1F600 at 6..10).
        // 1-, 2-, 3-, and 4-byte scalars (emoji U+1F600 at 6..10).
        let mixed: Str = Str::lit("aé€😀");
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&mixed, 0, 1),
            "a"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&mixed, 1, 3),
            "é"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&mixed, 3, 6),
            "€"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&mixed, 6, 10),
            "😀"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text::get_view(&mixed, 10, 10),
            ""
        ));
        assert!(matches!(rt::text::get_view(&mixed, 0, 2), None));
        assert!(matches!(rt::text::get_view(&mixed, 2, 3), None));
        assert!(matches!(rt::text::get_view(&mixed, 3, 4), None));
        assert!(matches!(rt::text::get_view(&mixed, 5, 6), None));
        assert!(matches!(rt::text::get_view(&mixed, 6, 7), None));
        assert!(matches!(rt::text::get_view(&mixed, 6, 9), None));
        assert!(matches!(rt::text::get_view(&mixed, 7, 10), None));
        // Calling through an existing view str preserves borrow and bounds.
        // Calling through an existing view str preserves borrow and bounds.
        let sub = &mixed[1..10];
        assert!(rt::text_utf8_tests::view_eq(
            rt::text_utf8_tests::sub_get_view(sub, 0, 2),
            "é"
        ));
        assert!(rt::text_utf8_tests::view_eq(
            rt::text_utf8_tests::sub_get_view(sub, 5, 9),
            "😀"
        ));
        assert!(matches!(rt::text_utf8_tests::sub_get_view(sub, 0, 1), None));
        assert!(matches!(
            rt::text_utf8_tests::sub_get_view(sub, 5, 10),
            None
        ));
        assert_eq!(mixed.len() as u64, 10);
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn char_indices_yields_exact_byte_offsets_and_scalars_without_trapping() {
    rt::testing::check(|| {
        let mut empty_n: u64 = 0;
        for _pair in rt::text::char_indices("") {
            empty_n += 1;
        }
        assert_eq!(empty_n, 0);
        let mixed: Str = Str::lit("aé€😀");
        let mut offs: Vec<u64> = Vec::new();
        let mut cps: Vec<u32> = Vec::new();
        for (i, c) in rt::text::char_indices(&mixed) {
            let cp: u32 = c;
            assert!(rt::text::is_char_boundary(&mixed, i));
            offs.push(i);
            cps.push(cp);
        }
        assert!(offs.len() == 4 && offs[0] == 0 && offs[1] == 1 && offs[2] == 3 && offs[3] == 6);
        assert!(
            cps.len() == 4 && cps[0] == 97 && cps[1] == 233 && cps[2] == 8364 && cps[3] == 128512
        );
        // Manual cursor iteration via next() over multi-byte punctuation and umlaut.
        // Manual cursor iteration via next() over multi-byte punctuation and umlaut.
        let sample: Str = Str::lit("It\u{2019}s Zürich");
        let mut it = rt::text::char_indices(&sample);
        let mut seen: Vec<(u64, u32)> = Vec::new();
        while let Some((i, c)) = it.next() {
            let cp: u32 = c;
            seen.push((i, cp));
        }
        assert_eq!(seen.len() as u64, 11);
        assert!(seen[0].0 == 0 && seen[0].1 == 73);
        assert!(seen[2].0 == 2 && seen[2].1 == 0x2019);
        assert!(seen[3].0 == 5 && seen[3].1 == 115);
        assert!(seen[6].0 == 8 && seen[6].1 == 0xFC);
        assert!(seen[7].0 == 10 && seen[7].1 == 114);
        assert_eq!(it.at, sample.len() as u64);
        assert!(matches!(it.next(), None));
        // Slicing consecutive char_indices offsets with get_view never traps and rebuilds the string.
        // Slicing consecutive char_indices offsets with get_view never traps and rebuilds the string.
        let mut rebuilt: Str = Str::new();
        let mut starts: Vec<u64> = Vec::new();
        for (i, _c) in rt::text::char_indices(&sample) {
            starts.push(i);
        }
        for k in 0u64..starts.len() as u64 {
            let lo: u64 = starts[k as usize];
            let hi: u64 = if k + 1 < starts.len() as u64 {
                starts[(k + 1) as usize]
            } else {
                sample.len() as u64
            };
            let piece = rt::text::get_view(&sample, lo, hi);
            assert!(matches!(piece, Some(_)));
            if let Some(v) = piece {
                rebuilt.push_str(v);
            }
        }
        assert_eq!(&*rebuilt, &*sample);
        Ok(())
    });
}

// std/text/utf8_tests.blood
#[test]
#[cfg(test)]
fn get_view_and_char_indices_perform_zero_heap_allocations_on_long_strings_views_and_literals() {
    rt::testing::check(|| {
        let chunk: Str = Str::lit("aé€😀");
        let mut s: Str = Str::with_capacity(64);
        for _i in 0u64..4 {
            s.push_str(&chunk);
        }
        assert_eq!(s.len() as u64, 40);
        assert!(rt::text_utf8_tests::get_view_zero_alloc_check(&s));
        let allocs0: u64 = heap_allocs();
        let bytes0: u64 = rt::perf::heap_bytes();
        let mut count: u64 = 0;
        let mut ok: bool = true;
        for (i, c) in rt::text::char_indices(&s) {
            let cp: u32 = c;
            let base: u64 = (count / 4) * 10;
            let (want_off, want_cp) = match count % 4 {
                0 => (base, 97u32),
                1 => (base + 1, 233),
                2 => (base + 3, 8364),
                _ => (base + 6, 128512),
            };
            if i != want_off || cp != want_cp {
                ok = false;
            }
            count += 1;
        }
        let sub = &s[10..20];
        let mut sub_count: u64 = 0;
        for (i, c) in rt::text::char_indices(sub) {
            let cp: u32 = c;
            let (want_off, want_cp) = match sub_count {
                0 => (0u64, 97u32),
                1 => (1, 233),
                2 => (3, 8364),
                _ => (6, 128512),
            };
            if i != want_off || cp != want_cp {
                ok = false;
            }
            sub_count += 1;
        }
        let allocs1: u64 = heap_allocs();
        let bytes1: u64 = rt::perf::heap_bytes();
        assert!(allocs1 == allocs0 && bytes1 == bytes0);
        assert!(ok && count == 16 && sub_count == 4);
        assert!(s.len() == 40 && s.starts_with(&*chunk) && s.ends_with(&*chunk));
        Ok(())
    });
}
