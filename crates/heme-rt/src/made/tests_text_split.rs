//! Translated from `std.tests.text_split`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/split_tests.blood
#[test]
#[cfg(test)]
fn join_slow_handles_empty_totals_the_23_24_byte_sso_boundary_and_sparse_65_part_joins() {
    rt::testing::check(|| {
        let mut empty65: Vec<Str> = Vec::new();
        for _i in 0u64..65 {
            empty65.push(Str::new());
        }
        rt::text_split_tests::check_join(&empty65, "");
        for &nonempty in [23u64, 24u64].iter() {
            let mut parts: Vec<Str> = Vec::new();
            for i in 0u64..65 {
                if i < nonempty {
                    parts.push(rt::text_split_tests::make_token(i + 1, 1));
                } else {
                    parts.push(Str::new());
                }
            }
            rt::text_split_tests::check_join(&parts, "");
            let mut scattered: Vec<Str> = Vec::new();
            let mut placed: u64 = 0;
            for i in 0u64..65 {
                if (i % 3 == 0) || i == 64 || (nonempty == 24 && i == 1) {
                    scattered.push(rt::text_split_tests::make_token(i + 1, 1));
                    placed = placed + 1;
                } else {
                    scattered.push(Str::new());
                }
            }
            assert_eq!(placed, nonempty);
            rt::text_split_tests::check_join(&scattered, "");
        }
        let sep9: Str = Str::lit("123456789");
        for &sum in [2u64, 14u64, 15u64].iter() {
            let head: u64 = sum / 2;
            let tail: u64 = sum - head;
            let pair: Vec<Str> = vec![
                rt::text_split_tests::make_token(31, head),
                rt::text_split_tests::make_token(32, tail),
            ];
            rt::text_split_tests::check_join(&pair, &sep9);
        }
        rt::text_split_tests::check_join(&empty65, ",");
        let mut one65: Vec<Str> = Vec::new();
        for i in 0u64..65 {
            if i == 32 {
                one65.push(Str::lit("z"));
            } else {
                one65.push(Str::new());
            }
        }
        rt::text_split_tests::check_join(&one65, ",");
        Ok(())
    });
}

// std/text/split_tests.blood
#[test]
#[cfg(test)]
fn join_transitions_cleanly_across_the_64_byte_fast_path_boundary() {
    rt::testing::check(|| {
        for &sep_len in [1u64, 2u64].iter() {
            let sep: Str = rt::text_split_tests::make_token(40 + sep_len, sep_len);
            for tail_len in 0u64..4 {
                let pair: Vec<Str> = vec![
                    rt::text_split_tests::make_token(50, 63 - sep_len),
                    rt::text_split_tests::make_token(60 + tail_len, tail_len),
                ];
                rt::text_split_tests::check_join(&pair, &sep);
            }
        }
        for &sep_len in [0u64, 1u64, 2u64, 8u64, 9u64].iter() {
            let sep: Str = rt::text_split_tests::make_token(70 + sep_len * 3, sep_len);
            for &head_len in [55u64, 56u64, 57u64, 63u64, 64u64, 65u64].iter() {
                let head: Str = rt::text_split_tests::make_token(80 + head_len, head_len);
                for &tail_len in [0u64, 1u64, 2u64, 8u64, 9u64].iter() {
                    let pair: Vec<Str> = vec![
                        head.clone(),
                        rt::text_split_tests::make_token(90 + tail_len, tail_len),
                    ];
                    rt::text_split_tests::check_join(&pair, &sep);
                }
            }
        }
        Ok(())
    });
}

// std/text/split_tests.blood
#[test]
#[cfg(test)]
fn join_slow_matches_reference_across_separator_widths_and_part_lengths() {
    rt::testing::check(|| {
        let part_lens: [u64; 11] = [0, 1, 2, 3, 4, 5, 7, 8, 9, 16, 33];
        for &sep_len in [0u64, 1u64, 2u64, 3u64, 4u64, 7u64, 8u64, 9u64, 17u64].iter() {
            let sep: Str = rt::text_split_tests::make_token(100 + sep_len, sep_len);
            for pi in 0..part_lens.len() as u64 {
                let plen: u64 = part_lens[pi as usize];
                let per: u64 = sep_len + plen;
                let need: u64 = if per == 0 {
                    70
                } else {
                    (65 + sep_len) / per + 1
                };
                let count: u64 = if need > 20 { need } else { 20 };
                let mut parts: Vec<Str> = Vec::new();
                for i in 0..count {
                    parts.push(rt::text_split_tests::make_token(
                        200 + sep_len * 13 + plen * 7 + i,
                        plen,
                    ));
                }
                rt::text_split_tests::check_join(&parts, &sep);
            }
            let mut mixed: Vec<Str> = Vec::new();
            for i in 0..44u64 {
                mixed.push(rt::text_split_tests::make_token(
                    500 + sep_len * 11 + i,
                    part_lens[(i % part_lens.len() as u64) as usize],
                ));
            }
            rt::text_split_tests::check_join(&mixed, &sep);
        }
        for &sep_len in [0u64, 1u64, 2u64, 7u64, 8u64, 9u64].iter() {
            let sep: Str = rt::text_split_tests::make_token(600 + sep_len, sep_len);
            let mut parts: Vec<Str> = Vec::new();
            for i in 0..256u64 {
                parts.push(rt::text_split_tests::make_token(
                    700 + sep_len * 17 + i,
                    i % 5,
                ));
            }
            rt::text_split_tests::check_join(&parts, &sep);
        }
        Ok(())
    });
}

// std/text/split_tests.blood
#[test]
#[cfg(test)]
fn join_slow_preserves_exact_tail_bytes_around_safe8_and_trailing_empties() {
    rt::testing::check(|| {
        for &sep_len in [0u64, 1u64, 2u64, 7u64, 8u64, 9u64].iter() {
            let sep: Str = rt::text_split_tests::make_token(800 + sep_len, sep_len);
            for tail_len in 0u64..13 {
                for &trailing in [0u64, 1u64, 2u64, 4u64].iter() {
                    let mut parts: Vec<Str> = Vec::new();
                    parts.push(rt::text_split_tests::make_token(900, 72));
                    parts.push(rt::text_split_tests::make_token(910 + tail_len, tail_len));
                    for _t in 0..trailing {
                        parts.push(Str::new());
                    }
                    rt::text_split_tests::check_join(&parts, &sep);
                }
                for &inject in [1u64, 2u64, 4u64].iter() {
                    for &end_len in [1u64, 7u64, 8u64, 9u64].iter() {
                        let mut parts: Vec<Str> = Vec::new();
                        parts.push(rt::text_split_tests::make_token(920, 72));
                        parts.push(rt::text_split_tests::make_token(930 + tail_len, tail_len));
                        for _e in 0..inject {
                            parts.push(Str::new());
                        }
                        parts.push(rt::text_split_tests::make_token(
                            940 + tail_len + end_len,
                            end_len,
                        ));
                        rt::text_split_tests::check_join(&parts, &sep);
                    }
                }
            }
        }
        Ok(())
    });
}

// std/text/split_tests.blood
#[test]
#[cfg(test)]
fn join_slow_preserves_multi_byte_utf_8_across_fast_and_slow_boundaries() {
    rt::testing::check(|| {
        let words: Vec<Str> = vec![
            Str::lit("é"),
            Str::lit("αβ"),
            Str::lit("中"),
            Str::lit("日本語"),
            Str::lit("🚀"),
            Str::lit("·"),
            Str::lit("—"),
            Str::lit("🔹"),
        ];
        let seps: Vec<Str> = vec![
            Str::new(),
            Str::lit("é"),
            Str::lit("·"),
            Str::lit("—"),
            Str::lit("中"),
            Str::lit("日本語"),
            Str::lit("🚀"),
            Str::lit("🔹"),
            Str::lit("αβγδ!"),
        ];
        for si in 0..seps.len() as u64 {
            let sep = &seps[si as usize];
            let small: Vec<Str> = vec![Str::lit("é"), Str::lit("中"), Str::lit("🚀")];
            rt::text_split_tests::check_join(&small, sep);
            let mut mid: Vec<Str> = Vec::new();
            for i in 0..20u64 {
                mid.push(words[(i % words.len() as u64) as usize].clone());
            }
            rt::text_split_tests::check_join(&mid, sep);
            let mut long: Vec<Str> = Vec::new();
            for i in 0..70u64 {
                long.push(words[((i * 3) % words.len() as u64) as usize].clone());
            }
            rt::text_split_tests::check_join(&long, sep);
        }
        Ok(())
    });
}
