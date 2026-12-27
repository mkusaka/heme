//! Translated from `std.tests.text`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text_tests.blood
#[test]
#[cfg(test)]
fn tape_builds_inline_and_heap_strings() {
    fn run(seed: u64, random: &mut rt::Tape) -> TestResult {
        rt::text_tests::check_repeated_string(random);
        Ok(())
    }
    rt::testing::check(|| {
        (0..8).try_for_each(|seed| {
            let (w, mut t) = rt::testing::case_words(seed, &[]);
            run(seed, &mut t)
        })
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn seed_builds_inline_and_heap_strings() {
    fn run(seed: u64) -> TestResult {
        let mut random = Tape::fresh(seed);
        rt::text_tests::check_repeated_string(&mut random);
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn lines_splits_at_every_ending_and_drops_one_carriage_return() {
    rt::testing::check(|| {
        let ls: Vec<Str> = rt::text::lines("a\r\nb\nc\r\nd\r");
        assert_eq!(ls.len() as u64, 4);
        assert!(ls[0] == "a" && ls[1] == "b" && ls[2] == "c" && ls[3] == "d");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn lines_of_empty_text_one_newline_and_a_final_newline() {
    rt::testing::check(|| {
        assert_eq!(rt::text::lines("").len() as u64, 0);
        let one: Vec<Str> = rt::text::lines("\n");
        assert!(one.len() == 1 && one[0].is_empty());
        let two: Vec<Str> = rt::text::lines("x\n");
        assert!(two.len() == 1 && two[0] == "x");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn lines_reads_a_line_that_crosses_a_word_boundary_whole() {
    rt::testing::check(|| {
        let long: Str =
            Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789");
        let text: Str = rt::text(&[&long, &"\n", &long, &"\n"]);
        let ls: Vec<Str> = rt::text::lines(&text);
        assert_eq!(ls.len() as u64, 2);
        assert!(ls[0].len() == long.len() && ls[1] == long);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn find_from_finds_a_one_byte_needle_in_every_word_and_reports_none() {
    rt::testing::check(|| {
        let s: Str = Str::lit("0123456789abcdefg");
        assert_eq!(rt::text::find_from(&s, "g", 0).unwrap_or(99), 16);
        assert_eq!(rt::text::find_from(&s, "0", 0).unwrap_or(99), 0);
        assert_eq!(rt::text::find_from(&s, "a", 8).unwrap_or(99), 10);
        assert_eq!(rt::text::find_from(&s, "g", 16).unwrap_or(99), 16);
        assert_eq!(rt::text::find_from(&s, "g", 17).unwrap_or(99), 99);
        assert_eq!(rt::text::find_from(&s, "z", 0).unwrap_or(99), 99);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn find_from_still_reads_a_longer_needle_and_an_empty_one_at_the_start() {
    rt::testing::check(|| {
        assert_eq!(rt::text::find_from("abcabc", "bc", 2).unwrap_or(99), 4);
        assert_eq!(rt::text::find_from("abc", "cab", 0).unwrap_or(99), 99);
        assert_eq!(rt::text::find_from("abc", "", 1).unwrap_or(99), 1);
        Ok(())
    });
}

// std/text_tests.blood
/// `find_from` and `contains` go through `find_sub_in`, so every needle shape it handles reaches
/// them: a multibyte needle, one behind `from`, one missing, the empty needle at and past the end,
/// and a `from` past the string.
#[test]
#[cfg(test)]
fn find_from_and_contains_route_multibyte_empty_and_out_of_range_needles_the_same_way() {
    rt::testing::check(|| {
        let s: Str = Str::lit("héllo wörld €x");
        assert_eq!(s.len() as u64, 18);
        assert_eq!(rt::text::find_from(&s, "wörld", 0).unwrap_or(99), 7);
        assert_eq!(rt::text::find_from(&s, "€", 0).unwrap_or(99), 14);
        assert_eq!(rt::text::find_from(&s, "xyz", 0).unwrap_or(99), 99);
        assert_eq!(rt::text::find_from(&s, "", 0).unwrap_or(99), 0);
        assert_eq!(
            rt::text::find_from(&s, "", s.len() as u64).unwrap_or(99),
            s.len() as u64
        );
        assert_eq!(rt::text::find_from(&s, "x", 20).unwrap_or(99), 99);
        assert_eq!(rt::text::find_from(&s, "wörld", 8).unwrap_or(99), 99);
        assert!(s.contains("wörld") && s.contains("€") && s.contains(""));
        assert!(
            !s.contains("zz") && !s.contains("wörlds") && !s.contains(&*rt::str_concat(&s, "z"))
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_u64_appends_every_width_of_decimal() {
    rt::testing::check(|| {
        let mut s: Str = Str::new();
        rt::text::push_u64(&mut s, 0);
        rt::text::push_u64(&mut s, 7);
        rt::text::push_u64(&mut s, 10);
        rt::text::push_u64(&mut s, 999);
        rt::text::push_u64(&mut s, 1000);
        rt::text::push_u64(&mut s, 4294967296);
        rt::text::push_u64(&mut s, 18446744073709551615);
        assert_eq!(&*s, "07109991000429496729618446744073709551615");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_i64_keeps_the_sign_and_the_most_negative_value() {
    rt::testing::check(|| {
        let mut s: Str = Str::lit("x");
        rt::text::push_i64(&mut s, 0);
        rt::text::push_i64(&mut s, -5);
        rt::text::push_i64(&mut s, -9223372036854775808);
        assert_eq!(&*s, "x0-5-9223372036854775808");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn bytes_eq_follows_the_length_every_word_and_the_tail() {
    rt::testing::check(|| {
        let mut a: Vec<u8> = Vec::new();
        for i in 0u64..100 {
            a.push(i as u8);
        }
        let mut b: Vec<u8> = rt::text_tests::copy_of(&a);
        assert!(rt::bytes::eq(&a, &b));
        assert!(rt::bytes::eq(&a, &a));
        assert!(rt::bytes::eq(&(&a)[..0], &(&b)[..0]));
        assert!(!rt::bytes::eq(&a, &(&b)[..99]));
        b[70] = 0;
        assert!(!rt::bytes::eq(&a, &b));
        b[70] = 70;
        b[99] = 0;
        assert!(!rt::bytes::eq(&a, &b));
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn bytes_eq_compares_a_two_byte_pair_at_every_offset() {
    rt::testing::check(|| {
        let a: Vec<u8> = vec![1, 2];
        let mut b: Vec<u8> = vec![1, 2];
        assert!(rt::bytes::eq(&a, &b));
        b[1] = 3;
        assert!(!rt::bytes::eq(&a, &b));
        Ok(())
    });
}

// std/text_tests.blood
/// A push of 1..16 bytes copies through the emitted ladder (bytes, two words, or one
/// `memcpy`), each length twice so the second one lands in a warm buffer.
#[test]
#[cfg(test)]
fn push_copies_every_length_up_to_16_bytes_out_of_a_warm_buffer() {
    rt::testing::check(|| {
        let src: Str = Str::lit("abcdefghijklmnop");
        for n in 1u64..17 {
            let mut s: Str = Str::new();
            for round in 0u64..2 {
                let piece = &src[..n as usize];
                s.push_str(piece);
            }
            assert_eq!(s.len() as u64, n * 2);
            for i in 0..n * 2 {
                assert_eq!(s.as_bytes()[i as usize], src.as_bytes()[(i % n) as usize]);
            }
            s.push_str("");
            assert_eq!(s.len() as u64, n * 2);
            for i in 0..n * 2 {
                assert_eq!(s.as_bytes()[i as usize], src.as_bytes()[(i % n) as usize]);
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
/// A concat, or a push that outgrows its head's block, copies each half through the runtime's
/// ladder (bytes, overlapping words, or one `memcpy`), so every pair of lengths up to 40 lands.
#[test]
#[cfg(test)]
fn concat_and_a_regrowing_push_copy_every_head_and_tail_length_up_to_40() {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-0123456789+abcdef",
        );
        for n in 0u64..41 {
            for m in 0u64..41 {
                let want = &src[..(n + m) as usize];
                assert_eq!(
                    &*rt::str_concat(&src[..n as usize], &src[n as usize..(n + m) as usize]),
                    AsRef::<str>::as_ref(&want)
                );
                let mut s: Str = Str::new();
                s.push_str(&src[..n as usize]);
                s.push_str(&src[n as usize..(n + m) as usize]);
                assert!(s.len() as u64 == n + m && s == *want);
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn to_str_takes_ascii_past_the_32_byte_step_and_rejects_a_tail_byte() {
    rt::testing::check(|| {
        let mut ascii: Vec<u8> = Vec::new();
        for i in 0u64..70 {
            ascii.push(97);
        }
        let s: Str = bytes_to_str(&ascii).unwrap_or_default();
        assert_eq!(s.len() as u64, 70);
        let mut mixed: Vec<u8> = rt::text_tests::copy_of(&ascii);
        mixed[64] = 195;
        mixed[65] = 169;
        let t: Str = bytes_to_str(&mixed).unwrap_or_default();
        assert_eq!(t.len() as u64, 70);
        mixed[65] = 40;
        assert_eq!(&*bytes_to_str(&mixed).unwrap_or_default(), "");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_handles_swar_8_9_digit_paths_signs_overflow_and_exact_error_offsets() {
    rt::testing::check(|| {
        assert_eq!(rt::num::parse_u64("0").unwrap_or(99), 0);
        assert_eq!(rt::num::parse_u64("+0").unwrap_or(99), 0);
        assert_eq!(rt::num::parse_u64("00000000").unwrap_or(99), 0);
        assert_eq!(rt::num::parse_u64("12345678").unwrap_or(0), 12345678);
        assert_eq!(rt::num::parse_u64("99999999").unwrap_or(0), 99999999);
        assert_eq!(rt::num::parse_u64("000000000").unwrap_or(99), 0);
        assert_eq!(rt::num::parse_u64("123456789").unwrap_or(0), 123456789);
        assert_eq!(rt::num::parse_u64("999999999").unwrap_or(0), 999999999);
        assert_eq!(rt::num::parse_u64("+1234567").unwrap_or(0), 1234567);
        assert_eq!(rt::num::parse_u64("+12345678").unwrap_or(0), 12345678);
        assert_eq!(rt::num::parse_u64("+123456789").unwrap_or(0), 123456789);
        assert_eq!(
            rt::num::parse_u64("9999999999999999999").unwrap_or(0),
            9999999999999999999
        );
        assert_eq!(
            rt::num::parse_u64("+9999999999999999999").unwrap_or(0),
            9999999999999999999
        );
        assert_eq!(
            rt::num::parse_u64("18446744073709551615").unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(
            rt::num::parse_u64("+18446744073709551615").unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(rt::num::parse_u64("0000000000000000000001").unwrap_or(0), 1);
        assert_eq!(rt::text_tests::parse_u64_malformed_at(""), 0);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("+"), 1);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("-0"), 0);
        assert_eq!(
            rt::text_tests::parse_u64_malformed_at("18446744073709551616"),
            -2
        );
        assert_eq!(
            rt::text_tests::parse_u64_malformed_at("99999999999999999999"),
            -2
        );
        assert_eq!(rt::text_tests::parse_u64_malformed_at("a2345678"), 0);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("1a345678"), 1);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("12a45678"), 2);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("123a5678"), 3);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("1234a678"), 4);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("12345a78"), 5);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("123456a8"), 6);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("1234567a"), 7);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("1234567/"), 7);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("1234567:"), 7);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("a23456789"), 0);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("123a5678b"), 3);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("12345678a"), 8);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("12345678/"), 8);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("12345678:"), 8);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("+1234a67"), 5);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("+1234567a"), 8);
        assert_eq!(rt::text_tests::parse_u64_malformed_at("++2345678"), 1);
        assert_eq!(
            rt::text_tests::parse_u64_malformed_at("12345678901234567a9"),
            17
        );
        assert_eq!(
            rt::num::parse_i64("-9223372036854775808").unwrap_or(0),
            -9223372036854775808
        );
        assert_eq!(
            rt::num::parse_i64("9223372036854775807").unwrap_or(0),
            9223372036854775807
        );
        assert_eq!(rt::num::parse_i64("-123456789").unwrap_or(0), -123456789);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_u64_decimal_len_and_write_decimal_match_across_every_power_of_10_boundary() {
    rt::testing::check(|| {
        let mut p: u64 = 1;
        for d in 1u64..20 {
            let lo: u64 = p - 1;
            let hi: u64 = p;
            let up: u64 = p + 1;
            let mut slo: Str = Str::new();
            rt::text::push_u64(&mut slo, lo);
            let mut shi: Str = Str::new();
            rt::text::push_u64(&mut shi, hi);
            let mut sup: Str = Str::new();
            rt::text::push_u64(&mut sup, up);
            assert!(
                slo.len() as u64 == rt::text::decimal_len(lo)
                    && rt::num::parse_u64(&slo).unwrap_or(999999) == lo
            );
            assert!(
                shi.len() as u64 == d
                    && shi.len() as u64 == rt::text::decimal_len(hi)
                    && rt::num::parse_u64(&shi).unwrap_or(0) == hi
            );
            assert!(
                sup.len() as u64 == rt::text::decimal_len(up)
                    && rt::num::parse_u64(&sup).unwrap_or(0) == up
            );
            p = p * 10;
        }
        let bigs: [u64; 7] = [
            9999999999999999,
            10000000000000000,
            100000000000000000,
            1000000000000000000,
            9999999999999999999,
            10000000000000000000,
            18446744073709551615,
        ];
        for i in 0u64..7 {
            let mut s: Str = Str::new();
            rt::text::push_u64(&mut s, bigs[i as usize]);
            let mut pre: Str = Str::lit("x=");
            rt::text::push_u64(&mut pre, bigs[i as usize]);
            assert_eq!(s.len() as u64, rt::text::decimal_len(bigs[i as usize]));
            assert_eq!(rt::num::parse_u64(&s).unwrap_or(0), bigs[i as usize]);
            assert_eq!(&*pre, &*rt::str_concat("x=", &s));
        }
        {
            let short = &mut rt::filled::<u8>(0, 3)[..];
            assert_eq!(rt::text::write_decimal(short, 0, 123456), 6);
            assert!(short[0] == 49 && short[1] == 50 && short[2] == 51);
            Ok(())
        }
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn trim_views_match_the_owned_trims_on_empty_ascii_and_utf_8_text() {
    rt::testing::check(|| {
        let empty: Str = Str::new();
        assert!(rt::text_tests::trim_views_match(
            &empty,
            empty.trim_ascii(),
            &rt::text::trim_start(&empty),
            &rt::text::trim_end(&empty)
        ));
        let spaces: Str = Str::lit(" \t\r\n ");
        assert!(rt::text_tests::trim_views_match(
            &spaces,
            spaces.trim_ascii(),
            &rt::text::trim_start(&spaces),
            &rt::text::trim_end(&spaces)
        ));
        let ascii: Str = Str::lit("  hello world  ");
        assert!(rt::text_tests::trim_views_match(
            &ascii,
            ascii.trim_ascii(),
            &rt::text::trim_start(&ascii),
            &rt::text::trim_end(&ascii)
        ));
        let utf8: Str = Str::lit("\t\n  café \r\n");
        assert!(rt::text_tests::trim_views_match(
            &utf8,
            utf8.trim_ascii(),
            &rt::text::trim_start(&utf8),
            &rt::text::trim_end(&utf8)
        ));
        let plain: Str = Str::lit("abc");
        assert!(rt::text_tests::trim_views_match(
            &plain,
            plain.trim_ascii(),
            &rt::text::trim_start(&plain),
            &rt::text::trim_end(&plain)
        ));
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn trim_views_lend_the_same_bytes_without_copying_or_allocating() {
    rt::testing::check(|| {
        let sample: Str = Str::lit("   hello world   ");
        let t0 = sample.trim_ascii();
        let t1: Str = rt::text::trim_start(&sample);
        let t2: Str = rt::text::trim_end(&sample);
        let ok: bool = rt::text_tests::trim_views_match_zero_alloc(&sample, t0, &t1, &t2);
        assert!(ok);
        assert_eq!(rt::text_tests::text_len(rt::text::trim_view(&sample)), 11);
        assert_eq!(
            rt::text_tests::text_len(rt::text::trim_start_view(&sample)),
            14
        );
        assert_eq!(
            rt::text_tests::text_len(rt::text::trim_end_view(&sample)),
            14
        );
        assert_eq!(
            &*rt::text_tests::text_of(rt::text::trim_view(&sample)),
            "hello world"
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_push_ascii_and_push_char_handle_all_128_ascii_bytes_utf_8_and_scale() {
    rt::testing::check(|| {
        let mut all: Str = Str::new();
        for i in 0u64..128 {
            rt::text::push_ascii(&mut all, rt::text::Ascii(i as u8));
        }
        assert_eq!(all.len() as u64, 128);
        for i in 0u64..128 {
            assert_eq!(all.as_bytes()[i as usize], i as u8);
        }
        let mut mixed: Str = Str::new();
        mixed.push_str("");
        rt::text::push_char(&mut mixed, rt::text::Char(65));
        rt::text::push_char(&mut mixed, rt::text::Char(233));
        rt::text::push_char(&mut mixed, rt::text::Char(8364));
        mixed.push_str("!");
        assert_eq!(&*mixed, "Aé€!");
        let mut big: Str = Str::new();
        for i in 0u64..1000 {
            big.push_str("abcd");
        }
        assert!(big.len() == 4000 && big.starts_with("abcdabcd") && big.ends_with("abcdabcd"));
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn join_repeat_and_replace_handle_edge_cases_utf_8_and_scale_linearly() {
    rt::testing::check(|| {
        let empty: Vec<Str> = Vec::new();
        assert_eq!(&*rt::text::join(&empty, ","), "");
        assert_eq!(&*rt::text::join(&vec![Str::lit("only")], ","), "only");
        assert_eq!(&*rt::text::join(&vec![Str::new(), Str::new()], ""), "");
        assert_eq!(&*rt::text::join(&vec![Str::new(), Str::new()], ","), ",");
        assert_eq!(
            &*rt::text::join(&vec![Str::lit("α"), Str::lit("β"), Str::lit("γ")], "·"),
            "α·β·γ"
        );
        let mut parts: Vec<Str> = Vec::new();
        for i in 0u64..1000 {
            parts.push(Str::lit("xy"));
        }
        let joined: Str = rt::text::join(&parts, ",");
        assert!(
            joined.len() == 2999 && joined.starts_with("xy,xy,xy") && joined.ends_with("xy,xy,xy")
        );
        assert_eq!(&*rt::text::repeat("abc", 0), "");
        assert_eq!(&*rt::text::repeat("", 100), "");
        assert_eq!(&*rt::text::repeat("abc", 1), "abc");
        assert_eq!(&*rt::text::repeat("ab", 5), "ababababab");
        assert_eq!(&*rt::text::repeat("é", 4), "éééé");
        let rep: Str = rt::text::repeat("abcd", 2000);
        assert!(rep.len() == 8000 && rep.starts_with("abcdabcd") && rep.ends_with("abcdabcd"));
        assert_eq!(&*rt::text::replace("aaa", "aa", "b"), "ba");
        assert_eq!(&*rt::text::replace("aaa", "a", ""), "");
        assert_eq!(&*rt::text::replace("a,b,c", ",", "::"), "a::b::c");
        assert_eq!(&*rt::text::replace("café-café", "é", "e"), "cafe-cafe");
        assert_eq!(&*rt::text::replace("hello", "", "x"), "hello");
        let unchanged: Str = rt::text_tests::replace_miss_at_most_one_alloc(&rep);
        assert_eq!(&*unchanged, &*rep);
        let big_rep: Str = rt::text::replace(&rt::text::repeat("a,b;", 500), ",", "|");
        assert!(big_rep.len() == 2000 && big_rep.starts_with("a|b;a|b;") && !big_rep.contains(","));
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn join_copies_every_part_length_across_the_word_classes_exactly() {
    rt::testing::check(|| {
        let parts: Vec<Str> = vec![
            Str::lit("abcd"),
            Str::lit("abcde"),
            Str::lit("abcdef"),
            Str::lit("abcdefg"),
            Str::lit("abcdefgh"),
            Str::lit("abcdefghi"),
            Str::lit("abcdefghijklmno"),
            Str::lit("abcdefghijklmnop"),
            Str::lit("abcdefghijklmnopq"),
            Str::lit("abcdefghij"),
        ];
        let mut want: Str = Str::new();
        for i in 0..parts.len() as u64 {
            if i > 0 {
                want.push_str("---");
            }
            want.push_str(&parts[i as usize]);
        }
        assert!(want.len() == 124 && rt::text::join(&parts, "---") == want);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn join_inside_the_small_string_class_performs_zero_heap_allocations() {
    rt::testing::check(|| {
        let parts: Vec<Str> = vec![Str::lit("ab"), Str::lit("cd"), Str::lit("ef")];
        let joined: Str = rt::text_tests::join_zero_alloc(&parts, "-");
        assert_eq!(&*joined, "ab-cd-ef");
        let mid: Vec<Str> = vec![
            Str::lit("abcdef"),
            Str::lit("ghijkl"),
            Str::lit("mnopqr"),
            Str::lit("stuvwx"),
        ];
        let joined_mid: Str = rt::text_tests::join_at_most_one_alloc(&mid, "-");
        assert_eq!(joined_mid.len() as u64, 27);
        Ok(())
    });
}

// std/text_tests.blood
/// `"aé€𝄞"`: `a` at 0, `é` at 1, `€` at 3, `𝄞` at 6, ten bytes in all.
#[test]
#[cfg(test)]
fn floor_char_boundary_stops_at_or_before_a_scalar_s_start() {
    rt::testing::check(|| {
        let s: Str = Str::lit("aé€𝄞");
        let want: [u64; 11] = [0, 1, 1, 3, 3, 3, 6, 6, 6, 6, 10];
        for at in 0u64..11 {
            let got: u64 = rt::text::floor_char_boundary(&s, at);
            assert_eq!(got, want[at as usize]);
            assert!(rt::text::is_char_boundary(&s, got));
            assert_eq!((&s[..got as usize]).len() as u64, got);
        }
        assert_eq!(rt::text::floor_char_boundary(&s, 99), s.len() as u64);
        assert_eq!(rt::text::floor_char_boundary("abc", 2), 2);
        assert_eq!(rt::text::floor_char_boundary("", 0), 0);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn clear_keeps_the_heap_block_with_no_allocation_and_the_block_stays_ours() {
    rt::testing::check(|| {
        let mut s: Str = Str::with_capacity(256);
        for _i in 0u64..8 {
            s.push_str("0123456789abcdef");
        }
        let (p0, n0, c0) = rt::text_tests::str_parts(&s);
        assert!(n0 == 128 && c0 >= 256);
        let allocs: u64 = heap_allocs();
        rt::text_tests::clear_and_refill(&mut s);
        assert_eq!(heap_allocs(), allocs);
        let (p1, n1, c1) = rt::text_tests::str_parts(&s);
        assert!(p1 == p0 && n1 == 128 && c1 == c0);
        s.clear();
        let (p2, n2, c2) = rt::text_tests::str_parts(&s);
        assert!(p2 == p0 && n2 == 0 && c2 == c0 && s == "");
        s.clear();
        let (p3, n3, c3) = rt::text_tests::str_parts(&s);
        assert!(p3 == p0 && n3 == 0 && c3 == c0);
        let mut other: Str = Str::with_capacity(256);
        other.push_str("ZZZZZZZZZZZZZZZZ");
        assert!(rt::text_tests::str_parts(&other).0 != p0);
        s.push_str("Q");
        assert!(s == "Q" && other == "ZZZZZZZZZZZZZZZZ");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn clear_empties_empty_static_inline_and_heap_strings_while_preserving_heap_capacity() {
    rt::testing::check(|| {
        let mut e: Str = Str::new();
        e.clear();
        assert!(e == "" && e.is_empty());
        let mut lit: Str = Str::lit("hello world");
        lit.clear();
        assert!(lit == "" && lit.is_empty());
        let mut long_lit: Str = Str::lit("a static literal longer than twenty-three bytes");
        long_lit.clear();
        assert!(long_lit == "" && long_lit.is_empty());
        let mut sso: Str = Str::new();
        sso.push_str("short inline");
        assert_eq!(sso.len() as u64, 12);
        sso.clear();
        assert!(sso == "" && sso.is_empty());
        sso.push_str("again");
        assert_eq!(&*sso, "again");
        let mut big: Str = Str::with_capacity(256);
        for _i in 0u64..8 {
            big.push_str("0123456789abcdef");
        }
        assert_eq!(big.len() as u64, 128);
        let cap_before: u64 = rt::str_cap(&big);
        assert!(cap_before >= 256);
        big.clear();
        assert!(big == "" && big.is_empty());
        assert_eq!(rt::str_cap(&big), cap_before);
        let allocs_before: u64 = heap_allocs();
        for _i in 0u64..8 {
            big.push_str("fedcba9876543210");
        }
        let allocs_after: u64 = heap_allocs();
        assert!(
            big.len() == 128
                && big.starts_with("fedcba9876543210")
                && allocs_after == allocs_before
        );
        Ok(())
    });
}

// std/text_tests.blood
/// Each probe rounds its own copy of the decimal point: 9.999999999999999e40 carries on every one-
/// to nine-digit prefix, and a shared point would print it ten times too high.
#[test]
#[cfg(test)]
fn push_f64_shortest_keeps_the_decimal_point_across_probes_that_carry() {
    rt::testing::check(|| {
        let xs: Vec<f64> = vec![
            9.999999999999999e40,
            1e36,
            1e100,
            1e300,
            1.2345e50,
            2.5e-320,
            1e-310,
        ];
        let want: [Str; 7] = [
            Str::lit("9.999999999999998e40"),
            Str::lit("1e36"),
            Str::lit("1e100"),
            Str::lit("1e300"),
            Str::lit("1.2345e50"),
            Str::lit("2.5e-320"),
            Str::lit("1e-310"),
        ];
        for i in 0..xs.len() as u64 {
            let mut got: Str = Str::new();
            rt::text::push_f64_shortest(&mut got, xs[i as usize]);
            assert_eq!(&*got, &*want[i as usize]);
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_names_the_shortest_text_of_every_edge_and_hard_case() {
    rt::testing::check(|| {
        let mut xs: Vec<f64> = Vec::new();
        xs.push(0.0);
        xs.push(-0.0);
        xs.push(f64::NAN);
        xs.push(1.0 / 0.0);
        xs.push(-1.0 / 0.0);
        xs.push(1.0);
        xs.push(-1.0);
        xs.push(0.1);
        xs.push(0.2);
        xs.push(0.3);
        xs.push(1e-10);
        xs.push(1e20);
        xs.push(5e-324);
        xs.push(1.7976931348623157e308);
        xs.push(3.141592653589793);
        xs.push(0.30000000000000004);
        xs.push(1e16);
        xs.push(1e15);
        xs.push(123456789012345680.0);
        xs.push(2.2250738585072014e-308);
        xs.push(1.5e-7);
        xs.push(100.0);
        xs.push(0.0001);
        xs.push(0.00001);
        xs.push(9007199254740992.0);
        xs.push(2.5);
        xs.push(1.0 / 3.0);
        xs.push(2.0 / 3.0);
        xs.push(1e23);
        xs.push(1e-300);
        xs.push(1.23e-4);
        xs.push(8432736576.0);
        xs.push(0.000030000000000000004);
        let want: [Str; 33] = [
            Str::lit("0.0"),
            Str::lit("-0.0"),
            Str::lit("NaN"),
            Str::lit("inf"),
            Str::lit("-inf"),
            Str::lit("1.0"),
            Str::lit("-1.0"),
            Str::lit("0.1"),
            Str::lit("0.2"),
            Str::lit("0.3"),
            Str::lit("1e-10"),
            Str::lit("1e20"),
            Str::lit("5e-324"),
            Str::lit("1.7976931348623157e308"),
            Str::lit("3.141592653589793"),
            Str::lit("0.30000000000000004"),
            Str::lit("1e16"),
            Str::lit("1000000000000000.0"),
            Str::lit("1.2345678901234568e17"),
            Str::lit("2.2250738585072014e-308"),
            Str::lit("1.5e-7"),
            Str::lit("100.0"),
            Str::lit("0.0001"),
            Str::lit("1e-5"),
            Str::lit("9007199254740992.0"),
            Str::lit("2.5"),
            Str::lit("0.3333333333333333"),
            Str::lit("0.6666666666666666"),
            Str::lit("1e23"),
            Str::lit("1e-300"),
            Str::lit("0.000123"),
            Str::lit("8432736576.0"),
            Str::lit("3.0000000000000004e-5"),
        ];
        for i in 0..xs.len() as u64 {
            let mut got: Str = Str::new();
            rt::text::push_f64_shortest(&mut got, xs[i as usize]);
            assert_eq!(&*got, &*want[i as usize]);
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn t_5000_deterministic_floats_print_text_that_reads_back_bit_for_bit() {
    rt::testing::check(|| {
        let mut seed: u64 = 20261201;
        for _i in 0..5000u64 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let x: f64 = f64::from_bits(seed);
            let mut got: Str = Str::new();
            rt::text::push_f64_shortest(&mut got, x);
            if x.is_nan() {
                assert_eq!(&*got, "NaN");
            } else if x == 1.0 / 0.0 || x == -1.0 / 0.0 {
                assert_eq!(
                    &*got,
                    &*(if x > 0.0 {
                        Str::lit("inf")
                    } else {
                        Str::lit("-inf")
                    })
                );
            } else {
                let back: f64 = match rt::num::parse_f64(&got) {
                    Ok(v) => v,
                    Err(Malformed { at: _ }) => 0.0,
                };
                assert_eq!(back.to_bits(), x.to_bits());
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn t_5000_deterministic_f32_values_print_their_own_shortest_text() {
    rt::testing::check(|| {
        let mut seed: u64 = 991;
        for _i in 0..5000u64 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let x: f32 = f32::from_bits((seed >> 32u64) as u32);
            let mut got: Str = Str::new();
            rt::text::push_f32_shortest(&mut got, x);
            if x != x {
                assert_eq!(&*got, "NaN");
            } else if x == 1.0f32 / 0.0f32 || x == -1.0f32 / 0.0f32 {
                assert_eq!(
                    &*got,
                    &*(if x > 0.0f32 {
                        Str::lit("inf")
                    } else {
                        Str::lit("-inf")
                    })
                );
            } else {
                let back: f64 = match rt::num::parse_f64(&got) {
                    Ok(v) => v,
                    Err(Malformed { at: _ }) => 0.0,
                };
                assert_eq!((back as f32).to_bits(), x.to_bits());
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_f32_shortest_handles_every_exponent_ceiling_subnormal_and_18_byte_plain_edge() {
    rt::testing::check(|| {
        let edges: [u32; 8] = [
            0x0000_0000,
            0x8000_0000,
            0x0000_0001,
            0x8000_0001,
            0x38d1_b717,
            0x3727_c5ac,
            0x5a0e1bc9,
            0x5a0e1bca,
        ];
        let want: [Str; 8] = [
            Str::lit("0.0"),
            Str::lit("-0.0"),
            Str::lit("1e-45"),
            Str::lit("-1e-45"),
            Str::lit("0.0001"),
            Str::lit("1e-5"),
            Str::lit("9999999000000000.0"),
            Str::lit("1e16"),
        ];
        for i in 0..8u64 {
            let mut s: Str = Str::new();
            rt::text::push_f32_shortest(&mut s, f32::from_bits(edges[i as usize]));
            assert_eq!(&*s, &*want[i as usize]);
        }
        for e in 0u32..255 {
            let lo: u32 = e << 23u32;
            for &b in [if lo == 0 { 1u32 } else { lo }, lo | 1, lo | 0x007f_ffff].iter() {
                let mut s: Str = Str::new();
                rt::text::push_f32_shortest(&mut s, f32::from_bits(b));
                let back: f64 = match rt::num::parse_f64(&s) {
                    Ok(v) => v,
                    Err(Malformed { .. }) => 0.0,
                };
                assert_eq!((back as f32).to_bits(), b);
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_f64_trimmed_drops_trailing_zeros_and_a_bare_point() {
    rt::testing::check(|| {
        let mut a: Str = Str::new();
        rt::text::push_f64_trimmed(&mut a, 2.5, 3);
        let mut b: Str = Str::new();
        rt::text::push_f64_trimmed(&mut b, 2.0, 3);
        let mut c: Str = Str::new();
        rt::text::push_f64_trimmed(&mut c, 0.0, 2);
        let mut d: Str = Str::new();
        rt::text::push_f64_trimmed(&mut d, -1.25, 4);
        let mut e: Str = Str::new();
        rt::text::push_f64_trimmed(&mut e, 1.0 / 3.0, 4);
        let mut f: Str = Str::new();
        rt::text::push_f64_trimmed(&mut f, 100.0, 0);
        let mut g: Str = Str::new();
        rt::text::push_f64_trimmed(&mut g, 1.0 / 0.0, 3);
        let mut h: Str = Str::new();
        rt::text::push_f64_trimmed(&mut h, f64::NAN, 3);
        let mut i: Str = Str::new();
        rt::text::push_f64_trimmed(&mut i, 1234.5678, 2);
        let mut p: Str = Str::lit("v=");
        rt::text::push_f64_trimmed(&mut p, 3.0, 2);
        assert_eq!(&*a, "2.5");
        assert_eq!(&*b, "2");
        assert_eq!(&*c, "0");
        assert_eq!(&*d, "-1.25");
        assert_eq!(&*e, "0.3333");
        assert_eq!(&*f, "100");
        assert_eq!(&*g, "inf");
        assert_eq!(&*h, "NaN");
        assert_eq!(&*i, "1234.57");
        assert_eq!(&*p, "v=3");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn split_views_and_lines_views_match_the_owned_splits_on_empty_crlf_multi_byte_and_utf_8_text() {
    rt::testing::check(|| {
        assert!(rt::text_tests::split_views_match("", Str::lit(",")));
        assert!(rt::text_tests::split_views_match("a", Str::lit(",")));
        assert!(rt::text_tests::split_views_match(",", Str::lit(",")));
        assert!(rt::text_tests::split_views_match("a,b,c", Str::lit(",")));
        assert!(rt::text_tests::split_views_match("a,,c,", Str::lit(",")));
        assert!(rt::text_tests::split_views_match("a::b::c", Str::lit("::")));
        assert!(rt::text_tests::split_views_match("a::b::c", Str::new()));
        assert!(rt::text_tests::split_views_match("α,β,γ", Str::lit(",")));
        assert!(rt::text_tests::split_views_match("a·b·c", Str::lit("·")));
        assert!(rt::text_tests::split_views_match(
            "no separator",
            Str::lit(",")
        ));
        assert!(rt::text_tests::lines_views_match(""));
        assert!(rt::text_tests::lines_views_match("\n"));
        assert!(rt::text_tests::lines_views_match("one"));
        assert!(rt::text_tests::lines_views_match("one\n"));
        assert!(rt::text_tests::lines_views_match("a\r\nb\nc\r\nd\r"));
        assert!(rt::text_tests::lines_views_match("\n\n"));
        assert!(rt::text_tests::lines_views_match("café\nελληνικά\r\n𝄞"));
        Ok(())
    });
}

// std/text_tests.blood
/// The parts of `split_views` name bytes of `s`; the only allocation is the vector's
/// spine, exactly what pushing the same number of view elements costs.
#[test]
#[cfg(test)]
fn split_views_and_lines_views_lend_every_part_allocating_only_the_vector_spine() {
    rt::testing::check(|| {
        let sample: Str = Str::lit("a,bb,ccc,dddd");
        let spine_before: u64 = heap_allocs();
        let mut spine = Vec::new();
        for i in 0u64..4 {
            let v = &sample[..0];
            spine.push(v);
        }
        let spine_cost: u64 = heap_allocs() - spine_before;
        let split_before: u64 = heap_allocs();
        let parts = rt::text::split_views(&sample, Str::lit(","));
        let split_cost: u64 = heap_allocs() - split_before;
        assert_eq!(spine.len() as u64, 4);
        assert!(
            parts.len() == 4
                && parts[0] == "a"
                && parts[1] == "bb"
                && parts[2] == "ccc"
                && parts[3] == "dddd"
        );
        assert_eq!(split_cost, spine_cost);
        let text: Str = Str::lit("a\r\nbb\nccc");
        let lspine_before: u64 = heap_allocs();
        let mut lspine = Vec::new();
        for i in 0u64..3 {
            let v = &text[..0];
            lspine.push(v);
        }
        let lspine_cost: u64 = heap_allocs() - lspine_before;
        let lines_before: u64 = heap_allocs();
        let ls = rt::text::lines_views(&text);
        let lines_cost: u64 = heap_allocs() - lines_before;
        assert_eq!(lspine.len() as u64, 3);
        assert!(ls.len() == 3 && ls[0] == "a" && ls[1] == "bb" && ls[2] == "ccc");
        assert_eq!(lines_cost, lspine_cost);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn cmp_matches_byte_order_across_every_word_and_half_word_boundary() {
    rt::testing::check(|| {
        let mut keys: Vec<Str> = Vec::new();
        keys.push(Str::new());
        keys.push(Str::lit("a"));
        keys.push(Str::lit("ab"));
        keys.push(Str::lit("abc"));
        keys.push(Str::lit("abcd"));
        keys.push(Str::lit("abce"));
        keys.push(Str::lit("abcdefg"));
        keys.push(Str::lit("abcdefgh"));
        keys.push(Str::lit("abcdefgi"));
        keys.push(Str::lit("abcdefghi"));
        keys.push(Str::lit("abcdefghij"));
        keys.push(Str::lit("abcdefghijk"));
        keys.push(Str::lit("abcdefghijkl"));
        keys.push(Str::lit("abcdefghijklm"));
        keys.push(Str::lit("abcdefghijklmn"));
        keys.push(Str::lit("abcdefghijklmno"));
        keys.push(Str::lit("abcdefghijklmnop"));
        keys.push(Str::lit("abcdefghijklmnopq"));
        keys.push(Str::lit("abcdefghijklmnopqr"));
        keys.push(Str::lit("abcdefghijklmnopqrs"));
        keys.push(Str::lit("abcdefghijklmnopqrst"));
        keys.push(Str::lit("abcdefghijklmnopqrstu"));
        keys.push(Str::lit("abcdefghijklmnopqrstuv"));
        keys.push(Str::lit("abcdefghijklmnopqrstuvw"));
        keys.push(Str::lit("abcdefghijklmnopqrstuvwx"));
        keys.push(Str::lit("abcdefghijklmnopqrstuvwxy"));
        keys.push(Str::lit("abcdefghijklmnopqrstuvwxz"));
        keys.push(Str::lit("abcdefghijklmnopqrstuvwxyA"));
        keys.push(Str::lit("abcdefghijjklmnopqrstuvwxy"));
        keys.push(Str::lit("abcdefghijklmnopqrstuvwxyzabcdef"));
        keys.push(Str::lit("abd"));
        keys.push(Str::lit("aca"));
        keys.push(Str::lit("pre"));
        keys.push(Str::lit("post"));
        keys.push(Str::lit("params"));
        keys.push(Str::lit("b"));
        keys.push(Str::lit("z"));
        keys.push(rt::text::from_scalar(233));
        keys.push(rt::text::from_scalar(255));
        let mut bad: u64 = 0;
        for i in 0..keys.len() as u64 {
            for j in 0..keys.len() as u64 {
                if rt::text_tests::order_rank(rt::text::cmp(&keys[i as usize], &keys[j as usize]))
                    != rt::text_tests::order_rank(rt::text_tests::ref_cmp(
                        &keys[i as usize],
                        &keys[j as usize],
                    ))
                {
                    bad = bad + 1;
                }
            }
        }
        assert_eq!(bad, 0);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn str_equal_reads_every_length_up_to_20_whole_with_each_byte_flipped_and_each_length_off_by_one() {
    rt::testing::check(|| {
        let alpha: Vec<Str> = vec![
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("c"),
            Str::lit("d"),
            Str::lit("e"),
            Str::lit("f"),
            Str::lit("g"),
            Str::lit("h"),
            Str::lit("i"),
            Str::lit("j"),
            Str::lit("k"),
            Str::lit("l"),
            Str::lit("m"),
            Str::lit("n"),
            Str::lit("o"),
            Str::lit("p"),
            Str::lit("q"),
            Str::lit("r"),
            Str::lit("s"),
            Str::lit("t"),
            Str::lit("u"),
        ];
        for n in 0u64..21 {
            let mut a = Str::new();
            let mut b = Str::new();
            for i in 0..n {
                a.push_str(&alpha[i as usize]);
                b.push_str(&alpha[i as usize]);
            }
            assert!(&a == &b);
            for i in 0..n {
                let mut c = Str::new();
                for j in 0..n {
                    c.push_str(if j == i { "Z" } else { &alpha[j as usize] });
                }
                assert!(!(&a == &c));
            }
            let mut longer = b;
            longer.push_str("a");
            assert!(!(&a == &longer));
        }
        Ok(())
    });
}

// std/text_tests.blood
/// Every class edge (24, 56, 120, 248 payload bytes) and the first total past it join byte for
/// byte, and one join is one allocation whatever the total.
#[test]
#[cfg(test)]
fn join_is_exact_across_each_small_class_edge_and_the_248_byte_cutover() {
    rt::testing::check(|| {
        for &total in [
            23u64, 24u64, 25u64, 56u64, 57u64, 120u64, 121u64, 248u64, 249u64, 300u64,
        ]
        .iter()
        {
            let k: u64 = (total + 1) / 3;
            let mut parts: Vec<Str> = Vec::new();
            let mut want: Str = Str::new();
            for i in 0..k {
                let mut p: Str = Str::lit("a");
                rt::text::push_u64(&mut p, i % 10);
                if i + 1 == k {
                    p.push_str(&rt::text::repeat("q", total + 1 - 3 * k));
                }
                if i > 0 {
                    want.push_str(",");
                }
                want.push_str(&p);
                parts.push(p);
            }
            let got: Str = rt::text::join(&parts, ",");
            assert!(want.len() as u64 == total && got.len() as u64 == total && got == want);
        }
        let mut bench: Vec<Str> = Vec::new();
        for i in 0u64..8 {
            let mut p: Str = Str::lit("part");
            rt::text::push_u64(&mut p, i);
            bench.push(p);
        }
        let before: u64 = heap_allocs();
        let joined: Str = rt::text::join(&bench, ",");
        let cost: u64 = heap_allocs() - before;
        assert!(
            joined.len() == 47 && joined.starts_with("part0,part1,") && joined.ends_with(",part7")
        );
        assert_eq!(cost, 1);
        Ok(())
    });
}

// std/text_tests.blood
/// Covers the 64-byte single-byte-separator fast path and its fallback edges: `pos == 56` with
/// `plen` in `0..=8`, `total` at `23/24/56/57/63/64/65`, `n` at `64/65`, `head.len` at `0/56/57`,
/// UTF-8 multi-byte parts (`4..=7` bytes), empty/multi-byte separators, and 1 alloc per call.
#[test]
#[cfg(test)]
fn join_fast_path_matches_naive_push_across_64_byte_scratch_and_utf_8_boundaries() {
    rt::testing::check(|| {
        let tails: Vec<Str> = vec![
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
        for i in 0..tails.len() as u64 {
            let mut want: Str =
                Str::lit("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx,");
            want.push_str(&tails[i as usize]);
            let mut pair: Vec<Str> = vec![Str::lit(
                "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            )];
            pair.push(rt::text(&[&tails[i as usize]]));
            let got: Str = rt::text::join(&pair, ",");
            assert!(got == want && got.len() == 57 + tails[i as usize].len());
        }
        let h57: Str = Str::lit("yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy");
        assert_eq!(
            &*rt::text::join(&vec![h57.clone(), Str::lit("abcde")], ","),
            &*rt::text(&[&h57, &",abcde"])
        );
        assert_eq!(
            &*rt::text::join(
                &vec![
                    Str::new(),
                    Str::lit("café"),
                    Str::lit("naïve"),
                    Str::lit("résumé"),
                    Str::lit("über"),
                    Str::lit("αβ")
                ],
                ","
            ),
            ",café,naïve,résumé,über,αβ"
        );
        let mut e64: Vec<Str> = Vec::new();
        for _i in 0u64..64 {
            e64.push(Str::new());
        }
        assert_eq!(&*rt::text::join(&e64, ","), &*rt::text::repeat(",", 63));
        e64.push(Str::new());
        assert_eq!(&*rt::text::join(&e64, ","), &*rt::text::repeat(",", 64));
        let parts: Vec<Str> = vec![
            Str::new(),
            Str::lit("a"),
            Str::lit("ab"),
            Str::lit("abc"),
            Str::lit("abcd"),
            Str::lit("abcde"),
            Str::lit("abcdef"),
            Str::lit("abcdefg"),
            Str::lit("abcdefgh"),
            Str::lit("0123456789abcdefg"),
        ];
        for &sep in ["", ",", "::", "----", "123456789012345678"].iter() {
            let mut want: Str = Str::new();
            for i in 0..parts.len() as u64 {
                if i > 0 {
                    want.push_str(sep);
                }
                want.push_str(&parts[i as usize]);
            }
            let b0: u64 = heap_allocs();
            let got: Str = rt::text::join(&parts, sep);
            let cost: u64 = heap_allocs() - b0;
            assert!(got == want && cost == 1);
        }
        for &p in ["abcd", "abcde", "abcdef", "abcdefg"].iter() {
            let rep: Vec<Str> = vec![
                rt::text(&[&p]),
                rt::text(&[&p]),
                rt::text(&[&p]),
                rt::text(&[&p]),
                rt::text(&[&p]),
                rt::text(&[&p]),
            ];
            let b0: u64 = heap_allocs();
            let got: Str = rt::text::join(&rep, ",");
            let cost: u64 = heap_allocs() - b0;
            assert!(
                got == rt::text(&[&p, &",", &p, &",", &p, &",", &p, &",", &p, &",", &p])
                    && cost == 1
            );
        }
        Ok(())
    });
}

// std/text_tests.blood
/// Matrix over `sep_len` 0..=9, `plen` 0..=9, 55..=57, and 63..=65, and `n` 0..=3, 8, and 63..=65 matches a
/// naive byte-by-byte oracle, covering both 64-byte scratch paths, SSO/heap cutovers, and fallback.
#[test]
#[cfg(test)]
fn join_sep_len_part_length_and_count_boundaries_match_naive_oracle() {
    rt::testing::check(|| {
        let alphabet: Str =
            Str::lit("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abc");
        let seps: [Str; 10] = [
            Str::new(),
            Str::lit("u"),
            Str::lit("uv"),
            Str::lit("uvw"),
            Str::lit("uvwx"),
            Str::lit("uvwxy"),
            Str::lit("uvwxyz"),
            Str::lit("uvwxyzA"),
            Str::lit("uvwxyzAB"),
            Str::lit("uvwxyzABC"),
        ];
        let ns: [u64; 8] = [0, 1, 2, 3, 8, 63, 64, 65];
        let plens: [u64; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 55, 56, 57, 63, 64, 65];
        for pi in 0..plens.len() as u64 {
            let part: Str = Str::from(&alphabet[..plens[pi as usize] as usize]);
            for ni in 0..ns.len() as u64 {
                let n: u64 = ns[ni as usize];
                let mut parts: Vec<Str> = Vec::new();
                for _i in 0..n {
                    parts.push(part.clone());
                }
                for si in 0..seps.len() as u64 {
                    let sep = &seps[si as usize];
                    let got: Str = rt::text::join(&parts, sep);
                    assert!(rt::text_tests::join_pattern_matches(&part, n, sep, &got));
                }
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
/// Exact total-length edges 22..=24, 55..=57, and 63..=65 across `sep_len` 0..=8, single-byte head 57 fallback, sep_len 8
/// empty/pos 56 parts, sep_len 7 + plen 1 at pos 56, plen 4..=7 combined stores, asymmetric pos 57..=62 tail separators,
/// 64-byte head with empty sep, sep_len 2 overflow, UTF-8 separators/parts, zero total, and the 9-byte SSO fallback.
#[test]
#[cfg(test)]
fn join_exact_total_boundaries_pos_56_overflow_and_utf_8_follow_the_naive_oracle() {
    rt::testing::check(|| {
        let alphabet: Str =
            Str::lit("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abc");
        let totals: [u64; 9] = [22, 23, 24, 55, 56, 57, 63, 64, 65];
        for sl in 0u64..=8 {
            let sep: Str = Str::from(&alphabet[20..(20 + sl) as usize]);
            for ti in 0..totals.len() as u64 {
                let total: u64 = totals[ti as usize];
                let body: u64 = total - sl;
                let hlen: u64 = body / 2;
                let tlen: u64 = body - hlen;
                let head: Str = Str::from(&alphabet[..hlen as usize]);
                let tail: Str = Str::from(&alphabet[..tlen as usize]);
                let got: Str = rt::text::join(&vec![head.clone(), tail.clone()], &sep);
                assert!(got.len() as u64 == total && got == rt::text(&[&head, &sep, &tail]));
            }
        }
        let h56: Str = Str::from(&alphabet[..56]);
        let h57: Str = Str::from(&alphabet[..57]);
        assert_eq!(
            &*rt::text::join(&vec![h57.clone(), Str::lit("abcde")], ","),
            &*rt::text(&[&h57, &",abcde"])
        );
        let mut e9: Vec<Str> = Vec::new();
        for _i in 0u64..9 {
            e9.push(Str::new());
        }
        let s8: Str = Str::lit("12345678");
        let r8: Str = rt::text(&[&s8, &s8, &s8, &s8, &s8, &s8, &s8, &s8]);
        assert!(rt::text::join(&e9, &s8) == r8 && r8.len() == 64);
        assert_eq!(
            &*rt::text::join(&vec![h56.clone(), Str::lit("x")], &s8),
            &*rt::text(&[&h56, &s8, &"x"])
        );
        let s7: Str = Str::lit("1234567");
        assert_eq!(
            &*rt::text::join(&vec![h56.clone(), Str::lit("x")], &s7),
            &*rt::text(&[&h56, &s7, &"x"])
        );
        for &sep in ["::", ""].iter() {
            for &plen in [4u64, 5u64, 6u64, 7u64].iter() {
                let p: Str = Str::from(&alphabet[..plen as usize]);
                let h: Str = Str::from(&alphabet[..40]);
                assert_eq!(
                    &*rt::text::join(&vec![h.clone(), p.clone()], sep),
                    &*rt::text(&[&h, &sep, &p])
                );
            }
        }
        let p6: Str = Str::from(&alphabet[..6]);
        assert_eq!(
            &*rt::text::join(&vec![h57.clone(), p6.clone()], ", "),
            &*rt::text(&[&h57, &", ", &p6])
        );
        let p7: Str = Str::from(&alphabet[..7]);
        let mut p8x: Vec<Str> = Vec::new();
        let mut w70: Str = Str::new();
        for i in 0u64..8 {
            if i > 0 {
                w70.push_str(", ");
            }
            w70.push_str(&p7);
            p8x.push(p7.clone());
        }
        assert!(rt::text::join(&p8x, ", ") == w70 && w70.len() == 70);
        let uparts: Vec<Str> = vec![
            Str::lit("αβ"),
            Str::lit("γ"),
            Str::lit("😀"),
            Str::lit("é"),
            Str::lit("日本語"),
        ];
        for &sep in ["·", " · ", "日本語", "αβγδ"].iter() {
            let mut want: Str = Str::new();
            for i in 0..uparts.len() as u64 {
                if i > 0 {
                    want.push_str(sep);
                }
                want.push_str(&uparts[i as usize]);
            }
            let got: Str = rt::text::join(&uparts, sep);
            assert!(got == want && got.len() == want.len());
        }
        assert_eq!(
            &*rt::text::join(&vec![Str::new(), Str::new(), Str::new()], ""),
            ""
        );
        let mut e65: Vec<Str> = Vec::new();
        for _i in 0u64..65 {
            e65.push(Str::new());
        }
        assert_eq!(&*rt::text::join(&e65, ""), "");
        e65.push(Str::lit("z"));
        assert_eq!(&*rt::text::join(&e65, ""), "z");
        let s9: Str = Str::lit("123456789");
        assert_eq!(&*rt::text::join(&vec![Str::new(), Str::new()], &s9), &*s9);
        // Fitting asymmetric pos 57..=62 tail-separator copies (sep_len 2..=64-pos) in the 64-byte stack path.
        // Fitting asymmetric pos 57..=62 tail-separator copies (sep_len 2..=64-pos) in the 64-byte stack path.
        for pos in 57u64..=62 {
            let h = Str::from(&alphabet[..pos as usize]);
            let max_sl = 64 - pos;
            for sl in 2u64..=max_sl {
                let sep = Str::from(&alphabet[10..(10 + sl) as usize]);
                let got_empty = rt::text::join(&vec![h.clone(), Str::new()], &sep);
                assert!(got_empty.len() as u64 == pos + sl && got_empty == rt::text(&[&h, &sep]));
                let plen = 64 - pos - sl;
                if plen > 0 {
                    let tail = Str::from(&alphabet[..plen as usize]);
                    let got_full = rt::text::join(&vec![h.clone(), tail.clone()], &sep);
                    assert!(got_full.len() == 64 && got_full == rt::text(&[&h, &sep, &tail]));
                }
            }
        }
        let h64 = Str::from(&alphabet[..64]);
        assert_eq!(&*rt::text::join(&vec![h64.clone(), Str::new()], ""), &*h64);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn split_and_join_evaluate_in_const_context() {
    rt::testing::check(|| {
        assert_eq!(&*(*rt::text_tests::SPLIT_JOIN_CONST), "a|b|c");
        assert_eq!(
            &*(*rt::text_tests::SPLIT_JOIN_CONST_MULTI),
            "alpha :: beta :: gamma"
        );
        assert!(
            (*rt::text_tests::SPLIT_JOIN_CONST_TAIL)
                == "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, 12345"
                && (*rt::text_tests::SPLIT_JOIN_CONST_TAIL).len() == 64
        );
        Ok(())
    });
}

// std/text_tests.blood
/// Single-byte split scans 64-byte SIMD masks and pre-counts the suffix once past 256 bytes;
/// every cut across those boundaries must still match slices and the scanner oracle.
#[test]
#[cfg(test)]
fn split_single_byte_matches_slices_and_oracle_across_scan_and_pre_count_boundaries() {
    rt::testing::check(|| {
        let base: Str = rt::text::repeat("abcdefghij", 40);
        for cut in 0..81u64 {
            assert!(rt::text_tests::split_pair_matches(&base, cut));
        }
        for &cut in [
            127u64, 128u64, 129u64, 191u64, 192u64, 193u64, 255u64, 256u64, 257u64, 300u64, 320u64,
            399u64, 400u64,
        ]
        .iter()
        {
            assert!(rt::text_tests::split_pair_matches(&base, cut));
        }
        assert!(rt::text_tests::split_pair_matches("", 0));
        for &len in [
            1u64, 31u64, 32u64, 63u64, 64u64, 65u64, 127u64, 128u64, 129u64, 255u64, 256u64, 257u64,
        ]
        .iter()
        {
            let b: Str = rt::text_tests::pattern_len_text(len);
            assert!(rt::text_tests::split_pair_matches(&b, 0));
            assert!(rt::text_tests::split_pair_matches(&b, len / 2));
            assert!(rt::text_tests::split_pair_matches(&b, len));
        }
        let dense: Str = rt::text::repeat(",", 130);
        let all: Vec<Str> = rt::text::split(&dense, ",");
        assert_eq!(all.len() as u64, 131);
        for i in 0..all.len() as u64 {
            assert_eq!(all[i as usize].len() as u64, 0);
        }
        let samples: Vec<Str> = vec![
            Str::new(),
            Str::lit(","),
            Str::lit(",,"),
            Str::lit("a,"),
            Str::lit(",a"),
            Str::lit("a,,b,"),
            Str::lit("α,β,,γ,"),
            Str::lit("a·b·c"),
            Str::lit("α·β··γ·"),
            rt::text::repeat("a,", 200),
            rt::text::repeat("α,", 130),
            rt::text::repeat("abcdefghij", 40),
        ];
        for si in 0..samples.len() as u64 {
            let s = &samples[si as usize];
            for &sep in [",", "·", "::", ""].iter() {
                let want: Vec<Str> = rt::text_tests::split_scan_oracle(s, sep);
                let got: Vec<Str> = rt::text::split(s, sep);
                assert_eq!(got.len() as u64, want.len() as u64);
                for i in 0..want.len() as u64 {
                    assert_eq!(&*got[i as usize], &*want[i as usize]);
                }
            }
        }
        // Long single-byte split reserves the exact spine once: every part is 1 byte (SSO) or empty.
        // Long single-byte split reserves the exact spine once: every part is 1 byte (SSO) or empty.
        let onealloc: Str = rt::text::repeat("a,", 200);
        let before: u64 = heap_allocs();
        let parts: Vec<Str> = rt::text::split(&onealloc, ",");
        let cost: u64 = heap_allocs() - before;
        assert!(parts.len() == 201 && parts[0] == "a" && parts[200].is_empty() && cost == 1);
        Ok(())
    });
}

// std/text_tests.blood
/// The long join path (more than 64 parts or separators other than one byte) copies with
/// overlapping 32- and 16-byte SIMD moves; every part length class must match naive pushes
/// byte for byte in one allocation, including UTF-8, empty parts and multi-byte separators.
#[test]
#[cfg(test)]
fn join_long_path_copies_every_length_class_and_utf_8_exactly_in_one_allocation() {
    rt::testing::check(|| {
        for &len in [
            0u64, 1u64, 2u64, 3u64, 4u64, 7u64, 8u64, 15u64, 16u64, 17u64, 23u64, 24u64, 31u64,
            32u64, 33u64, 47u64, 63u64, 64u64, 65u64, 78u64, 79u64, 96u64, 127u64, 128u64, 129u64,
        ]
        .iter()
        {
            let part: Str = rt::text_tests::pattern_len_text(len);
            let mut parts: Vec<Str> = Vec::with_capacity(65);
            let mut want: Str = Str::new();
            for i in 0..65u64 {
                if i > 0 {
                    want.push_str(",");
                }
                want.push_str(&part);
                parts.push(part.clone());
            }
            let before: u64 = heap_allocs();
            let got: Str = rt::text::join(&parts, ",");
            let cost: u64 = heap_allocs() - before;
            assert!(got == want && got.len() == want.len() && cost == 1);
        }
        for &len in [33u64, 48u64, 63u64, 64u64, 65u64, 78u64, 129u64].iter() {
            let p: Str = rt::text_tests::pattern_len_text(len);
            let pair: Vec<Str> = vec![p.clone(), p.clone()];
            let got: Str = rt::text::join(&pair, ",");
            assert!(got.len() as u64 == 2 * len + 1 && got.starts_with(&*p) && got.ends_with(&*p));
        }
        let mut empties: Vec<Str> = Vec::with_capacity(70);
        for _i in 0..70u64 {
            empties.push(Str::new());
        }
        assert_eq!(&*rt::text::join(&empties, ","), &*rt::text::repeat(",", 69));
        assert_eq!(
            &*rt::text::join(&empties, "::"),
            &*rt::text::repeat("::", 69)
        );
        assert_eq!(&*rt::text::join(&empties, ""), "");
        let u: Str = Str::lit("café");
        let mut uparts: Vec<Str> = Vec::with_capacity(70);
        let mut uwant: Str = Str::new();
        for i in 0..70u64 {
            if i > 0 {
                uwant.push_str("::");
            }
            uwant.push_str(&u);
            uparts.push(rt::text(&[&u]));
        }
        let ujoined: Str = rt::text::join(&uparts, "::");
        assert!(ujoined == uwant && ujoined.len() == uwant.len());
        Ok(())
    });
}

// std/text_tests.blood
/// `split_views` reads its separator by value, so a literal that dies with the call is enough:
/// this test is the live proof that the call compiles, and it names the parts it lends.
#[test]
#[cfg(test)]
fn split_views_takes_a_literal_separator_and_lends_the_parts_of_its_own_s() {
    rt::testing::check(|| {
        let line: Str = Str::lit("a,bb,,ccc");
        let parts = rt::text::split_views(&line, Str::lit(","));
        assert_eq!(parts.len() as u64, 4);
        assert!(parts[0] == "a" && parts[1] == "bb" && parts[2].is_empty() && parts[3] == "ccc");
        let tail = parts[3];
        assert!(tail.len() == 3 && tail == "ccc");
        let pair: Str = Str::lit("x::y::");
        let long = rt::text::split_views(&pair, Str::lit("::"));
        assert!(long.len() == 3 && long[0] == "x" && long[1] == "y" && long[2].is_empty());
        let plain: Str = Str::lit("abc");
        let one = rt::text::split_views(&plain, Str::new());
        assert!(one.len() == 1 && one[0] == "abc");
        let blank: Str = Str::new();
        let none = rt::text::split_views(&blank, Str::lit(","));
        assert!(none.len() == 1 && none[0].is_empty());
        Ok(())
    });
}

// std/text_tests.blood
/// `push_byte` and the ASCII halves of `push_char`/`push_ascii` append one byte each with no
/// heap block, so a byte loop builds `s` in place; a non-ASCII scalar still goes through
/// `from_scalar`.
#[test]
#[cfg(test)]
fn push_byte_push_char_and_push_ascii_append_one_byte_each() {
    rt::testing::check(|| {
        let mut s: Str = Str::new();
        rt::text::push_byte(&mut s, b'A');
        rt::text::push_byte(&mut s, b'B');
        rt::text::push_byte(&mut s, b'C');
        assert!(s == "ABC" && s.len() == 3);
        let mut t: Str = Str::lit("hi");
        rt::text::push_byte(&mut t, b'!');
        assert_eq!(&*t, "hi!");
        let mut u: Str = Str::new();
        rt::text::push_char(&mut u, rt::text::Char(65));
        rt::text::push_ascii(&mut u, rt::text::Ascii(66));
        rt::text::push_char(&mut u, rt::text::Char(233));
        assert!(u.len() == 4 && u == "ABé");
        Ok(())
    });
}

// std/text_tests.blood
/// An append into an empty `str` owns its bytes: `push_byte`, `push_u64`, `push_i64` and
/// `push_u64_pad_start` all hand their Arena scratch slice to [[std.text.push]], which copies it into
/// the string (inline up to 23 bytes), so the result is never a view of a slice the Arena frame that
/// made it has let go. A `raw_str_view` there instead would read whatever the arena gave that byte
/// to next.
#[test]
#[cfg(test)]
fn an_append_into_an_empty_str_owns_its_bytes_so_the_arena_that_made_them_cannot_take_them_back() {
    rt::testing::check(|| {
        let mut b: Str = Str::new();
        {
            let item_1__ = b'A';
            rt::text::push_byte(&mut b, item_1__)
        };
        let mut u: Str = Str::new();
        rt::text::push_u64(&mut u, 12345678901234567890);
        let mut i: Str = Str::new();
        rt::text::push_i64(&mut i, 0 - 9007199254740993);
        let mut p: Str = Str::new();
        rt::text::push_u64_pad_start(&mut p, 7, 5, rt::text::Char(48));
        let mut w: Str = Str::new();
        rt::text::push_u64_pad_start(&mut w, 1, 30, rt::text::Char(32));
        {
            let after = &mut rt::filled::<u8>(0x7F, 64)[..];
            assert!(after.len() == 64 && after[0] == 0x7F);
        }
        assert!(b.len() == 1 && b.as_bytes()[0] == b'A' && b == "A");
        assert_eq!(&*u, "12345678901234567890");
        assert_eq!(&*i, "-9007199254740993");
        assert_eq!(&*p, "00007");
        assert!(w.len() == 30 && w.as_bytes()[0] == b' ' && w.as_bytes()[29] == b'1');
        Ok(())
    });
}

// std/text_tests.blood
/// A builder that knows its size starts from one block: 60 appends fit the 300 reserved.
#[test]
#[cfg(test)]
fn with_capacity_makes_room_so_a_build_of_that_size_allocates_nothing_more() {
    rt::testing::check(|| {
        let mut s: Str = Str::with_capacity(300);
        s.push_str("n=");
        let before: u64 = heap_allocs();
        for i in 0u64..60 {
            s.push_str("abc");
        }
        assert!(heap_allocs() == before && s.len() == 182);
        assert!(s.starts_with("n=abcabc") && s.ends_with("abc"));
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn two_byte_count_covers_every_final_pair_and_skips_overlapping_matches() {
    rt::testing::check(|| {
        for n in 0..132u64 {
            let prefix = rt::text::repeat("x", n);
            assert_eq!(rt::text_tests::count_pair_no_alloc(&prefix, "\r\n"), 0);
            assert_eq!(
                rt::text_tests::count_pair_no_alloc(&rt::str_concat(&prefix, "\r\n"), "\r\n"),
                1
            );
            assert_eq!(
                rt::text_tests::count_pair_no_alloc(&rt::str_concat(&prefix, "éé"), "é"),
                2
            );
            assert_eq!(
                rt::text_tests::count_pair_no_alloc(&rt::text::repeat("a", n), "aa"),
                n / 2
            );
        }
        let dense = rt::text::repeat("ab", 257);
        assert_eq!(rt::text_tests::count_pair_no_alloc(&dense, "ab"), 257);
        assert_eq!(rt::text_tests::count_pair_no_alloc(&dense, "ba"), 256);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn two_byte_count_matches_a_scalar_scan_on_mixed_utf_8() {
    rt::testing::check(|| {
        let mut rng = rt::rand::seeded(417);
        let pieces: [Str; 6] = [
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("é"),
            Str::lit("è"),
            Str::lit("界"),
            Str::lit("🌊"),
        ];
        for n in 0..100u64 {
            let mut s: Str = Str::new();
            for _i in 0..n {
                s.push_str(&pieces[rng.range_u64(0, pieces.len() as u64) as usize]);
            }
            for &needle in ["ab", "é", "aa"].iter() {
                let mut expected: u64 = 0;
                let mut at: u64 = 0;
                while at + 1 < s.len() as u64 {
                    if s.as_bytes()[at as usize] == needle.as_bytes()[0]
                        && s.as_bytes()[(at + 1) as usize] == needle.as_bytes()[1]
                    {
                        expected += 1;
                        at += 2;
                    } else {
                        at += 1;
                    }
                }
                assert_eq!(rt::text_tests::count_pair_no_alloc(&s, needle), expected);
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
/// Covers SWAR word boundaries and UTF-8 edge cases for rfind, eq_ignore_ascii_case, lower/upper,
/// char_count, matches_at, count, replace (1-byte fast path) and camel_case.
#[test]
#[cfg(test)]
fn swar_text_scans_match_byte_semantics_across_word_boundaries_and_utf_8() {
    rt::testing::check(|| {
        assert_eq!(
            (match rt::text::rfind("abcabc", "a") {
                Ok(v) => v,
                Err(NotFound {}) => 99,
            }),
            3
        );
        assert_eq!(
            (match rt::text::rfind("0123456789abcdef0123456789abcdef", "0") {
                Ok(v) => v,
                Err(NotFound {}) => 99,
            }),
            16
        );
        assert_eq!(
            (match rt::text::rfind("0123456789abcdef", "0123") {
                Ok(v) => v,
                Err(NotFound {}) => 99,
            }),
            0
        );
        assert_eq!(
            (match rt::text::rfind("0123456789abcdef", "cdef") {
                Ok(v) => v,
                Err(NotFound {}) => 99,
            }),
            12
        );
        assert_eq!(
            (match rt::text::rfind("0123456789abcdef", "") {
                Ok(v) => v,
                Err(NotFound {}) => 99,
            }),
            16
        );
        assert_eq!(
            (match rt::text::rfind("0123456789abcdef", "z") {
                Ok(v) => v,
                Err(NotFound {}) => 99,
            }),
            99
        );
        assert!(
            "HelloWorld_0123456789_AbCdEf".eq_ignore_ascii_case("helloworld_0123456789_abcdef")
        );
        assert!(
            !"HelloWorld_0123456789_AbCdEf".eq_ignore_ascii_case("helloworld_0123456789_abcdeX")
        );
        assert!(!"@[`{0123456789".eq_ignore_ascii_case("`{@[{123456789"));
        assert!(!"ÀÀÀÀÀÀÀÀ".eq_ignore_ascii_case("àààààààà"));
        let edge: Str = Str::lit("@AZ[`az{0123456789_HelloWorld_XYZ!");
        assert_eq!(
            &*rt::text::lower(&edge),
            "@az[`az{0123456789_helloworld_xyz!"
        );
        assert_eq!(
            &*rt::text::upper(&edge),
            "@AZ[`AZ{0123456789_HELLOWORLD_XYZ!"
        );
        assert!(
            rt::text::upper("a") == "A"
                && rt::text::lower("Z") == "z"
                && rt::text::lower("") == ""
                && rt::text::upper("") == ""
        );
        assert!(rt::text::lower("ÄBC_xyz") == "äbc_xyz" && rt::text::upper("äbc_XYZ") == "ÄBC_XYZ");
        let ascii40: Str = Str::lit("0123456789abcdef0123456789abcdef01234567");
        assert_eq!(rt::text::char_count(&ascii40), 40);
        let utf40: Str = Str::lit("résumé_naïve_café_αβγδ_日本語_0123456789_end!");
        assert_eq!(rt::text::char_count(&utf40), 42);
        assert!(!rt::text::matches_at("éx", 1, "x"));
        assert_eq!(
            &*rt::text::replace("a,b,c,d,e,f,g,h,i,j", ",", ";"),
            "a;b;c;d;e;f;g;h;i;j"
        );
        assert_eq!(
            &*rt::text::replace("no_match_here", ",", ";"),
            "no_match_here"
        );
        assert_eq!(
            &*rt::text::camel_case("HTTPServer_MaxIdle", 45),
            "h-t-t-p-server--max-idle"
        );
        assert!(rt::text::count("aaabaaa", "a") == 6 && rt::text::count("aaabaaa", "aa") == 2);
        Ok(())
    });
}

// std/text_tests.blood
/// Covers push_u64's zero-Arena <100 fast path, empty-target single-copy path, non-empty appends,
/// negative push_i64 empty/non-empty paths, and write_decimal's <100 fast path (including short buffers).
#[test]
#[cfg(test)]
fn push_u64_push_i64_and_write_decimal_match_across_0_105_empty_non_empty_targets_and_short_buffers()
 {
    rt::testing::check(|| {
        for n in 0u64..105 {
            let mut empty: Str = Str::new();
            rt::text::push_u64(&mut empty, n);
            let mut pref: Str = Str::lit("x=");
            rt::text::push_u64(&mut pref, n);
            assert_eq!(&*pref, &*rt::str_concat("x=", &empty));
            assert_eq!(
                (match rt::num::parse_u64(&empty) {
                    Ok(v) => v,
                    Err(rt::OneOf2::A(Malformed { .. })) => 9999,
                    Err(rt::OneOf2::B(Overflow {})) => 9999,
                }),
                n
            );
            assert_eq!(empty.len() as u64, rt::text::decimal_len(n));
            let mut pos_i: Str = Str::new();
            rt::text::push_i64(&mut pos_i, n as i64);
            assert_eq!(&*pos_i, &*empty);
            if n > 0 {
                let mut neg_e: Str = Str::new();
                rt::text::push_i64(&mut neg_e, 0 - n as i64);
                let mut neg_p: Str = Str::lit("v=");
                rt::text::push_i64(&mut neg_p, 0 - n as i64);
                assert!(
                    neg_e == rt::str_concat("-", &empty) && neg_p == rt::str_concat("v=-", &empty)
                );
            }
            {
                let none = &mut rt::filled::<u8>(0, 0)[..];
                assert_eq!(rt::text::write_decimal(none, 0, n), empty.len() as u64);
                let one = &mut rt::filled::<u8>(0, 1)[..];
                assert_eq!(rt::text::write_decimal(one, 0, n), empty.len() as u64);
                assert_eq!(one[0], empty.as_bytes()[0]);
                let full = &mut rt::filled::<u8>(0, 4)[..];
                let end: u64 = rt::text::write_decimal(full, 0, n);
                assert_eq!(end, empty.len() as u64);
                for j in 0u64..end {
                    assert_eq!(full[j as usize], empty.as_bytes()[j as usize]);
                }
            }
        }
        let mut big_e: Str = Str::new();
        rt::text::push_u64(&mut big_e, 18446744073709551615);
        let mut big_p: Str = Str::lit("max=");
        rt::text::push_u64(&mut big_p, 18446744073709551615);
        assert!(big_e == "18446744073709551615" && big_p == "max=18446744073709551615");
        let mut min_e: Str = Str::new();
        rt::text::push_i64(&mut min_e, 0 - 9223372036854775807 - 1);
        let mut min_p: Str = Str::lit("min=");
        rt::text::push_i64(&mut min_p, 0 - 9223372036854775807 - 1);
        assert!(min_e == "-9223372036854775808" && min_p == "min=-9223372036854775808");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn swar_text_predicates_are_total_in_refined_type_laws_across_word_and_utf_8_boundaries() {
    rt::testing::check(|| {
        assert_eq!(
            rt::text_tests::req_text_laws(
                "/usr/local/bin/blood",
                "std/text_tests.blood",
                "YeS_LoNg_WoRd",
                "café_123"
            ),
            8
        );
        assert!(rt::text::matches_at(
            "0123456789abcdef",
            0,
            "0123456789abcdef"
        ));
        assert!(!rt::text::matches_at(
            "0123456789abcdef",
            0,
            "0123456789abcdeX"
        ));
        assert!("AbCdEfGh".eq_ignore_ascii_case("abcdefgh"));
        assert!(!"AbCdEfGh".eq_ignore_ascii_case("abcdefgX"));
        assert!("AbCdEfGhI".eq_ignore_ascii_case("abcdefghi"));
        assert_eq!(rt::text::char_count("0123456789abcdef0123456789abcdef"), 32);
        assert_eq!(
            rt::text::char_count("0123456789abcdef0123456789abcdefé"),
            33
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_covers_ryu_boundaries_24_byte_split_swar_point_shifts_and_zero_heap_allocs() {
    rt::testing::check(|| {
        // Every integer-digit width 1..=16 with fractional part exercises all SWAR shift arms (1, 2..7, 8..15, 16).
        // Every integer-digit width 1..=16 with fractional part exercises all SWAR shift arms (1, 2..7, 8..15, 16).
        let swar_cases: [f64; 10] = [
            1.5,
            12.345,
            1234567.89,
            12345678.125,
            123456789.5,
            12345678901234.5,
            123456789012345.5,
            -12345678.125,
            -123456789012345.5,
            4503599627370495.5,
        ];
        for i in 0..10u64 {
            let mut got: Str = Str::new();
            rt::text::push_f64_shortest(&mut got, swar_cases[i as usize]);
            let back: f64 = match rt::num::parse_f64(&got) {
                Ok(v) => v,
                Err(Malformed { .. }) => 0.0,
            };
            assert_eq!(back.to_bits(), swar_cases[i as usize].to_bits());
        }
        // Exact string checks for critical edges, subnormals, -NaN, 2^52/2^53, powers of 10, and 24-byte -MIN_POSITIVE.
        // Exact string checks for critical edges, subnormals, -NaN, 2^52/2^53, powers of 10, and 24-byte -MIN_POSITIVE.
        let edge_bits: [u64; 17] = [
            0x0000_0000_0000_0000,
            0x8000_0000_0000_0000,
            0x0000_0000_0000_0001,
            0x8000_0000_0000_0001,
            0x0000_0000_0000_0002,
            0x0000_0000_0000_0003,
            0x000f_ffff_ffff_ffff,
            0x0010_0000_0000_0000,
            0x8010_0000_0000_0000,
            0x7fef_ffff_ffff_ffff,
            0xffef_ffff_ffff_ffff,
            0x7ff0_0000_0000_0000,
            0xfff0_0000_0000_0000,
            0xfff8_0000_0000_0001,
            0x4330_0000_0000_0000,
            0x433f_ffff_ffff_ffff,
            0x4340_0000_0000_0000,
        ];
        let edge_want: [Str; 17] = [
            Str::lit("0.0"),
            Str::lit("-0.0"),
            Str::lit("5e-324"),
            Str::lit("-5e-324"),
            Str::lit("1e-323"),
            Str::lit("1.5e-323"),
            Str::lit("2.225073858507201e-308"),
            Str::lit("2.2250738585072014e-308"),
            Str::lit("-2.2250738585072014e-308"),
            Str::lit("1.7976931348623157e308"),
            Str::lit("-1.7976931348623157e308"),
            Str::lit("inf"),
            Str::lit("-inf"),
            Str::lit("NaN"),
            Str::lit("4503599627370496.0"),
            Str::lit("9007199254740991.0"),
            Str::lit("9007199254740992.0"),
        ];
        // Pre-sized destination keeps its heap block with zero heap allocations across all 17 edges (incl. 24 B).
        // Pre-sized destination keeps its heap block with zero heap allocations across all 17 edges (incl. 24 B).
        let mut buf: Str = Str::with_capacity(64);
        let cap_before: u64 = rt::str_cap(&buf);
        rt::text::push_f64_shortest(&mut buf, 1.5);
        let allocs_before: u64 = heap_allocs();
        for i in 0..17u64 {
            buf.clear();
            rt::text::push_f64_shortest(&mut buf, f64::from_bits(edge_bits[i as usize]));
            assert_eq!(&*buf, &*edge_want[i as usize]);
        }
        let allocs_after: u64 = heap_allocs();
        assert!(allocs_after == allocs_before && rt::str_cap(&buf) == cap_before);
        // Halfway ties, e2=0..3 (q=0), and negative decimal thresholds.
        // Halfway ties, e2=0..3 (q=0), and negative decimal thresholds.
        // 2^54 (e2=0, q=0)
        // 2^55 (e2=1, q=0)
        // 2^56 (e2=2, q=0)
        // 2^57 (e2=3, q=0)
        // 1e22 (exact)
        // 1e23
        // 1e-4
        // 1e-5
        // 1e16
        let ties: [u64; 10] = [
            0x4350_0000_0000_0000,
            0x4350_0000_0000_0001,
            0x4360_0000_0000_0000,
            0x4370_0000_0000_0000,
            0x4380_0000_0000_0000,
            0x4480_f0cf_064d_d592,
            0x44b5_2d02_c7e1_4af6,
            0x3f1a_36e2_eb1c_432d,
            0x3ee4_f8b5_88e3_68f1,
            0x4341_c379_37e0_8000,
        ];
        for i in 0..10u64 {
            buf.clear();
            let x: f64 = f64::from_bits(ties[i as usize]);
            rt::text::push_f64_shortest(&mut buf, x);
            let back: f64 = match rt::num::parse_f64(&buf) {
                Ok(v) => v,
                Err(Malformed { .. }) => 0.0,
            };
            assert_eq!(back.to_bits(), ties[i as usize]);
        }
        // Exact 16-digit integer + 1-digit fractional (shift_left == 16) doesn't exist in f64 (ulp >= 2),
        // verify dense neighbors around 2^52 and 2^53 boundary and all powers of 2 by step of 17.
        // Exact 16-digit integer + 1-digit fractional (shift_left == 16) doesn't exist in f64 (ulp >= 2),
        // verify dense neighbors around 2^52 and 2^53 boundary and all powers of 2 by step of 17.
        let mut e: u64 = 0;
        while e <= 2046 {
            let base: u64 = e << 52u64;
            for d in 0..2u64 {
                let b: u64 = if d == 0 { base } else { base | 1 };
                buf.clear();
                rt::text::push_f64_shortest(&mut buf, f64::from_bits(b));
                let back: f64 = match rt::num::parse_f64(&buf) {
                    Ok(v) => v,
                    Err(Malformed { .. }) => 0.0,
                };
                assert_eq!(back.to_bits(), b);
            }
            e = e + 17;
        }
        // Zero-alloc check across prefix append too.
        // Zero-alloc check across prefix append too.
        buf.clear();
        buf.push_str("v=");
        rt::text::push_f64_shortest(&mut buf, f64::from_bits(0x8010_0000_0000_0000));
        assert_eq!(&*buf, "v=-2.2250738585072014e-308");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_byte_covers_all_128_ascii_bytes_in_native_and_const_eval_with_zero_extra_heap_allocs() {
    rt::testing::check(|| {
        assert_eq!(
            (*rt::text_tests::PUSH_BYTE_ALL_ASCII_CONST).len() as u64,
            128
        );
        for i in 0u64..128 {
            assert_eq!(
                (*rt::text_tests::PUSH_BYTE_ALL_ASCII_CONST).as_bytes()[i as usize],
                i as u8
            );
        }
        let mut cap_s: Str = Str::with_capacity(128);
        let before_cap: u64 = heap_allocs();
        for i in 0u64..128 {
            rt::text::push_byte(&mut cap_s, i as u8);
        }
        assert!(cap_s.len() == 128 && heap_allocs() - before_cap == 0);
        assert_eq!(&*cap_s, &*(*rt::text_tests::PUSH_BYTE_ALL_ASCII_CONST));
        let before_sso: u64 = heap_allocs();
        let mut sso: Str = Str::new();
        for i in 0u64..23 {
            rt::text::push_byte(&mut sso, (65 + i) as u8);
        }
        assert!(sso.len() == 23 && heap_allocs() - before_sso == 0);
        for i in 0u64..23 {
            assert_eq!(sso.as_bytes()[i as usize], (65 + i) as u8);
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_u64_and_push_i64_match_exact_boundaries_across_const_eval_and_native_with_zero_heap_allocs()
{
    rt::testing::check(|| {
        let runtime_transcript: Str = rt::text_tests::push_int_boundaries_transcript();
        assert_eq!(
            &*runtime_transcript,
            &*(*rt::text_tests::PUSH_INT_BOUNDARIES_CONST)
        );
        let mut heap_buf: Str = Str::with_capacity(256);
        let mut p: u64 = 10;
        for k in 1u64..20 {
            let vals: [u64; 3] = [p - 1, p, p + 1];
            for j in 0u64..3 {
                let v: u64 = vals[j as usize];
                let before_sso: u64 = heap_allocs();
                let mut e: Str = Str::new();
                rt::text::push_u64(&mut e, v);
                let mut pre: Str = Str::lit("x=");
                rt::text::push_u64(&mut pre, v);
                assert_eq!(heap_allocs() - before_sso, 0);
                assert_eq!(&*pre, &*rt::str_concat("x=", &e));
                assert_eq!(e.len() as u64, rt::text::decimal_len(v));
                assert_eq!(
                    (match rt::num::parse_u64(&e) {
                        Ok(v) => v,
                        Err(rt::OneOf2::A(Malformed { .. })) => 0,
                        Err(rt::OneOf2::B(Overflow {})) => 0,
                    }),
                    v
                );
                {
                    let ref_b = &mut rt::filled::<u8>(0, 24)[..];
                    let end: u64 = rt::text::write_decimal(ref_b, 0, v);
                    assert_eq!(end, e.len() as u64);
                    for i in 0u64..end {
                        assert_eq!(e.as_bytes()[i as usize], ref_b[i as usize]);
                    }
                }
                heap_buf.clear();
                heap_buf.push_str("012345678901234567890123=");
                let before_heap: u64 = heap_allocs();
                rt::text::push_u64(&mut heap_buf, v);
                assert_eq!(heap_allocs() - before_heap, 0);
                assert_eq!(
                    &*heap_buf,
                    &*rt::str_concat("012345678901234567890123=", &e)
                );
            }
            if k <= 18 {
                let nvals: [i64; 3] = [0 - (p - 1) as i64, 0 - p as i64, 0 - (p + 1) as i64];
                for j in 0u64..3 {
                    let nv: i64 = nvals[j as usize];
                    let before_neg: u64 = heap_allocs();
                    let mut ne: Str = Str::new();
                    rt::text::push_i64(&mut ne, nv);
                    let mut npre: Str = Str::lit("x=");
                    rt::text::push_i64(&mut npre, nv);
                    assert_eq!(heap_allocs() - before_neg, 0);
                    assert_eq!(&*npre, &*rt::str_concat("x=", &ne));
                    assert_eq!(
                        (match rt::num::parse_i64(&ne) {
                            Ok(v) => v,
                            Err(rt::OneOf2::A(Malformed { .. })) => 0,
                            Err(rt::OneOf2::B(Overflow {})) => 0,
                        }),
                        nv
                    );
                    {
                        let ref_b = &mut rt::filled::<u8>(0, 24)[..];
                        let end: u64 = rt::text::write_i64(ref_b, 0, nv);
                        assert_eq!(end, ne.len() as u64);
                        for i in 0u64..end {
                            assert_eq!(ne.as_bytes()[i as usize], ref_b[i as usize]);
                        }
                    }
                }
            }
            if k < 19 {
                p = p * 10;
            }
        }
        let before_small: u64 = heap_allocs();
        for n in 0u64..101 {
            let mut s: Str = Str::new();
            rt::text::push_u64(&mut s, n);
            let mut ps: Str = Str::lit("x=");
            rt::text::push_u64(&mut ps, n);
            assert!(
                s.len() as u64 == rt::text::decimal_len(n) && ps.len() as u64 == s.len() as u64 + 2
            );
        }
        for n in 999u64..1002 {
            let mut s: Str = Str::new();
            rt::text::push_u64(&mut s, n);
            assert_eq!(
                (match rt::num::parse_u64(&s) {
                    Ok(v) => v,
                    Err(rt::OneOf2::A(Malformed { .. })) => 0,
                    Err(rt::OneOf2::B(Overflow {})) => 0,
                }),
                n
            );
        }
        let mut umax: Str = Str::new();
        rt::text::push_u64(&mut umax, 18446744073709551615);
        let mut umax_p: Str = Str::lit("x=");
        rt::text::push_u64(&mut umax_p, 18446744073709551615);
        let imin_v: i64 = 0 - 9223372036854775807 - 1;
        let mut imin: Str = Str::new();
        rt::text::push_i64(&mut imin, imin_v);
        let mut imin_p: Str = Str::lit("x=");
        rt::text::push_i64(&mut imin_p, imin_v);
        let mut imin1: Str = Str::new();
        rt::text::push_i64(&mut imin1, 0 - 9223372036854775807);
        let mut imax: Str = Str::new();
        rt::text::push_i64(&mut imax, 9223372036854775807);
        assert_eq!(heap_allocs() - before_small, 0);
        assert!(umax == "18446744073709551615" && umax_p == "x=18446744073709551615");
        assert!(imin == "-9223372036854775808" && imin_p == "x=-9223372036854775808");
        assert!(imin1 == "-9223372036854775807" && imax == "9223372036854775807");
        for v in 0u64..10000 {
            let mut s20: Str = Str::new();
            let x20: u64 = 10000000000000000000 + v * 1000000000000 + v * 100000000 + v * 10000 + v;
            rt::text::push_u64(&mut s20, x20);
            assert_eq!(s20.len() as u64, 20);
            assert_eq!(
                (match rt::num::parse_u64(&s20) {
                    Ok(v) => v,
                    Err(rt::OneOf2::A(Malformed { .. })) => 0,
                    Err(rt::OneOf2::B(Overflow {})) => 0,
                }),
                x20
            );
            let mut s19: Str = Str::new();
            let x19: u64 = 1000000000000000000 + (9999 - v) * 10000 + v;
            rt::text::push_u64(&mut s19, x19);
            assert_eq!(s19.len() as u64, 19);
            assert_eq!(
                (match rt::num::parse_u64(&s19) {
                    Ok(v) => v,
                    Err(rt::OneOf2::A(Malformed { .. })) => 0,
                    Err(rt::OneOf2::B(Overflow {})) => 0,
                }),
                x19
            );
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn find_fold_from_and_next_field_cover_ascii_folding_utf_8_bytes_empties_and_bounds() {
    rt::testing::check(|| {
        assert_eq!(
            rt::text::find_fold_from("Hello, HELLO", "hello", 0).unwrap_or(99),
            0
        );
        assert_eq!(
            rt::text::find_fold_from("Hello, HELLO", "hello", 1).unwrap_or(99),
            7
        );
        assert_eq!(
            rt::text::find_fold_from("Hello, HELLO", "hello", 8).unwrap_or(99),
            99
        );
        assert_eq!(rt::text::find_fold_from("abc", "", 3).unwrap_or(99), 3);
        assert_eq!(rt::text::find_fold_from("abc", "", 4).unwrap_or(99), 99);
        assert_eq!(rt::text::find_fold_from("€AbC", "aBc", 0).unwrap_or(99), 3);
        assert_eq!(rt::text::rfind("abcdefgh", "a").unwrap_or(99), 0);
        assert_eq!(rt::text::rfind("ab______", "a").unwrap_or(99), 0);
        let mut at: u64 = 0;
        assert_eq!(
            &*rt::text::next_field("a,,b", ",", &mut at).unwrap_or_else(|_| Str::lit("!")),
            "a"
        );
        assert_eq!(
            &*rt::text::next_field("a,,b", ",", &mut at).unwrap_or_else(|_| Str::lit("!")),
            ""
        );
        assert_eq!(
            &*rt::text::next_field("a,,b", ",", &mut at).unwrap_or_else(|_| Str::lit("!")),
            "b"
        );
        assert_eq!(
            &*rt::text::next_field("a,,b", ",", &mut at).unwrap_or_else(|_| Str::lit("!")),
            "!"
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_cmp_handles_every_length_0_40_single_byte_flips_nul_utf_8_aliasing_and_zero_heap() {
    rt::testing::check(|| {
        assert!((*rt::text_tests::CMP_VM_CHECK));
        let nul = rt::text::from_scalar(0);
        let hi7f = rt::text::from_scalar(127);
        let hi80 = rt::text::from_scalar(128);
        let hiff = rt::text::from_scalar(255);
        assert!(matches!(
            rt::text_tests::cmp_under_zero_heap(&nul, "a"),
            Ordering::Less
        ));
        assert!(matches!(
            rt::text_tests::cmp_under_zero_heap("a", &nul),
            Ordering::Greater
        ));
        assert!(matches!(
            rt::text_tests::cmp_under_zero_heap(&hi7f, &hi80),
            Ordering::Less
        ));
        assert!(matches!(
            rt::text_tests::cmp_under_zero_heap(&hi80, &hiff),
            Ordering::Less
        ));
        let mut nul_a = Str::lit("abcdefgh");
        nul_a.push_str(&nul);
        nul_a.push_str("a");
        let mut nul_b = Str::lit("abcdefgh");
        nul_b.push_str(&nul);
        nul_b.push_str("b");
        assert!(matches!(
            rt::text_tests::cmp_under_zero_heap(&nul_a, &nul_b),
            Ordering::Less
        ));
        assert!(matches!(
            rt::text_tests::cmp_under_zero_heap(&nul_b, &nul_a),
            Ordering::Greater
        ));
        let mut nul_long_a = Str::lit("0123456789abcdef01234567");
        nul_long_a.push_str(&nul);
        nul_long_a.push_str("x");
        let mut nul_long_b = Str::lit("0123456789abcdef01234567");
        nul_long_b.push_str(&nul);
        nul_long_b.push_str("y");
        assert!(matches!(
            rt::text_tests::cmp_under_zero_heap(&nul_long_a, &nul_long_b),
            Ordering::Less
        ));
        for n in 0u64..41 {
            let mut base = Str::new();
            let mut same = Str::new();
            for i in 0u64..n {
                let ch = rt::text::from_scalar((98 + (i % 20)) as u32);
                base.push_str(&ch);
                same.push_str(&ch);
            }
            let mut ext = base.clone();
            ext.push_str("a");
            assert!(matches!(
                rt::text_tests::cmp_under_zero_heap(&base, &base),
                Ordering::Equal
            ));
            assert!(matches!(
                rt::text_tests::cmp_under_zero_heap(&base, &same),
                Ordering::Equal
            ));
            assert!(matches!(
                rt::text_tests::cmp_under_zero_heap(&base, &ext),
                Ordering::Less
            ));
            assert!(matches!(
                rt::text_tests::cmp_under_zero_heap(&ext, &base),
                Ordering::Greater
            ));
            for pos in 0u64..n {
                let mut lo = Str::new();
                let mut hi = Str::new();
                for i in 0u64..n {
                    let code: u64 = 98 + (i % 20);
                    lo.push_str(&rt::text::from_scalar(
                        (if i == pos { code - 1 } else { code }) as u32,
                    ));
                    hi.push_str(&rt::text::from_scalar(
                        (if i == pos { code + 1 } else { code }) as u32,
                    ));
                }
                assert!(matches!(
                    rt::text_tests::cmp_under_zero_heap(&lo, &base),
                    Ordering::Less
                ));
                assert!(matches!(
                    rt::text_tests::cmp_under_zero_heap(&base, &lo),
                    Ordering::Greater
                ));
                assert!(matches!(
                    rt::text_tests::cmp_under_zero_heap(&base, &hi),
                    Ordering::Less
                ));
                assert!(matches!(
                    rt::text_tests::cmp_under_zero_heap(&hi, &base),
                    Ordering::Greater
                ));
                assert!(matches!(
                    rt::text_tests::cmp_under_zero_heap(&lo, &hi),
                    Ordering::Less
                ));
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_matches_dragonbox_shorter_interval_clamps_exact_ties_and_boundaries() {
    rt::testing::check(|| {
        // Shorter-interval normal powers of 2 where nearest center lies below left endpoint (1/4 vs 1/2 ulp)
        // or carries trailing zeros: exp = 6, 16, 47, 66, 1022, 1023, 1999, 2045.
        // Shorter-interval normal powers of 2 where nearest center lies below left endpoint (1/4 vs 1/2 ulp)
        // or carries trailing zeros: exp = 6, 16, 47, 66, 1022, 1023, 1999, 2045.
        let exps: [u64; 8] = [6, 16, 47, 66, 1022, 1023, 1999, 2045];
        let want: [Str; 8] = [
            Str::lit("7.120236347223045e-307"),
            Str::lit("7.291122019556398e-304"),
            Str::lit("1.56575653125701e-294"),
            Str::lit("8.209073602596753e-289"),
            Str::lit("0.5"),
            Str::lit("1.0"),
            Str::lit("6.386688990511104e293"),
            Str::lit("4.49423283715579e307"),
        ];
        for i in 0..8u64 {
            let mut s: Str = Str::new();
            rt::text::push_f64_shortest(&mut s, f64::from_bits(exps[i as usize] << 52u64));
            assert_eq!(&*s, &*want[i as usize]);
        }
        // Exact integer fast-path boundaries (1..9 digits) and negative 2^53.
        // Exact integer fast-path boundaries (1..9 digits) and negative 2^53.
        let ints: [f64; 6] = [1.0, -9.0, 9999999.0, -9999999.0, 99999999.0, -99999999.0];
        let iwant: [Str; 6] = [
            Str::lit("1.0"),
            Str::lit("-9.0"),
            Str::lit("9999999.0"),
            Str::lit("-9999999.0"),
            Str::lit("99999999.0"),
            Str::lit("-99999999.0"),
        ];
        for i in 0..6u64 {
            let mut s: Str = Str::new();
            rt::text::push_f64_shortest(&mut s, ints[i as usize]);
            assert_eq!(&*s, &*iwant[i as usize]);
        }
        // Mode B max 23-byte negative (-0.000 + 17 digits) and Mode A at=16 (4503599627370495.5).
        // Mode B max 23-byte negative (-0.000 + 17 digits) and Mode A at=16 (4503599627370495.5).
        let mut b1: Str = Str::new();
        rt::text::push_f64_shortest(&mut b1, 4503599627370495.5);
        assert_eq!(&*b1, "4503599627370495.5");
        let mut b2: Str = Str::new();
        let tiny: f64 = -0.00012345678901234567;
        rt::text::push_f64_shortest(&mut b2, tiny);
        let back: f64 = match rt::num::parse_f64(&b2) {
            Ok(v) => v,
            Err(Malformed { .. }) => 0.0,
        };
        assert!(back.to_bits() == tiny.to_bits() && b2.len() <= 23);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn find_byte_in_long_avx2_tails_find_sub_in_swar_borrow_lanes_and_adversarial_fallback() {
    rt::testing::check(|| {
        // Long find_byte_in across the 256-byte threshold and 32-byte tail alignments.
        // Long find_byte_in across the 256-byte threshold and 32-byte tail alignments.
        let lens: [u64; 7] = [255, 256, 272, 287, 288, 303, 321];
        for li in 0..7u64 {
            let mut hay: Str = Str::new();
            for _k in 0..lens[li as usize] {
                hay.push_str("a");
            }
            assert_eq!(
                rt::text::find_byte_in(&hay, 0, hay.len() as u64, 122),
                hay.len() as u64
            );
            hay.push_str("z");
            assert_eq!(
                rt::text::find_byte_in(&hay, 0, hay.len() as u64, 122),
                lens[li as usize]
            );
        }
        // SWAR borrow-lane check: 'a' (0x61) followed by '`' (0x60) differs by 1.
        // SWAR borrow-lane check: 'a' (0x61) followed by '`' (0x60) differs by 1.
        let borrow_hay: Str = Str::lit("a`a`a`a`a`a`a`a`a`a`a`a`aa");
        assert_eq!(rt::text::find(&borrow_hay, "aa").unwrap_or(999), 24);
        assert!(!borrow_hay[..24].contains("aa"));
        // Trigger find_sub_pair_swar fallback (> 4 false positives on repeated single byte).
        // Trigger find_sub_pair_swar fallback (> 4 false positives on repeated single byte).
        let mut adv: Str = Str::new();
        for _k in 0..100u64 {
            adv.push_str("aaaa");
        }
        assert!(!adv.contains("aaaab"));
        adv.push_str("b");
        assert_eq!(rt::text::find(&adv, "aaaab").unwrap_or(9999), 396);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn trim_matches_ascii_bitset_preserves_utf_8_and_push_hex_u64_push_row_avoid_temp_heap_allocs() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::trim_matches("  \"éx€'  ", "\"' "), "éx€");
        assert_eq!(&*rt::text::trim_matches("---é---", "-"), "é");
        assert_eq!(&*rt::text::trim_matches("ééaéé", "é"), "a");
        let mut hx: Str = Str::new();
        let h0: u64 = heap_allocs();
        rt::text::push_hex_u64(&mut hx, 0x0123_4567_89ab_cdef, 16);
        assert!(hx == "0123456789abcdef" && heap_allocs() == h0);
        let mut hx_wide: Str = Str::new();
        rt::text::push_hex_u64(&mut hx_wide, 0x1f, 36);
        assert_eq!(&*hx_wide, "00000000000000000000000000000000001f");
        // push_row with pad == 24 (> SSO 23B) and pad == 70 (> 64B chunk) allocates zero per row.
        // push_row with pad == 24 (> SSO 23B) and pad == 70 (> 64B chunk) allocates zero per row.
        let mut row_buf: Str = Str::with_capacity(256);
        let cells: Vec<Str> = vec![Str::lit("ok"), Str::lit("x"), Str::lit("end")];
        let widths: Vec<u64> = vec![24, 69, 4];
        let r0: u64 = heap_allocs();
        rt::text::push_row(&mut row_buf, &cells, &widths);
        assert!(heap_allocs() == r0 && row_buf.len() as u64 == 26 + 71 + 4);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn write_decimal_and_write_i64_guard_u64_max_offsets_and_short_measuring_buffers() {
    rt::testing::check(|| {
        let buf = &mut rt::filled::<u8>(0x5a, 8)[..];
        let umax: u64 = 18446744073709551615;
        assert_eq!(rt::text::write_decimal(buf, umax, 42), 1);
        assert_eq!(rt::text::write_decimal(buf, umax, 12345), 4);
        assert_eq!(rt::text::write_decimal(buf, umax - 1, 999), 1);
        assert_eq!(rt::text::write_i64(buf, umax, -99), 2);
        assert_eq!(rt::text::write_i64(buf, umax, -9223372036854775807 - 1), 19);
        for i in 0u64..8 {
            assert_eq!(buf[i as usize], 0x5a);
        }
        let empty = &mut rt::filled::<u8>(0, 0)[..];
        assert_eq!(rt::text::write_decimal(empty, 0, 0), 1);
        assert_eq!(rt::text::write_decimal(empty, 0, umax), 20);
        assert_eq!(rt::text::write_i64(empty, 0, -9223372036854775807 - 1), 20);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_u64_and_push_i64_cover_0_999_17_20_digit_edges_and_sso_23_24_byte_boundary_without_heap_allocs()
 {
    rt::testing::check(|| {
        let (umax, imin) = rt::text_tests::check_push_u64_i64_range_zero_alloc();
        let mut su24: Str = Str::lit("abcd");
        rt::text::push_u64(&mut su24, umax);
        assert!(su24.len() == 24 && su24 == "abcd18446744073709551615");
        let mut si24: Str = Str::lit("abcd");
        rt::text::push_i64(&mut si24, imin);
        assert!(si24.len() == 24 && si24 == "abcd-9223372036854775808");
        let u_vals: [u64; 8] = [
            10000000000000000,
            99999999999999999,
            100000000000000000,
            999999999999999999,
            1000000000000000000,
            9999999999999999999,
            10000000000000000000,
            umax,
        ];
        let u_want: [Str; 8] = [
            Str::lit("10000000000000000"),
            Str::lit("99999999999999999"),
            Str::lit("100000000000000000"),
            Str::lit("999999999999999999"),
            Str::lit("1000000000000000000"),
            Str::lit("9999999999999999999"),
            Str::lit("10000000000000000000"),
            Str::lit("18446744073709551615"),
        ];
        for i in 0u64..8 {
            let mut e: Str = Str::new();
            rt::text::push_u64(&mut e, u_vals[i as usize]);
            let mut p: Str = Str::lit("k=");
            rt::text::push_u64(&mut p, u_vals[i as usize]);
            assert!(e == u_want[i as usize] && p == rt::str_concat("k=", &u_want[i as usize]));
        }
        let i_vals: [i64; 7] = [
            -10000000000000000,
            -99999999999999999,
            -100000000000000000,
            -999999999999999999,
            -1000000000000000000,
            -9223372036854775807,
            imin,
        ];
        let i_want: [Str; 7] = [
            Str::lit("-10000000000000000"),
            Str::lit("-99999999999999999"),
            Str::lit("-100000000000000000"),
            Str::lit("-999999999999999999"),
            Str::lit("-1000000000000000000"),
            Str::lit("-9223372036854775807"),
            Str::lit("-9223372036854775808"),
        ];
        for i in 0u64..7 {
            let mut e: Str = Str::new();
            rt::text::push_i64(&mut e, i_vals[i as usize]);
            let mut p: Str = Str::lit("k=");
            rt::text::push_i64(&mut p, i_vals[i as usize]);
            assert!(e == i_want[i as usize] && p == rt::str_concat("k=", &i_want[i as usize]));
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_u64_and_push_i64_preserve_pre_allocated_std_text_with_capacity_buffer_across_all_digit_bands()
 {
    rt::testing::check(|| {
        let mut s: Str = Str::with_capacity(128);
        let (p0, n0, _) = rt::text_tests::str_parts(&s);
        let c0: u64 = rt::str_cap(&s);
        assert!(n0 == 0 && c0 >= 128);
        let u_cases: [u64; 6] = [
            0,
            42,
            123456,
            1234567890123,
            45000000000000000,
            18446744073709551615,
        ];
        let i_cases: [i64; 6] = [
            -7,
            -42,
            -123456,
            -1234567890123,
            -45000000000000000,
            0 - 9223372036854775807 - 1,
        ];
        let allocs0: u64 = heap_allocs();
        rt::text_tests::refill_preallocated_numbers(&mut s, &u_cases, &i_cases);
        assert_eq!(heap_allocs(), allocs0);
        let (p1, _, _) = rt::text_tests::str_parts(&s);
        let c1: u64 = rt::str_cap(&s);
        assert!(p1 == p0 && c1 == c0 && s == "-9223372036854775808:trailing-bytes-past-sso-24");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_from_utf8_lossy_conforms_to_unicode_table_3_7_across_valid_overlong_surrogate_truncated_and_simd_length_inputs()
 {
    rt::testing::check(|| {
        let rep: Str = Str::lit("\u{FFFD}");
        // Empty and valid fast-path inputs (ASCII + exact 2/3/4-byte scalar boundaries).
        // Empty and valid fast-path inputs (ASCII + exact 2/3/4-byte scalar boundaries).
        assert_eq!(&*rt::text_tests::lossy_of(&Vec::new()), "");
        assert_eq!(&*rt::text_tests::lossy_of(&vec![102, 111, 111]), "foo");
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xC2, 0x80]), "\u{0080}");
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xDF, 0xBF]), "\u{07FF}");
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xE0, 0xA0, 0x80]),
            "\u{0800}"
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xED, 0x9F, 0xBF]),
            "\u{D7FF}"
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xEE, 0x80, 0x80]),
            "\u{E000}"
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xEF, 0xBF, 0xBF]),
            "\u{FFFF}"
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF0, 0x90, 0x80, 0x80]),
            "\u{10000}"
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF4, 0x8F, 0xBF, 0xBF]),
            "\u{10FFFF}"
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xF0, 0x9F, 0x94, 0xA5]),
            "é€🔥"
        );
        // Invalid lead and lone continuation bytes -> 1 U+FFFD each.
        // Invalid lead and lone continuation bytes -> 1 U+FFFD each.
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0x80]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xBF]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xC0]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xC1]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xF5]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xFE]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xFF]), &*rep);
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![102, 111, 111, 0xFF, 98, 97, 114]),
            &*rt::text(&[&"foo", &rep, &"bar"])
        );
        // Overlong encodings: each byte is a maximal subpart of length 1 (Table 3-7).
        // Overlong encodings: each byte is a maximal subpart of length 1 (Table 3-7).
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xC0, 0xAF]),
            &*rt::text(&[&rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xC1, 0xBF]),
            &*rt::text(&[&rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xE0, 0x80, 0xAF]),
            &*rt::text(&[&rep, &rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xE0, 0x9F, 0xBF]),
            &*rt::text(&[&rep, &rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF0, 0x80, 0x80, 0xAF]),
            &*rt::text(&[&rep, &rep, &rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF0, 0x8F, 0xBF, 0xBF]),
            &*rt::text(&[&rep, &rep, &rep, &rep])
        );
        // UTF-16 surrogates and scalars past U+10FFFF: each byte is its own maximal subpart.
        // UTF-16 surrogates and scalars past U+10FFFF: each byte is its own maximal subpart.
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xED, 0xA0, 0x80]),
            &*rt::text(&[&rep, &rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xED, 0xBF, 0xBF]),
            &*rt::text(&[&rep, &rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xED, 0xA0, 0x80, 0xED, 0xB0, 0x80]),
            &*rt::text(&[&rep, &rep, &rep, &rep, &rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF4, 0x90, 0x80, 0x80]),
            &*rt::text(&[&rep, &rep, &rep, &rep])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF4, 0xBF, 0xBF, 0xBF]),
            &*rt::text(&[&rep, &rep, &rep, &rep])
        );
        // Truncated valid prefixes -> single U+FFFD per maximal valid prefix.
        // Truncated valid prefixes -> single U+FFFD per maximal valid prefix.
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xC3]), &*rep);
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xC3, 65]),
            &*rt::text(&[&rep, &"A"])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xC3, 0xC3, 0xA9]),
            &*rt::text(&[&rep, &"é"])
        );
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xE2]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xE2, 0x82]), &*rep);
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xE2, 0x82, 65]),
            &*rt::text(&[&rep, &"A"])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xE2, 0x82, 0xC3, 0xA9]),
            &*rt::text(&[&rep, &"é"])
        );
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xF0]), &*rep);
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xF0, 0x9F]), &*rep);
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF0, 0x9F, 65]),
            &*rt::text(&[&rep, &"A"])
        );
        assert_eq!(&*rt::text_tests::lossy_of(&vec![0xF0, 0x9F, 0x94]), &*rep);
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF0, 0x9F, 0x94, 65]),
            &*rt::text(&[&rep, &"A"])
        );
        assert_eq!(
            &*rt::text_tests::lossy_of(&vec![0xF0, 0x9F, 0x94, 0xC3, 0xA9]),
            &*rt::text(&[&rep, &"é"])
        );
        // Long (> 128 B) buffers exercise SIMD validation fast-path (valid) and bulk span copy (lossy).
        // Long (> 128 B) buffers exercise SIMD validation fast-path (valid) and bulk span copy (lossy).
        let mut long_valid: Bytes = Bytes::with_capacity(200);
        for _i in 0..80u64 {
            rt::push_byte(&mut long_valid, b'a');
        }
        rt::push_bytes(&mut long_valid, "café-🔥-".as_bytes());
        for _i in 0..80u64 {
            rt::push_byte(&mut long_valid, b'z');
        }
        let lv_out: Str = rt::text::from_utf8_lossy(&long_valid);
        assert_eq!(&*lv_out, &*bytes_to_str(&long_valid)?);
        let mut long_bad: Bytes = Bytes::with_capacity(200);
        for _i in 0..70u64 {
            rt::push_byte(&mut long_bad, b'x');
        }
        rt::push_byte(&mut long_bad, 0xE2);
        rt::push_byte(&mut long_bad, 0x82);
        rt::push_bytes(&mut long_bad, "é".as_bytes());
        for _i in 0..70u64 {
            rt::push_byte(&mut long_bad, b'y');
        }
        rt::push_byte(&mut long_bad, 0xFF);
        let lb_out: Str = rt::text::from_utf8_lossy(&long_bad);
        let mut want_bad: Str = rt::text::repeat("x", 70);
        want_bad.push_str(&rt::text(&[&rep, &"é"]));
        want_bad.push_str(&rt::text::repeat("y", 70));
        want_bad.push_str(&rep);
        assert_eq!(&*lb_out, &*want_bad);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_from_utf8_slice_validates_utf_8_boundaries_rejects_malformed_bytes_with_exact_offsets_and_returns_owned_str()
 {
    rt::testing::check(|| {
        // Empty, ASCII, and exact 2/3/4-byte scalar boundaries.
        // Empty, ASCII, and exact 2/3/4-byte scalar boundaries.
        assert_eq!(&*rt::text_tests::utf8_slice_ok(&Vec::new())?, "");
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![104, 101, 108, 108, 111])?,
            "hello"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xC2, 0x80])?,
            "\u{0080}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xDF, 0xBF])?,
            "\u{07FF}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xE0, 0xA0, 0x80])?,
            "\u{0800}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xED, 0x9F, 0xBF])?,
            "\u{D7FF}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xEE, 0x80, 0x80])?,
            "\u{E000}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xEF, 0xBF, 0xBF])?,
            "\u{FFFF}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xF0, 0x90, 0x80, 0x80])?,
            "\u{10000}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![0xF4, 0x8F, 0xBF, 0xBF])?,
            "\u{10FFFF}"
        );
        assert_eq!(
            &*rt::text_tests::utf8_slice_ok(&vec![
                0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xF0, 0x9F, 0x94, 0xA5
            ])?,
            "é€🔥"
        );
        // Invalid lead and lone continuation bytes -> exact byte offsets.
        // Invalid lead and lone continuation bytes -> exact byte offsets.
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0x80]), 0);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xBF]), 0);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xC0]), 0);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xC1]), 0);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xF5]), 0);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xFF]), 0);
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![97, 98, 99, 0x80, 100]),
            3
        );
        // Overlong encodings (2, 3, and 4 byte): `at` names the exact offending byte.
        // Overlong encodings (2, 3, and 4 byte): `at` names the exact offending byte.
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xC0, 0xAF]), 0);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xC1, 0xBF]), 0);
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![65, 0xE0, 0x80, 0xAF]),
            2
        );
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![65, 66, 0xE0, 0x9F, 0xBF]),
            3
        );
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![0xF0, 0x80, 0x80, 0xAF]),
            1
        );
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![0xC3, 0xA9, 0xF0, 0x8F, 0xBF, 0xBF]),
            3
        );
        // UTF-16 surrogates (U+D800..U+DFFF) and scalars past U+10FFFF.
        // UTF-16 surrogates (U+D800..U+DFFF) and scalars past U+10FFFF.
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![0xED, 0xA0, 0x80]),
            1
        );
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![65, 0xED, 0xBF, 0xBF]),
            2
        );
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![0xE2, 0x82, 0xAC, 0xF4, 0x90, 0x80, 0x80]),
            4
        );
        // Truncated sequences at end of slice and interrupted by ASCII.
        // Truncated sequences at end of slice and interrupted by ASCII.
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xC3]), 1);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![65, 0xC3, 66]), 2);
        assert_eq!(rt::text_tests::utf8_slice_err_at(&vec![0xE2, 0x82]), 2);
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![0xC3, 0xA9, 0xE2, 0x82, 65]),
            4
        );
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![0xF0, 0x9F, 0x94]),
            3
        );
        assert_eq!(
            rt::text_tests::utf8_slice_err_at(&vec![65, 0xF0, 0x9F, 0x94, 66]),
            4
        );
        // Long (> 128 B) buffers exercise SIMD validation fast path + exact offset past 128 B.
        // Long (> 128 B) buffers exercise SIMD validation fast path + exact offset past 128 B.
        let mut long_ok: Bytes = Bytes::with_capacity(200);
        for _i in 0..80u64 {
            rt::push_byte(&mut long_ok, b'a');
        }
        rt::push_bytes(&mut long_ok, "café-🔥-".as_bytes());
        for _i in 0..80u64 {
            rt::push_byte(&mut long_ok, b'z');
        }
        assert_eq!(&*bytes_to_str(&long_ok)?, &*bytes_to_str(&long_ok)?);
        let mut long_bad: Bytes = Bytes::with_capacity(200);
        for _i in 0..135u64 {
            rt::push_byte(&mut long_bad, b'x');
        }
        rt::push_byte(&mut long_bad, 0xED);
        rt::push_byte(&mut long_bad, 0xA0);
        rt::push_byte(&mut long_bad, 0x80);
        for _i in 0..20u64 {
            rt::push_byte(&mut long_bad, b'y');
        }
        let bad_off: u64 = match 'try_5: {
            let _ = match bytes_to_str(&long_bad) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(bad_off, 136);
        // Returned `str` owns its bytes independently of subsequent source mutation.
        // Returned `str` owns its bytes independently of subsequent source mutation.
        let mut owned_src: Vec<u8> = vec![111, 107, 33];
        let decoded: Str = bytes_to_str(&owned_src)?;
        owned_src[0] = 88;
        assert_eq!(&*decoded, "ok!");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_from_utf8_lossy_and_from_utf8_slice_handle_hostile_utf_8_across_16b_32b_64b_256b_simd_boundaries()
 {
    rt::testing::check(|| {
        let rep: Str = Str::lit("\u{FFFD}");
        let boundaries: Vec<u64> = vec![
            0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 255, 256, 257,
        ];
        // Overlongs, surrogates (U+D800..U+DFFF), > U+10FFFF, and truncated 2/3/4-byte tails.
        // Overlongs, surrogates (U+D800..U+DFFF), > U+10FFFF, and truncated 2/3/4-byte tails.
        let overlong2: Vec<u8> = vec![0xC0, 0x80];
        let overlong3: Vec<u8> = vec![0xE0, 0x80, 0x80];
        let overlong4: Vec<u8> = vec![0xF0, 0x80, 0x80, 0x80];
        let surr_lo: Vec<u8> = vec![0xED, 0xA0, 0x80];
        let surr_mid: Vec<u8> = vec![0xED, 0xAD, 0xBF];
        let surr_hi: Vec<u8> = vec![0xED, 0xBF, 0xBF];
        let above_max: Vec<u8> = vec![0xF4, 0x90, 0x80, 0x80];
        let lead_f5: Vec<u8> = vec![0xF5, 0x80, 0x80, 0x80];
        let trunc2: Vec<u8> = vec![0xC3];
        let trunc3: Vec<u8> = vec![0xE2, 0x82];
        let trunc4: Vec<u8> = vec![0xF0, 0x9F, 0x94];
        for bi in 0..boundaries.len() as u64 {
            let p: u64 = boundaries[bi as usize];
            assert!(rt::text_tests::check_hostile_utf8_at(
                p, &overlong2, 0, 2, ""
            ));
            assert!(rt::text_tests::check_hostile_utf8_at(
                p, &overlong3, 1, 3, "Z"
            ));
            assert!(rt::text_tests::check_hostile_utf8_at(
                p, &overlong4, 1, 4, "é"
            ));
            assert!(rt::text_tests::check_hostile_utf8_at(p, &surr_lo, 1, 3, ""));
            assert!(rt::text_tests::check_hostile_utf8_at(
                p, &surr_mid, 1, 3, "!"
            ));
            assert!(rt::text_tests::check_hostile_utf8_at(
                p, &surr_hi, 1, 3, "🔥"
            ));
            assert!(rt::text_tests::check_hostile_utf8_at(
                p, &above_max, 1, 4, ""
            ));
            assert!(rt::text_tests::check_hostile_utf8_at(
                p, &lead_f5, 0, 4, "ok"
            ));
            assert!(rt::text_tests::check_hostile_utf8_at(p, &trunc2, 1, 1, ""));
            assert!(rt::text_tests::check_hostile_utf8_at(p, &trunc2, 1, 1, "Z"));
            assert!(rt::text_tests::check_hostile_utf8_at(p, &trunc3, 2, 1, ""));
            assert!(rt::text_tests::check_hostile_utf8_at(p, &trunc3, 2, 1, "é"));
            assert!(rt::text_tests::check_hostile_utf8_at(p, &trunc4, 3, 1, ""));
            assert!(rt::text_tests::check_hostile_utf8_at(p, &trunc4, 3, 1, "Z"));
        }
        // Completed valid 2/3/4-byte scalars immediately before stray continuation or invalid lead
        // right on SIMD boundaries must never be rewound into by utf8_rewind_incomplete.
        // Completed valid 2/3/4-byte scalars immediately before stray continuation or invalid lead
        // right on SIMD boundaries must never be rewound into by utf8_rewind_incomplete.
        let mb_prefixes: Vec<Str> = vec![
            Str::lit("é"),
            Str::lit("€"),
            Str::lit("🔥"),
            Str::lit("é€🔥"),
        ];
        let simd_pads: Vec<u64> = vec![0, 14, 16, 30, 32, 62, 64, 254, 256];
        for si in 0..simd_pads.len() as u64 {
            for mi in 0..mb_prefixes.len() as u64 {
                let mut b: Bytes = Bytes::new();
                for _k in 0..simd_pads[si as usize] {
                    rt::push_byte(&mut b, b'p');
                }
                rt::push_bytes(&mut b, mb_prefixes[mi as usize].as_bytes());
                let err_pos: u64 = b.len() as u64;
                rt::push_byte(&mut b, 0x80);
                rt::push_bytes(&mut b, "end".as_bytes());
                let mut want: Str = rt::text::repeat("p", simd_pads[si as usize]);
                want.push_str(&mb_prefixes[mi as usize]);
                want.push_str(&rep);
                want.push_str("end");
                let got_err: u64 = match 'try_5: {
                    let _ = match bytes_to_str(&b) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(999999)
                } {
                    Ok(v) => v,
                    Err(Malformed { at }) => at,
                };
                assert!(got_err == err_pos && rt::text::from_utf8_lossy(&b) == want);
            }
        }
        // Multi-error buffer separated by >256B pure-ASCII runs (exercises 256B SIMD ascii_prefix_end skip
        // after the first SIMD-validated prefix) plus an all-invalid 300B buffer.
        // Multi-error buffer separated by >256B pure-ASCII runs (exercises 256B SIMD ascii_prefix_end skip
        // after the first SIMD-validated prefix) plus an all-invalid 300B buffer.
        let mut multi: Bytes = Bytes::with_capacity(900);
        for _i in 0..270u64 {
            rt::push_byte(&mut multi, b'a');
        }
        rt::push_byte(&mut multi, 0xED);
        rt::push_byte(&mut multi, 0xA0);
        rt::push_byte(&mut multi, 0x80);
        for _i in 0..270u64 {
            rt::push_byte(&mut multi, b'b');
        }
        rt::push_bytes(&mut multi, "café".as_bytes());
        rt::push_byte(&mut multi, 0xF0);
        rt::push_byte(&mut multi, 0x9F);
        rt::push_byte(&mut multi, 0x94);
        for _i in 0..270u64 {
            rt::push_byte(&mut multi, b'c');
        }
        let mut want_multi: Str = rt::text::repeat("a", 270);
        want_multi.push_str(&rt::text(&[&rep, &rep, &rep]));
        want_multi.push_str(&rt::text::repeat("b", 270));
        want_multi.push_str(&rt::text(&[&"café", &rep]));
        want_multi.push_str(&rt::text::repeat("c", 270));
        assert_eq!(&*rt::text::from_utf8_lossy(&multi), &*want_multi);
        let mut all_bad: Bytes = Bytes::with_capacity(300);
        for _i in 0..300u64 {
            rt::push_byte(&mut all_bad, 0xFF);
        }
        assert_eq!(
            &*rt::text::from_utf8_lossy(&all_bad),
            &*rt::text::repeat(&rep, 300)
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn swar_write_decimal_and_write_i64_match_every_digit_band_preserve_sentinels_and_truncate_cleanly()
{
    rt::testing::check(|| {
        let u_cases: [u64; 22] = [
            0,
            1,
            9,
            10,
            99,
            100,
            999,
            1000,
            9999,
            10000,
            9999999,
            10000000,
            99999999,
            100000000,
            4294967295,
            9999999999999999,
            10000000000000000,
            99999999999999999,
            100000000000000000,
            1000000000000000000,
            10000000000000000000,
            18446744073709551615,
        ];
        let u_want: [Str; 22] = [
            Str::lit("0"),
            Str::lit("1"),
            Str::lit("9"),
            Str::lit("10"),
            Str::lit("99"),
            Str::lit("100"),
            Str::lit("999"),
            Str::lit("1000"),
            Str::lit("9999"),
            Str::lit("10000"),
            Str::lit("9999999"),
            Str::lit("10000000"),
            Str::lit("99999999"),
            Str::lit("100000000"),
            Str::lit("4294967295"),
            Str::lit("9999999999999999"),
            Str::lit("10000000000000000"),
            Str::lit("99999999999999999"),
            Str::lit("100000000000000000"),
            Str::lit("1000000000000000000"),
            Str::lit("10000000000000000000"),
            Str::lit("18446744073709551615"),
        ];
        for i in 0u64..22 {
            let v: u64 = u_cases[i as usize];
            let want = &u_want[i as usize];
            let mut buf: [u8; 28] = [0x5a; 28];
            let end: u64 = rt::text::write_decimal(&mut buf, 3, v);
            assert_eq!(end, 3 + want.len() as u64);
            for pre in 0u64..3 {
                assert_eq!(buf[pre as usize], 0x5a);
            }
            for k in 0u64..want.len() as u64 {
                assert_eq!(buf[(3 + k) as usize], want.as_bytes()[k as usize]);
            }
            for post in end..28 {
                assert_eq!(buf[post as usize], 0x5a);
            }
            // Short buffer truncation preserves exact prefix and returns logical end.
            // Short buffer truncation preserves exact prefix and returns logical end.
            let cap: u64 = if want.len() > 1 {
                want.len() as u64 - 1
            } else {
                0
            };
            {
                let trunc = &mut rt::filled::<u8>(0x5a, cap)[..];
                let tend: u64 = rt::text::write_decimal(trunc, 0, v);
                assert_eq!(tend, want.len() as u64);
                for k in 0u64..cap {
                    assert_eq!(trunc[k as usize], want.as_bytes()[k as usize]);
                }
            }
        }
        let imin: i64 = 0 - 9223372036854775807 - 1;
        let i_cases: [i64; 10] = [
            imin,
            0 - 10000000000000000,
            0 - 100000000,
            0 - 10000,
            0 - 100,
            0 - 99,
            0 - 1,
            0,
            42,
            9223372036854775807,
        ];
        let i_want: [Str; 10] = [
            Str::lit("-9223372036854775808"),
            Str::lit("-10000000000000000"),
            Str::lit("-100000000"),
            Str::lit("-10000"),
            Str::lit("-100"),
            Str::lit("-99"),
            Str::lit("-1"),
            Str::lit("0"),
            Str::lit("42"),
            Str::lit("9223372036854775807"),
        ];
        for i in 0u64..10 {
            let mut buf: [u8; 28] = [0x5a; 28];
            let end: u64 = rt::text::write_i64(&mut buf, 2, i_cases[i as usize]);
            let want = &i_want[i as usize];
            assert_eq!(end, 2 + want.len() as u64);
            assert!(buf[0] == 0x5a && buf[1] == 0x5a);
            for k in 0u64..want.len() as u64 {
                assert_eq!(buf[(2 + k) as usize], want.as_bytes()[k as usize]);
            }
            for post in end..28 {
                assert_eq!(buf[post as usize], 0x5a);
            }
        }
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn text_parse_u64_and_parse_i64_read_a_whole_string_and_refuse_junk_empty_input_and_overflow() {
    rt::testing::check(|| {
        assert_eq!(rt::text::parse_u64("0")?, 0);
        assert_eq!(rt::text::parse_u64("80")?, 80);
        assert_eq!(rt::text::parse_u64("+80")?, 80);
        assert_eq!(rt::text::parse_u64("18446744073709551615")?, u64::MAX);
        assert_eq!(rt::text::parse_i64("0")?, 0);
        assert_eq!(
            rt::text::parse_i64("-9223372036854775808")?,
            0 - 9223372036854775807 - 1
        );
        assert_eq!(
            rt::text::parse_i64("+9223372036854775807")?,
            9223372036854775807
        );
        assert_eq!(rt::text::parse_i64("-1")?, 0 - 1);
        // Trailing junk, a leading space and the empty string are whole-string failures, never a
        // prefix parse: "80x" is the port typo a cursor parser used to answer as 80.
        // Trailing junk, a leading space and the empty string are whole-string failures, never a
        // prefix parse: "80x" is the port typo a cursor parser used to answer as 80.
        let junk_cases: [Str; 6] = [
            Str::lit("80x"),
            Str::lit("x80"),
            Str::lit("80 "),
            Str::lit(" 80"),
            Str::new(),
            Str::lit("+"),
        ];
        for s in junk_cases.iter() {
            let unsigned_ok: bool = match 'try_2: {
                let _ = match rt::text::parse_u64(s) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(Malformed { at })) => {
                    assert!(at <= s.len() as u64);
                    false
                }
                Err(rt::OneOf2::B(Overflow {})) => false,
            };
            assert!(!unsigned_ok);
            let signed_ok: bool = match 'try_3: {
                let _ = match rt::text::parse_i64(s) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(Malformed { at })) => {
                    assert!(at <= s.len() as u64);
                    false
                }
                Err(rt::OneOf2::B(Overflow {})) => false,
            };
            assert!(!signed_ok);
        }
        let over: bool = match 'try_4: {
            let _ = match rt::text::parse_u64("18446744073709551616") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { .. })) => false,
        };
        assert!(over);
        let over_signed: bool = match 'try_5: {
            let _ = match rt::text::parse_i64("9223372036854775808") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { .. })) => false,
        };
        assert!(over_signed);
        // A sign the type cannot carry and a magnitude past the signed range are whole-string
        // failures too: `-1` is no `u64` and `-9223372036854775809` underflows `i64` (the bound is
        // `i64.MIN`, one past `i64.MAX` of magnitude), never a wrapped positive.
        // A sign the type cannot carry and a magnitude past the signed range are whole-string
        // failures too: `-1` is no `u64` and `-9223372036854775809` underflows `i64` (the bound is
        // `i64.MIN`, one past `i64.MAX` of magnitude), never a wrapped positive.
        let negative_unsigned: bool = match 'try_6: {
            let _ = match rt::text::parse_u64("-1") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => {
                assert_eq!(at, 0);
                false
            }
            Err(rt::OneOf2::B(Overflow {})) => false,
        };
        assert!(!negative_unsigned);
        let signed_underflow: bool = match 'try_7: {
            let _ = match rt::text::parse_i64("-9223372036854775809") {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { .. })) => false,
        };
        assert!(signed_underflow);
        Ok(())
    });
}

// std/text_tests.blood
/// `ascii_lower_str` folds only `A`..`Z`; every non-ASCII UTF-8 byte is copied as written, so a
/// multi-byte scalar can never reach `push_byte`'s `b < 128` check.
#[test]
#[cfg(test)]
fn ascii_lower_str_folds_ascii_letters_only_and_copies_non_ascii_scalars_intact() {
    rt::testing::check(|| {
        let s: Str = Str::lit("日本語/CAFÉ/🔥/Foo");
        assert_eq!(&*rt::text::ascii_lower_str(&s), "日本語/cafÉ/🔥/foo");
        assert!(rt::text::ascii_lower_str("") == "" && rt::text::ascii_lower_str("abc") == "abc");
        assert!(
            rt::text::ascii_lower_str("ABC") == "abc"
                && rt::text::ascii_lower_str("MiXeD") == "mixed"
        );
        Ok(())
    });
}

// std/text_tests.blood
/// `replace_ascii_byte` replaces one ASCII byte and copies every other byte — including every
/// byte of a multi-byte scalar — unchanged, so a non-ASCII path or identifier cannot trap.
#[test]
#[cfg(test)]
fn replace_ascii_byte_replaces_one_ascii_byte_and_copies_non_ascii_bytes_whole() {
    rt::testing::check(|| {
        let s: Str = Str::lit("日本語/CAFÉ/🔥/Foo");
        assert_eq!(
            &*rt::text::replace_ascii_byte(&s, 47, 95),
            "日本語_CAFÉ_🔥_Foo"
        );
        assert_eq!(
            &*rt::text::replace_ascii_byte(&s, 65, 97),
            "日本語/CaFÉ/🔥/Foo"
        );
        assert_eq!(&*rt::text::replace_ascii_byte(&s, 92, 47), &*s);
        assert_eq!(&*rt::text::replace_ascii_byte("", 47, 95), "");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn len_and_is_empty_answer_a_literal_an_owned_str_and_a_view_str_at_one_header_read() {
    rt::testing::check(|| {
        let lit: Str = Str::lit("hello");
        let mut owned: Str = Str::with_capacity(8);
        owned.push_str("hello");
        let v = &owned;
        let a0 = heap_allocs();
        assert!(lit.len() == 5 && lit.len() == lit.len());
        assert!(owned.len() == 5 && owned.len() == owned.len());
        assert!(v.len() == 5 && v.len() == v.len());
        assert!(!lit.is_empty() && !owned.is_empty() && !v.is_empty());
        assert!("".is_empty() && "".is_empty());
        assert!(!"x".is_empty() && "x".len() == 1);
        assert_eq!(heap_allocs(), a0);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn len_and_is_empty_agree_with_the_len_field_in_const_evaluation() {
    rt::testing::check(|| {
        assert!(rt::text_tests::LEN_OF_LITERAL == 3 && rt::text_tests::FIELD_OF_LITERAL == 3);
        assert!(rt::text_tests::EMPTY_LITERAL);
        assert_eq!(
            rt::text_tests::LEN_OF_LITERAL,
            rt::text_tests::FIELD_OF_LITERAL
        );
        let s: Str = Str::lit("abcd");
        assert!(s.len() == s.len() && s.len() == 4);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_u64_and_push_i64_exact_strings_across_boundaries_and_destination_str_layouts() {
    rt::testing::check(|| {
        let uvals: [u64; 21] = [
            0,
            1,
            9,
            10,
            99,
            100,
            999,
            1000,
            9999,
            10000,
            99999999,
            100000000,
            9999999999999999,
            10000000000000000,
            99999999999999999,
            100000000000000000,
            999999999999999999,
            1000000000000000000,
            9999999999999999999,
            10000000000000000000,
            18446744073709551615,
        ];
        let ustrs: [Str; 21] = [
            Str::lit("0"),
            Str::lit("1"),
            Str::lit("9"),
            Str::lit("10"),
            Str::lit("99"),
            Str::lit("100"),
            Str::lit("999"),
            Str::lit("1000"),
            Str::lit("9999"),
            Str::lit("10000"),
            Str::lit("99999999"),
            Str::lit("100000000"),
            Str::lit("9999999999999999"),
            Str::lit("10000000000000000"),
            Str::lit("99999999999999999"),
            Str::lit("100000000000000000"),
            Str::lit("999999999999999999"),
            Str::lit("1000000000000000000"),
            Str::lit("9999999999999999999"),
            Str::lit("10000000000000000000"),
            Str::lit("18446744073709551615"),
        ];
        let h0: u64 = heap_allocs();
        for i in 0u64..21 {
            let mut s: Str = Str::new();
            rt::text::push_u64(&mut s, uvals[i as usize]);
            assert!(s == ustrs[i as usize] && rt::str_cap(&s) == 0);
        }
        assert_eq!(heap_allocs(), h0);
        // Sample non-trivial 18..=20-digit values exercising every digit slot in swar_pack_4x8.
        // Sample non-trivial 18..=20-digit values exercising every digit slot in swar_pack_4x8.
        let mut s18: Str = Str::new();
        rt::text::push_u64(&mut s18, 123456789012345678);
        assert_eq!(&*s18, "123456789012345678");
        let mut s19: Str = Str::new();
        rt::text::push_u64(&mut s19, 1234567890123456789);
        assert_eq!(&*s19, "1234567890123456789");
        let mut s20: Str = Str::new();
        rt::text::push_u64(&mut s20, 12345678901234567890);
        assert_eq!(&*s20, "12345678901234567890");
        // Signed extremes and boundaries (including 17..=19-digit magnitudes through swar_write_20).
        // Signed extremes and boundaries (including 17..=19-digit magnitudes through swar_write_20).
        let ivals: [i64; 11] = [
            0 - 9223372036854775807 - 1,
            0 - 9223372036854775807,
            0 - 1234567890123456789,
            0 - 1000000000000000000,
            0 - 100000000000000000,
            0 - 99999999999999999,
            0 - 10000000000000000,
            0 - 1,
            0,
            1,
            9223372036854775807,
        ];
        let istrs: [Str; 11] = [
            Str::lit("-9223372036854775808"),
            Str::lit("-9223372036854775807"),
            Str::lit("-1234567890123456789"),
            Str::lit("-1000000000000000000"),
            Str::lit("-100000000000000000"),
            Str::lit("-99999999999999999"),
            Str::lit("-10000000000000000"),
            Str::lit("-1"),
            Str::lit("0"),
            Str::lit("1"),
            Str::lit("9223372036854775807"),
        ];
        for i in 0u64..11 {
            let mut s: Str = Str::new();
            rt::text::push_i64(&mut s, ivals[i as usize]);
            assert_eq!(&*s, &*istrs[i as usize]);
        }
        // Pre-allocated empty and cleared heap str preserves capacity across all 21 boundaries.
        // Pre-allocated empty and cleared heap str preserves capacity across all 21 boundaries.
        let mut buf: Str = Str::with_capacity(64);
        let cap0: u64 = rt::str_cap(&buf);
        let h1: u64 = heap_allocs();
        for i in 0u64..21 {
            rt::text::push_u64(&mut buf, uvals[i as usize]);
            assert!(buf == ustrs[i as usize] && rt::str_cap(&buf) == cap0);
            buf.clear();
        }
        rt::text::push_u64(&mut buf, 123456789012345678);
        rt::text::push_u64(&mut buf, 1234567890123456789);
        rt::text::push_u64(&mut buf, 18446744073709551615);
        assert!(
            buf == "123456789012345678123456789012345678918446744073709551615"
                && rt::str_cap(&buf) == cap0
        );
        assert_eq!(heap_allocs(), h1);
        // Heap growth when spare capacity is insufficient.
        // Heap growth when spare capacity is insufficient.
        let mut tight: Str = Str::with_capacity(24);
        tight.push_str("123456");
        rt::text::push_u64(&mut tight, 1000000000000000000);
        assert!(tight == "1234561000000000000000000" && rt::str_cap(&tight) >= 25);
        // SSO prefix lengths 1..=22 crossing 23 -> 24 with 18- and 20-digit values.
        // SSO prefix lengths 1..=22 crossing 23 -> 24 with 18- and 20-digit values.
        let pad: Str = Str::lit("abcdefghijklmnopqrstuv");
        for plen in 1u64..23 {
            let pfx: Str = Str::from(&pad[..plen as usize]);
            let mut t18: Str = Str::new();
            t18.push_str(&pfx);
            rt::text::push_u64(&mut t18, 123456789012345678);
            assert_eq!(&*t18, &*rt::str_concat(&pfx, "123456789012345678"));
            assert!((plen + 18 <= 23) == (rt::str_cap(&t18) == 0));
            let mut t19: Str = Str::new();
            t19.push_str(&pfx);
            rt::text::push_u64(&mut t19, 1234567890123456789);
            assert_eq!(&*t19, &*rt::str_concat(&pfx, "1234567890123456789"));
            assert!((plen + 19 <= 23) == (rt::str_cap(&t19) == 0));
            let mut t20: Str = Str::new();
            t20.push_str(&pfx);
            rt::text::push_u64(&mut t20, 18446744073709551615);
            assert_eq!(&*t20, &*rt::str_concat(&pfx, "18446744073709551615"));
            assert!((plen + 20 <= 23) == (rt::str_cap(&t20) == 0));
        }
        // Static literal and borrowed slice targets.
        // Static literal and borrowed slice targets.
        let mut lit: Str = Str::lit("abc");
        rt::text::push_u64(&mut lit, 18446744073709551615);
        assert_eq!(&*lit, "abc18446744073709551615");
        let mut backing: Str = Str::with_capacity(40);
        backing.push_str("prefix_payload_for_borrow_test_012345");
        let mut brw: Str = Str::from(&backing[..30]);
        rt::text::push_u64(&mut brw, 18446744073709551615);
        assert!(
            brw == "prefix_payload_for_borrow_test18446744073709551615"
                && backing == "prefix_payload_for_borrow_test_012345"
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_pad_end_mirrors_push_pad_start_across_widths_scalars_and_64_byte_chunks() {
    rt::testing::check(|| {
        let mut s: Str = Str::lit("[");
        rt::text::push_pad_end(&mut s, "hi", 5, rt::text::Char(46));
        s.push_str("]");
        assert_eq!(&*s, "[hi...]");
        let mut eq: Str = Str::new();
        rt::text::push_pad_end(&mut eq, "abcd", 4, rt::text::Char(32));
        assert_eq!(&*eq, "abcd");
        let mut long: Str = Str::new();
        rt::text::push_pad_end(&mut long, "abcdef", 3, rt::text::Char(32));
        assert_eq!(&*long, "abcdef");
        let mut zero: Str = Str::new();
        rt::text::push_pad_end(&mut zero, "hi", 0, rt::text::Char(32));
        assert_eq!(&*zero, "hi");
        let mut empty: Str = Str::new();
        rt::text::push_pad_end(&mut empty, "", 4, rt::text::Char(48));
        assert_eq!(&*empty, "0000");
        let mut utf: Str = Str::new();
        rt::text::push_pad_end(&mut utf, "é", 3, rt::text::Char(32));
        assert!(utf == "é  " && utf.len() == 4);
        let mut mbfill: Str = Str::new();
        rt::text::push_pad_end(&mut mbfill, "a", 3, rt::text::Char(183));
        assert!(mbfill == "a··" && rt::text::char_count(&mbfill) == 3);
        let mut pad_buf: Str = Str::with_capacity(128);
        let h0: u64 = heap_allocs();
        rt::text::push_pad_end(&mut pad_buf, "hi", 70, rt::text::Char(32));
        assert!(pad_buf.len() == 70 && pad_buf.starts_with("hi   "));
        pad_buf.clear();
        rt::text::push_pad_end(&mut pad_buf, "hi", 30, rt::text::Char(95));
        assert!(pad_buf.len() == 30 && pad_buf.starts_with("hi___"));
        assert_eq!(heap_allocs(), h0);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_quoted_and_fmt_quoted_escape_controls_and_quotes_while_passing_utf_8_through() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_quoted(""), "\"\"");
        assert_eq!(&*rt::text::fmt_quoted("abc"), "\"abc\"");
        assert_eq!(&*rt::text::fmt_quoted("a'b"), "\"a'b\"");
        assert_eq!(
            &*rt::text::fmt_quoted("a\"b\\c\nd\re\tf"),
            "\"a\\\"b\\\\c\\nd\\re\\tf\""
        );
        assert_eq!(&*rt::text::fmt_quoted("café € 😀"), "\"café € 😀\"");
        assert_eq!(&*rt::text::fmt_quoted("é\n€\"😀\\"), "\"é\\n€\\\"😀\\\\\"");
        let mut with_nul: Str = Str::lit("a");
        rt::text::push_byte(&mut with_nul, 0);
        with_nul.push_str("b");
        assert_eq!(&*rt::text::fmt_quoted(&with_nul), "\"a\\0b\"");
        for b in 0u64..128 {
            let mut ch: Str = Str::new();
            rt::text::push_byte(&mut ch, b as u8);
            let got: Str = rt::text::fmt_quoted(&ch);
            if b == 0 {
                assert_eq!(&*got, "\"\\0\"");
            } else if b == 9 {
                assert_eq!(&*got, "\"\\t\"");
            } else if b == 10 {
                assert_eq!(&*got, "\"\\n\"");
            } else if b == 13 {
                assert_eq!(&*got, "\"\\r\"");
            } else if b == 34 {
                assert_eq!(&*got, "\"\\\"\"");
            } else if b == 92 {
                assert_eq!(&*got, "\"\\\\\"");
            } else if b < 32 || b == 127 {
                let mut want: Str = Str::lit("\"\\x");
                rt::text::push_hex_u64(&mut want, b, 2);
                want.push_str("\"");
                assert_eq!(&*got, &*want);
            } else {
                assert!(
                    got.len() == 3
                        && got.as_bytes()[0] == b'"'
                        && got.as_bytes()[1] == b as u8
                        && got.as_bytes()[2] == b'"'
                );
            }
        }
        let mut qbuf: Str = Str::with_capacity(128);
        qbuf.push_str("key=");
        let a0: u64 = heap_allocs();
        rt::text::push_quoted(&mut qbuf, "plain_utf8_café_0123456789_0123456789");
        qbuf.push_str(" esc=");
        rt::text::push_quoted(&mut qbuf, "a\nb\tc\"d\\e");
        assert_eq!(
            &*qbuf,
            "key=\"plain_utf8_café_0123456789_0123456789\" esc=\"a\\nb\\tc\\\"d\\\\e\""
        );
        assert_eq!(heap_allocs(), a0);
        let mut ctrl: Str = Str::new();
        rt::text::push_byte(&mut ctrl, 1);
        rt::text::push_byte(&mut ctrl, 31);
        rt::text::push_byte(&mut ctrl, 127);
        qbuf.clear();
        let a1: u64 = heap_allocs();
        rt::text::push_quoted(&mut qbuf, &ctrl);
        assert!(qbuf == "\"\\x01\\x1f\\x7f\"" && heap_allocs() == a1);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn zeroize_empties_empty_static_inline_sso_heap_and_sliced_strings_without_mutating_source() {
    rt::testing::check(|| {
        let mut empty: Str = Str::new();
        rt::text_zeroize(&mut empty);
        assert!(empty == "" && empty.is_empty());
        rt::text_zeroize(&mut empty);
        assert_eq!(&*empty, "");
        let mut short_lit: Str = Str::lit("hello");
        rt::text_zeroize(&mut short_lit);
        assert!(short_lit == "" && short_lit.is_empty());
        let mut long_lit: Str =
            Str::lit("a static string literal strictly longer than twenty-three bytes");
        let allocs0: u64 = heap_allocs();
        rt::text_zeroize(&mut long_lit);
        assert!(long_lit == "" && long_lit.is_empty() && heap_allocs() == allocs0);
        let mut sso1: Str = Str::new();
        sso1.push_str("a");
        rt::text_zeroize(&mut sso1);
        assert!(sso1 == "" && sso1.is_empty() && rt::str_concat(&sso1, "z") == "z");
        sso1.push_str("after");
        assert_eq!(&*sso1, "after");
        let mut sso23: Str = Str::new();
        sso23.push_str("12345678901234567890123");
        assert_eq!(sso23.len() as u64, 23);
        rt::text_zeroize(&mut sso23);
        assert!(sso23 == "" && sso23.is_empty());
        let mut heap: Str = Str::with_capacity(128);
        heap.push_str("secret-heap-payload-longer-than-twenty-three-bytes");
        let mut sub: Str = Str::from(&heap[..32]);
        rt::text_zeroize(&mut sub);
        assert!(sub == "" && sub.is_empty());
        assert_eq!(&*heap, "secret-heap-payload-longer-than-twenty-three-bytes");
        rt::text_zeroize(&mut heap);
        assert!(heap == "" && heap.is_empty());
        let allocs1: u64 = heap_allocs();
        heap.push_str("reused-without-realloc-0123456789");
        assert!(heap == "reused-without-realloc-0123456789" && heap_allocs() == allocs1);
        heap.clear();
        rt::text_zeroize(&mut heap);
        assert!(heap == "" && heap.is_empty());
        assert_eq!(heap_allocs(), allocs1);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_scalar_and_push_bool_match_from_scalar_replace_invalid_scalars_and_stay_zero_alloc() {
    rt::testing::check(|| {
        assert_eq!(
            &*(*rt::text_tests::PUSH_HELPERS_CONST),
            "Aé€😀\u{FFFD}\u{FFFD}:true,false:ok"
        );
        assert_eq!(
            &*rt::text_tests::push_helpers_const_sample(),
            &*(*rt::text_tests::PUSH_HELPERS_CONST)
        );
        // Valid UTF-8 width boundaries (1, 2, 3, 4 bytes) and invalid surrogates / > U+10FFFF.
        // Valid UTF-8 width boundaries (1, 2, 3, 4 bytes) and invalid surrogates / > U+10FFFF.
        let valid: [u32; 11] = [
            0, 0x7F, 0x80, 0x7FF, 0x800, 0xD7FF, 0xE000, 0xFFFF, 0x10000, 0x1F600, 0x10FFFF,
        ];
        for i in 0u64..11 {
            let cp: u32 = valid[i as usize];
            let mut got: Str = Str::new();
            rt::text::push_scalar(&mut got, cp);
            assert_eq!(&*got, &*rt::text::from_scalar(cp));
        }
        let bad: [u32; 5] = [0xD800, 0xDAAA, 0xDFFF, 0x110000, 0xFFFF_FFFF];
        for i in 0u64..5 {
            let mut got: Str = Str::lit("[");
            rt::text::push_scalar(&mut got, bad[i as usize]);
            rt::text::push_byte(&mut got, b']');
            assert_eq!(&*got, "[\u{FFFD}]");
        }
        let mut buf: Str = Str::with_capacity(128);
        let a0: u64 = heap_allocs();
        rt::text::push_scalar(&mut buf, 0);
        rt::text::push_scalar(&mut buf, 0x7F);
        rt::text::push_scalar(&mut buf, 0xE9);
        rt::text::push_scalar(&mut buf, 0x20AC);
        rt::text::push_scalar(&mut buf, 0x1F600);
        rt::text::push_scalar(&mut buf, 0xD800);
        rt::text::push_scalar(&mut buf, 0x110000);
        rt::text::push_bool(&mut buf, true);
        rt::text::push_bool(&mut buf, false);
        assert_eq!(heap_allocs(), a0);
        assert!(
            buf.len() == 26
                && buf.as_bytes()[0] == 0
                && buf.as_bytes()[1] == 0x7F
                && buf.ends_with("truefalse")
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn push_utf8_appends_valid_slices_and_leaves_target_untouched_on_malformed() {
    rt::testing::check(|| {
        let mut s: Str = Str::with_capacity(128);
        s.push_str("head:");
        let a0: u64 = heap_allocs();
        rt::text::push_utf8(&mut s, &[])?;
        rt::text::push_utf8(&mut s, b"ascii-")?;
        let mb: [u8; 9] = [0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xF0, 0x9F, 0x98, 0x80];
        rt::text::push_utf8(&mut s, &mb)?;
        assert_eq!(heap_allocs(), a0);
        assert_eq!(&*s, "head:ascii-é€😀");
        let long_utf8: Str = Str::lit("longer-than-twenty-three-bytes-café-😀");
        let long_vec: Vec<u8> = long_utf8.as_bytes().to_vec();
        rt::text::push_byte(&mut s, b'|');
        rt::text::push_utf8(&mut s, &long_vec)?;
        assert_eq!(
            &*s,
            "head:ascii-é€😀|longer-than-twenty-three-bytes-café-😀"
        );
        let (p0, n0, _) = rt::text_tests::str_parts(&s);
        let c0: u64 = rt::str_cap(&s);
        let bad_cont: [u8; 3] = [65, 0x80, 66];
        let bad_overlong: [u8; 2] = [0xC0, 0xAF];
        let bad_surr: [u8; 4] = [65, 0xED, 0xA0, 0x80];
        let bad_trunc: [u8; 3] = [0xF0, 0x9F, 0x98];
        let at_cont: u64 = match 'try_1: {
            match rt::text::push_utf8(&mut s, &bad_cont) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        let at_over: u64 = match 'try_2: {
            match rt::text::push_utf8(&mut s, &bad_overlong) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        let at_surr: u64 = match 'try_3: {
            match rt::text::push_utf8(&mut s, &bad_surr) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        let at_trunc: u64 = match 'try_4: {
            match rt::text::push_utf8(&mut s, &bad_trunc) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert!(at_cont == 1 && at_over == 0 && at_surr == 2 && at_trunc == 3);
        let (p1, n1, _) = rt::text_tests::str_parts(&s);
        assert!(p1 == p0 && n1 == n0 && rt::str_cap(&s) == c0);
        assert_eq!(
            &*s,
            "head:ascii-é€😀|longer-than-twenty-three-bytes-café-😀"
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn str_dot_call_builder_helpers_compose_across_empty_sso_reserve_and_integer_extremes() {
    rt::testing::check(|| {
        let mut s: Str = Str::new();
        rt::text_reserve(&mut s, 0);
        rt::text_reserve(&mut s, 20);
        s.push_str("u=");
        rt::text::push_u64(&mut s, 0);
        rt::text::push_byte(&mut s, b',');
        rt::text::push_u64(&mut s, 18446744073709551615);
        s.push_str(" i=");
        rt::text::push_i64(&mut s, 0 - 9223372036854775807 - 1);
        rt::text::push_byte(&mut s, b',');
        rt::text::push_i64(&mut s, 9223372036854775807);
        s.push_str(" c=");
        rt::text::push_char(&mut s, rt::text::Char(0xE9));
        rt::text::push_scalar(&mut s, 0x1F600);
        s.push_str(" b=");
        rt::text::push_bool(&mut s, true);
        assert_eq!(
            &*s,
            "u=0,18446744073709551615 i=-9223372036854775808,9223372036854775807 c=é😀 b=true"
        );
        // with_capacity starting below SSO grows cleanly across 23 -> 24+ bytes; reserve + clear reuse.
        // with_capacity starting below SSO grows cleanly across 23 -> 24+ bytes; reserve + clear reuse.
        let mut small: Str = Str::with_capacity(8);
        small.push_str("12345678901234567890123");
        assert_eq!(small.len() as u64, 23);
        rt::text::push_byte(&mut small, b'!');
        assert!(small.len() == 24 && small == "12345678901234567890123!");
        rt::text_reserve(&mut small, 64);
        let a0: u64 = heap_allocs();
        for _i in 0u64..16 {
            small.push_str("abcd");
        }
        assert!(small.len() == 88 && heap_allocs() == a0);
        small.clear();
        assert!(small == "" && small.is_empty());
        let a1: u64 = heap_allocs();
        rt::text::push_utf8(&mut small, b"reused")?;
        assert!(small == "reused" && heap_allocs() == a1);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn damerau_levenshtein_cap_0_and_1_match_cap_2_exhaustively_over_abc_up_to_length_5_and_utf_8() {
    rt::testing::check(|| {
        let mut words: Vec<Str> = vec![Str::new()];
        let mut level_start: u64 = 0;
        for _len in 0u64..5 {
            let level_end: u64 = words.len() as u64;
            for i in level_start..level_end {
                words.push(rt::str_concat(&words[i as usize], "a"));
                words.push(rt::str_concat(&words[i as usize], "b"));
                words.push(rt::str_concat(&words[i as usize], "c"));
            }
            level_start = level_end;
        }
        assert_eq!(words.len() as u64, 364);
        for i in 0u64..words.len() as u64 {
            for j in 0u64..words.len() as u64 {
                let ref2: Option<u64> =
                    rt::text::damerau_levenshtein(&words[i as usize], &words[j as usize], 2);
                let d0: Option<u64> =
                    rt::text::damerau_levenshtein(&words[i as usize], &words[j as usize], 0);
                let d1: Option<u64> =
                    rt::text::damerau_levenshtein(&words[i as usize], &words[j as usize], 1);
                assert!(rt::text_tests::opt_u64_eq(
                    d0,
                    rt::text_tests::clamp_opt_u64(ref2, 0)
                ));
                assert!(rt::text_tests::opt_u64_eq(
                    d1,
                    rt::text_tests::clamp_opt_u64(ref2, 1)
                ));
            }
        }
        // Multi-byte UTF-8 pairs whose first differing byte falls mid-scalar.
        // Multi-byte UTF-8 pairs whose first differing byte falls mid-scalar.
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein("é", "è", 0),
            None
        ));
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein("é", "è", 1),
            Some(1)
        ));
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein("café", "cafè", 1),
            Some(1)
        ));
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein("éa", "aé", 1),
            None
        ));
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein("é", "😀", 1),
            None
        ));
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn damerau_levenshtein_cap_0_and_1_run_with_zero_heap_allocations_on_512_byte_strings() {
    rt::testing::check(|| {
        let base: Str = rt::text_tests::make_pattern_str(512);
        let same: Str = rt::text_tests::make_pattern_str(512);
        let sub_s: Str = rt::text_tests::with_byte_replaced(&base, 0, "z");
        let sub_m: Str = rt::text_tests::with_byte_replaced(&base, 256, "z");
        let sub_e: Str = rt::text_tests::with_byte_replaced(&base, 511, "z");
        let swap_s: Str = rt::text_tests::with_bytes_swapped(&base, 0, 1);
        let swap_m: Str = rt::text_tests::with_bytes_swapped(&base, 256, 257);
        let swap_e: Str = rt::text_tests::with_bytes_swapped(&base, 510, 511);
        let ins_s: Str = rt::text_tests::with_byte_inserted(&base, 0, "z");
        let ins_m: Str = rt::text_tests::with_byte_inserted(&base, 256, "z");
        let ins_e: Str = rt::text_tests::with_byte_inserted(&base, 512, "z");
        let del_s: Str = rt::text_tests::with_byte_deleted(&base, 0);
        let del_m: Str = rt::text_tests::with_byte_deleted(&base, 256);
        let del_e: Str = rt::text_tests::with_byte_deleted(&base, 511);
        let d2_sub: Str = rt::text_tests::with_byte_replaced(&sub_s, 511, "z");
        let d2_swap: Str = rt::text_tests::with_bytes_swapped(&base, 256, 258);
        let d2_len: Str = rt::text_tests::with_byte_inserted(&ins_e, 0, "z");
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein(&base, &d2_sub, 2),
            Some(2)
        ));
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein(&base, &d2_swap, 2),
            Some(2)
        ));
        assert!(rt::text_tests::opt_u64_eq(
            rt::text::damerau_levenshtein(&base, &d2_len, 2),
            Some(2)
        ));
        let a0: u64 = heap_allocs();
        assert!(rt::text_tests::check_damerau_cap01_zero_alloc(
            &base, &same, &sub_s, &sub_m, &sub_e, &swap_s, &swap_m, &swap_e, &ins_s, &ins_m,
            &ins_e, &del_s, &del_m, &del_e, &d2_sub, &d2_swap, &d2_len
        ));
        assert_eq!(heap_allocs(), a0);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn text_replace_1b_1b_delete_replace_ascii_byte_and_repeat_23_byte_sso_boundaries() {
    rt::testing::check(|| {
        // 15, 16, 23, and 24-byte 1B->1B replace & replace_ascii_byte (including UTF-8 pass-through).
        // 15, 16, 23, and 24-byte 1B->1B replace & replace_ascii_byte (including UTF-8 pass-through).
        assert_eq!(&*rt::text::replace("a", "a", "b"), "b");
        assert_eq!(
            &*rt::text::replace("a/b/c/d/e/f/g/h", "/", "_"),
            "a_b_c_d_e_f_g_h"
        );
        assert_eq!(
            &*rt::text::replace("a/b/c/d/e/f/g/h/", "/", "_"),
            "a_b_c_d_e_f_g_h_"
        );
        assert_eq!(
            &*rt::text::replace("0123456789/123456789/12", "/", "-"),
            "0123456789-123456789-12"
        );
        assert_eq!(
            &*rt::text::replace("0123456789/123456789/123", "/", "-"),
            "0123456789-123456789-123"
        );
        assert_eq!(
            &*rt::text::replace_ascii_byte("日本語/CAFÉ/x", 47, 95),
            "日本語_CAFÉ_x"
        );
        assert_eq!(
            &*rt::text::replace_ascii_byte("0123456789/123456789/12", 47, 45),
            "0123456789-123456789-12"
        );
        assert_eq!(
            &*rt::text::replace_ascii_byte("0123456789/123456789/123", 47, 45),
            "0123456789-123456789-123"
        );
        // 1B delete <= 23B (including deleting all bytes and first > 0).
        // 1B delete <= 23B (including deleting all bytes and first > 0).
        assert_eq!(&*rt::text::replace("///", "/", ""), "");
        assert_eq!(&*rt::text::replace("abc/def/ghi", "/", ""), "abcdefghi");
        assert_eq!(
            &*rt::text::replace("0123456789/123456789/12", "/", ""),
            "012345678912345678912"
        );
        assert_eq!(
            &*rt::text::replace("0123456789/123456789/123", "/", ""),
            "0123456789123456789123"
        );
        // repeat <= 23B (1/2/3/4/7/8-byte patterns, UTF-8, < 8B and >= 8B, exact 23B and 24B).
        // repeat <= 23B (1/2/3/4/7/8-byte patterns, UTF-8, < 8B and >= 8B, exact 23B and 24B).
        assert!(rt::text::repeat("x", 0) == "" && rt::text::repeat("x", 1) == "x");
        assert_eq!(&*rt::text::repeat(" ", 4), "    ");
        assert_eq!(&*rt::text::repeat(" ", 16), "                ");
        assert_eq!(&*rt::text::repeat("-", 23), "-----------------------");
        assert_eq!(&*rt::text::repeat("-", 24), "------------------------");
        assert_eq!(&*rt::text::repeat("ab", 11), "ababababababababababab");
        assert_eq!(&*rt::text::repeat("abc", 7), "abcabcabcabcabcabcabc");
        assert_eq!(&*rt::text::repeat("abcd", 5), "abcdabcdabcdabcdabcd");
        assert_eq!(&*rt::text::repeat("abcdefg", 3), "abcdefgabcdefgabcdefg");
        assert_eq!(&*rt::text::repeat("abcdefgh", 2), "abcdefghabcdefgh");
        assert_eq!(&*rt::text::repeat("東", 7), "東東東東東東東");
        // Zero heap allocations on <= 23-byte outputs.
        // Zero heap allocations on <= 23-byte outputs.
        let (l1, l2, l3, l4, l5, l6, l7) = rt::text_tests::replace_repeat_inline_lens_zero_alloc();
        assert!(l1 == 23 && l2 == 15 && l3 == 21 && l4 == 23 && l5 == 21 && l6 == 16 && l7 == 0);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_replace_23_byte_sso_stack_paths_across_1b_grow_equal_shrink_and_multi_grow_spill() {
    rt::testing::check(|| {
        // 1b-grow: exact 23 B (SSO fit) and 24 B (heap).
        // 1b-grow: exact 23 B (SSO fit) and 24 B (heap).
        assert_eq!(
            &*rt::text::replace("a/b/c/d/e/f/g/h/", "/", ":"),
            "a:b:c:d:e:f:g:h:"
        );
        assert_eq!(
            &*rt::text::replace("01234567890123456789a", "a", "xyz"),
            "01234567890123456789xyz"
        ); // 23 B
        assert_eq!(
            &*rt::text::replace("012345678901234567890a", "a", "xyz"),
            "012345678901234567890xyz"
        ); // 24 B
        assert_eq!(&*rt::text::replace("a/b/c/d", "/", "::"), "a::b::c::d");
        assert_eq!(
            &*rt::text::replace("/", "/", "01234567890123456789012"),
            "01234567890123456789012"
        ); // 23 B
        assert_eq!(
            &*rt::text::replace("/", "/", "012345678901234567890123"),
            "012345678901234567890123"
        ); // 24 B
        // Multi-byte equal length: 23 B and 24 B, multiple + adjacent matches.
        // Multi-byte equal length: 23 B and 24 B, multiple + adjacent matches.
        assert_eq!(&*rt::text::replace("foobarfoo", "foo", "qux"), "quxbarqux");
        assert_eq!(
            &*rt::text::replace("01234567890123456789abc", "abc", "xyz"),
            "01234567890123456789xyz"
        ); // 23 B
        assert_eq!(
            &*rt::text::replace("012345678901234567890abc", "abc", "xyz"),
            "012345678901234567890xyz"
        ); // 24 B
        // Multi-byte shrink (including delete tlen == 0) at 23 B and 24 B.
        // Multi-byte shrink (including delete tlen == 0) at 23 B and 24 B.
        assert_eq!(&*rt::text::replace("foo_bar_foo", "foo", "x"), "x_bar_x");
        assert_eq!(&*rt::text::replace("foo_foo", "foo", ""), "_");
        assert_eq!(&*rt::text::replace("foofoo", "foo", ""), "");
        assert_eq!(
            &*rt::text::replace("01234567890123456789abc", "abc", "z"),
            "01234567890123456789z"
        );
        assert_eq!(
            &*rt::text::replace("012345678901234567890abc", "abc", "z"),
            "012345678901234567890z"
        );
        // Multi-byte grow: exact 23 B fit, spill on segment copy (seg > 23 - w), and spill on replacement (tlen > 23 - w).
        // Multi-byte grow: exact 23 B fit, spill on segment copy (seg > 23 - w), and spill on replacement (tlen > 23 - w).
        assert_eq!(&*rt::text::replace("ab_cd_ab", "ab", "xyz"), "xyz_cd_xyz");
        assert_eq!(
            &*rt::text::replace("01234567890123456789ab", "ab", "xyz"),
            "01234567890123456789xyz"
        ); // 23 B
        assert_eq!(
            &*rt::text::replace("ab012345678901234567890", "ab", "xyz"),
            "xyz012345678901234567890"
        ); // 24 B seg spill
        assert_eq!(
            &*rt::text::replace("ab01234567890123456ab", "ab", "xyz"),
            "xyz01234567890123456xyz"
        ); // 23 B
        assert_eq!(
            &*rt::text::replace("ab012345678901234567ab", "ab", "xyz"),
            "xyz012345678901234567xyz"
        ); // 24 B tlen spill (must not drop 2nd ab!)
        assert_eq!(
            &*rt::text::replace("ab_ab_ab", "ab", "0123456789"),
            "0123456789_0123456789_0123456789"
        );
        assert_eq!(
            &*rt::text::replace("ababab", "ab", "0123456789"),
            "012345678901234567890123456789"
        ); // adjacent seg==0 spill // tlen spill with remaining matches
        assert_eq!(
            &*rt::text::replace("012345678901234567890ab", "ab", "xyz"),
            "012345678901234567890xyz"
        ); // first + tlen == 24
        // Multi-byte UTF-8 preserved.
        // Multi-byte UTF-8 preserved.
        assert_eq!(&*rt::text::replace("café_café", "café", "thé"), "thé_thé");
        assert_eq!(&*rt::text::replace("thé_thé", "thé", "café"), "café_café");
        // Zero heap allocations for all 4 SSO paths, and results survive an intervening heap allocation.
        // Zero heap allocations for all 4 SSO paths, and results survive an intervening heap allocation.
        let s1: Str = Str::lit("a/b/c/d");
        let s2: Str = Str::lit("01234567890123456789abc");
        let s3: Str = Str::lit("foo_bar_foo");
        let s4: Str = Str::lit("ab01234567890123456ab");
        let (r1, r2, r3, r4) = rt::text_tests::replace_sso_stack_zero_alloc(&s1, &s2, &s3, &s4);
        let _clobber: Str = rt::text::replace("ab_ab_ab", "ab", "0123456789");
        assert!(
            r1 == "a::b::c::d"
                && r2 == "01234567890123456789xyz"
                && r3 == "x_bar_x"
                && r4 == "xyz01234567890123456xyz"
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_replace_covers_all_six_dispatch_paths_for_constant_and_dynamic_arguments() {
    rt::testing::check(|| {
        let pairs: [(Str, Str, Str, Str); 12] = [
            (
                Str::lit("hello"),
                Str::new(),
                Str::lit("x"),
                Str::lit("hello"),
            ),
            (Str::new(), Str::lit("a"), Str::lit("b"), Str::new()),
            (
                Str::lit("hi"),
                Str::lit("hello"),
                Str::lit("x"),
                Str::lit("hi"),
            ),
            (
                Str::lit("a,b,c"),
                Str::lit(","),
                Str::lit(","),
                Str::lit("a,b,c"),
            ),
            (
                Str::lit("a,b,c"),
                Str::lit(","),
                Str::lit(";"),
                Str::lit("a;b;c"),
            ),
            (
                Str::lit("a,b,c"),
                Str::lit(","),
                Str::new(),
                Str::lit("abc"),
            ),
            (
                Str::lit("1+1=2"),
                Str::lit("1"),
                Str::lit("one"),
                Str::lit("one+one=2"),
            ),
            (
                Str::lit("foobarfoo"),
                Str::lit("foo"),
                Str::lit("foo"),
                Str::lit("foobarfoo"),
            ),
            (
                Str::lit("foobarfoo"),
                Str::lit("foo"),
                Str::lit("baz"),
                Str::lit("bazbarbaz"),
            ),
            (
                Str::lit("foobarfoo"),
                Str::lit("foo"),
                Str::lit("x"),
                Str::lit("xbarx"),
            ),
            (
                Str::lit("foobarfoo"),
                Str::lit("foo"),
                Str::new(),
                Str::lit("bar"),
            ),
            (
                Str::lit("ab_ab"),
                Str::lit("ab"),
                Str::lit("wxyz"),
                Str::lit("wxyz_wxyz"),
            ),
        ];
        for p in pairs.iter() {
            assert_eq!(&*rt::text::replace(&p.0, &p.1, &p.2), &*p.3);
        }
        assert_eq!(&*rt::text::replace("", "", ""), "");
        assert_eq!(&*rt::text::replace("", "a", ""), "");
        assert_eq!(&*rt::text::replace("", "a", "xy"), "");
        assert_eq!(&*rt::text::replace("a", "a", "a"), "a");
        assert_eq!(&*rt::text::replace("a,b,c", ",", ";"), "a;b;c");
        assert_eq!(&*rt::text::replace("a,b,c", ",", ""), "abc");
        assert_eq!(&*rt::text::replace("1+1=2", "1", "one"), "one+one=2");
        assert_eq!(
            &*rt::text::replace("a,b,c,d,e,f,g,h,i,j,k,l,m,n,o", ",", "::"),
            "a::b::c::d::e::f::g::h::i::j::k::l::m::n::o"
        );
        assert_eq!(&*rt::text::replace("foobarfoo", "foo", "baz"), "bazbarbaz");
        assert_eq!(&*rt::text::replace("foobarfoo", "foo", "x"), "xbarx");
        assert_eq!(
            &*rt::text::replace("ab012345678901234567ab", "ab", "xyz"),
            "xyz012345678901234567xyz"
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn windows_1252_decodes_all_256_byte_values_per_whatwg_encoding_standard() {
    rt::testing::check(|| {
        // WHATWG Encoding Standard table for 0x80..=0x9F (27 mapped graphics + 5 C1 controls).
        // WHATWG Encoding Standard table for 0x80..=0x9F (27 mapped graphics + 5 C1 controls).
        let c1_cps: [u32; 32] = [
            0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
            0x2039, 0x0152, 0x008D, 0x017D, 0x008F, 0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022,
            0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
        ];
        // Independent UTF-8 byte sequence for 0x80..=0x9F concatenated (15 * 2 + 17 * 3 = 81 bytes).
        // Independent UTF-8 byte sequence for 0x80..=0x9F concatenated (15 * 2 + 17 * 3 = 81 bytes).
        let c1_utf8: [u8; 81] = [
            0xE2, 0x82, 0xAC, 0xC2, 0x81, 0xE2, 0x80, 0x9A, 0xC6, 0x92, 0xE2, 0x80, 0x9E, 0xE2,
            0x80, 0xA6, 0xE2, 0x80, 0xA0, 0xE2, 0x80, 0xA1, 0xCB, 0x86, 0xE2, 0x80, 0xB0, 0xC5,
            0xA0, 0xE2, 0x80, 0xB9, 0xC5, 0x92, 0xC2, 0x8D, 0xC5, 0xBD, 0xC2, 0x8F, 0xC2, 0x90,
            0xE2, 0x80, 0x98, 0xE2, 0x80, 0x99, 0xE2, 0x80, 0x9C, 0xE2, 0x80, 0x9D, 0xE2, 0x80,
            0xA2, 0xE2, 0x80, 0x93, 0xE2, 0x80, 0x94, 0xCB, 0x9C, 0xE2, 0x84, 0xA2, 0xC5, 0xA1,
            0xE2, 0x80, 0xBA, 0xC5, 0x93, 0xC2, 0x9D, 0xC5, 0xBE, 0xC5, 0xB8,
        ];
        let mut all_in: [u8; 256] = [0u8; 256];
        let mut c1_in: [u8; 32] = [0u8; 32];
        for i in 0u64..256 {
            let b: u8 = i as u8;
            all_in[i as usize] = b;
            let want_cp: u32 = if i < 0x80 || i >= 0xA0 {
                i as u32
            } else {
                c1_cps[(i - 0x80) as usize]
            };
            let got_cp: u32 = rt::text::windows_1252_char(b);
            assert_eq!(got_cp, want_cp);
            let one: [u8; 1] = [b];
            let s: Str = rt::text::from_windows_1252(&one);
            let sb = s.as_bytes();
            assert!(rt::bytes::is_valid_utf8(sb));
            assert_eq!(&*s, &*rt::text::from_scalar(want_cp));
            let want_len: u64 = if want_cp < 0x80 {
                1
            } else if want_cp < 0x0800 {
                2
            } else {
                3
            };
            assert_eq!(s.len() as u64, want_len);
            if i >= 0x80 && i < 0xA0 {
                c1_in[(i - 0x80) as usize] = b;
            }
        }
        // Explicit checks for all 5 unassigned C1 bytes (pass through to U+0081..=U+009D).
        // Explicit checks for all 5 unassigned C1 bytes (pass through to U+0081..=U+009D).
        assert_eq!(
            &*rt::text::from_windows_1252(&[0x81, 0x8D, 0x8F, 0x90, 0x9D]),
            "\u{0081}\u{008D}\u{008F}\u{0090}\u{009D}"
        );
        // Concatenated C1 range matches independent UTF-8 byte sequence byte-for-byte.
        // Concatenated C1 range matches independent UTF-8 byte sequence byte-for-byte.
        let c1_out: Str = rt::text::from_windows_1252(&c1_in);
        let c1_bytes = c1_out.as_bytes();
        assert!(rt::bytes::eq(c1_bytes, &c1_utf8));
        // Full 256-byte table: 128*1 + 81 + 96*2 = 401 UTF-8 bytes, 256 scalars, valid UTF-8.
        // Full 256-byte table: 128*1 + 81 + 96*2 = 401 UTF-8 bytes, 256 scalars, valid UTF-8.
        let full: Str = rt::text::from_windows_1252(&all_in);
        let full_bytes = full.as_bytes();
        assert!(rt::bytes::is_valid_utf8(full_bytes));
        assert!(full.len() == 401 && rt::text::char_count(&full) == 256);
        let mut at: u64 = 0;
        for i in 0u64..256 {
            let d: Decoded = rt::text::decode_char(&full, at);
            let cp: u32 = d.c;
            let want_cp: u32 = if i < 0x80 || i >= 0xA0 {
                i as u32
            } else {
                c1_cps[(i - 0x80) as usize]
            };
            assert_eq!(cp, want_cp);
            at = at + d.len;
        }
        assert_eq!(at, full.len() as u64);
        // push_windows_1252 reproduces the exact same 401-byte string.
        // push_windows_1252 reproduces the exact same 401-byte string.
        let mut pushed: Str = Str::new();
        rt::text::push_windows_1252(&mut pushed, &all_in);
        assert_eq!(&*pushed, &*full);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn windows_1252_covers_empty_ascii_c1_latin_1_mixed_sso_23_24b_simd_boundaries_ownership_and_const_eval()
 {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::from_windows_1252(&[]), "");
        assert_eq!(
            &*rt::text::from_windows_1252(&[0x00, 0x41, 0x7F]),
            "\u{0000}A\u{007F}"
        );
        assert_eq!(&*rt::text::from_windows_1252(&[0x80, 0x99, 0x94]), "€™”");
        assert_eq!(
            &*rt::text::from_windows_1252(&[0xA0, 0xE9, 0xFF]),
            "\u{00A0}éÿ"
        );
        assert_eq!(
            &*rt::text::from_windows_1252(&[
                0x63, 0x61, 0x66, 0xE9, 0x20, 0x97, 0x20, 0x80, 0x31, 0x30, 0x99
            ]),
            "café — €10™"
        );
        // Exact 23-byte (SSO) and 24-byte (heap) output boundaries across ASCII, 2B, 3B, and mixed.
        // Exact 23-byte (SSO) and 24-byte (heap) output boundaries across ASCII, 2B, 3B, and mixed.
        assert_eq!(
            &*rt::text::from_windows_1252(&[0x61; 23]),
            &*rt::text::repeat("a", 23)
        );
        assert_eq!(
            &*rt::text::from_windows_1252(&[0x61; 24]),
            &*rt::text::repeat("a", 24)
        );
        let mut mix23: [u8; 22] = [0x61; 22];
        mix23[21] = 0xE9;
        assert_eq!(
            &*rt::text::from_windows_1252(&mix23),
            &*rt::text(&[&rt::text::repeat("a", 21), &"é"])
        );
        let mut mix24: [u8; 22] = [0x61; 22];
        mix24[21] = 0x80;
        assert_eq!(
            &*rt::text::from_windows_1252(&mix24),
            &*rt::text(&[&rt::text::repeat("a", 21), &"€"])
        );
        assert_eq!(
            &*rt::text::from_windows_1252(&[0x80; 7]),
            &*rt::text::repeat("€", 7)
        );
        assert_eq!(
            &*rt::text::from_windows_1252(&[0x80; 8]),
            &*rt::text::repeat("€", 8)
        );
        assert_eq!(
            &*rt::text::from_windows_1252(&[0xE9; 11]),
            &*rt::text::repeat("é", 11)
        );
        assert_eq!(
            &*rt::text::from_windows_1252(&[0xE9; 12]),
            &*rt::text::repeat("é", 12)
        );
        // ASCII prefix SIMD boundaries (7/8/15/16/31/32/63/64/255/256/257/300) for both pure ASCII and trailing C1.
        // ASCII prefix SIMD boundaries (7/8/15/16/31/32/63/64/255/256/257/300) for both pure ASCII and trailing C1.
        let lens: [u64; 12] = [7, 8, 15, 16, 31, 32, 63, 64, 255, 256, 257, 300];
        for k in 0u64..12 {
            let len: u64 = lens[k as usize];
            let mut v: Vec<u8> = vec![0x7A; len as usize];
            let pure_s: Str = rt::text::from_windows_1252(&v);
            assert_eq!(&*pure_s, &*rt::text::repeat("z", len));
            v.push(0x80);
            v.push(0x21);
            let trail_s: Str = rt::text::from_windows_1252(&v);
            assert_eq!(&*trail_s, &*rt::text(&[&rt::text::repeat("z", len), &"€!"]));
        }
        // Returned strings are owned and independent of subsequent source mutation.
        // Returned strings are owned and independent of subsequent source mutation.
        let mut src_asc: [u8; 32] = [0x41; 32];
        let owned_asc: Str = rt::text::from_windows_1252(&src_asc);
        src_asc[0] = 0x5A;
        assert_eq!(&*owned_asc, &*rt::text::repeat("A", 32));
        let mut src_mix: [u8; 32] = [0x42; 32];
        src_mix[0] = 0x80;
        let owned_mix: Str = rt::text::from_windows_1252(&src_mix);
        src_mix[0] = 0x5A;
        src_mix[1] = 0x5A;
        assert_eq!(&*owned_mix, &*rt::text(&[&"€", &rt::text::repeat("B", 31)]));
        // const-eval results match runtime.
        // const-eval results match runtime.
        assert_eq!((*rt::text_tests::WIN1252_CONST_EURO), 0x20AC);
        assert_eq!((*rt::text_tests::WIN1252_CONST_UNASSIGNED), 0x0081);
        assert_eq!(&*(*rt::text_tests::WIN1252_CONST_EMPTY), "");
        assert_eq!(&*(*rt::text_tests::WIN1252_CONST_ASCII), "hello world");
        assert_eq!(&*(*rt::text_tests::WIN1252_CONST_MIXED), "café — €10™");
        assert_eq!(
            &*(*rt::text_tests::WIN1252_CONST_LONG),
            "Price: €12.50 — “café” résumé™ • naïve"
        );
        assert_eq!(&*(*rt::text_tests::WIN1252_CONST_PUSH), "x:€5 é");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn windows_1252_keeps_23b_outputs_zero_alloc_23b_outputs_single_alloc_and_preserves_pre_allocated_str_capacity()
 {
    rt::testing::check(|| {
        let asc23: [u8; 23] = [0x61; 23];
        let asc24: [u8; 24] = [0x61; 24];
        let asc64: [u8; 64] = [0x61; 64];
        let mut mix23: [u8; 22] = [0x61; 22];
        mix23[21] = 0xE9;
        let mut mix24: [u8; 22] = [0x61; 22];
        mix24[21] = 0x80;
        let mut c1_all: [u8; 32] = [0u8; 32];
        for i in 0u64..32 {
            c1_all[i as usize] = (0x80 + i) as u8;
        }
        let short_mix: [u8; 11] = [
            0x63, 0x61, 0x66, 0xE9, 0x20, 0x97, 0x20, 0x80, 0x31, 0x30, 0x99,
        ];
        // Warm allocator / inline check.
        // Warm allocator / inline check.
        let a0: u64 = heap_allocs();
        let s_empty: Str = rt::text::from_windows_1252(&[]);
        let s_a23: Str = rt::text::from_windows_1252(&asc23);
        let s_m23: Str = rt::text::from_windows_1252(&mix23);
        let s_sm: Str = rt::text::from_windows_1252(&short_mix);
        assert!(s_empty.is_empty() && s_a23.len() == 23 && s_m23.len() == 23 && s_sm.len() == 18);
        assert_eq!(heap_allocs(), a0);
        // Outputs > 23 bytes perform exactly one heap allocation (pure ASCII, 24B mixed, 81B C1).
        // Outputs > 23 bytes perform exactly one heap allocation (pure ASCII, 24B mixed, 81B C1).
        let b0: u64 = heap_allocs();
        let s_a24: Str = rt::text::from_windows_1252(&asc24);
        let b1: u64 = heap_allocs();
        let s_a64: Str = rt::text::from_windows_1252(&asc64);
        let b2: u64 = heap_allocs();
        let s_m24: Str = rt::text::from_windows_1252(&mix24);
        let b3: u64 = heap_allocs();
        let s_c1: Str = rt::text::from_windows_1252(&c1_all);
        let b4: u64 = heap_allocs();
        assert!(s_a24.len() == 24 && s_a64.len() == 64 && s_m24.len() == 24 && s_c1.len() == 81);
        assert!(b1 - b0 == 1 && b2 - b1 == 1 && b3 - b2 == 1 && b4 - b3 == 1);
        // Pre-allocated str keeps its block on push_windows_1252; <= 23B pushes allocate nothing.
        // Pre-allocated str keeps its block on push_windows_1252; <= 23B pushes allocate nothing.
        let mut buf: Str = Str::with_capacity(256);
        let (p0, _, _) = rt::text_tests::str_parts(&buf);
        let cap0: u64 = rt::str_cap(&buf);
        let c0: u64 = heap_allocs();
        rt::text::push_windows_1252(&mut buf, &[]);
        rt::text::push_windows_1252(&mut buf, &short_mix);
        rt::text::push_windows_1252(&mut buf, b" | ");
        rt::text::push_windows_1252(&mut buf, &[0x80, 0x99, 0x94]);
        assert_eq!(heap_allocs(), c0);
        assert_eq!(&*buf, "café — €10™ | €™”");
        let (p1, _, _) = rt::text_tests::str_parts(&buf);
        assert!(p1 == p0 && rt::str_cap(&buf) == cap0);
        // Longer push (> 23B) still reuses the pre-allocated destination block without reallocating it.
        // Longer push (> 23B) still reuses the pre-allocated destination block without reallocating it.
        let c1: u64 = heap_allocs();
        rt::text::push_windows_1252(&mut buf, &c1_all);
        let c2: u64 = heap_allocs();
        let (p2, n2, _) = rt::text_tests::str_parts(&buf);
        assert!(p2 == p0 && n2 == 30 + 81 && rt::str_cap(&buf) == cap0 && c2 - c1 == 1);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn str_from_writer_sso_heap_boundaries_and_push_utf8_sso_chunks_utf_8_alignment() {
    rt::testing::check(|| {
        assert_eq!(&*rt::sfw_sso_budget(0), "");
        assert_eq!(&*rt::sfw_sso_budget(1), "A");
        assert_eq!(&*rt::sfw_sso_budget(23), "ABCDEFGHIJKLMNOPQRSTUVW");
        let partial: Str = rt::str_from_writer(23, |dst| {
            dst[0] = b'o';
            dst[1] = b'k';
            2
        });
        assert_eq!(&*partial, "ok");
        assert_eq!(&*rt::str_from_writer(64, |_dst| 0), "");
        assert_eq!(
            &*rt::str_from_writer(64, |dst| {
                dst[0] = b'h';
                dst[1] = b'i';
                2
            }),
            "hi"
        );
        let s24: Str = rt::str_from_writer(24, |dst| {
            for i in 0u64..24 {
                dst[i as usize] = (97 + (i % 26)) as u8;
            }
            24
        });
        assert_eq!(&*s24, "abcdefghijklmnopqrstuvwx");
        // Multi-byte UTF-8 boundaries (2-, 3-, and 4-byte scalars) across byte 23 and exact 23/46/47 ASCII boundaries.
        // Multi-byte UTF-8 boundaries (2-, 3-, and 4-byte scalars) across byte 23 and exact 23/46/47 ASCII boundaries.
        let mut out: Str = Str::with_capacity(128);
        let a23: Str = Str::lit("01234567890123456789012");
        let a46: Str = Str::lit("0123456789012345678901234567890123456789012345");
        let a47: Str = Str::lit("01234567890123456789012345678901234567890123456");
        for tc in [
            a23,
            a46,
            a47,
            Str::lit("aaaaaaaaaaaaaaaaaaaaaaé"),
            Str::lit("aaaaaaaaaaaaaaaaaaaaaa中"),
            Str::lit("aaaaaaaaaaaaaaaaaaaaa🔥tail"),
            Str::lit("🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥🔥"),
        ]
        .iter()
        {
            out.clear();
            rt::push_chunks_budget(&mut out, tc.as_bytes());
            assert_eq!(&*out, AsRef::<str>::as_ref(&tc));
        }
        out.clear();
        rt::push_chunks_budget(&mut out, b"");
        assert_eq!(&*out, "");
        // Single-byte replace wired through str_from_writer across SSO/heap boundary.
        // Single-byte replace wired through str_from_writer across SSO/heap boundary.
        assert_eq!(&*rt::text::replace("a/b/c", "/", "-"), "a-b-c");
        assert_eq!(
            &*rt::text::replace("012345678901234567890/2", "/", "-"),
            "012345678901234567890-2"
        );
        assert_eq!(
            &*rt::text::replace("0123456789012345678901/3", "/", "-"),
            "0123456789012345678901-3"
        );
        assert_eq!(
            &*rt::text::replace_ascii_byte("0123456789012345678901/3", b'/', b'-'),
            "0123456789012345678901-3"
        );
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn owned_split_strip_and_trim_preserve_utf_8_boundaries_across_sso_simd_and_non_ascii_bytes() {
    rt::testing::check(|| {
        // trim_bytes stops before any byte >= 128 even when the predicate matches lead/continuation bytes.
        // trim_bytes stops before any byte >= 128 even when the predicate matches lead/continuation bytes.
        assert_eq!(&*rt::text::trim_bytes("é", |b| b == 0xC3), "é");
        assert_eq!(
            &*rt::text::trim_bytes("aé", |b| b == 0xA9 || b == b'a'),
            "é"
        );
        assert_eq!(
            &*rt::text::trim_bytes("  é  ", |b| b == b' ' || b >= 0x80),
            "é"
        );
        // split_whitespace >= 64 bytes containing non-ASCII Unicode whitespace (C2 A0, C2 85, E2 80 89, E3 80 80) must NOT split mid-scalar.
        // split_whitespace >= 64 bytes containing non-ASCII Unicode whitespace (C2 A0, C2 85, E2 80 89, E3 80 80) must NOT split mid-scalar.
        let nbsp: Str = Str::lit("a\u{00A0}b\u{0085}c\u{2009}d\u{3000}e");
        let long_ws: Str = rt::text(&[
            &"   012345678901234567890123456789 ",
            &nbsp,
            &"  012345678901234567890123456789  ",
            &nbsp,
            &"  ",
        ]);
        assert!(long_ws.len() >= 64);
        let ws = rt::text::split_whitespace(&long_ws);
        assert!(
            ws.len() == 4
                && ws[0] == "012345678901234567890123456789"
                && ws[1] == nbsp
                && ws[2] == "012345678901234567890123456789"
                && ws[3] == nbsp
        );
        // Multi-byte UTF-8 separator, empty separator, empty string, exact strip, and trim/trim_start/trim_end around 23-byte SSO threshold.
        // Multi-byte UTF-8 separator, empty separator, empty string, exact strip, and trim/trim_start/trim_end around 23-byte SSO threshold.
        let sp = rt::text::split("a→b→c", "→");
        assert!(sp.len() == 3 && sp[0] == "a" && sp[1] == "b" && sp[2] == "c");
        let p1 = rt::text::split_once("é", "")?;
        assert!(p1.before == "" && p1.after == "é");
        let p2 = rt::text::split_once("", "")?;
        assert!(p2.before == "" && p2.after == "");
        assert_eq!(&*rt::text::strip_prefix("café", "café")?, "");
        assert_eq!(&*rt::text::strip_suffix("café", "café")?, "");
        assert!(
            rt::text::strip_suffix("aé", "é")? == "a" && rt::text::strip_prefix("éa", "é")? == "a"
        );
        let sp_e = rt::text::split("ab", "");
        assert!(sp_e.len() == 1 && sp_e[0] == "ab");
        let sp_z = rt::text::split("", ",");
        assert!(sp_z.len() == 1 && sp_z[0] == "");
        // split_single_byte with `é` straddling byte 64 (lead in lane 63, continuation in scalar tail).
        // split_single_byte with `é` straddling byte 64 (lead in lane 63, continuation in scalar tail).
        let p61: Str = Str::lit("0123456789012345678901234567890123456789012345678901234567890");
        let sb64 = rt::text::split(&rt::text(&[&"x,", &p61, &"é,z"]), ",");
        assert!(
            sb64.len() == 3
                && sb64[0] == "x"
                && sb64[1] == rt::text(&[&p61, &"é"])
                && sb64[2] == "z"
        );
        // Owned copy survives dropping locally allocated heap & SSO sources.
        // Owned copy survives dropping locally allocated heap & SSO sources.
        let mut kept_sp: Vec<Str> = Vec::new();
        let mut kept_tr: Str = Str::new();
        let mut kept_st: Str = Str::new();
        {
            let mut tmp_b = Bytes::new();
            rt::push_bytes(
                &mut tmp_b,
                "  prefix-012345678901234567890123456789-mid,012345678901234567890123456789  "
                    .as_bytes(),
            );
            let owned: Str = rt::bytes::bytes_::to_str_ascii(&tmp_b).unwrap_or_default();
            kept_sp = rt::text::split(&owned, ",");
            kept_tr = Str::from(owned.trim_ascii());
            kept_st = rt::text::strip_prefix(&kept_tr, "prefix-")?;
        }
        assert!(kept_sp.len() == 2 && kept_sp[1] == "012345678901234567890123456789  ");
        assert!(kept_st.starts_with("012345678901234567890123456789-mid,"));
        let s23: Str = Str::lit("01234567890123456789012");
        let s24: Str = Str::lit("012345678901234567890123");
        assert!(
            Str::from(rt::text(&[&"  ", &s23, &"  "]).trim_ascii()) == s23
                && Str::from(rt::text(&[&"  ", &s24, &"  "]).trim_ascii()) == s24
        );
        assert!(
            rt::text::trim_end(&rt::text(&[&"  ", &s23, &"  "])) == rt::text(&[&"  ", &s23])
                && rt::text::trim_start(&rt::text(&[&"  ", &s24, &"  "]))
                    == rt::text(&[&s24, &"  "])
        );
        assert!("   ".trim_ascii() == "" && rt::text::trim_end("   ") == "");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_rfind_handles_periodic_inputs_triggering_reversed_kmp_fallback() {
    rt::testing::check(|| {
        let a30: Str = rt::text::repeat("a", 30);
        let needle: Str = rt::text(&[&a30, &"ba"]);
        // Miss across >16 matching-endpoint candidates triggers rfind_kmp_rev and returns NotFound.
        // Miss across >16 matching-endpoint candidates triggers rfind_kmp_rev and returns NotFound.
        let miss_hay: Str = rt::text::repeat("a", 120);
        assert!(matches!(
            rt::text::rfind(&miss_hay, &needle),
            Err(NotFound {})
        ));
        // Hit at index 0 and multiple hits returning the last one.
        // Hit at index 0 and multiple hits returning the last one.
        let a100: Str = rt::text::repeat("a", 100);
        let h0: Str = rt::text(&[&needle, &a100]);
        assert_eq!(rt::text::rfind(&h0, &needle)?, 0);
        let h_multi: Str = rt::text(&[&"aaaaa", &needle, &"aaa", &needle, &a100]);
        assert_eq!(
            rt::text::rfind(&h_multi, &needle)?,
            5 + needle.len() as u64 + 3
        );
        // Overlapping periodic needle "aba...aba" with mismatch near the right end.
        // Overlapping periodic needle "aba...aba" with mismatch near the right end.
        let ab15: Str = rt::text::repeat("ab", 15);
        let ab14: Str = rt::text::repeat("ab", 14);
        let ab20: Str = rt::text::repeat("ab", 20);
        let ab40: Str = rt::text::repeat("ab", 40);
        let ov_n: Str = rt::text(&[&ab15, &"a"]);
        let ov_h: Str = rt::text(&[&ov_n, &"c", &ab20, &"c", &ab40, &"a"]);
        assert_eq!(
            rt::text::rfind(&ov_h, &ov_n)?,
            ov_h.len() as u64 - ov_n.len() as u64
        );
        let ov_h2: Str = rt::text(&[&"x", &ov_n, &ab14, &"c", &ab40, &"x"]);
        assert_eq!(rt::text::rfind(&ov_h2, &ov_n)?, 109);
        let ov_h3: Str = rt::text(&[&"x", &ov_n, &ab14, &"c", &ab14, &"c", &ab14, &"x"]);
        assert_eq!(rt::text::rfind(&ov_h3, &ov_n)?, 1);
        // UTF-8 multi-byte periodic needle returns exact byte offset.
        // UTF-8 multi-byte periodic needle returns exact byte offset.
        let e12: Str = rt::text::repeat("é", 12);
        let e40: Str = rt::text::repeat("é", 40);
        let u_n: Str = rt::text(&[&e12, &"xé"]);
        let u_h: Str = rt::text(&[&"z", &u_n, &e40]);
        assert_eq!(rt::text::rfind(&u_h, &u_n)?, 1);
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_is_ascii_handles_empty_ascii_0x7f_u_0080_boundary_simd_tail_utf_8_and_dot_calls() {
    rt::testing::check(|| {
        assert!(rt::text::is_ascii(""));
        assert!(rt::text::is_ascii(""));
        assert!(rt::text::is_ascii("hello, world! 0123456789"));
        assert!(rt::text::is_ascii("hello"));
        // 0x00 and 0x7f are the lowest and highest ASCII bytes; U+0080 (0xC2 0x80) is the first non-ASCII scalar.
        // 0x00 and 0x7f are the lowest and highest ASCII bytes; U+0080 (0xC2 0x80) is the first non-ASCII scalar.
        assert!(rt::text::is_ascii("\u{0}"));
        assert!(rt::text::is_ascii("\u{7f}"));
        assert!(!rt::text::is_ascii("\u{80}"));
        assert!(!rt::text::is_ascii("\u{80}"));
        // Every ASCII byte 0x00..=0x7f (128 bytes, past the 64-byte SIMD threshold in std.bytes.is_ascii).
        // Every ASCII byte 0x00..=0x7f (128 bytes, past the 64-byte SIMD threshold in std.bytes.is_ascii).
        let mut all_ascii: Str = Str::new();
        let mut b: u8 = 0;
        while b < 128 {
            rt::text::push_byte(&mut all_ascii, b);
            b += 1;
        }
        assert_eq!(all_ascii.len() as u64, 128);
        assert!(rt::text::is_ascii(&all_ascii));
        assert!(rt::text::is_ascii(&all_ascii));
        // 64-byte boundary (short vs skip_ascii_ge64).
        // 64-byte boundary (short vs skip_ascii_ge64).
        let a63: Str = rt::text::repeat("a", 63);
        let a64: Str = rt::text::repeat("a", 64);
        let a65: Str = rt::text::repeat("a", 65);
        assert!(rt::text::is_ascii(&a63) && rt::text::is_ascii(&a64) && rt::text::is_ascii(&a65));
        assert!(!rt::text::is_ascii(&rt::text(&[&a63, &"\u{80}"])));
        assert!(!rt::text::is_ascii(&rt::text(&[&a64, &"\u{80}"])));
        assert!(!rt::text::is_ascii(&rt::text(&[&a65, &"\u{80}"])));
        // 2-, 3-, and 4-byte UTF-8 scalars.
        // 2-, 3-, and 4-byte UTF-8 scalars.
        assert!(!rt::text::is_ascii("café"));
        assert!(!rt::text::is_ascii("日本語"));
        assert!(!rt::text::is_ascii("a🦀b"));
        // view str dot-call.
        // view str dot-call.
        let owned: Str = rt::text::repeat("abc123", 8);
        let v = &owned[..12];
        assert!(rt::text::is_ascii(v));
        let mixed: Str = Str::lit("abcédef");
        let ascii_prefix = &mixed[..3];
        let non_ascii_tail = &mixed[3..mixed.len()];
        assert!(rt::text::is_ascii(ascii_prefix));
        assert!(!rt::text::is_ascii(non_ascii_tail));
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn std_text_rsplit_once_mirrors_split_once_from_the_right() {
    rt::testing::check(|| {
        // Absent separator, empty haystack, and separator longer than haystack.
        // Absent separator, empty haystack, and separator longer than haystack.
        assert!(matches!(
            rt::text::rsplit_once("abc", ","),
            Err(NotFound {})
        ));
        assert!(matches!(rt::text::rsplit_once("", ","), Err(NotFound {})));
        assert!(matches!(rt::text::rsplit_once("a", "ab"), Err(NotFound {})));
        // Single and multiple occurrences (including dot-call and multi-byte/overlapping separators).
        // Single and multiple occurrences (including dot-call and multi-byte/overlapping separators).
        let single = rt::text::rsplit_once("a,b", ",")?;
        assert!(single.before == "a" && single.after == "b");
        let multi = rt::text::rsplit_once("a,b,c", ",")?;
        assert!(multi.before == "a,b" && multi.after == "c");
        let wide = rt::text::rsplit_once("a::b::c", "::")?;
        assert!(wide.before == "a::b" && wide.after == "c");
        let overlap = rt::text::rsplit_once("aaa", "aa")?;
        assert!(overlap.before == "a" && overlap.after == "");
        // Leading, trailing, and sole separator.
        // Leading, trailing, and sole separator.
        let lead = rt::text::rsplit_once(",abc", ",")?;
        assert!(lead.before == "" && lead.after == "abc");
        let trail = rt::text::rsplit_once("abc,", ",")?;
        assert!(trail.before == "abc" && trail.after == "");
        let only = rt::text::rsplit_once(",", ",")?;
        assert!(only.before == "" && only.after == "");
        // Empty separator matches at s.len (symmetric mirror of split_once matching at 0 via find/rfind).
        // Empty separator matches at s.len (symmetric mirror of split_once matching at 0 via find/rfind).
        let fwd = rt::text::split_once("é", "")?;
        assert!(fwd.before == "" && fwd.after == "é");
        let rev_u = rt::text::rsplit_once("é", "")?;
        assert!(rev_u.before == "é" && rev_u.after == "");
        let rev_a = rt::text::rsplit_once("abc", "")?;
        assert!(rev_a.before == "abc" && rev_a.after == "");
        let rev_e = rt::text::rsplit_once("", "")?;
        assert!(rev_e.before == "" && rev_e.after == "");
        // Multi-byte UTF-8 content and separator.
        // Multi-byte UTF-8 content and separator.
        let utf_sep = rt::text::rsplit_once("α→β→γ", "→")?;
        assert!(utf_sep.before == "α→β" && utf_sep.after == "γ");
        let utf_str = rt::text::rsplit_once("café/naïve/résumé", "/")?;
        assert!(utf_str.before == "café/naïve" && utf_str.after == "résumé");
        // Returned Pair owns its bytes past dropping a heap-allocated source (both >23B heap and <=23B SSO halves).
        // Returned Pair owns its bytes past dropping a heap-allocated source (both >23B heap and <=23B SSO halves).
        let mut kept: Pair = Pair {
            before: Str::new(),
            after: Str::new(),
        };
        let mut kept_sso: Pair = Pair {
            before: Str::new(),
            after: Str::new(),
        };
        {
            let left: Str = rt::text::repeat("L", 30);
            let right: Str = rt::text::repeat("R", 30);
            let src: Str = rt::text(&[&left, &"::mid::", &right]);
            kept = rt::text::rsplit_once(&src, "::")?;
            let src_sso: Str = rt::text(&[&left, &"::ok"]);
            kept_sso = rt::text::rsplit_once(&src_sso, "::")?;
        }
        assert_eq!(
            &*kept.before,
            &*rt::text(&[&rt::text::repeat("L", 30), &"::mid"])
        );
        assert_eq!(&*kept.after, &*rt::text::repeat("R", 30));
        assert_eq!(&*kept_sso.before, &*rt::text::repeat("L", 30));
        assert_eq!(&*kept_sso.after, "ok");
        Ok(())
    });
}

// std/text_tests.blood
#[test]
#[cfg(test)]
fn a_clone_of_a_slice_lent_to_a_str_parameter_owns_bytes_past_its_source() {
    rt::testing::check(|| {
        let want = rt::text::repeat("x", 49);
        let mut kept: Vec<Str> = Vec::new();
        for _ in 0u64..4 {
            let src = rt::text::repeat("x", 64);
            kept.push(rt::lent_dup::<Str>(&Str::from(&src[1..50])));
            kept.push(rt::lent_dup::<Str>(&Str::from(&src[1..4])));
        }
        // Reuse the freed source blocks, so a clone still pointing at one reads `#`.
        // Reuse the freed source blocks, so a clone still pointing at one reads `#`.
        let junk: Vec<Str> = (0u64..64)
            .map(|_| rt::text::repeat("#", 64))
            .collect::<Vec<_>>();
        assert_eq!(junk.len() as u64, 64);
        for i in 0..kept.len() as u64 {
            assert_eq!(
                &*kept[i as usize],
                &*(if i % 2 == 0 {
                    want.clone()
                } else {
                    Str::lit("xxx")
                })
            );
        }
        let mut src = rt::text::repeat("x", 64);
        let got = rt::lent_dup::<Str>(&Str::from(&src[1..50]));
        src = rt::text::repeat("y", 64);
        assert_eq!(&*got, &*want);
        assert_eq!(&*src, &*rt::text::repeat("y", 64));
        Ok(())
    });
}
