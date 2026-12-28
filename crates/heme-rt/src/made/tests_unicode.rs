//! Translated from `std.tests.unicode`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_18_gb9c_joins_linker_extend_consonant_and_breaks_across_zwnj_after_linker() {
    rt::testing::check(|| {
        // All 10 official Unicode 18.0.0 UAX #29 rev 49 GB9c vectors (no preceding consonant required).
        // All 10 official Unicode 18.0.0 UAX #29 rev 49 GB9c vectors (no preceding consonant required).
        let v1: Str = Str::lit("\u{094D}\u{0915}");
        assert!(
            rt::text::grapheme_count(&v1) == 1
                && rt::text::next_grapheme(&v1, 0) == 6
                && rt::text::prev_grapheme(&v1, v1.len() as u64) == 0
        );
        let v2: Str = Str::lit("\u{094D}\u{0308}\u{0915}");
        assert!(
            rt::text::grapheme_count(&v2) == 1
                && rt::text::next_grapheme(&v2, 0) == 8
                && rt::text::prev_grapheme(&v2, v2.len() as u64) == 0
        );
        let v3: Str = Str::lit("\u{1CF5}\u{0915}");
        assert!(
            rt::text::grapheme_count(&v3) == 1
                && rt::text::next_grapheme(&v3, 0) == 6
                && rt::text::prev_grapheme(&v3, v3.len() as u64) == 0
        );
        let v4: Str = Str::lit("\u{1CF5}\u{0308}\u{0915}");
        assert!(
            rt::text::grapheme_count(&v4) == 1
                && rt::text::next_grapheme(&v4, 0) == 8
                && rt::text::prev_grapheme(&v4, v4.len() as u64) == 0
        );
        let v5: Str = Str::lit("a\u{094D}\u{0924}");
        assert!(
            rt::text::grapheme_count(&v5) == 1
                && rt::text::next_grapheme(&v5, 0) == 7
                && rt::text::prev_grapheme(&v5, v5.len() as u64) == 0
        );
        let v6: Str = Str::lit("?\u{094D}\u{0924}");
        assert!(
            rt::text::grapheme_count(&v6) == 1
                && rt::text::next_grapheme(&v6, 0) == 7
                && rt::text::prev_grapheme(&v6, v6.len() as u64) == 0
        );
        let v7: Str = Str::lit("\u{1B05}\u{1B44}\u{1B33}\u{1B03}");
        assert!(
            rt::text::grapheme_count(&v7) == 1
                && rt::text::next_grapheme(&v7, 0) == 12
                && rt::text::prev_grapheme(&v7, v7.len() as u64) == 0
        );
        let v8: Str = Str::lit("\u{1CF5}\u{0995}");
        assert!(
            rt::text::grapheme_count(&v8) == 1
                && rt::text::next_grapheme(&v8, 0) == 6
                && rt::text::prev_grapheme(&v8, v8.len() as u64) == 0
        );
        let v9: Str = Str::lit("\u{1CF6}\u{09AA}");
        assert!(
            rt::text::grapheme_count(&v9) == 1
                && rt::text::next_grapheme(&v9, 0) == 6
                && rt::text::prev_grapheme(&v9, v9.len() as u64) == 0
        );
        let v10: Str = Str::lit("\u{11A3A}\u{11A0B}");
        assert!(
            rt::text::grapheme_count(&v10) == 1
                && rt::text::next_grapheme(&v10, 0) == 8
                && rt::text::prev_grapheme(&v10, v10.len() as u64) == 0
        );
        // ZWNJ (U+200C) is Extend but not InCB=Extend, so it breaks GB9c when placed after the linker,
        // while a linker after ZWNJ still arms GB9c for the following consonant in Unicode 18.
        // ZWNJ (U+200C) is Extend but not InCB=Extend, so it breaks GB9c when placed after the linker,
        // while a linker after ZWNJ still arms GB9c for the following consonant in Unicode 18.
        let zwnj_before: Str = Str::lit("\u{0915}\u{200C}\u{094D}\u{0915}");
        assert!(
            rt::text::grapheme_count(&zwnj_before) == 1
                && rt::text::next_grapheme(&zwnj_before, 0) == 12
        );
        let zwnj_after: Str = Str::lit("\u{0915}\u{094D}\u{200C}\u{0915}");
        assert!(
            rt::text::grapheme_count(&zwnj_after) == 2
                && rt::text::next_grapheme(&zwnj_after, 0) == 9
        );
        // Valid conjuncts: simple, with nukta + ZWJ, and chained triple conjunct.
        // Valid conjuncts: simple, with nukta + ZWJ, and chained triple conjunct.
        assert_eq!(rt::text::grapheme_count("\u{0915}\u{094D}\u{0915}"), 1);
        assert_eq!(
            rt::text::grapheme_count("\u{0915}\u{093C}\u{094D}\u{200D}\u{0915}"),
            1
        );
        assert_eq!(
            rt::text::grapheme_count("\u{0915}\u{094D}\u{0915}\u{094D}\u{0915}"),
            1
        );
        assert_eq!(rt::text::grapheme_count("\u{0915}\u{0915}"), 2);
        // Documented char_width exceptions: U+00AD soft hyphen = 1, Hangul medial Jamo U+1161 = 0.
        // Documented char_width exceptions: U+00AD soft hyphen = 1, Hangul medial Jamo U+1161 = 0.
        assert_eq!(rt::text::char_width(rt::text::Char(0x00AD)), 1);
        assert_eq!(rt::text::char_width(rt::text::Char(0x1161)), 0);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_cluster_in_and_str_width_range_keep_full_width_when_vs16_crosses_limit() {
    rt::testing::check(|| {
        let hash_vs16: Str = Str::lit("#\u{FE0F}");
        let c: Cluster = rt::text::cluster_in(&hash_vs16, 0, 1);
        assert!(c.end == 1 && c.width == 2);
        assert_eq!(rt::text::str_width_range(&hash_vs16, 0, 1), 2);
        let run_vs16: Str = Str::lit("1234567#\u{FE0F}");
        assert_eq!(rt::text::str_width_range(&run_vs16, 0, 8), 9);
        assert_eq!(rt::text::str_width_range("ab\u{6F22}", 0, 2), 2);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_table_boundaries_and_cross_ascii_case_folding() {
    rt::testing::check(|| {
        assert_eq!(rt::text::char_width(rt::text::Char(0xD7FF)), 1);
        assert_eq!(rt::text::char_width(rt::text::Char(0xE000)), 1);
        assert_eq!(rt::text::char_width(rt::text::Char(0x1FFFF)), 1);
        assert_eq!(rt::text::char_width(rt::text::Char(0x20000)), 2);
        assert_eq!(rt::text::char_width(rt::text::Char(0x2FFFD)), 2);
        assert_eq!(rt::text::char_width(rt::text::Char(0x2FFFE)), 1);
        assert_eq!(rt::text::char_width(rt::text::Char(0x3FFFD)), 2);
        assert_eq!(rt::text::char_width(rt::text::Char(0x3FFFE)), 1);
        assert_eq!(rt::text::char_width(rt::text::Char(0xE0000)), 0);
        assert_eq!(rt::text::char_width(rt::text::Char(0xE0FFF)), 0);
        assert_eq!(rt::text::char_width(rt::text::Char(0xE1000)), 1);
        assert_eq!(rt::text::char_width(rt::text::Char(0x10FFFF)), 1);
        assert!(rt::text::eq_fold("K", "\u{212A}") && rt::text::eq_fold("k", "\u{212A}"));
        assert!(rt::text::eq_fold("S", "\u{017F}") && rt::text::eq_fold("s", "\u{017F}"));
        assert_eq!(rt::text::fold_char(rt::text::Char(0x1E97F)), 0x1E97F);
        assert_eq!(rt::text::fold_char(rt::text::Char(0x1E980)), 0x1E980);
        assert_eq!(rt::text::fold_char(rt::text::Char(0x10FFFF)), 0x10FFFF);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_printable_runs_step_32_bytes_across_ascii_controls_combining_marks_and_wide_scalars() {
    rt::testing::check(|| {
        // A run shorter than the vector, exactly it, one past it, and two runs in a row.
        // A run shorter than the vector, exactly it, one past it, and two runs in a row.
        for &n in [31u64, 32u64, 33u64, 63u64, 64u64, 65u64, 128u64].iter() {
            let s: Str = rt::text::repeat("x", n);
            assert_eq!(rt::text::str_width(&s), n);
            assert_eq!(rt::text::grapheme_count(&s), n);
        }
        // A control right after a full run is its own zero-width cluster.
        // A control right after a full run is its own zero-width cluster.
        let ctl: Str = rt::str_concat(&rt::text::repeat("x", 32), "\n");
        assert!(rt::text::str_width(&ctl) == 32 && rt::text::grapheme_count(&ctl) == 33);
        // A combining mark right after a full run still joins the last base: one more cell is not added.
        // A combining mark right after a full run still joins the last base: one more cell is not added.
        let comb: Str = rt::str_concat(&rt::text::repeat("x", 32), "\u{301}");
        assert!(rt::text::str_width(&comb) == 32 && rt::text::grapheme_count(&comb) == 32);
        // Two combining marks and a wide scalar after a 64-byte run.
        // Two combining marks and a wide scalar after a 64-byte run.
        let marks: Str = rt::str_concat(&rt::text::repeat("x", 64), "e\u{301}\u{327}");
        assert!(rt::text::str_width(&marks) == 65 && rt::text::grapheme_count(&marks) == 65);
        // Wide scalars and an emoji past full runs keep their own cells.
        // Wide scalars and an emoji past full runs keep their own cells.
        let wide: Str = rt::str_concat(&rt::text::repeat("x", 64), "\u{65e5}\u{672c}\u{8a9e}");
        assert!(rt::text::str_width(&wide) == 70 && rt::text::grapheme_count(&wide) == 67);
        let emoji: Str = rt::str_concat(&rt::text::repeat("x", 33), "\u{1f600}");
        assert!(rt::text::str_width(&emoji) == 35 && rt::text::grapheme_count(&emoji) == 34);
        // A measured range that ends inside a run, at its end and past it.
        // A measured range that ends inside a run, at its end and past it.
        assert_eq!(rt::text::str_width_range(&wide, 0, 40), 40);
        assert_eq!(rt::text::str_width_range(&wide, 0, 64), 64);
        assert_eq!(rt::text::str_width_range(&wide, 0, 67), 66);
        assert_eq!(rt::text::str_width_range(&wide, 31, 64), 33);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_display_width_handles_c0_c1_del_zwsp_fitzpatrick_modifiers_prepend_wide_flags_and_dangling_zwj()
 {
    rt::testing::check(|| {
        // C0 (0x00..0x1F), DEL (0x7F), C1 (0x80..0x9F), ZWSP (U+200B) all have width 0.
        // C0 (0x00..0x1F), DEL (0x7F), C1 (0x80..0x9F), ZWSP (U+200B) all have width 0.
        for c in 0u32..32 {
            assert_eq!(rt::text::char_width(rt::text::Char(c)), 0);
        }
        assert_eq!(rt::text::char_width(rt::text::Char(0x7F)), 0);
        for c in 0x80u32..0xA0 {
            assert_eq!(rt::text::char_width(rt::text::Char(c)), 0);
        }
        assert_eq!(rt::text::char_width(rt::text::Char(0x200B)), 0);
        // Dangling ZWJ after text-default emoji must NOT widen to 2.
        // Dangling ZWJ after text-default emoji must NOT widen to 2.
        assert_eq!(rt::text::grapheme_width("\u{2764}\u{200D}"), 1);
        assert!(
            rt::text::grapheme_count("\u{2600}\u{200D}a") == 2
                && rt::text::str_width("\u{2600}\u{200D}a") == 2
        );
        // Joined emoji ZWJ sequence (including two text-default emoji) DOES widen to 2.
        // Joined emoji ZWJ sequence (including two text-default emoji) DOES widen to 2.
        assert_eq!(rt::text::grapheme_width("\u{2764}\u{200D}\u{1F525}"), 2);
        assert_eq!(rt::text::grapheme_width("\u{2764}\u{200D}\u{2620}"), 2);
        assert_eq!(
            rt::text::grapheme_count(
                "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}"
            ),
            1
        );
        assert_eq!(
            rt::text::str_width("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}"),
            2
        );
        // Text-default emoji base + Fitzpatrick skin-tone modifiers widen to 2; ASCII + modifier stays 1.
        // Text-default emoji base + Fitzpatrick skin-tone modifiers widen to 2; ASCII + modifier stays 1.
        assert_eq!(rt::text::grapheme_width("\u{261D}\u{1F3FB}"), 2);
        assert_eq!(rt::text::grapheme_width("\u{26F9}\u{1F3FC}"), 2);
        assert_eq!(rt::text::grapheme_width("\u{270C}\u{1F3FD}"), 2);
        assert_eq!(rt::text::grapheme_width("\u{270D}\u{1F3FE}"), 2);
        assert_eq!(rt::text::grapheme_width("\u{1F590}\u{1F3FF}"), 2);
        assert_eq!(rt::text::grapheme_width("a\u{1F3FB}"), 1);
        // Prepend (U+0600, width 1) joined to wide scalar, emoji, chained Prepend, or emoji ZWJ widens to 2.
        // Prepend (U+0600, width 1) joined to wide scalar, emoji, chained Prepend, or emoji ZWJ widens to 2.
        assert!(
            rt::text::grapheme_count("\u{0600}\u{6F22}") == 1
                && rt::text::str_width("\u{0600}\u{6F22}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{0600}\u{0600}\u{6F22}") == 1
                && rt::text::str_width("\u{0600}\u{0600}\u{6F22}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{0600}\u{1F600}") == 1
                && rt::text::str_width("\u{0600}\u{1F600}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{0600}\u{2764}\u{200D}\u{1F525}") == 1
                && rt::text::str_width("\u{0600}\u{2764}\u{200D}\u{1F525}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{0600}\u{261D}\u{1F3FB}") == 1
                && rt::text::str_width("\u{0600}\u{261D}\u{1F3FB}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{0600}a") == 1 && rt::text::str_width("\u{0600}a") == 1
        );
        // VS15, VS16, keycap, Hangul L+V+T, and 1..4 regional indicators.
        // VS15, VS16, keycap, Hangul L+V+T, and 1..4 regional indicators.
        assert_eq!(rt::text::grapheme_width("\u{2764}\u{FE0E}"), 1);
        assert_eq!(rt::text::grapheme_width("\u{2764}\u{FE0F}"), 2);
        assert_eq!(rt::text::grapheme_width("#\u{FE0F}\u{20E3}"), 2);
        assert!(
            rt::text::grapheme_count("\u{1100}\u{1161}\u{11A8}") == 1
                && rt::text::str_width("\u{1100}\u{1161}\u{11A8}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{1F1FA}") == 1 && rt::text::str_width("\u{1F1FA}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{1F1FA}\u{1F1F8}") == 1
                && rt::text::str_width("\u{1F1FA}\u{1F1F8}") == 2
        );
        assert!(
            rt::text::grapheme_count("\u{1F1FA}\u{1F1F8}\u{1F1EF}") == 2
                && rt::text::str_width("\u{1F1FA}\u{1F1F8}\u{1F1EF}") == 4
        );
        assert!(
            rt::text::grapheme_count("\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}") == 2
                && rt::text::str_width("\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}") == 4
        );
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn cluster_bounded_and_decode_char_bounded_never_read_bytes_past_mid_codepoint_limit() {
    rt::testing::check(|| {
        // Mid-UTF-8 codepoint cuts on trailing modifiers
        // Mid-UTF-8 codepoint cuts on trailing modifiers
        let c1: Cluster = rt::text::cluster_bounded("#\u{FE0F}", 0, 2);
        assert!(c1.end == 1 && c1.width == 1);
        let c2: Cluster = rt::text::cluster_bounded("#\u{FE0E}", 0, 3);
        let c3: Cluster = rt::text::cluster_bounded("#\u{FE0F}", 0, 3);
        assert!(c2.end == c3.end && c2.width == c3.width && c3.end == 1 && c3.width == 1);
        let c4: Cluster = rt::text::cluster_bounded("\u{2764}\u{FE0F}", 0, 4);
        assert!(c4.end == 3 && c4.width == 1);
        let c5: Cluster = rt::text::cluster_bounded("e\u{0301}\u{FE0F}", 0, 4);
        assert!(c5.end == 3 && c5.width == 1);
        let c6: Cluster = rt::text::cluster_bounded("a\u{0301}", 0, 2);
        assert!(c6.end == 1 && c6.width == 1);
        // Cut inside the first scalar: lone 0xE4 decodes to U+FFFD (width 1), identical regardless of excluded bytes
        // Cut inside the first scalar: lone 0xE4 decodes to U+FFFD (width 1), identical regardless of excluded bytes
        let c7: Cluster = rt::text::cluster_bounded("\u{4E2D}", 0, 1);
        assert!(c7.end == 1 && c7.width == 1);
        let c8: Cluster = rt::text::cluster_bounded("\u{4E00}", 0, 1);
        assert!(c8.end == c7.end && c8.width == c7.width);
        // Boundary/clamping cases: at >= limit, limit > s.len, at > s.len, stray continuation byte
        // Boundary/clamping cases: at >= limit, limit > s.len, at > s.len, stray continuation byte
        let ce1: Cluster = rt::text::cluster_bounded("abc", 2, 2);
        assert!(ce1.end == 2 && ce1.width == 0);
        let ce2: Cluster = rt::text::cluster_bounded("abc", 3, 1);
        assert!(ce2.end == 1 && ce2.width == 0);
        let ce3: Cluster = rt::text::cluster_bounded("a", 0, 99);
        assert!(ce3.end == 1 && ce3.width == 1);
        let ce4: Cluster = rt::text::cluster_bounded("a", 50, 99);
        assert!(ce4.end == 1 && ce4.width == 0);
        let d_cont: Decoded = rt::text::decode_char_bounded("\u{4E2D}", 1, 2);
        assert!(d_cont.c == rt::text::Char(65533) && d_cont.len == 1);
        let d_empty: Decoded = rt::text::decode_char_bounded("a", 1, 1);
        assert_eq!(d_empty.len, 0);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn char_start_before_walks_backward_across_1_to_4_byte_utf_8_scalar_boundaries() {
    rt::testing::check(|| {
        let s: Str = Str::lit(
            "a\u{007F}\u{0080}\u{07FF}\u{0800}\u{D7FF}\u{E000}\u{FFFF}\u{10000}\u{10FFFF}",
        );
        assert_eq!(s.len() as u64, 26);
        assert_eq!(rt::text::char_start_before(&s, 26), 22);
        assert_eq!(rt::text::char_start_before(&s, 22), 18);
        assert_eq!(rt::text::char_start_before(&s, 18), 15);
        assert_eq!(rt::text::char_start_before(&s, 15), 12);
        assert_eq!(rt::text::char_start_before(&s, 12), 9);
        assert_eq!(rt::text::char_start_before(&s, 9), 6);
        assert_eq!(rt::text::char_start_before(&s, 6), 4);
        assert_eq!(rt::text::char_start_before(&s, 4), 2);
        assert_eq!(rt::text::char_start_before(&s, 2), 1);
        assert_eq!(rt::text::char_start_before(&s, 1), 0);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn char_start_before_traps_requires_violation_at_zero_past_end_or_mid_scalar() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::text::char_start_before("", 0);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::text::char_start_before("a", 0);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::text::char_start_before("a", 2);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::text::char_start_before("é", 1);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::text::char_start_before("€", 1);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::text::char_start_before("€", 2);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::text::char_start_before("😀", 2);
        });
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_grapheme_width_and_case_fold_queries_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut long_s: Str = Str::with_capacity(64);
        let mut long_fold: Str = Str::with_capacity(64);
        long_s.push_str("aé 중😀 hello-world-beyond-inline-24");
        long_fold.push_str("AÉ 중😀 HELLO-WORLD-BEYOND-INLINE-24");
        assert!(long_s.len() >= 24 && long_fold.len() >= 24);
        assert!(rt::unicode_zero_alloc_check(&long_s, &long_fold));
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_is_alphabetic_and_is_alphanumeric_classify_ascii_latin_1_scripts_digits_and_punctuation()
{
    rt::testing::check(|| {
        assert!(
            (*rt::UNI_CONST_ALPHA_A) && (*rt::UNI_CONST_ALPHA_CJK) && !(*rt::UNI_CONST_ALPHA_ZERO)
        );
        assert!(
            (*rt::UNI_CONST_ALNUM_ZERO)
                && (*rt::UNI_CONST_ALNUM_ARABIC)
                && (*rt::UNI_CONST_ALNUM_SUP2)
                && !(*rt::UNI_CONST_ALNUM_USCORE)
        );
        // Full ASCII + Latin-1 agreement with ASCII helpers and decoded range tables.
        // Full ASCII + Latin-1 agreement with ASCII helpers and decoded range tables.
        for cp in 0u32..256 {
            let c: u32 = rt::text::Char(cp);
            let alpha: bool = rt::text::is_alphabetic(c);
            let alnum: bool = rt::text::is_alphanumeric(c);
            let tbl_alpha: bool = rt::ucd_range_contains(
                &rt::UNI_ALPHABETIC,
                rt::UNI_ALPHA_CHK_CP,
                rt::UNI_ALPHA_CHK_OFF,
                cp,
            );
            let tbl_num: bool = rt::ucd_range_contains(
                &rt::UNI_NUMERIC,
                rt::UNI_NUM_CHK_CP,
                rt::UNI_NUM_CHK_OFF,
                cp,
            );
            assert!(alpha == tbl_alpha);
            assert!(alnum == (tbl_alpha || tbl_num));
            if cp < 128 {
                assert!(alpha == (cp as u8).is_ascii_alphabetic());
                assert!(alnum == rt::text::is_ascii_alnum(cp as u8));
            }
        }
        // Latin-1 edge scalars: ª µ º, ² ³ ¹ ¼ ½ ¾, × ÷, accented letters, ß, ÿ.
        // Latin-1 edge scalars: ª µ º, ² ³ ¹ ¼ ½ ¾, × ÷, accented letters, ß, ÿ.
        // Greek
        // Cyrillic
        // Hebrew, Arabic, Devanagari (incl. Other_Alphabetic vowel sign)
        // Roman numeral (Nl, also Alphabetic), circled letter, Kelvin sign
        // Kana, CJK, Hangul, Unicode 18 additions
        let alpha_yes: [u32; 42] = [
            0x00AA, 0x00B5, 0x00BA, 0x00C0, 0x00D6, 0x00D8, 0x00DF, 0x00E9, 0x00F6, 0x00F8, 0x00FF,
            0x017F, 0x0295, 0x0345, 0x0391, 0x03A9, 0x03B1, 0x03C2, 0x03C9, 0x0401, 0x0410, 0x042F,
            0x0430, 0x044F, 0x0451, 0x05D0, 0x0627, 0x0915, 0x093E, 0x212A, 0x2160, 0x24B6, 0x3042,
            0x30A2, 0x3400, 0x4E2D, 0x9FFF, 0xAC00, 0xD7A3, 0x16EA0, 0x20000, 0x3FC3F,
        ];
        for &cp in alpha_yes.iter() {
            let c: u32 = rt::text::Char(cp);
            assert!(rt::text::is_alphabetic(c) && rt::text::is_alphanumeric(c));
        }
        // Numeric scalars that are NOT Alphabetic (Nd and No).
        // Numeric scalars that are NOT Alphabetic (Nd and No).
        let num_only: [u32; 16] = [
            0x0030, 0x0039, 0x00B2, 0x00B3, 0x00B9, 0x00BC, 0x00BD, 0x00BE, 0x0660, 0x0669, 0x0966,
            0x096F, 0x2460, 0xFF10, 0xFF19, 0x1FBF9,
        ];
        for &cp in num_only.iter() {
            let c: u32 = rt::text::Char(cp);
            assert!(!rt::text::is_alphabetic(c) && rt::text::is_alphanumeric(c));
        }
        // Controls, whitespace, punctuation, symbols, non-alphabetic marks, boundaries, emoji.
        // Controls, whitespace, punctuation, symbols, non-alphabetic marks, boundaries, emoji.
        let neither: [u32; 28] = [
            0x0000, 0x001F, 0x0020, 0x0021, 0x002D, 0x002E, 0x002F, 0x005F, 0x007F, 0x00A0, 0x00D7,
            0x00F7, 0x0301, 0x200B, 0x200D, 0x2014, 0x20AC, 0x3000, 0x3001, 0x3002, 0xD7A4, 0xD7FC,
            0xD7FF, 0xE000, 0xFF3F, 0xFFFD, 0x1F600, 0x10FFFF,
        ];
        for &cp in neither.iter() {
            let c: u32 = rt::text::Char(cp);
            assert!(!rt::text::is_alphabetic(c) && !rt::text::is_alphanumeric(c));
        }
        assert!(!rt::text::is_alphanumeric(rt::text::Char(0x1FBFA)));
        assert!(!rt::text::is_alphanumeric(rt::text::Char(0x3FC40)));
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_alphabetic_and_numeric_tables_satisfy_invariants_and_agree_with_case_and_whitespace() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::unicode_version(), "18.0.0");
        assert!(rt::UNI_NUMERIC_MAX <= rt::UNI_ALPHA_MAX);
        assert_eq!(
            rt::ucd_verify_table(
                &rt::UNI_ALPHABETIC,
                rt::UNI_ALPHA_CHK_CP,
                rt::UNI_ALPHA_CHK_OFF,
                1853,
                775,
                160254,
                rt::UNI_ALPHA_MAX,
                0x18b85c62b9ea676d
            ),
            0
        );
        assert_eq!(
            rt::ucd_verify_table(
                &rt::UNI_NUMERIC,
                rt::UNI_NUM_CHK_CP,
                rt::UNI_NUM_CHK_OFF,
                430,
                148,
                2247,
                rt::UNI_NUMERIC_MAX,
                0xa733fa9ca1fa416a
            ),
            0
        );
        // Every scalar with a simple case mapping (UNI_CASE covers < 125312) is Alphabetic, and every
        // White_Space scalar (all <= 12288) is not alphanumeric.
        // Every scalar with a simple case mapping (UNI_CASE covers < 125312) is Alphabetic, and every
        // White_Space scalar (all <= 12288) is not alphanumeric.
        for cp in 0u32..125312 {
            if cp >= 0xD800 && cp <= 0xDFFF {
                continue;
            }
            let c: u32 = rt::text::Char(cp);
            if rt::text::fold_char(c) != c
                || rt::text::lower_char(c) != c
                || rt::text::upper_char(c) != c
            {
                assert!(rt::text::is_alphabetic(c) && rt::text::is_alphanumeric(c));
            }
            if rt::text::is_whitespace(c) {
                assert!(!rt::text::is_alphabetic(c) && !rt::text::is_alphanumeric(c));
            }
        }
        // Surrogates and out-of-range code points return false from the backing helpers and decode lossily to U+FFFD.
        // Surrogates and out-of-range code points return false from the backing helpers and decode lossily to U+FFFD.
        for surr in 0xD800u32..0xE000 {
            assert!(!rt::is_alphabetic_u32(surr) && !rt::is_alphanumeric_u32(surr));
        }
        let oob: [u32; 4] = [0x11_0000, 0x11_0001, 0x7FFF_FFFF, u32::MAX];
        for &bad in oob.iter() {
            assert!(!rt::is_alphabetic_u32(bad) && !rt::is_alphanumeric_u32(bad));
        }
        assert!(!rt::text::is_alphanumeric(rt::text::scalar_char(
            3, 3, 0xD800, true
        )));
        assert!(!rt::text::is_alphanumeric(rt::text::scalar_char(
            4, 4, 0x11_0000, true
        )));
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_char_traps_on_surrogates_and_out_of_range_code_points() {
    rt::testing::check(|| {
        let bad_cps: [u32; 4] = [0xD800, 0xDFFF, 0x11_0000, u32::MAX];
        for &bad in bad_cps.iter() {
            rt::testing::expect_trap(|| {
                let _ = rt::text::Char(bad);
            });
        }
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn next_grapheme_bytes_and_prev_grapheme_bytes_match_str_walkers_across_valid_utf_8_and_const_eval()
{
    rt::testing::check(|| {
        assert!((*rt::NGB_ASCII) == 1 && (*rt::NGB_CRLF) == 2 && (*rt::NGB_COMB) == 3);
        assert!((*rt::NGB_BYTES_BAD) == 1 && (*rt::NGB_BYTES_OOB) == 1);
        assert!((*rt::PGB_CRLF) == 1 && (*rt::PGB_BYTES_BAD) == 1);
        let empty: &[u8] = &[];
        assert_eq!(rt::text::next_grapheme_bytes(empty, 0), 0);
        assert_eq!(rt::text::next_grapheme_bytes(empty, 1), 0);
        assert_eq!(rt::text::next_grapheme_bytes(empty, u64::MAX), 0);
        assert_eq!(rt::text::prev_grapheme_bytes(empty, 0), 0);
        assert_eq!(rt::text::prev_grapheme_bytes(empty, 1), 0);
        assert_eq!(rt::text::prev_grapheme_bytes(empty, u64::MAX), 0);
        let samples: [Str; 26] = [
            Str::new(),
            Str::lit("a"),
            Str::lit("hello world"),
            Str::lit("\u{0000}\t\u{007F}"),
            Str::lit("\r\n"),
            Str::lit("\r"),
            Str::lit("\n"),
            Str::lit("a\r\nb\r\r\n\n\r"),
            Str::lit("\r\u{0301}"),
            Str::lit("\n\u{0301}"),
            Str::lit("e\u{0301}"),
            Str::lit("a\u{0301}\u{0302}z"),
            Str::lit("\u{1F469}\u{200D}\u{1F680}"),
            Str::lit("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}x"),
            Str::lit("\u{1F1FA}"),
            Str::lit("\u{1F1FA}\u{1F1F8}"),
            Str::lit("\u{1F1FA}\u{1F1F8}\u{1F1EF}"),
            Str::lit("\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}"),
            Str::lit("\u{1100}\u{1161}\u{11A8}"),
            Str::lit("\u{AC00}\u{11A8}"),
            Str::lit("\u{0915}\u{094D}\u{0937}"),
            Str::lit("\u{0915}\u{093C}\u{094D}\u{200D}\u{0915}\u{0915}\u{094D}\u{200C}\u{0915}"),
            Str::lit("\u{0600}a\u{0600}\u{6F22}\u{0600}\r"),
            Str::lit("#\u{FE0F}#\u{FE0F}\u{20E3}\u{2764}\u{FE0F}"),
            Str::lit("\u{FFFD}\u{FFFD}\u{0301}"),
            Str::lit(
                "a\u{0301}\u{0302}\u{0303}\u{0304}\u{0305}\u{0306}\u{0307}\u{0308}\u{0309}\u{030A}\u{030B}\u{030C}z",
            ),
        ];
        for s in samples.iter() {
            rt::assert_grapheme_bytes_parity_zero_alloc(s);
        }
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn next_grapheme_bytes_and_prev_grapheme_bytes_isolate_every_malformed_utf_8_byte() {
    rt::testing::check(|| {
        // Lone continuation and invalid lead bytes.
        // Lone continuation and invalid lead bytes.
        rt::assert_grapheme_bytes_clusters(&[0x80], &[1]);
        rt::assert_grapheme_bytes_clusters(&[0x80, 0xBF], &[1, 2]);
        rt::assert_grapheme_bytes_clusters(&[0xFF], &[1]);
        rt::assert_grapheme_bytes_clusters(&[0xC0, 0xC1, 0xF5, 0xFF], &[1, 2, 3, 4]);
        // Truncated 2-, 3-, and 4-byte sequences at EOF, before ASCII, before combining mark, and before ZWJ.
        // Truncated 2-, 3-, and 4-byte sequences at EOF, before ASCII, before combining mark, and before ZWJ.
        rt::assert_grapheme_bytes_clusters(&[0xC3], &[1]);
        rt::assert_grapheme_bytes_clusters(&[0xC3, 0x61], &[1, 2]);
        rt::assert_grapheme_bytes_clusters(&[0xC3, 0xCC, 0x81], &[1, 3]);
        rt::assert_grapheme_bytes_clusters(&[0xE2, 0x82], &[1, 2]);
        rt::assert_grapheme_bytes_clusters(&[0xE2, 0x82, 0x61], &[1, 2, 3]);
        rt::assert_grapheme_bytes_clusters(&[0xE2, 0x82, 0xCC, 0x81], &[1, 2, 4]);
        rt::assert_grapheme_bytes_clusters(&[0xF0, 0x9F, 0x98], &[1, 2, 3]);
        rt::assert_grapheme_bytes_clusters(&[0xF0, 0x9F, 0x98, 0x61], &[1, 2, 3, 4]);
        rt::assert_grapheme_bytes_clusters(&[0xF0, 0x9F, 0x98, 0xCC, 0x81], &[1, 2, 3, 5]);
        rt::assert_grapheme_bytes_clusters(&[0xF0, 0x9F, 0x80, 0xE2, 0x80, 0x8D], &[1, 2, 3, 6]);
        // Overlong encodings, UTF-16 surrogates, and > U+10FFFF.
        // Overlong encodings, UTF-16 surrogates, and > U+10FFFF.
        rt::assert_grapheme_bytes_clusters(&[0xC0, 0xAF], &[1, 2]);
        rt::assert_grapheme_bytes_clusters(&[0xE0, 0x80, 0xAF], &[1, 2, 3]);
        rt::assert_grapheme_bytes_clusters(&[0xF0, 0x80, 0x80, 0xAF], &[1, 2, 3, 4]);
        rt::assert_grapheme_bytes_clusters(&[0xED, 0xA0, 0x80], &[1, 2, 3]);
        rt::assert_grapheme_bytes_clusters(&[0xED, 0xBF, 0xBF], &[1, 2, 3]);
        rt::assert_grapheme_bytes_clusters(&[0xF4, 0x90, 0x80, 0x80], &[1, 2, 3, 4]);
        // Never merges across or into a neighboring valid grapheme (Extend, CRLF, Prepend, RI).
        // Never merges across or into a neighboring valid grapheme (Extend, CRLF, Prepend, RI).
        rt::assert_grapheme_bytes_clusters(&[0x65, 0xCC, 0x81, 0xFF], &[3, 4]);
        rt::assert_grapheme_bytes_clusters(&[0x65, 0xFF, 0xCC, 0x81], &[1, 2, 4]);
        rt::assert_grapheme_bytes_clusters(&[0x0D, 0xFF, 0x0A], &[1, 2, 3]);
        rt::assert_grapheme_bytes_clusters(&[0xD8, 0x80, 0xFF], &[2, 3]);
        rt::assert_grapheme_bytes_clusters(
            &[0xF0, 0x9F, 0x87, 0xBA, 0xFF, 0xF0, 0x9F, 0x87, 0xB8],
            &[4, 5, 9],
        );
        rt::assert_grapheme_bytes_clusters(&[0xC3, 0xA9, 0x80], &[2, 3]);
        // Validly encoded U+FFFD still participates in UAX #29 (joins Extend), unlike a malformed byte.
        // Validly encoded U+FFFD still participates in UAX #29 (joins Extend), unlike a malformed byte.
        rt::assert_grapheme_bytes_clusters(&[0xEF, 0xBF, 0xBD, 0xCC, 0x81], &[5]);
        rt::assert_grapheme_bytes_clusters(&[0xFF, 0xCC, 0x81], &[1, 3]);
        // Long run of stray continuation bytes stays bounded and steps 1 byte each way.
        // Long run of stray continuation bytes stays bounded and steps 1 byte each way.
        let cont_run: [u8; 64] = [0x80; 64];
        assert_eq!(rt::text::next_grapheme_bytes(&cont_run, 0), 1);
        assert_eq!(rt::text::prev_grapheme_bytes(&cont_run, 64), 63);
        assert_eq!(rt::text::prev_grapheme_bytes(&cont_run, 32), 31);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn unicode_ascii_simd_fast_paths_match_across_const_eval_boundaries_crlf_controls_and_case_fold() {
    rt::testing::check(|| {
        assert!(
            (*rt::GC_EMPTY_CONST) == 0
                && (*rt::GC_SHORT_CONST) == 11
                && (*rt::GC_CRLF_CONST) == 4
                && (*rt::GC_LONG_CONST) == 65
        );
        assert!((*rt::SW_SHORT_CONST) == 3 && (*rt::SW_VS16_CONST) == 5);
        assert!((*rt::EF_EQ_CONST) && (*rt::EF_KELVIN_CONST) && !(*rt::EF_ALIAS_CONST));
        assert!(
            rt::text::char_width(rt::text::Char(0)) == 0
                && rt::text::char_width(rt::text::Char(127)) == 0
        );
        assert!(
            rt::text::grapheme_width("a") == 1
                && rt::text::grapheme_width("\n") == 0
                && rt::text::grapheme_width("") == 0
        );
        // Combining mark, VS16, and CRLF at every boundary around 16/32/64/128 bytes.
        // Combining mark, VS16, and CRLF at every boundary around 16/32/64/128 bytes.
        let mut ok_all: bool = true;
        for &off in [
            0u64, 1u64, 2u64, 3u64, 4u64, 7u64, 8u64, 15u64, 16u64, 17u64, 31u64, 32u64, 33u64,
            63u64, 64u64, 65u64, 127u64, 128u64, 129u64,
        ]
        .iter()
        {
            let pre: Str = rt::text::repeat("a", off);
            let s_comb: Str = rt::str_concat(&pre, "\u{0301}");
            let want_gc: u64 = if off == 0 { 1 } else { off };
            if rt::text::grapheme_count(&s_comb) != want_gc || rt::text::str_width(&s_comb) != off {
                ok_all = false;
            }
            let s_crlf: Str = rt::str_concat(&pre, "\r\n\u{0301}");
            if rt::text::grapheme_count(&s_crlf) != off + 2 || rt::text::str_width(&s_crlf) != off {
                ok_all = false;
            }
            let s_vs16: Str = rt::str_concat(&pre, "#\u{FE0F}x");
            if rt::text::str_width_range(&s_vs16, 0, off + 1) != off + 2 {
                ok_all = false;
            }
            if rt::text::grapheme_count(&rt::str_concat(&pre, "\n\t\r\n")) != off + 3 {
                ok_all = false;
            }
            if rt::text::str_width(&rt::str_concat(&pre, "\n\t\r\n")) != off {
                ok_all = false;
            }
            let up: Str = rt::text::repeat("A", off);
            if !rt::text::eq_fold(&pre, &up) || rt::text::eq_fold(&pre, &rt::str_concat(&up, "x")) {
                ok_all = false;
            }
            if !rt::text::eq_fold(&rt::str_concat(&pre, "k"), &rt::str_concat(&up, "\u{212A}")) {
                ok_all = false;
            }
            if !rt::text::eq_fold(&rt::str_concat(&pre, "s"), &rt::str_concat(&up, "\u{017F}")) {
                ok_all = false;
            }
            if rt::text::eq_fold(
                &rt::str_concat(&pre, "ss"),
                &rt::str_concat(&up, "\u{00DF}"),
            ) {
                ok_all = false;
            }
            if rt::text::eq_fold(&rt::str_concat(&pre, "["), &rt::str_concat(&up, "{")) {
                ok_all = false;
            }
            if rt::text::eq_fold(&rt::str_concat(&pre, "@"), &rt::str_concat(&up, "`")) {
                ok_all = false;
            }
        }
        // ucd_vdigit LUT agrees with non-ASCII byte fallback (>= 128 -> 63).
        // ucd_vdigit LUT agrees with non-ASCII byte fallback (>= 128 -> 63).
        for b in 128u64..256 {
            if rt::ucd_vdigit(b as u8) != 63 {
                ok_all = false;
            }
        }
        assert!(ok_all);
        // prev_grapheme handles LF, CRLF, and control after non-ASCII directly.
        // prev_grapheme handles LF, CRLF, and control after non-ASCII directly.
        assert_eq!(rt::text::prev_grapheme("a\r\n", 3), 1);
        assert_eq!(rt::text::prev_grapheme("a\n", 2), 1);
        assert_eq!(rt::text::prev_grapheme("\u{0600}\t", 3), 2);
        assert_eq!(rt::text::prev_grapheme("\u{0600}\n", 3), 2);
        Ok(())
    });
}

// std/unicode_tests.blood
#[test]
#[cfg(test)]
fn kirat_rai_vowel_signs_have_width_1_while_keeping_gcb_v_and_hangul_width_0() {
    rt::testing::check(|| {
        let word = "\u{16D43}\u{16D63}";
        assert_eq!(rt::text::grapheme_count(word), 2);
        assert_eq!(rt::text::str_width(word), 2);
        assert_eq!(rt::text::str_width_range(word, 0, word.len() as u64), 2);
        let cluster = rt::text::cluster_at(word, 4);
        assert_eq!(cluster.width, 1);
        assert_eq!(cluster.end, 8);
        assert_eq!(rt::text::cluster_bounded(word, 4, 8).width, 1);
        assert_eq!(rt::text::cluster_in(word, 4, 8).width, 1);
        // All five edited scalars stay GCB=V (join Hangul L and V, break after Other) with width 1.
        // All five edited scalars stay GCB=V (join Hangul L and V, break after Other) with width 1.
        for &vowel in [
            "\u{16D63}",
            "\u{16D67}",
            "\u{16D68}",
            "\u{16D69}",
            "\u{16D6A}",
        ]
        .iter()
        {
            assert_eq!(rt::text::str_width(vowel), 1);
            assert_eq!(rt::text::grapheme_width(vowel), 1);
            assert_eq!(
                rt::text::grapheme_count(&rt::text(&[&"\u{1100}", &vowel])),
                1
            );
            assert_eq!(
                rt::text::grapheme_count(&rt::text(&[&"\u{1161}", &vowel])),
                1
            );
            assert_eq!(
                rt::text::grapheme_count(&rt::text(&[&"\u{16D43}", &vowel])),
                2
            );
            assert_eq!(rt::text::str_width(&rt::text(&[&"\u{16D43}", &vowel])), 2);
        }
        // U+16D68 decomposes to U+16D67 + U+16D67; GCB=V keeps them in one 1-cell cluster (GB7).
        // U+16D68 decomposes to U+16D67 + U+16D67; GCB=V keeps them in one 1-cell cluster (GB7).
        let pair = "\u{16D67}\u{16D67}";
        assert_eq!(rt::text::grapheme_count(pair), 1);
        assert_eq!(rt::text::str_width(pair), 1);
        assert_eq!(rt::text::grapheme_width(pair), 1);
        assert_eq!(rt::text::next_grapheme(pair, 0), 8);
        assert_eq!(rt::text::prev_grapheme(pair, 8), 0);
        // Full 64-entry U+16D40..U+16D7F chunk, overlapping U+13440..U+1347F tail, and Hangul V.
        // Full 64-entry U+16D40..U+16D7F chunk, overlapping U+13440..U+1347F tail, and Hangul V.
        for cp in 0x16D40u32..0x16D80 {
            assert_eq!(rt::text::char_width(rt::text::Char(cp)), 1);
        }
        assert_eq!(rt::text::char_width(rt::text::Char(0x1347F)), 1);
        for cp in 0x1160u32..0x11A8 {
            assert_eq!(rt::text::char_width(rt::text::Char(cp)), 0);
        }
        for cp in 0xD7B0u32..0xD7C7 {
            assert_eq!(rt::text::char_width(rt::text::Char(cp)), 0);
        }
        Ok(())
    });
}
