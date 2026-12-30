//! `pkg/fuzzy/fuzzy_match_tests.blood`.
#[allow(unused_imports)]
use crate::tests_fuzzy::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_anchor::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_query::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_rank::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_score::*;
use crate::*;

pub(crate) fn pin_hit(m: &mut Matcher, needle: &[u8], line: &[u8], score: i64, positions: &[u64]) {
    assert!(matches!(m.score_only(needle, line), Some(got) if got == score));
    let Some(hit) = m.match_indices(needle, line) else {
        panic!("pattern assertion failed")
    };
    assert_eq!(hit.score, score);
    same_positions(&hit.positions, positions);
}

pub(crate) fn above(m: &mut Matcher, needle: &str, first: &str, second: &str) {
    let Some(a) = m.score_only(needle.as_bytes(), first.as_bytes()) else {
        panic!("pattern assertion failed")
    };
    let Some(b) = m.score_only(needle.as_bytes(), second.as_bytes()) else {
        panic!("pattern assertion failed")
    };
    assert!(a > b);
}

#[test]
fn exact_case_path_boundaries_camel_case_and_consecutive_runs_improve_scores() {
    rt::testing::check(|| {
        for &mode in [CaseMode::Smart, CaseMode::Insensitive].iter() {
            let mut m = Matcher::new(mode);
            above(&mut m, "abc", "abc", "/abc");
            above(&mut m, "abc", "/abc", "_abc");
            above(&mut m, "abc", "_abc", "xabc");
            above(&mut m, "abc", "xabc", "axxxxxxxxbc");
            above(&mut m, "bar", "fooBar", "foobar");
            above(&mut m, "aB", "a/B", "a_B");
            above(&mut m, "aB", "aB", "axxxxxxxxB");
            above(&mut m, "abc", "abc", "ABC");
            if matches!(mode, CaseMode::Smart) {
                assert!(matches!(m.score_only(b"Ab", b"ab"), None));
            } else {
                above(&mut m, "Ab", "Ab", "ab");
            }
        }
        Ok(())
    });
}

#[test]
fn baseline_scores_include_negative_hits_and_rank_them_ahead_of_misses() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        assert!(matches!(m.score_only(b"", b""), Some(0)));
        assert!(matches!(m.score_only(b"", b"foo"), Some(0)));
        assert!(matches!(m.score_only(b"foo", b""), None));
        assert!(matches!(m.score_only(b"foo", b"fo"), None));
        assert!(matches!(m.score_only(b"abc", b"a_b_c"), Some(74)));
        assert!(matches!(m.score_only(b"abc", b"xabc"), Some(72)));
        assert!(matches!(m.score_only(b"/a", b"//a"), Some(55)));
        assert!(matches!(m.score_only(b"/a", b"///a"), Some(54)));
        assert!(matches!(m.score_only(b"ab", b"axxb"), Some(44)));
        assert!(matches!(m.score_only(b"/", b"x/.01234"), Some(16)));
        assert!(matches!(m.score_only(b"ss", b"src/lib.rs"), Some(38)));
        assert!(matches!(m.score_only(b"00", b"01234567"), None));
        assert!(matches!(m.score_only(b"000", b"01123456"), None));
        assert!(matches!(m.score_only(b"dd", b"index.ts"), None));
        assert!(matches!(m.score_only(b"idd", b"index.ts"), None));
        assert!(matches!(m.score_only(b"abb", b"xxxxxxabc"), None));
        assert!(matches!(m.score_only(b"abc", b"cba"), None));
        assert!(matches!(m.score_only(b"A", b"xxxxxxxxxxxxxxxxa"), None));
        assert!(matches!(
            m.score_only_folded(b"ab", b"axxbxxxxxxxxxxxx", CaseFold::Sensitive),
            Some(44)
        ));
        let shallow = rt::text(&[&"a", &rt::text::repeat("x", 47), &"b"]);
        let deep = rt::text(&[&"a", &rt::text::repeat("x", 100), &"b"]);
        pin_hit(&mut m, b"ab", shallow.as_bytes(), -1, &[0, 48]);
        pin_hit(&mut m, b"ab", deep.as_bytes(), -54, &[0, 101]);
        let ranked = m.rank_lines("ab", &[deep, shallow, Str::lit("ba")], 0, QueryMode::Fuzzy);
        assert_eq!(ranked.len() as u64, 2);
        assert_eq!(ranked[0].index, 1);
        assert_eq!(ranked[0].score, -1);
        assert_eq!(ranked[1].index, 0);
        assert_eq!(ranked[1].score, -54);
        Ok(())
    });
}

#[test]
fn optimal_byte_positions_can_skip_an_earlier_match_and_preserve_smart_case() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        pin_hit(&mut m, b"ab", b"aXbXY/ab", 54, &[6, 7]);
        pin_hit(&mut m, b"abc", b"a_b_c xabc", 74, &[0, 2, 4]);
        pin_hit(&mut m, "é".as_bytes(), "café".as_bytes(), 44, &[3, 4]);
        let widths: [u64; 3] = [16, 37, 65];
        for &width in widths.iter() {
            let pad = rt::text::repeat("z", width - 4);
            pin_hit(
                &mut m,
                b"Abc",
                rt::text(&[&pad, &"/Abc"]).as_bytes(),
                82,
                &[width - 3, width - 2, width - 1],
            );
            assert!(matches!(
                m.match_indices(b"Abc", rt::text(&[&pad, &"/abc"]).as_bytes()),
                None
            ));
            pin_hit(
                &mut m,
                b"abc",
                rt::text(&[&pad, &"/ABC"]).as_bytes(),
                79,
                &[width - 3, width - 2, width - 1],
            );
        }
        assert!(matches!(
            m.match_indices("ÉAbc".as_bytes(), "éAbc".as_bytes()),
            None
        ));
        assert!(matches!(
            m.match_indices("ÉAbc".as_bytes(), "ÉAbc".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            m.match_indices("Σ".as_bytes(), "σ".as_bytes()),
            None
        ));
        Ok(())
    });
}

#[test]
fn trace_appends_on_success_preserves_output_on_miss_and_resets_scratch_on_empty() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let mut out: Vec<u64> = vec![77];
        assert!(matches!(
            m.match_indices_folded_into("é".as_bytes(), "aé".as_bytes(), CaseFold::Fold, &mut out),
            Some(44)
        ));
        same_positions(&out, &[77, 1, 2]);
        assert!(matches!(
            m.match_indices_folded_into(b"z", "aé".as_bytes(), CaseFold::Fold, &mut out),
            None
        ));
        same_positions(&out, &[77, 1, 2]);
        assert!(!m.found.is_empty());
        assert!(matches!(
            m.match_indices_folded_into(b"", b"abc", CaseFold::Fold, &mut out),
            Some(0)
        ));
        same_positions(&out, &[77, 1, 2]);
        assert_eq!(m.found.len() as u64, 0);
        Ok(())
    });
}

#[test]
fn repeated_traces_agree_with_fresh_matchers_through_both_mask_words() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let widths: [u64; 11] = [16, 17, 31, 32, 63, 64, 65, 96, 127, 128, 132];
        for &w in widths.iter() {
            let line = rt::text(&[&"aXb", &rt::text::repeat("x", w - 7), &"/Abc"]);
            for &needle in ["ab", "aX", "abc", "Abc", "AC", "xb", "xa", "xxc"].iter() {
                let mut fresh = Matcher::new(CaseMode::Smart);
                let got = m.match_indices(needle.as_bytes(), line.as_bytes());
                if let Some(hit) = fresh.match_indices(needle.as_bytes(), line.as_bytes()) {
                    let Some(v) = &got else {
                        panic!("pattern assertion failed")
                    };
                    assert_eq!(v.score, hit.score);
                    same_positions(&v.positions, &hit.positions);
                } else {
                    assert!(matches!(got, None));
                }
            }
        }
        Ok(())
    });
}

#[test]
fn unicode_scores_count_needle_bytes_and_return_full_haystack_spans() {
    rt::testing::check(|| {
        for &mode in MODES.iter() {
            let mut m = Matcher::new(mode);
            pin_hit(
                &mut m,
                "あ".as_bytes(),
                "日本語/あいう".as_bytes(),
                82,
                &[10, 11, 12],
            );
            pin_hit(
                &mut m,
                "🦀".as_bytes(),
                "rust🦀/🦀".as_bytes(),
                110,
                &[9, 10, 11, 12],
            );
            pin_hit(&mut m, "λa".as_bytes(), "λ日本a".as_bytes(), 68, &[0, 1, 8]);
            pin_hit(&mut m, "éa".as_bytes(), "é日xxa".as_bytes(), 69, &[0, 1, 7]);
            if matches!(mode, CaseMode::Sensitive) {
                assert!(matches!(
                    m.score_only("café".as_bytes(), "CAFÉ".as_bytes()),
                    None
                ));
            } else {
                pin_hit(&mut m, "éa".as_bytes(), "É日A".as_bytes(), 69, &[0, 1, 5]);
                pin_hit(
                    &mut m,
                    "ßx".as_bytes(),
                    "ẞ日X".as_bytes(),
                    69,
                    &[0, 1, 2, 6],
                );
                assert!(matches!(
                    m.score_only("привет".as_bytes(), "ПРИВЕТ".as_bytes()),
                    Some(_)
                ));
                assert!(matches!(
                    m.score_only("αβγ".as_bytes(), "ΑΒΓ".as_bytes()),
                    Some(_)
                ));
                above(&mut m, "café", "café", "CAFÉ");
                above(&mut m, "café", "Café", "CAFÉ");
            }
        }
        let mut smart = Matcher::new(CaseMode::Smart);
        assert!(matches!(
            smart.score_only("Привет".as_bytes(), "привет".as_bytes()),
            None
        ));
        assert!(matches!(
            smart.score_only("\u{03d2}a".as_bytes(), "\u{03d2}A".as_bytes()),
            None
        ));
        assert!(matches!(
            smart.score_only("\u{03d2}a".as_bytes(), "\u{03d2}a".as_bytes()),
            Some(_)
        ));
        for &query in ["café", "'café", "^café$"].iter() {
            let rows = smart.rank_lines(
                query,
                &[Str::lit("CAFÉ"), Str::lit("Café"), Str::lit("café")],
                0,
                QueryMode::Fuzzy,
            );
            assert_eq!(rows.len() as u64, 3);
            for i in 0u64..3 {
                assert_eq!(rows[i as usize].index, 2 - i);
            }
        }
        Ok(())
    });
}

#[test]
fn kelvin_and_long_s_fold_both_ways_while_spans_follow_the_source_width() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        pin_hit(&mut m, b"k", "10\u{212a}!".as_bytes(), 15, &[2, 3, 4]);
        pin_hit(&mut m, b"s", "10ſ!".as_bytes(), 15, &[2, 3]);
        let pad = rt::text::repeat("x", 29);
        check_pair(&mut m, b"k", rt::text(&[&pad, &"\u{212a}"]).as_bytes());
        assert!(matches!(
            m.score_only(b"k", rt::text(&[&pad, &"\u{212a}"]).as_bytes()),
            Some(24)
        ));
        assert!(matches!(
            m.score_only(b"K", rt::text(&[&pad, &"xx\u{212a}"]).as_bytes()),
            None
        ));
        let mut insensitive = Matcher::new(CaseMode::Insensitive);
        pin_hit(&mut insensitive, "\u{212a}".as_bytes(), b"k", 87, &[0]);
        pin_hit(&mut insensitive, "ſ".as_bytes(), b"S", 59, &[0]);
        check_pair(&mut insensitive, "\u{212a}ſ".as_bytes(), b"ks");
        let xs = rt::text::repeat("x", 31);
        for &mode in [CaseMode::Smart, CaseMode::Insensitive].iter() {
            let mut reverse = Matcher::new(mode);
            check_pair(
                &mut reverse,
                "\u{212a}".as_bytes(),
                rt::text(&[&xs, &"k"]).as_bytes(),
            );
            check_pair(
                &mut reverse,
                "ſ".as_bytes(),
                rt::text(&[&xs, &"s"]).as_bytes(),
            );
            assert!(matches!(
                reverse.score_only("z\u{212a}".as_bytes(), rt::text(&[&xs, &"k"]).as_bytes()),
                None
            ));
            assert!(matches!(
                reverse.score_only("zſ".as_bytes(), rt::text(&[&xs, &"s"]).as_bytes()),
                None
            ));
        }
        check_pair(&mut insensitive, b"SK", "ſ\u{212a}".as_bytes());
        Ok(())
    });
}

#[test]
fn cross_scalar_matches_fail_and_lowercase_unicode_earns_the_camel_bonus() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        assert!(matches!(
            m.score_only("é".as_bytes(), "à©".as_bytes()),
            None
        ));
        assert!(matches!(
            m.score_only("é".as_bytes(), "àĩ".as_bytes()),
            None
        ));
        assert!(matches!(
            m.score_only_folded("é".as_bytes(), "à©".as_bytes(), CaseFold::Sensitive),
            None
        ));
        assert!(matches!(
            m.score_only_folded("é".as_bytes(), "àĩ".as_bytes(), CaseFold::Sensitive),
            None
        ));
        assert!(matches!(m.score_only(b"B", "ßB".as_bytes()), Some(25)));
        assert!(matches!(m.score_only(b"B", "ÉB".as_bytes()), Some(16)));
        assert!(matches!(m.score_only(b"b", "éb".as_bytes()), Some(16)));
        pin_hit(&mut m, b"B", "1B_xéB".as_bytes(), 25, &[6]);
        assert!(matches!(m.score_only(b"B", "éB".as_bytes()), Some(25)));
        assert!(matches!(m.score_only(b"B", b"1B"), Some(16)));
        assert!(matches!(m.score_only(b"B", b"aB"), Some(25)));
        assert!(matches!(m.score_only(b"b", "éB".as_bytes()), Some(24)));
        assert!(matches!(m.score_only(b"Bar", "éBar".as_bytes()), Some(81)));
        assert!(matches!(m.score_only(b"Bar", b"1Bar"), Some(72)));
        assert!(matches!(m.score_only(b"aB", "a_xéB".as_bytes()), Some(51)));
        assert!(matches!(m.score_only(b"aB", "a_xÉB".as_bytes()), Some(42)));
        above(&mut m, "aB", "a_xéB", "a_x1B");
        Ok(())
    });
}

/// Score each base as a short window and as a full line extending past the SIMD cutoff.
pub(crate) fn check_sk_fallback(m: &mut Matcher, base: &[u8]) {
    let mut text: Vec<u8> = Vec::new();
    text.extend_from_slice(base);
    rt::vec_::resize_u8(&mut text, base.len() as u64 + 64, b'x');
    let mut out: Vec<u64> = Vec::new();
    for &end in [base.len() as u64, text.len() as u64].iter() {
        let hay = &text[..end as usize];
        for &n in ["s", "k", "test", "kit"].iter() {
            let want = score_unicode_only(m, n.as_bytes(), hay, true);
            let exists: Option<i64> = if matches!(want, Some(_)) {
                Some(0)
            } else {
                None
            };
            same_score(
                score_sk_fallback(m, n.as_bytes(), hay, MatchGoal::Score),
                want,
            );
            same_score(
                score_sk_fallback(m, n.as_bytes(), hay, MatchGoal::Exists),
                exists,
            );
            same_score(m.score_only_folded(n.as_bytes(), hay, CaseFold::Fold), want);
            out.clear();
            same_score(
                m.match_indices_folded_into(n.as_bytes(), hay, CaseFold::Fold, &mut out),
                want,
            );
            if end < 64 {
                same_score(
                    m.score_ascii_window(
                        n.as_bytes(),
                        &text,
                        0,
                        end,
                        CaseFold::Fold,
                        MatchGoal::Score,
                    ),
                    want,
                );
                same_score(
                    m.score_ascii_window(
                        n.as_bytes(),
                        &text,
                        0,
                        end,
                        CaseFold::Fold,
                        MatchGoal::Exists,
                    ),
                    exists,
                );
            }
        }
    }
}

#[test]
fn swar_simd_and_long_tails_agree_with_forced_unicode_for_s_and_k() {
    rt::testing::check(|| {
        let sizes: [u64; 17] = [
            8, 9, 10, 11, 12, 13, 14, 15, 16, 20, 31, 32, 40, 64, 69, 70, 71,
        ];
        let tails = [
            "aſ",
            "a\u{212a}",
            "0\u{212a}",
            "teſt",
            "ſ\u{212a}",
            "aé",
            "aK",
            "ſsab",
            "ſab",
            "\u{212a}ab",
            "abſs",
        ];
        let needles = [
            "s", "k", "S", "K", "sk", "test", "as", "ak", "0k", "sa", "ka", "sab", "kab", "abss",
        ];
        let mut m = Matcher::new(CaseMode::Smart);
        let mut sensitive = Matcher::new(CaseMode::Sensitive);
        for &size in sizes.iter() {
            for &tail in tails.iter() {
                let line = rt::text(&[&rt::text::repeat("x", size - tail.len() as u64), &tail]);
                for &n in needles.iter() {
                    for &fold in FOLDS.iter() {
                        let want = score_unicode_only(
                            &mut m,
                            n.as_bytes(),
                            line.as_bytes(),
                            matches!(fold, CaseFold::Fold),
                        );
                        same_score(
                            m.score_only_folded(n.as_bytes(), line.as_bytes(), fold),
                            want,
                        );
                    }
                    check_single(&mut m, n, &line);
                    check_single(&mut sensitive, n, &line);
                }
            }
        }
        for &base in [
            "café/test_kit",
            "caféB/test_kit",
            "\u{0130}/\u{0131}/test",
            "日本語/skip",
        ]
        .iter()
        {
            check_sk_fallback(&mut m, base.as_bytes());
        }
        check_sk_fallback(&mut m, b"bad\xc5 test");
        check_sk_fallback(&mut m, b"bad\xe2 kit");
        // Only the first SWAR word contains a high byte.
        for &line in [
            "ſxxxxxxxxxx",
            "\u{212a}xxxxxxxxxxxx",
            "ſaxxxxxxxxxx",
            "\u{212a}axxxxxxxxxxx",
        ]
        .iter()
        {
            for &n in ["s", "k", "sa", "ka"].iter() {
                for &fold in FOLDS.iter() {
                    let want = score_unicode_only(
                        &mut m,
                        n.as_bytes(),
                        line.as_bytes(),
                        matches!(fold, CaseFold::Fold),
                    );
                    same_score(
                        m.score_only_folded(n.as_bytes(), line.as_bytes(), fold),
                        want,
                    );
                }
            }
        }
        let leads: [u8; 2] = [0xc5, 0xe2];
        for &n in ["s", "k"].iter() {
            let partner = if n == "s" { "ſ" } else { "\u{212a}" };
            let hay = rt::text(&[&rt::text::repeat("x", 70 - partner.len() as u64), &partner]);
            assert!(is_subseq(n.as_bytes(), hay.as_bytes(), CaseFold::Fold));
            assert!(!is_subseq(
                n.as_bytes(),
                hay.as_bytes(),
                CaseFold::Sensitive
            ));
            for pad in [Str::new(), rt::text::repeat("x", 70)].iter() {
                for &lead in leads.iter() {
                    let mut raw: Vec<u8> = Vec::new();
                    raw.extend_from_slice(pad.as_bytes());
                    raw.push(lead);
                    for &goal in GOALS.iter() {
                        assert!(matches!(
                            score_sk_fallback(&mut m, n.as_bytes(), &raw, goal),
                            None
                        ));
                    }
                }
                for &goal in GOALS.iter() {
                    assert!(matches!(
                        score_sk_fallback(
                            &mut m,
                            n.as_bytes(),
                            rt::text(&[&pad, &"é"]).as_bytes(),
                            goal
                        ),
                        None
                    ));
                }
            }
        }
        assert!(has_ascii_sk(b"aS"));
        assert!(has_ascii_sk(b"K"));
        assert!(!has_ascii_sk("ſ\u{212a}".as_bytes()));
        assert!(!requires_non_ascii(b"", CaseFold::Fold));
        assert!(!requires_non_ascii(b"k", CaseFold::Fold));
        assert!(!requires_non_ascii(b"abc", CaseFold::Sensitive));
        assert!(!requires_non_ascii("ſ\u{212a}".as_bytes(), CaseFold::Fold));
        assert!(requires_non_ascii(
            "ſ\u{212a}".as_bytes(),
            CaseFold::Sensitive
        ));
        assert!(requires_non_ascii("ſé".as_bytes(), CaseFold::Fold));
        assert!(requires_non_ascii(&[255], CaseFold::Fold));
        assert!(is_subseq(b"s", "xſ".as_bytes(), CaseFold::Fold));
        assert!(!is_subseq(b"s", "xſ".as_bytes(), CaseFold::Sensitive));
        assert!(is_subseq("\u{212a}".as_bytes(), b"K", CaseFold::Fold));
        assert!(!is_subseq(b"k", "\u{212a}".as_bytes(), CaseFold::Sensitive));
        Ok(())
    });
}

#[test]
fn needle_masks_distinguish_full_keys_and_folds_across_reuse_and_fast_rejects() {
    rt::testing::check(|| {
        assert_eq!(MASK_CACHE_MAX, 32);
        let prefix = rt::text::repeat("a", 16);
        let short = rt::text(&[&prefix, &"b"]);
        let long = rt::text(&[&prefix, &prefix]);
        let lines = [
            rt::text(&[&long, &"B"]),
            rt::text(&[&long, &"b"]),
            rt::text(&[&prefix, &"B", &prefix]),
            Str::lit("Kk"),
            Str::lit("\u{212a}é"),
            rt::text(&[&prefix, &"CAFÉ"]),
        ];
        let needles = [
            Str::lit("ab"),
            short,
            rt::text(&[&prefix, &"c"]),
            long,
            rt::text(&[&prefix, &"b123456789012345"]),
            Str::lit("\u{212a}"),
            Str::lit("é"),
            Str::lit("aaaa"),
            Str::lit("aaaaaaaaaaaa"),
            Str::lit("café"),
            Str::lit("CAFÉ"),
        ];
        for &mode in MODES.iter() {
            let mut warm = Matcher::new(mode);
            for n in needles.iter() {
                for line in lines.iter() {
                    for &fold in [CaseFold::Fold, CaseFold::Sensitive, CaseFold::Fold].iter() {
                        let mut cold = Matcher::new(mode);
                        let want = cold.score_only_folded(n.as_bytes(), line.as_bytes(), fold);
                        same_score(
                            warm.score_only_folded(n.as_bytes(), line.as_bytes(), fold),
                            want,
                        );
                        same_score(
                            warm.score_only_folded(n.as_bytes(), line.as_bytes(), fold),
                            want,
                        );
                        if n.len() >= 17 {
                            assert!(needle_cache_hit(
                                &warm,
                                n.as_bytes(),
                                matches!(fold, CaseFold::Fold)
                            ));
                            assert!(!needle_cache_hit(
                                &warm,
                                n.as_bytes(),
                                matches!(fold, CaseFold::Sensitive)
                            ));
                        }
                        let mut fresh = Matcher::new(mode);
                        same_score(
                            warm.score_only(n.as_bytes(), line.as_bytes()),
                            fresh.score_only(n.as_bytes(), line.as_bytes()),
                        );
                    }
                }
            }
            assert!(matches!(
                warm.score_only_folded("a\u{212a}".as_bytes(), b"ak", CaseFold::Fold),
                Some(115)
            ));
            assert!(matches!(
                warm.score_only_folded("a\u{212a}".as_bytes(), b"ak", CaseFold::Sensitive),
                None
            ));
            assert!(matches!(
                warm.score_only_folded("aé".as_bytes(), b"ak", CaseFold::Fold),
                None
            ));
            for &cached in ["aba", "abcdea", "abcdefghijka"].iter() {
                let flipped = rt::text(&[&&cached[..cached.len() - 1], &"X"]);
                assert!(matches!(
                    warm.score_only_folded(cached.as_bytes(), cached.as_bytes(), CaseFold::Fold),
                    Some(_)
                ));
                assert!(needle_cache_hit(&warm, cached.as_bytes(), true));
                assert!(!needle_cache_hit(&warm, flipped.as_bytes(), true));
                assert!(matches!(
                    warm.score_only_folded(flipped.as_bytes(), cached.as_bytes(), CaseFold::Fold),
                    None
                ));
            }
            let key = rt::text(&[&prefix, &"0123456789abcdef"]);
            for word in 0u64..4 {
                let mut different: Vec<u8> = Vec::new();
                different.extend_from_slice(key.as_bytes());
                different[(8 * word + 7) as usize] = b'X';
                assert!(matches!(
                    warm.score_only_folded(key.as_bytes(), key.as_bytes(), CaseFold::Fold),
                    Some(900)
                ));
                assert!(needle_cache_hit(&warm, key.as_bytes(), true));
                assert!(!needle_cache_hit(&warm, &different, true));
                assert!(matches!(
                    warm.score_only_folded(&different, key.as_bytes(), CaseFold::Fold),
                    None
                ));
                assert!(matches!(
                    warm.score_only_folded(key.as_bytes(), key.as_bytes(), CaseFold::Fold),
                    Some(900)
                ));
            }
            for &n in ["a\u{212a}", "aſ", "aé"].iter() {
                check_pair(
                    &mut warm,
                    n.as_bytes(),
                    rt::text(&[&prefix, &"akas"]).as_bytes(),
                );
                assert!(matches!(
                    warm.score_only_folded(
                        n.as_bytes(),
                        rt::text(&[&prefix, &"akas"]).as_bytes(),
                        CaseFold::Sensitive
                    ),
                    None
                ));
                let folded = warm.score_only_folded(
                    n.as_bytes(),
                    rt::text(&[&prefix, &"akas"]).as_bytes(),
                    CaseFold::Fold,
                );
                if n == "aé" {
                    assert!(matches!(folded, None));
                } else {
                    assert!(matches!(folded, Some(_)));
                }
            }
        }
        Ok(())
    });
}

pub(crate) fn contiguous_hit(m: &mut Matcher, n: &str, h: &str, start: u64, score: i64) {
    let Some(hit) = m.match_indices(n.as_bytes(), h.as_bytes()) else {
        panic!("pattern assertion failed")
    };
    assert_eq!(hit.score, score);
    assert_eq!(hit.positions.len() as u64, n.len() as u64);
    for i in 0..n.len() as u64 {
        assert_eq!(hit.positions[i as usize], start + i);
    }
    assert!(matches!(m.score_only(n.as_bytes(), h.as_bytes()), Some(actual) if actual == score));
}

#[test]
fn needle_and_window_caps_separate_optimal_middle_paths_from_two_greedy_starts() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let sizes: [u64; 2] = [256, 257];
        for &size in sizes.iter() {
            let n = rt::text::repeat("a", size);
            let hay = rt::text::repeat("a", 260);
            contiguous_hit(&mut m, &n, &hay, 0, size as i64 * 28 + 4);
            let spaced = rt::text(&[&"axx/", &n, &"/xa"]);
            let Some(v) = m.match_indices(n.as_bytes(), spaced.as_bytes()) else {
                panic!("pattern assertion failed")
            };
            same_score(m.score_only(n.as_bytes(), spaced.as_bytes()), Some(v.score));
            if size == 256 {
                assert_eq!(v.positions[0], 4);
                assert_eq!(v.score, 7166);
            } else {
                assert_eq!(v.positions[0], 0);
                assert_eq!(v.score, 7193);
            }
        }
        let early = rt::text(&[&"a", &rt::text::repeat("x", 1999), &"/abc"]);
        let decoys = rt::text(&[
            &early,
            &rt::text::repeat("x", 2076),
            &"a",
            &rt::text::repeat("x", 13),
            &"bc",
        ]);
        assert_eq!(decoys.len() as u64, 4096);
        pin_hit(&mut m, b"abc", decoys.as_bytes(), 82, &[2001, 2002, 2003]);
        pin_hit(
            &mut m,
            b"abc",
            rt::text(&[&decoys, &"c"]).as_bytes(),
            45,
            &[4080, 4094, 4095],
        );
        let huge = rt::text::repeat("a", 10240);
        contiguous_hit(&mut m, &rt::text::repeat("a", 500), &huge, 0, 14004);
        assert!(matches!(m.score_only(b"ab", huge.as_bytes()), None));
        assert!(matches!(m.match_indices(b"ab", huge.as_bytes()), None));
        Ok(())
    });
}

#[test]
fn long_lines_retain_exact_tight_windows_and_early_greedy_runs() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let pad = rt::text::repeat("z", 5000);
        pin_hit(
            &mut m,
            b"ab",
            rt::text(&[&pad, &"aXbXY/ab", &pad]).as_bytes(),
            54,
            &[5006, 5007],
        );
        let over = rt::text(&[&"a", &pad, &"/ab", &pad, &"ab"]);
        pin_hit(&mut m, b"ab", over.as_bytes(), 44, &[10004, 10005]);
        let wide = rt::text(&[&"needle", &rt::text::repeat("x", 16366), &"n_e_e_d_l_e!"]);
        assert_eq!(wide.len() as u64, 16384);
        contiguous_hit(&mut m, "needle", &wide, 0, 172);
        Ok(())
    });
}

pub(crate) fn no_rows(m: &Matcher) {
    assert_eq!(m.row_a.len() as u64, 0);
    assert_eq!(m.row_b.len() as u64, 0);
    assert_eq!(m.d16_a.len() as u64, 0);
    assert_eq!(m.d16_b.len() as u64, 0);
    assert_eq!(m.bonus.len() as u64, 0);
    assert_eq!(m.parents.len() as u64, 0);
}

pub(crate) fn bounded_hay(m: &Matcher, limit: u64) {
    assert!((m.u_hr.len() as u64) <= limit);
    assert!((m.u_hf.len() as u64) <= limit);
    assert!((m.u_hoff.len() as u64) <= limit);
    assert!((m.u_hend.len() as u64) <= limit);
}

#[test]
fn unicode_scratch_follows_the_tight_window_and_stays_bounded_during_fallback() {
    rt::testing::check(|| {
        let mut tight = Matcher::new(CaseMode::Smart);
        pin_hit(
            &mut tight,
            "éa".as_bytes(),
            rt::text(&[&"éa", &rt::text::repeat("z", 16000)]).as_bytes(),
            88,
            &[0, 1, 2],
        );
        assert_eq!(tight.u_hr.len() as u64, 2);
        assert_eq!(tight.u_hf.len() as u64, 2);
        bounded_hay(&tight, 2);
        let mut large = Matcher::new(CaseMode::Smart);
        let n = rt::text::repeat("é", 1000);
        let short = rt::text::repeat("É", 999);
        assert!(matches!(
            large.match_indices(n.as_bytes(), short.as_bytes()),
            None
        ));
        contiguous_hit(&mut large, &n, &rt::text(&[&short, &"É"]), 0, 55004);
        let spaced = rt::text(&[&"É ", &short]);
        let Some(hit) = large.match_indices(n.as_bytes(), spaced.as_bytes()) else {
            panic!("pattern assertion failed")
        };
        assert_eq!(hit.positions.len() as u64, 2000);
        assert_eq!(hit.positions[2], 3);
        same_score(
            large.score_only(n.as_bytes(), spaced.as_bytes()),
            Some(hit.score),
        );
        assert!((large.u_nr.len() as u64) <= MAX_DP_NEEDLE);
        assert!((large.u_nf.len() as u64) <= MAX_DP_NEEDLE);
        assert!((large.u_nw.len() as u64) <= MAX_DP_NEEDLE);
        no_rows(&large);
        bounded_hay(&large, 0);
        let mut m = Matcher::new(CaseMode::Smart);
        let gap = rt::text::repeat("x", 4100);
        pin_hit(
            &mut m,
            "éa".as_bytes(),
            rt::text(&[&"éa", &gap, &"/ÉA"]).as_bytes(),
            88,
            &[0, 1, 2],
        );
        bounded_hay(&m, 0);
        pin_hit(
            &mut m,
            "éa".as_bytes(),
            rt::text(&[&"é", &gap, &"/ÉA"]).as_bytes(),
            80,
            &[4103, 4104, 4105],
        );
        bounded_hay(&m, 0);
        no_rows(&m);
        Ok(())
    });
}

#[test]
fn window_masks_exclude_neighboring_folds_at_both_edges_of_a_63_byte_view() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let line = rt::text(&[&"ſ", &rt::text::repeat("x", 62), &"q\u{212a}"]);
        assert!(matches!(
            m.score_ascii_window(
                b"q",
                line.as_bytes(),
                2,
                65,
                CaseFold::Fold,
                MatchGoal::Exists
            ),
            Some(0)
        ));
        assert!(matches!(
            m.score_ascii_window(
                b"q",
                line.as_bytes(),
                2,
                65,
                CaseFold::Fold,
                MatchGoal::Score
            ),
            Some(16)
        ));
        for &needle in ["s", "k", "qk", "xsk"].iter() {
            assert!(matches!(
                m.score_ascii_window(
                    needle.as_bytes(),
                    line.as_bytes(),
                    2,
                    65,
                    CaseFold::Fold,
                    MatchGoal::Exists
                ),
                None
            ));
            assert!(matches!(
                m.score_ascii_window(
                    needle.as_bytes(),
                    line.as_bytes(),
                    2,
                    65,
                    CaseFold::Fold,
                    MatchGoal::Score
                ),
                None
            ));
        }
        assert_eq!(m.u_nr.len() as u64, 0);
        let framed = rt::text(&[&"ſ\u{212a}ask_s_kſ\u{212a}", &rt::text::repeat("x", 64)]);
        for &n in ["s", "sk", "as", "ask"].iter() {
            let want = m.score_only_folded(n.as_bytes(), b"ask_s_k", CaseFold::Fold);
            assert!(matches!(want, Some(_)));
            same_score(
                m.score_ascii_window(
                    n.as_bytes(),
                    framed.as_bytes(),
                    5,
                    12,
                    CaseFold::Fold,
                    MatchGoal::Score,
                ),
                want,
            );
            assert_eq!(m.u_nr.len() as u64, 0);
        }
        let wide = rt::text(&[&"ſ", &rt::text::repeat("x", 62), &"sſ"]);
        for &fold in FOLDS.iter() {
            let want = m.score_only_folded(b"s", (&wide[2..65]).as_bytes(), fold);
            assert!(matches!(want, Some(16)));
            same_score(
                m.score_ascii_window(b"s", wide.as_bytes(), 2, 65, fold, MatchGoal::Score),
                want,
            );
            assert_eq!(m.u_nr.len() as u64, 0);
            assert!(matches!(
                m.score_ascii_window(b"s", wide.as_bytes(), 2, 65, fold, MatchGoal::Exists),
                Some(0)
            ));
        }
        let inside = rt::text(&[&"zzxſ", &rt::text::repeat("z", 64)]);
        assert!(matches!(
            m.score_ascii_window(
                b"s",
                inside.as_bytes(),
                2,
                5,
                CaseFold::Fold,
                MatchGoal::Score
            ),
            Some(15)
        ));
        assert_eq!(m.u_nr.len() as u64, 1);
        let tail = rt::text(&[&"zz", &rt::text::repeat("x", 61), &"ſz"]);
        let expected = m.score_only_folded(b"s", (&tail[2..65]).as_bytes(), CaseFold::Fold);
        assert!(matches!(expected, Some(15)));
        assert!(matches!(
            m.score_ascii_window(
                b"s",
                tail.as_bytes(),
                2,
                65,
                CaseFold::Fold,
                MatchGoal::Exists
            ),
            Some(0)
        ));
        same_score(
            m.score_ascii_window(
                b"s",
                tail.as_bytes(),
                2,
                65,
                CaseFold::Fold,
                MatchGoal::Score,
            ),
            expected,
        );
        let mut malformed = Matcher::new(CaseMode::Smart);
        let mut bad: Vec<u8> = vec![0xa9, 0xc3];
        rt::vec_::resize_u8(&mut bad, 64, 0);
        assert!(matches!(
            malformed.score_ascii_window(
                "é".as_bytes(),
                &bad,
                0,
                2,
                CaseFold::Fold,
                MatchGoal::Score
            ),
            None
        ));
        assert_eq!(malformed.u_nr.len() as u64, 0);
        let valid = rt::text(&[&"é", &rt::text::repeat("x", 62)]);
        assert!(matches!(
            malformed.score_ascii_window(
                &[0xa9],
                valid.as_bytes(),
                0,
                2,
                CaseFold::Fold,
                MatchGoal::Score
            ),
            None
        ));
        for &goal in GOALS.iter() {
            assert!(matches!(
                malformed.score_ascii_window(
                    &[0xa9],
                    valid.as_bytes(),
                    0,
                    2,
                    CaseFold::Sensitive,
                    goal
                ),
                None
            ));
        }
        assert_eq!(malformed.u_nr.len() as u64, 0);
        Ok(())
    });
}

pub(crate) fn warmed_score(m: &mut Matcher, needle: &str, text: &str) -> Option<i64> {
    let _budget = AllocBudget::new(0);
    m.score_only(needle.as_bytes(), text.as_bytes())
}

pub(crate) fn warm_window(
    m: &mut Matcher,
    n: &str,
    text: &str,
    end: u64,
    fold: CaseFold,
    goal: MatchGoal,
) -> Option<i64> {
    let _budget = AllocBudget::new(0);
    m.score_ascii_window(n.as_bytes(), text.as_bytes(), 0, end, fold, goal)
}

#[test]
fn warm_scoring_and_fresh_existence_probes_avoid_heap_allocation() {
    rt::testing::check(|| {
        let gap = rt::text::repeat("x", 120);
        for &mode in MODES.iter() {
            let mut m = Matcher::new(mode);
            for &n in ["abc", "éab"].iter() {
                let line = rt::text(&[&"éa", &gap, &"b", &gap, &"c"]);
                let score = m.score_only(n.as_bytes(), line.as_bytes());
                assert!(matches!(score, Some(_)));
                let before = heap_allocs();
                let got = warmed_score(&mut m, n, &line);
                assert_eq!(heap_allocs() - before, 0);
                same_score(got, score);
                if n == "abc" {
                    assert!(m.d16_a.len() >= 240);
                } else {
                    assert!(m.u_hr.len() >= 120);
                }
            }
            let wide = rt::text(&[&"a", &rt::text::repeat("x", 32), &"bc"]);
            let lines = [
                wide,
                Str::lit("a_b_c"),
                Str::lit("ſ\u{212a}"),
                Str::lit("Éa"),
                Str::lit("S"),
                Str::lit("k"),
                Str::lit("\u{212a}"),
                Str::lit("éab"),
                Str::lit("abc"),
                Str::lit("aſ"),
                Str::lit("a\u{212a}"),
                Str::lit("teſt"),
            ];
            for line in lines.iter() {
                let padded = rt::text(&[&line, &gap]);
                for &n in [
                    "abc", "s", "K", "k", "\u{212a}", "ſ", "é", "Éa", "sk", "as", "ak", "test",
                ]
                .iter()
                {
                    let fold = fold_of(mode, n.as_bytes());
                    let score = m.score_only(n.as_bytes(), line.as_bytes());
                    let mut fresh = Matcher::new(mode);
                    let got = warm_window(
                        &mut fresh,
                        n,
                        &padded,
                        line.len() as u64,
                        fold,
                        MatchGoal::Exists,
                    );
                    if matches!(score, Some(_)) {
                        assert!(matches!(got, Some(0)));
                    } else {
                        assert!(matches!(got, None));
                    }
                    assert_eq!(fresh.u_nr.len() as u64, 0);
                    bounded_hay(&fresh, 0);
                    let before = heap_allocs();
                    let actual = warm_window(
                        &mut m,
                        n,
                        &padded,
                        line.len() as u64,
                        fold,
                        MatchGoal::Score,
                    );
                    assert_eq!(heap_allocs() - before, 0);
                    same_score(actual, score);
                }
            }
        }
        Ok(())
    });
}
