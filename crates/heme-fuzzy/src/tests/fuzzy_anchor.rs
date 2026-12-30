//! `pkg/fuzzy/fuzzy_anchor_tests.blood`.
#[allow(unused_imports)]
use crate::tests_fuzzy::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_match::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_query::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_rank::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_score::*;
use crate::*;

pub(crate) const ANCHORS: [Anchor; 5] = [
    Anchor::Exact,
    Anchor::Boundary,
    Anchor::Prefix,
    Anchor::Suffix,
    Anchor::Whole,
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Occurrence {
    pub(crate) span: ByteSpan,
    pub(crate) score: i64,
    pub(crate) changes: u64,
}

/// Try consecutive decoded units in source order. Only the first eligible occurrence counts.
pub(crate) fn first_anchor(ns: &[Glyph], hs: &[Glyph], anchor: Anchor) -> Option<Occurrence> {
    if ns.is_empty() || ns.len() > hs.len() {
        return None;
    }
    for i in 0..(hs.len() as u64 - ns.len() as u64 + 1) {
        let end = i + ns.len() as u64;
        if matches!(anchor, Anchor::Prefix | Anchor::Whole) && i > 0 {
            break;
        }
        if matches!(anchor, Anchor::Suffix | Anchor::Whole) && end != hs.len() as u64 {
            continue;
        }
        let mut matched: u64 = 0;
        let mut changes: u64 = 0;
        while matched < ns.len() as u64 {
            let h = hs[(i + matched) as usize];
            let n = ns[matched as usize];
            if n.key != h.key {
                break;
            }
            if n.raw != h.raw {
                changes += 1;
            }
            matched += 1;
        }
        if matched == ns.len() as u64 {
            if matches!(anchor, Anchor::Boundary) {
                if i > 0 {
                    if is_alnum_unit(hs[(i - 1) as usize].raw) {
                        continue;
                    }
                }
                if end < hs.len() as u64 {
                    if is_alnum_unit(hs[end as usize].raw) {
                        continue;
                    }
                }
            }
            let span = ByteSpan {
                start: hs[i as usize].start,
                end: hs[(end - 1) as usize].end,
            };
            let width = ns[(matched - 1) as usize].end as i64;
            let score = 20 + width * 28 + hs[i as usize].bonus - changes as i64;
            return Some(Occurrence {
                span,
                score,
                changes,
            });
        }
    }
    None
}

pub(crate) fn check_anchors(n: &[u8], h: &[u8], mode: CaseMode) {
    let mut m = Matcher::new(mode);
    let fold = fold_of(mode, n);
    let slot = AnchorSlot::new(n, fold);
    let ns = glyphs(n, fold);
    let hs = glyphs(h, fold);
    let needle = bytes_to_str(n).unwrap_or_default();
    let line = bytes_to_str(h).unwrap_or_default();
    let invalid = needle.len() != n.len() || line.len() != h.len();
    for &a in ANCHORS.iter() {
        let span = m.anchored_span(&slot, h, a);
        let score = m.anchored_score(&slot, h, a);
        let once = anchor_hit_oneshot(n, h, matches!(fold, CaseFold::Fold), a, true);
        let plain = anchor_hit_oneshot(n, h, matches!(fold, CaseFold::Fold), a, false);
        let want = first_anchor(&ns, &hs, a);
        if let Some(hit) = want {
            assert!(matches!(span, Some(v) if v == hit.span));
            assert!(matches!(score, Some(v) if v == hit.score));
            let Some(raw) = once else {
                panic!("pattern assertion failed")
            };
            assert_eq!(raw.start, hit.span.start);
            assert_eq!(raw.end, hit.span.end);
            assert_eq!(raw.mismatches, hit.changes);
            let Some(range) = plain else {
                panic!("pattern assertion failed")
            };
            assert_eq!(range.start, hit.span.start);
            assert_eq!(range.end, hit.span.end);
        } else {
            assert!(matches!(span, None));
            assert!(matches!(score, None));
            assert!(matches!(once, None));
            assert!(matches!(plain, None));
        }
        if !invalid {
            same_score(anchored(&needle, &line, mode, a), score);
            if matches!(a, Anchor::Exact) {
                let at = exact_at(&needle, &line, mode);
                if let Some(hit) = want {
                    assert!(matches!(at, Some(i) if i == hit.span.start));
                } else {
                    assert!(matches!(at, None));
                }
            }
        }
    }
}

#[test]
fn prepared_and_one_shot_anchors_follow_scalar_order_for_valid_and_raw_inputs() {
    fn run(seed: u64) -> TestResult {
        let mut rng = rt::rand::seeded(seed);
        for trial in 0u64..60 {
            let length = trial % 25;
            let alphabet: u64 = if trial < 25 { 26 } else { 22 };
            let mut hay: Vec<u8> = Vec::new();
            let mut needle: Vec<u8> = Vec::new();
            let start = rng.below(length + 1);
            let size = 1 + rng.below(6);
            for i in 0..length {
                let index = rng.below(alphabet);
                append_symbol(&mut hay, index);
                if between(i, start, start + size - 1) {
                    let pick = if rng.below(4) == 0 { index ^ 1 } else { index };
                    append_symbol(&mut needle, pick);
                }
            }
            if trial % 3 == 0 {
                needle.clear();
                for _ in 0..(1 + rng.below(26)) {
                    append_symbol(&mut needle, rng.below(alphabet));
                }
            }
            for &mode in MODES.iter() {
                check_anchors(&needle, &hay, mode);
                check_anchors(&hay, &hay, mode);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn anchors_reject_empty_needles_and_preserve_scores_across_lane_transitions() {
    rt::testing::check(|| {
        let widths: [u64; 9] = [15, 16, 17, 31, 32, 33, 63, 64, 65];
        let lengths: [u64; 6] = [1, 4, 9, 10, 20, 40];
        assert_eq!(ANCHOR_BONUS, 32);
        for &mode in MODES.iter() {
            for &h in ["", "foo", "a/b"].iter() {
                check_anchors(b"", h.as_bytes(), mode);
            }
            let mut m = Matcher::new(mode);
            for &width in widths.iter() {
                let line = rt::text(&[&rt::text::repeat("x", width - 3), &"Ssz"]);
                assert!(matches!(
                    exact_at(&line, &line, CaseMode::Insensitive),
                    Some(0)
                ));
                assert!(
                    matches!(exact_at("z", &line, CaseMode::Insensitive), Some(i) if i == width - 1)
                );
                assert!(matches!(exact_at("Ssz", &line, mode), Some(i) if i == width - 3));
                if matches!(mode, CaseMode::Sensitive) {
                    assert!(matches!(exact_at("ss", &line, mode), None));
                } else {
                    assert!(matches!(exact_at("ss", &line, mode), Some(i) if i == width - 3));
                }
            }
            for &length in lengths.iter() {
                let word = rt::text::repeat("a", length);
                let Some(base) = m.score_only(word.as_bytes(), word.as_bytes()) else {
                    panic!("pattern assertion failed")
                };
                for &a in ANCHORS.iter() {
                    assert!(
                        matches!(anchored(&word, &word, mode, a), Some(s) if s == base + ANCHOR_BONUS)
                    );
                }
            }
        }
        let long = rt::text(&[&rt::text::repeat("a", 16384), &"needle"]);
        assert!(matches!(
            exact_at("needle", &long, CaseMode::Smart),
            Some(16384)
        ));
        assert!(matches!(exact_at("needles", &long, CaseMode::Smart), None));
        assert!(matches!(exact_at("{a", "[a", CaseMode::Insensitive), None));
        assert!(matches!(
            exact_at("{a", "[a{a", CaseMode::Insensitive),
            Some(2)
        ));
        assert!(matches!(exact_at("{A", "[a", CaseMode::Insensitive), None));
        assert!(matches!(
            exact_at("{A", "{a", CaseMode::Insensitive),
            Some(0)
        ));
        assert!(matches!(exact_at("{", "[", CaseMode::Insensitive), None));
        assert!(matches!(exact_at("@", "`", CaseMode::Insensitive), None));
        assert!(matches!(exact_at("\\", "|", CaseMode::Insensitive), None));
        assert!(matches!(
            exact_at("az", "AZ", CaseMode::Insensitive),
            Some(0)
        ));
        assert!(matches!(
            exact_at("ZA", "za", CaseMode::Insensitive),
            Some(0)
        ));
        Ok(())
    });
}

pub(crate) fn span_at(
    m: &mut Matcher,
    slot: &AnchorSlot,
    h: &[u8],
    a: Anchor,
    start: u64,
    end: u64,
) {
    let Some(span) = m.anchored_span(slot, h, a) else {
        panic!("pattern assertion failed")
    };
    assert_eq!(span.start, start);
    assert_eq!(span.end, end);
}

pub(crate) fn anchor_pin(needle: &str, line: &str, a: Anchor, start: u64, end: u64, score: i64) {
    let slot = AnchorSlot::new(needle.as_bytes(), CaseFold::Fold);
    let mut m = Matcher::new(CaseMode::Sensitive);
    span_at(&mut m, &slot, line.as_bytes(), a, start, end);
    assert!(matches!(m.anchored_score(&slot, line.as_bytes(), a), Some(v) if v == score));
    assert!(matches!(anchored(needle, line, CaseMode::Insensitive, a), Some(v) if v == score));
    if matches!(a, Anchor::Exact) {
        assert!(matches!(exact_at(needle, line, CaseMode::Insensitive), Some(v) if v == start));
    }
}

#[test]
fn anchored_spans_score_the_first_eligible_raw_byte_range() {
    rt::testing::check(|| {
        anchor_pin("foo", "foo", Anchor::Whole, 0, 3, 120);
        anchor_pin("foo", "FOO", Anchor::Exact, 0, 3, 117);
        anchor_pin("foo", "src/foo", Anchor::Exact, 4, 7, 114);
        anchor_pin("bar", "foobar", Anchor::Suffix, 3, 6, 104);
        anchor_pin("bar", "foo/bar", Anchor::Boundary, 4, 7, 114);
        anchor_pin("bar", "fooBAR", Anchor::Exact, 3, 6, 110);
        anchor_pin("foo", "_foo", Anchor::Boundary, 1, 4, 112);
        anchor_pin("foo", "(foo)", Anchor::Boundary, 1, 4, 104);
        anchor_pin("foo", "xfoo /foo", Anchor::Exact, 1, 4, 104);
        anchor_pin("foo", "xfoo /foo", Anchor::Boundary, 6, 9, 114);
        anchor_pin("k", "10\u{212a}!", Anchor::Exact, 2, 5, 47);
        anchor_pin("-", "a-b -", Anchor::Boundary, 4, 5, 56);
        anchor_pin("a", "a1 aa/a", Anchor::Boundary, 6, 7, 58);
        anchor_pin("é", "é日_é", Anchor::Boundary, 6, 8, 84);
        anchor_pin("é", "🦀É", Anchor::Exact, 4, 6, 75);
        assert!(matches!(
            anchored("foo", "foo ", CaseMode::Smart, Anchor::Whole),
            None
        ));
        assert!(matches!(
            anchored("foo", "foo1", CaseMode::Smart, Anchor::Boundary),
            None
        ));
        assert!(matches!(
            anchored("foo", "日foo", CaseMode::Smart, Anchor::Boundary),
            None
        ));
        anchor_pin("foo", "\u{345}foo", Anchor::Boundary, 2, 5, 104);
        anchor_pin("ẞ", "B\u{a40}ẞ", Anchor::Boundary, 4, 7, 104);
        assert!(matches!(exact_at("é", "É", CaseMode::Sensitive), None));
        assert!(matches!(
            exact_at("k", "ab\u{212a}", CaseMode::Smart),
            Some(2)
        ));
        assert!(matches!(exact_at("ß", "SS", CaseMode::Insensitive), None));
        let mut m = Matcher::new(CaseMode::Smart);
        let overlap = AnchorSlot::new(b"a-a", CaseFold::Sensitive);
        span_at(&mut m, &overlap, b"xa-a-a", Anchor::Boundary, 3, 6);
        assert!(matches!(
            m.anchored_score(&overlap, b"xa-a-a", Anchor::Boundary),
            Some(112)
        ));
        for &edge in [
            "é",
            "\u{00b2}",
            "\u{2160}",
            "\u{0661}",
            "\u{4e2d}",
            "\u{1df40}",
        ]
        .iter()
        {
            assert!(matches!(
                anchored(
                    "foo",
                    &rt::text(&[&"foo", &edge]),
                    CaseMode::Smart,
                    Anchor::Boundary
                ),
                None
            ));
        }
        for &edge in ["\u{0301}", "\u{24d0}", "\u{0345}"].iter() {
            assert!(matches!(
                anchored(
                    "foo",
                    &rt::text(&[&"foo", &edge]),
                    CaseMode::Smart,
                    Anchor::Boundary
                ),
                Some(120)
            ));
        }
        for &mode in [CaseMode::Sensitive, CaseMode::Insensitive].iter() {
            for &line in ["\u{212a}", "ſ", "k", "s"].iter() {
                for &n in ["k", "s", "ſ", "\u{212a}"].iter() {
                    check_anchors(n.as_bytes(), line.as_bytes(), mode);
                }
            }
            check_anchors(b"sss", "ſ".as_bytes(), mode);
            check_anchors(b"kkkk", "\u{212a}".as_bytes(), mode);
            check_anchors("\u{212a}\u{212a}".as_bytes(), b"k", mode);
            check_anchors("\u{212a}\u{212a}".as_bytes(), b"kk", mode);
        }
        Ok(())
    });
}

#[test]
fn malformed_anchors_cannot_start_inside_a_valid_scalar() {
    rt::testing::check(|| {
        let h: [u8; 7] = [0xa9, 47, 0xc3, 0xa9, 47, 0xc3, 0xff];
        for &mode in MODES.iter() {
            check_anchors(&[0xa9], "é".as_bytes(), mode);
            check_anchors(&[0xc3], "é".as_bytes(), mode);
            check_anchors(&[0xc3, 0xff], &h, mode);
            check_anchors(&[0xa9], &h, mode);
            check_anchors(&[0xff], &h, mode);
            check_anchors(&h, &h, mode);
            check_anchors(&[0xa9, 47], &[0xc3, 0xa9, 47], mode);
            check_anchors(&[0xa9], &[0xc3, 0xa9, 0xa9], mode);
        }
        let mut m = Matcher::new(CaseMode::Smart);
        let raw = AnchorSlot::new(b"\xc3a", CaseFold::Fold);
        assert!(matches!(
            m.anchored_span(&raw, b"\xe3a", Anchor::Exact),
            None
        ));
        assert!(matches!(
            m.anchored_span(
                &AnchorSlot::new(b"\xe3a", CaseFold::Fold),
                b"\xc3a",
                Anchor::Exact
            ),
            None
        ));
        span_at(&mut m, &raw, b"\xe3a\xc3a", Anchor::Exact, 2, 4);
        let strict = AnchorSlot::new(b"A\xa9", CaseFold::Sensitive);
        assert!(matches!(
            m.anchored_span(&strict, b"a\xa9", Anchor::Boundary),
            None
        ));
        span_at(
            &mut m,
            &AnchorSlot::new(b"A\xa9", CaseFold::Fold),
            b"a\xa9",
            Anchor::Boundary,
            0,
            2,
        );
        for &fold in FOLDS.iter() {
            let foo = AnchorSlot::new(b"foo", fold);
            span_at(&mut m, &foo, b"\xa9foo\xff", Anchor::Boundary, 1, 4);
            span_at(&mut m, &foo, b"\xc3foo", Anchor::Boundary, 1, 4);
            assert!(matches!(
                m.anchored_span(&foo, "éfoo".as_bytes(), Anchor::Boundary),
                None
            ));
            let lead = AnchorSlot::new(&[0xc3], fold);
            let tail = AnchorSlot::new(&[0xa9], fold);
            span_at(&mut m, &tail, b"a\xa9_\xa9", Anchor::Boundary, 3, 4);
            span_at(&mut m, &lead, &h, Anchor::Exact, 5, 6);
            span_at(&mut m, &tail, &h, Anchor::Prefix, 0, 1);
            span_at(&mut m, &tail, &h, Anchor::Boundary, 0, 1);
            assert!(matches!(m.anchored_span(&tail, &h, Anchor::Suffix), None));
            assert!(matches!(
                m.anchored_span(&lead, "é".as_bytes(), Anchor::Prefix),
                None
            ));
            assert!(matches!(
                m.anchored_span(&tail, "é".as_bytes(), Anchor::Suffix),
                None
            ));
            assert!(matches!(
                m.anchored_score(&tail, &h, Anchor::Prefix),
                Some(64)
            ));
        }
        Ok(())
    });
}

#[test]
fn repetitive_ascii_unicode_and_raw_bytes_resume_at_the_first_complete_occurrence() {
    rt::testing::check(|| {
        let needle = rt::text(&[&rt::text::repeat("a", 8192), &"ba"]);
        let run = rt::text::repeat("a", 32768);
        let line = rt::text(&[&run, &"Ba"]);
        assert!(matches!(
            exact_at(&needle, &line, CaseMode::Insensitive),
            Some(24576)
        ));
        assert!(matches!(
            exact_at(&needle, &line, CaseMode::Sensitive),
            None
        ));
        assert!(matches!(
            exact_at(&needle, &run, CaseMode::Insensitive),
            None
        ));
        let (fast, offset) = find_fold_ascii_core(line.as_bytes(), needle.as_bytes(), false, false);
        assert!(matches!(fast, None));
        assert!(offset > 0);
        assert!(offset <= 24576);
        let probe = rt::text(&[&rt::text::repeat("a", 100), &"ba"]);
        let mixed = rt::text(&[&&run[..400], &"B", &&run[..299], &"b", &&run[..199]]);
        assert_eq!(mixed.len() as u64, 900);
        let (early, from) = find_fold_ascii_core(mixed.as_bytes(), probe.as_bytes(), false, false);
        assert!(matches!(early, None));
        assert!(from > 0);
        assert!(from <= 300);
        assert!(matches!(
            exact_at(&probe, &mixed, CaseMode::Insensitive),
            Some(300)
        ));
        assert!(matches!(
            exact_at(&probe, &mixed, CaseMode::Sensitive),
            Some(600)
        ));
        let un = rt::text(&[&rt::text::repeat("é", 100), &"ü"]);
        let uh = rt::text(&[&rt::text::repeat("É", 800), &"Ü"]);
        let (first, resume) = find_unicode_hit_core(uh.as_bytes(), un.as_bytes(), true, false);
        assert!(matches!(first, None));
        assert!(resume > 0);
        assert!(resume <= 1400);
        assert!(matches!(exact_at(&un, &uh, CaseMode::Smart), Some(1400)));
        let mut m = Matcher::new(CaseMode::Sensitive);
        span_at(
            &mut m,
            &AnchorSlot::new(un.as_bytes(), CaseFold::Fold),
            uh.as_bytes(),
            Anchor::Exact,
            1400,
            1602,
        );
        let mut raw: Vec<u8> = vec![0xa9; 600];
        raw.push(0xff);
        let mut pattern: Vec<u8> = vec![0xa9; 50];
        pattern.push(0xff);
        let mut prefixed: Vec<u8> = Vec::new();
        prefixed.extend_from_slice(rt::text::repeat("é", 200).as_bytes());
        rt::vec_::resize_u8(&mut prefixed, 600, 0xa9);
        prefixed.push(0xc3);
        let mut suffix: Vec<u8> = vec![0xa9; 50];
        suffix.push(0xc3);
        for &fold in FOLDS.iter() {
            let slot = AnchorSlot::new(&pattern, fold);
            span_at(&mut m, &slot, &raw, Anchor::Exact, 550, 601);
            span_at(
                &mut m,
                &AnchorSlot::new(&suffix, fold),
                &prefixed,
                Anchor::Exact,
                550,
                601,
            );
            let Some(hit) = anchor_hit_oneshot(
                &pattern,
                &raw,
                matches!(fold, CaseFold::Fold),
                Anchor::Exact,
                false,
            ) else {
                panic!("pattern assertion failed")
            };
            assert_eq!(hit.start, 550);
            assert_eq!(hit.end, 601);
        }
        Ok(())
    });
}

#[test]
fn boundary_kmp_skips_overlapping_nonwords_before_a_final_eligible_word() {
    rt::testing::check(|| {
        let needle = rt::text::repeat("a", 32);
        let run = rt::text::repeat("a", 368);
        let blocked = rt::text(&[&run, &needle]);
        let eligible = rt::text(&[&run, &"/", &needle]);
        let (first, resume) = find_exact_ascii_core(eligible.as_bytes(), needle.as_bytes(), true);
        assert!(matches!(first, None));
        assert!(resume > 0);
        assert!(resume < 369);
        let mut m = Matcher::new(CaseMode::Smart);
        for &fold in FOLDS.iter() {
            let slot = AnchorSlot::new(needle.as_bytes(), fold);
            assert!(matches!(
                m.anchored_span(&slot, blocked.as_bytes(), Anchor::Boundary),
                None
            ));
            span_at(
                &mut m,
                &slot,
                eligible.as_bytes(),
                Anchor::Boundary,
                369,
                401,
            );
            span_at(&mut m, &slot, eligible.as_bytes(), Anchor::Exact, 0, 32);
        }
        let word = rt::text::repeat("é", 40);
        let miss = rt::text::repeat("é", 300);
        let hit = rt::text(&[&miss, &" ", &rt::text::repeat("É", 40)]);
        for &fold in FOLDS.iter() {
            let slot = AnchorSlot::new(word.as_bytes(), fold);
            let (quick, from) = find_unicode_hit_core(
                hit.as_bytes(),
                word.as_bytes(),
                matches!(fold, CaseFold::Fold),
                true,
            );
            assert!(matches!(quick, None));
            assert!(from > 0);
            assert!(from < 601);
            assert!(matches!(
                m.anchored_span(&slot, miss.as_bytes(), Anchor::Boundary),
                None
            ));
            if matches!(fold, CaseFold::Fold) {
                span_at(&mut m, &slot, hit.as_bytes(), Anchor::Boundary, 601, 681);
            } else {
                assert!(matches!(
                    m.anchored_span(&slot, hit.as_bytes(), Anchor::Boundary),
                    None
                ));
            }
        }
        same_indices(
            &m.rank_lines(
                &rt::text(&[&"'", &word, &"'"]),
                &[miss, hit],
                0,
                QueryMode::Fuzzy,
            ),
            &[1],
        );
        assert_eq!(m.q_lps.len() as u64, 40);
        assert_eq!(m.q_nf.len() as u64, 40);
        Ok(())
    });
}

#[test]
fn exact_fast_path_stops_at_64_bytes_and_rank_caches_longer_patterns() {
    rt::testing::check(|| {
        assert_eq!(EXACT_KMP_CUT, 64);
        for size in 64u64..66 {
            let left = rt::text::repeat("a", 48);
            let n = rt::text(&[&left, &"b", &rt::text::repeat("a", size - 49)]);
            let near = rt::text::repeat("a", size);
            let lines = [
                rt::text(&[&"x", &n]),
                rt::text(&[&near, &"/", &n]),
                near.clone(),
            ];
            let mut m = Matcher::new(CaseMode::Sensitive);
            for &boundary in [false, true].iter() {
                for i in 0u64..3 {
                    let line = &lines[i as usize];
                    let (first, resume) =
                        find_exact_ascii_core(line.as_bytes(), n.as_bytes(), boundary);
                    if size == 64 {
                        assert_eq!(resume, line.len() as u64 + 1);
                        if i == 1 {
                            assert!(matches!(first, Some(65)));
                        } else if boundary || i != 0 {
                            assert!(matches!(first, None));
                        } else {
                            assert!(matches!(first, Some(1)));
                        }
                    } else {
                        assert!(matches!(first, None));
                        assert_eq!(resume, 0);
                    }
                }
                if size == 65 {
                    let (outside, pos) =
                        find_exact_ascii_core((&near[..64]).as_bytes(), n.as_bytes(), boundary);
                    assert!(matches!(outside, None));
                    assert_eq!(pos, 65);
                    let short = [Str::from(&near[..64])];
                    let hits = if boundary {
                        m.rank_lines(&rt::text(&[&"'", &n, &"'"]), &short, 0, QueryMode::Fuzzy)
                    } else {
                        m.rank_lines(&n, &short, 0, QueryMode::Exact)
                    };
                    assert_eq!(hits.len() as u64, 0);
                    assert_eq!(m.q_lps.len() as u64, 0);
                }
            }
            assert!(matches!(
                exact_at(&n, &lines[0], CaseMode::Sensitive),
                Some(1)
            ));
            assert!(
                matches!(exact_at(&n, &lines[1], CaseMode::Sensitive), Some(at) if at == size + 1)
            );
            assert!(matches!(exact_at(&n, &lines[2], CaseMode::Sensitive), None));
            let expected: u64 = if size == 64 { 0 } else { 65 };
            same_indices(&m.rank_lines(&n, &lines, 0, QueryMode::Exact), &[1, 0]);
            assert_eq!(m.q_lps.len() as u64, expected);
            same_indices(
                &m.rank_lines(&rt::text(&[&"'", &n, &"'"]), &lines, 0, QueryMode::Fuzzy),
                &[1],
            );
            assert_eq!(m.q_lps.len() as u64, expected);
        }
        let needle = rt::text(&[&rt::text::repeat("a", 65535), &"b"]);
        let hay = rt::text::repeat("a", 131072);
        let (hit, resume) = find_exact_ascii_core(hay.as_bytes(), needle.as_bytes(), false);
        assert!(matches!(hit, None));
        assert_eq!(resume, 0);
        assert!(matches!(exact_at(&needle, &hay, CaseMode::Sensitive), None));
        let mut m = Matcher::new(CaseMode::Sensitive);
        let q = rt::text(&[&"'", &needle, &"'"]);
        let copies = rt::text(&[&"x", &needle, &" ", &needle]);
        let exact = m.rank_lines(&needle, &[copies.clone()], 0, QueryMode::Exact);
        same_indices(&exact, &[0]);
        let boundary = m.rank_lines(&q, &[hay, copies], 0, QueryMode::Fuzzy);
        same_indices(&boundary, &[1]);
        assert!(boundary[0].score > exact[0].score);
        assert_eq!(m.q_lps.len() as u64, 65536);
        let mut folded = Matcher::new(CaseMode::Smart);
        let term = rt::text(&[&rt::text::repeat("é", 20), &"b"]);
        let block = rt::text::repeat("É", 80);
        let rows = [block.clone(), rt::text(&[&block, &"B"]), block.clone()];
        same_indices(&folded.rank_lines(&term, &rows, 0, QueryMode::Exact), &[1]);
        assert_eq!(folded.q_lps.len() as u64, 21);
        assert_eq!(folded.q_nf.len() as u64, 21);
        same_indices(&folded.rank_lines("b", &rows, 0, QueryMode::Fuzzy), &[1]);
        assert_eq!(folded.q_lps.len() as u64, 0);
        assert_eq!(folded.q_nf.len() as u64, 0);
        same_indices(
            &folded.rank_lines(
                "éa$",
                &[Str::lit("ÉA"), Str::lit("ÉAX"), Str::lit("xÉA")],
                0,
                QueryMode::Fuzzy,
            ),
            &[0, 2],
        );
        Ok(())
    });
}

#[test]
fn slots_own_needle_bytes_and_tables_independently_of_each_matcher() {
    rt::testing::check(|| {
        let empty = AnchorSlot::new(b"", CaseFold::Fold);
        assert_eq!(empty.lps.len() as u64, 0);
        assert_eq!(empty.uni_nf.len() as u64, 0);
        let mut source: Vec<u8> = vec![97; 65];
        let sensitive = AnchorSlot::new(&source, CaseFold::Sensitive);
        let folded = AnchorSlot::new(&source, CaseFold::Fold);
        source[0] = 90;
        assert_eq!(sensitive.needle[0], 97);
        assert_eq!(folded.needle[0], 97);
        assert_eq!(sensitive.lps.len() as u64, 65);
        assert_eq!(folded.lps.len() as u64, 65);
        assert_eq!(folded.uni_nf.len() as u64, 0);
        let both = AnchorSlot::new(rt::text::repeat("s", 67).as_bytes(), CaseFold::Fold);
        assert_eq!(both.lps.len() as u64, 134);
        assert_eq!(both.uni_nf.len() as u64, 67);
        let unicode = AnchorSlot::new(rt::text::repeat("\u{212a}ſ", 17).as_bytes(), CaseFold::Fold);
        assert_eq!(unicode.lps.len() as u64, 34);
        assert_eq!(unicode.uni_nf.len() as u64, 34);
        let upper = rt::text::repeat("A", 65);
        let lower = rt::text::repeat("a", 65);
        for &mode in [CaseMode::Sensitive, CaseMode::Insensitive].iter() {
            let mut m = Matcher::new(mode);
            assert!(matches!(m.anchored_span(&empty, b"", Anchor::Whole), None));
            assert!(matches!(
                m.anchored_span(&sensitive, upper.as_bytes(), Anchor::Exact),
                None
            ));
            span_at(&mut m, &folded, upper.as_bytes(), Anchor::Exact, 0, 65);
            span_at(&mut m, &sensitive, lower.as_bytes(), Anchor::Exact, 0, 65);
            span_at(
                &mut m,
                &both,
                rt::text::repeat("ſ", 67).as_bytes(),
                Anchor::Exact,
                0,
                134,
            );
            span_at(
                &mut m,
                &unicode,
                rt::text::repeat("KS", 17).as_bytes(),
                Anchor::Exact,
                0,
                34,
            );
            assert_eq!(m.q_lps.len() as u64, 0);
            assert_eq!(m.q_nf.len() as u64, 0);
            same_indices(
                &m.rank_lines("zzz", &[Str::lit("zzz")], 0, QueryMode::Exact),
                &[0],
            );
            span_at(&mut m, &folded, upper.as_bytes(), Anchor::Exact, 0, 65);
        }
        let keys = rt::text::repeat("k", 65);
        let ks = AnchorSlot::new(keys.as_bytes(), CaseFold::Fold);
        assert_eq!(ks.lps.len() as u64, 130);
        assert_eq!(ks.uni_nf.len() as u64, 65);
        let blocked = rt::text(&[&keys, &keys, &"\u{212a}x"]);
        let allowed = rt::text(&[&blocked, &" ", &&keys[..64], &"\u{212a}"]);
        let run = rt::text::repeat("é", 130);
        let wide = AnchorSlot::new(rt::text(&[&&run[..128], &"日"]).as_bytes(), CaseFold::Fold);
        assert_eq!(wide.lps.len() as u64, 65);
        assert_eq!(wide.uni_nf.len() as u64, 65);
        let mut m = Matcher::new(CaseMode::Sensitive);
        assert!(matches!(
            m.anchored_span(&ks, blocked.as_bytes(), Anchor::Boundary),
            None
        ));
        span_at(&mut m, &ks, allowed.as_bytes(), Anchor::Boundary, 135, 202);
        assert_eq!(m.q_starts.len() as u64, 65);
        assert_eq!(m.q_lps.len() as u64, 0);
        assert_eq!(m.q_nf.len() as u64, 0);
        assert!(matches!(
            m.anchored_span(&wide, rt::text(&[&run, &"x"]).as_bytes(), Anchor::Exact),
            None
        ));
        span_at(
            &mut m,
            &wide,
            rt::text(&[&run, &"日"]).as_bytes(),
            Anchor::Exact,
            132,
            263,
        );
        assert_eq!(m.q_lps.len() as u64, 0);
        assert_eq!(m.q_nf.len() as u64, 0);
        Ok(())
    });
}

#[test]
fn short_slots_restore_populated_query_tables_after_exhausting_the_scan_budget() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Insensitive);
        let long = rt::text(&[&rt::text::repeat("é", 40), &"ü"]);
        let hay = rt::text(&[&rt::text::repeat("É", 300), &"Ü"]);
        same_indices(
            &m.rank_lines(&long, &[hay.clone()], 0, QueryMode::Exact),
            &[0],
        );
        assert_eq!(m.q_lps.len() as u64, 41);
        assert_eq!(m.q_nf.len() as u64, 41);
        let ascii = AnchorSlot::new(rt::text::repeat("a", 64).as_bytes(), CaseFold::Sensitive);
        assert_eq!(ascii.lps.len() as u64, 0);
        let run = rt::text::repeat("a", 400);
        assert!(matches!(
            m.anchored_span(&ascii, run.as_bytes(), Anchor::Boundary),
            None
        ));
        assert_eq!(m.q_lps.len() as u64, 41);
        let short = rt::text(&[&rt::text::repeat("é", 30), &"ü"]);
        let slot = AnchorSlot::new(short.as_bytes(), CaseFold::Fold);
        assert_eq!(slot.uni_nf.len() as u64, 0);
        assert_eq!(slot.lps.len() as u64, 0);
        let (hit, resume) = find_unicode_hit_core(hay.as_bytes(), short.as_bytes(), true, false);
        assert!(matches!(hit, None));
        assert!(resume < hay.len() as u64);
        span_at(&mut m, &slot, hay.as_bytes(), Anchor::Exact, 540, 602);
        assert_eq!(m.q_lps.len() as u64, 41);
        assert_eq!(m.q_nf.len() as u64, 41);
        assert_eq!(m.q_nf[40], 0xfc);
        assert_eq!(m.q_lps[40], 0);
        Ok(())
    });
}
