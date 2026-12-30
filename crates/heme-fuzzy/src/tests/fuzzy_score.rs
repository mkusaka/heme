//! `pkg/fuzzy/fuzzy_score_tests.blood`.
#[allow(unused_imports)]
use crate::tests_fuzzy::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_anchor::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_match::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_query::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_rank::*;
use crate::*;

/// One decoded unit with the source byte interval retained even for invalid UTF-8.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glyph {
    pub(crate) raw: u32,
    pub(crate) key: u32,
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) bonus: i64,
}

pub(crate) fn decoded_at(bytes: &[u8], at: u64) -> Option<Decoded> {
    let dec = match rt::bytes::decode_utf8_at(bytes, at) {
        Ok(v) => v,
        Err(_) => return None,
    };
    Some(dec)
}

pub(crate) fn glyphs(bytes: &[u8], fold: CaseFold) -> Vec<Glyph> {
    let mut out: Vec<Glyph> = Vec::with_capacity(bytes.len());
    let mut at: u64 = 0;
    let mut prev: u32 = 0;
    while at < bytes.len() as u64 {
        let mut raw: u32 = 0x80000000 | bytes[at as usize] as u32;
        let mut width: u64 = 1;
        if let Some(dec) = decoded_at(bytes, at) {
            let code: u32 = dec.c;
            raw = code;
            width = dec.len;
        }
        let key: u32 = if matches!(fold, CaseFold::Fold) && raw <= 0x10ffff {
            let fc: u32 = rt::text::fold_char(rt::text::Char(raw));
            fc
        } else {
            raw
        };
        let bonus: i64 = if at == 0 {
            16
        } else {
            expected_bonus(prev, raw)
        };
        out.push(Glyph {
            raw,
            key,
            start: at,
            end: at + width,
            bonus,
        });
        prev = raw;
        at += width;
    }
    out
}

pub(crate) fn credit(n: Glyph, h: Glyph) -> i64 {
    let width = (n.end - n.start) as i64;
    let diff: i64 = if n.raw == h.raw { 0 } else { 1 };
    28 * width - 12 - diff
}

pub(crate) fn transition(h: Glyph, previous: u64) -> i64 {
    if h.start == previous {
        return 12;
    }
    h.bonus - 2 - (h.start - previous) as i64
}

pub(crate) fn enumerate_paths(ns: &[Glyph], hs: &[Glyph], i: u64, j: u64) -> Option<i64> {
    if i == ns.len() as u64 {
        return Some(0);
    }
    let mut best: Option<i64> = None;
    for k in j..hs.len() as u64 {
        if ns[i as usize].key != hs[k as usize].key {
            continue;
        }
        let Some(tail) = enumerate_paths(ns, hs, i + 1, k + 1) else {
            continue;
        };
        let step = if i == 0 {
            hs[k as usize].bonus
        } else {
            transition(hs[k as usize], hs[(j - 1) as usize].end)
        };
        let score = credit(ns[i as usize], hs[k as usize]) + step + tail;
        if let Some(old) = best
            && old >= score
        {
            continue;
        }
        best = Some(score);
    }
    best
}

/// Keep the best score ending at each unit. A skipped prefix is free only in row zero.
pub(crate) fn optimal(ns: &[Glyph], hs: &[Glyph]) -> Option<i64> {
    if ns.is_empty() {
        return Some(0);
    }
    if ns.len() > hs.len() {
        return None;
    }
    let dead: i64 = -1000000000;
    let mut row: Vec<i64> = vec![dead; hs.len()];
    for i in 0..ns.len() as u64 {
        let mut diagonal = dead;
        let mut gap = dead;
        for j in 0..hs.len() as u64 {
            let h = hs[j as usize];
            let old = row[j as usize];
            let mut best = if i == 0 { h.bonus } else { dead };
            if diagonal != dead {
                best = diagonal + 12;
            }
            if gap != dead {
                best = best.max(gap + h.bonus);
            }
            row[j as usize] = if ns[i as usize].key != h.key || best == dead {
                dead
            } else {
                best + credit(ns[i as usize], h)
            };
            if diagonal != dead {
                gap = gap.max(diagonal - 2);
            }
            if gap != dead {
                gap -= (h.end - h.start) as i64;
            }
            diagonal = old;
        }
    }
    let mut best = dead;
    for &score in row.iter() {
        if score > best {
            best = score;
        }
    }
    if best == dead { None } else { Some(best) }
}

pub(crate) fn same_score(got: Option<i64>, want: Option<i64>) {
    if let Some(score) = want {
        assert!(matches!(got, Some(actual) if actual == score));
    } else {
        assert!(matches!(got, None));
    }
}

pub(crate) fn same_positions(got: &[u64], want: &[u64]) {
    assert_eq!(got.len() as u64, want.len() as u64);
    for i in 0..want.len() as u64 {
        assert_eq!(got[i as usize], want[i as usize]);
    }
}

/// Consume whole byte spans in increasing order and rescore the selected path.
pub(crate) fn verify_path(ns: &[Glyph], hs: &[Glyph], hit: &Match) {
    let mut p: u64 = 0;
    let mut j: u64 = 0;
    let mut end: u64 = 0;
    let mut sum: i64 = 0;
    for &n in ns.iter() {
        assert!(p < hit.positions.len() as u64);
        while j < hs.len() as u64 {
            if hs[j as usize].start >= hit.positions[p as usize] {
                break;
            }
            j += 1;
        }
        assert!(j < hs.len() as u64);
        let h = hs[j as usize];
        assert_eq!(h.key, n.key);
        sum += credit(n, h);
        sum += if p == 0 { h.bonus } else { transition(h, end) };
        for b in h.start..h.end {
            assert!(p < hit.positions.len() as u64);
            assert_eq!(hit.positions[p as usize], b);
            p += 1;
        }
        j += 1;
        end = h.end;
    }
    assert_eq!(p, hit.positions.len() as u64);
    assert_eq!(hit.score, sum);
}

pub(crate) fn check_pair(m: &mut Matcher, needle: &[u8], hay: &[u8]) {
    let fold = fold_of(m.mode, needle);
    if rt::bytes::is_ascii(needle) {
        let mut upper = false;
        for &b in needle.iter() {
            if b >= b'A' && b <= b'Z' {
                upper = true;
            }
        }
        let expected: CaseFold = match m.mode {
            CaseMode::Sensitive => CaseFold::Sensitive,
            CaseMode::Insensitive => CaseFold::Fold,
            CaseMode::Smart => {
                if upper {
                    CaseFold::Sensitive
                } else {
                    CaseFold::Fold
                }
            }
        };
        assert!(fold == expected);
    }
    let ns = glyphs(needle, fold);
    let hs = glyphs(hay, fold);
    let want = optimal(&ns, &hs);
    if ns.len() <= 3 {
        if hs.len() <= 8 {
            same_score(enumerate_paths(&ns, &hs, 0, 0), want);
        }
    }
    same_score(m.score_only(needle, hay), want);
    same_score(m.score_only_folded(needle, hay, fold), want);
    assert!(is_subseq(needle, hay, fold) == matches!(want, Some(_)));
    let mut out: Vec<u64> = vec![9999];
    same_score(
        m.match_indices_folded_into(needle, hay, fold, &mut out),
        want,
    );
    assert_eq!(out[0], 9999);
    let traced = m.match_indices(needle, hay);
    if let Some(hit) = &traced {
        assert!(matches!(want, Some(value) if value == hit.score));
        same_positions(&out[1..], &hit.positions);
        verify_path(&ns, &hs, hit);
    } else {
        assert!(matches!(want, None));
        assert_eq!(out.len() as u64, 1);
    }
    if hay.len() < 64 {
        let mut text: Vec<u8> = vec![47, 97];
        text.extend_from_slice(hay);
        rt::vec_::resize_u8(&mut text, 66, 97);
        same_score(
            m.score_ascii_window(
                needle,
                &text,
                2,
                2 + hay.len() as u64,
                fold,
                MatchGoal::Score,
            ),
            want,
        );
        let exists = m.score_ascii_window(
            needle,
            &text,
            2,
            2 + hay.len() as u64,
            fold,
            MatchGoal::Exists,
        );
        if matches!(want, Some(_)) {
            assert!(matches!(exists, Some(0)));
        } else {
            assert!(matches!(exists, None));
        }
    }
}

pub(crate) fn sample_text(rng: &mut Rng, alphabet: &[Str], count: u64) -> Str {
    let mut text = Str::new();
    for _ in 0..count {
        text.push_str(&alphabet[rng.below(alphabet.len() as u64) as usize]);
    }
    text
}

/// Single plain terms bypass the general ranker. Compare its score and membership.
pub(crate) fn check_single(m: &mut Matcher, n: &str, hay: &str) {
    let want = m.score_only(n.as_bytes(), hay.as_bytes());
    let got = m.rank_lines(n, &[rt::owned(&hay)], 0, QueryMode::Fuzzy);
    if let Some(score) = want {
        same_rows(&got, &[Ranked { index: 0, score }]);
    } else {
        assert_eq!(got.len() as u64, 0);
    }
}

pub(crate) fn check_starts(m: &mut Matcher, n: &str, hay: &str) {
    check_single(m, n, hay);
    for &fold in FOLDS.iter() {
        let ns = glyphs(n.as_bytes(), fold);
        let hs = glyphs(hay.as_bytes(), fold);
        let want = optimal(&ns, &hs);
        let mut first: u64 = 0;
        if matches!(want, Some(_)) {
            while hs[first as usize].key != ns[0].key {
                first += 1;
            }
        }
        same_score(
            m.score_ascii_from(n.as_bytes(), hay.as_bytes(), fold, first),
            want,
        );
        if first > 0 {
            assert!(matches!(
                m.score_ascii_from(n.as_bytes(), hay.as_bytes(), fold, first - 1),
                None
            ));
        }
        assert!(matches!(
            m.score_ascii_from(n.as_bytes(), hay.as_bytes(), fold, hay.len() as u64),
            None
        ));
    }
}

#[test]
fn smart_case_detects_uppercase_in_every_byte_of_a_word_and_its_tail() {
    rt::testing::check(|| {
        assert!(matches!(fold_of(CaseMode::Smart, b"abc"), CaseFold::Fold));
        assert!(matches!(
            fold_of(CaseMode::Smart, b"abcdefgh"),
            CaseFold::Fold
        ));
        assert!(matches!(
            fold_of(CaseMode::Smart, b"abcdefghij"),
            CaseFold::Fold
        ));
        assert!(matches!(
            fold_of(CaseMode::Smart, b"@abcdef["),
            CaseFold::Fold
        ));
        assert!(matches!(
            fold_of(CaseMode::Smart, "abcdefgé".as_bytes()),
            CaseFold::Fold
        ));
        assert!(matches!(
            fold_of(CaseMode::Smart, "abcdefgÉ".as_bytes()),
            CaseFold::Sensitive
        ));
        let lower = "abcdefgh";
        for i in 0u64..9 {
            let needle = rt::text(&[&&lower[..i as usize], &"Z", &&lower[i as usize..]]);
            assert!(matches!(
                fold_of(CaseMode::Smart, needle.as_bytes()),
                CaseFold::Sensitive
            ));
        }
        let mut m = Matcher::new(CaseMode::Smart);
        assert!(matches!(
            m.score_only(lower.as_bytes(), b"ABCDEFGH"),
            Some(_)
        ));
        Ok(())
    });
}

#[test]
fn ascii_dynamic_programming_agrees_with_exhaustive_short_paths_and_every_lane_width() {
    rt::testing::check(|| {
        let lanes: [u64; 19] = [
            1, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 80, 96, 127, 128, 129, 200,
        ];
        let mut rng = rt::rand::seeded(91021);
        let chars = ["a", "A", "b", "B", "/", "_", "a", "x", "-", "s", "k", "0"];
        for &mode in MODES.iter() {
            let mut m = Matcher::new(mode);
            for w in 1u64..201 {
                let hay = sample_text(&mut rng, &chars.map(Str::from), w);
                let n = rng.below(8);
                let probe = sample_text(&mut rng, &chars.map(Str::from), n);
                check_pair(&mut m, probe.as_bytes(), hay.as_bytes());
                let mut selected: Vec<u8> = Vec::new();
                for i in 0..w {
                    if selected.len() == 12 {
                        break;
                    }
                    if rng.below(4) == 0 {
                        selected.push(hay.as_bytes()[i as usize]);
                    }
                }
                check_pair(&mut m, &selected, hay.as_bytes());
                check_pair(&mut m, b"aBz", hay.as_bytes());
                for &lane in lanes.iter() {
                    if lane != w {
                        continue;
                    }
                    let picked = bytes_to_str(&selected).unwrap_or_default();
                    for query in [
                        probe.clone(),
                        picked,
                        Str::lit("aBz"),
                        Str::lit("a"),
                        Str::lit("ab"),
                        Str::lit("ask"),
                    ]
                    .iter()
                    {
                        if !query.is_empty() {
                            check_starts(&mut m, query, &hay);
                        }
                    }
                }
            }
            let widths: [u64; 6] = [16, 17, 31, 32, 33, 64];
            for &width in widths.iter() {
                let word = sample_text(&mut rng, &chars.map(Str::from), width);
                let tail = rt::text::repeat("a", 64);
                let hay = rt::text(&[&"a", &word, &"/", &tail]);
                check_pair(&mut m, word.as_bytes(), hay.as_bytes());
                check_pair(&mut m, word.as_bytes(), word.as_bytes());
            }
            for &hay in ["", "aB_aab", "ab/Abab", "aa_a_aaa", "xB/a-AB", "0ask_A"].iter() {
                for &n in ["", "a", "ab", "aB", "aaa", "a_a", "sk"].iter() {
                    check_pair(&mut m, n.as_bytes(), hay.as_bytes());
                }
            }
        }
        Ok(())
    });
}

#[test]
fn small_mixed_case_ascii_samples_match_enumerated_paths() {
    fn run(seed: u64) -> TestResult {
        let mut r = rt::rand::seeded(seed);
        let chars = ["a", "b", "A", "B", "a", "/", "_", "0"];
        for &mode in MODES.iter() {
            let mut m = Matcher::new(mode);
            for i in 0u64..40 {
                let hay = sample_text(&mut r, &chars.map(Str::from), i % 8 + 1);
                let length = r.below(4);
                let n = sample_text(&mut r, &chars.map(Str::from), length);
                check_pair(&mut m, n.as_bytes(), hay.as_bytes());
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// Adjacent entries are candidate fold partners. The last four symbols are raw bytes.
pub(crate) fn append_symbol(out: &mut Vec<u8>, index: u64) {
    let alphabet = [
        "a", "A", "s", "ſ", "k", "\u{212a}", "é", "É", "σ", "Σ", "ß", "ẞ", "日", "🦀", "/", "_",
        "0", "x", "λ", "Λ", "b", "B",
    ];
    let invalid: [u8; 4] = [0xa9, 0x80, 0xff, 0xe0];
    if index < 22 {
        out.extend_from_slice(alphabet[index as usize].as_bytes());
    } else {
        out.push(invalid[(index - 22) as usize]);
    }
}

#[test]
fn unicode_and_malformed_samples_agree_with_scalar_paths_in_all_modes() {
    fn run(seed: u64) -> TestResult {
        let mut r = rt::rand::seeded(seed);
        for trial in 0u64..60 {
            let w = 1 + trial % 12;
            let mut hay: Vec<u8> = Vec::new();
            let mut needle: Vec<u8> = Vec::new();
            let count = r.below(6);
            let mut remaining = count;
            for i in 0..w {
                let idx = r.below(26);
                append_symbol(&mut hay, idx);
                if r.below(w - i) < remaining {
                    remaining -= 1;
                    let choice = r.below(4);
                    let pick = if choice == 0 {
                        r.below(26)
                    } else if choice == 1 {
                        idx ^ 1
                    } else {
                        idx
                    };
                    append_symbol(&mut needle, pick);
                }
            }
            for &mode in MODES.iter() {
                let mut m = Matcher::new(mode);
                check_pair(&mut m, &needle, &hay);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn signed_16_bit_scores_separate_reachable_paths_from_extended_sentinels() {
    rt::testing::check(|| {
        assert_eq!(MAX_DP_HAYSTACK, 4096);
        assert_eq!(MAX_DP_NEEDLE, 256);
        assert_eq!(SCORE_MATCH, 16);
        assert_eq!(BONUS_FIRST, 16);
        assert_eq!(BONUS_CONSECUTIVE, 12);
        assert_eq!(PENALTY_GAP_START, 3);
        assert_eq!(PENALTY_GAP_EXT, 1);
        assert_eq!(PENALTY_CASE, 1);
        assert_eq!(UNREACH_I16, -24000);
        assert_eq!(REACH_CUT_I16, -8000);
        assert!(MAX_DP_HAYSTACK < 65536);
        assert_eq!(STEP_CONSEC_I16 as i64, SCORE_MATCH + BONUS_CONSECUTIVE);
        assert_eq!(PENALTY_CASE_I16 as i64, PENALTY_CASE);
        assert_eq!(PENALTY_GAP_START_I16 as i64, PENALTY_GAP_START);
        assert_eq!(PENALTY_GAP_EXT_I16 as i64, PENALTY_GAP_EXT);
        let n = MAX_DP_NEEDLE as i64;
        let w = MAX_DP_HAYSTACK as i64;
        let rise = (SCORE_MATCH + BONUS_CONSECUTIVE) * (n - 1);
        let loss = w * PENALTY_GAP_EXT + n * (PENALTY_GAP_START + PENALTY_CASE);
        assert!(SCORE_MATCH + BONUS_FIRST + rise <= 32767);
        assert!(-loss >= REACH_CUT_I16 as i64);
        assert!(UNREACH_I16 as i64 + rise < REACH_CUT_I16 as i64);
        Ok(())
    });
}

#[test]
fn starting_hints_must_identify_a_matching_first_byte_across_word_boundaries() {
    rt::testing::check(|| {
        let offsets: [u64; 7] = [1, 31, 62, 64, 96, 127, 128];
        for &mode in MODES.iter() {
            let mut m = Matcher::new(mode);
            let full = "aBcdEfGHij01234";
            check_pair(&mut m, full.as_bytes(), full.as_bytes());
            let exact = fold_of(mode, full.as_bytes());
            assert!(matches!(
                m.score_ascii_from(full.as_bytes(), full.as_bytes(), exact, 0),
                Some(424)
            ));
            assert!(matches!(
                m.score_only(full.as_bytes(), full.as_bytes()),
                Some(424)
            ));
            assert!(matches!(
                m.score_ascii_from(b"", full.as_bytes(), exact, 99),
                Some(0)
            ));
            for &offset in offsets.iter() {
                let pad = rt::text::repeat("x", offset);
                for hay in [
                    rt::text(&[&pad, &"abczzzzz"]),
                    rt::text(&[&pad, &"Ab_c/aBc"]),
                ]
                .iter()
                {
                    let fold = fold_of(mode, b"abc");
                    let score = optimal(&glyphs(b"abc", fold), &glyphs(hay.as_bytes(), fold));
                    if matches!(fold, CaseFold::Sensitive)
                        && hay.as_bytes()[offset as usize] == b'A'
                    {
                        assert!(matches!(
                            m.score_ascii_from(b"abc", hay.as_bytes(), fold, offset),
                            None
                        ));
                        continue;
                    }
                    same_score(
                        m.score_ascii_from(b"abc", hay.as_bytes(), fold, offset),
                        score,
                    );
                    assert!(matches!(
                        m.score_ascii_from(b"abc", hay.as_bytes(), fold, offset - 1),
                        None
                    ));
                    assert!(matches!(
                        m.score_ascii_from(b"abc", hay.as_bytes(), fold, hay.len() as u64),
                        None
                    ));
                }
            }
        }
        let mut m = Matcher::new(CaseMode::Smart);
        assert!(matches!(
            m.score_ascii_from(b"a", b"Abc", CaseFold::Fold, 0),
            Some(31)
        ));
        assert!(matches!(
            m.score_ascii_from(b"a", b"Abc", CaseFold::Sensitive, 0),
            None
        ));
        let pad = rt::text::repeat("x", 63);
        check_pair(&mut m, b"ab", rt::text(&[&pad, &"ab", &pad]).as_bytes());
        check_pair(
            &mut m,
            b"ab",
            rt::text(&[&"a", &pad, &"ab", &pad]).as_bytes(),
        );
        for &fold in FOLDS.iter() {
            assert!(matches!(
                m.score_ascii_from(b"a", b"abc", fold, 0),
                Some(32)
            ));
            assert!(matches!(m.score_ascii_from(b"b", b"abc", fold, 0), None));
            for tail in [Str::lit("0123456789"), rt::text::repeat("x", 26)].iter() {
                assert!(matches!(
                    m.score_ascii_from(b"ab", rt::text(&[&"abxxab", &tail]).as_bytes(), fold, 4),
                    Some(44)
                ));
            }
            let widths: [u64; 3] = [96, 127, 128];
            for &h in widths.iter() {
                let line = rt::text(&[&"xxxxxxxxx/main", &rt::text::repeat("x", h - 18), &"main"]);
                assert!(matches!(
                    m.score_ascii_from(b"main", line.as_bytes(), fold, 10),
                    Some(110)
                ));
                assert!(matches!(
                    m.score_ascii_from(b"main", line.as_bytes(), fold, h - 4),
                    Some(100)
                ));
            }
            assert!(matches!(
                m.score_ascii_from(b"ab", rt::text(&[&pad, &"ab", &pad]).as_bytes(), fold, 63),
                Some(44)
            ));
        }
        same_score(
            m.score_ascii_from(b"s", "ſ".as_bytes(), CaseFold::Fold, 0),
            m.score_only(b"s", "ſ".as_bytes()),
        );
        for i in 1u64..4 {
            assert!(matches!(
                m.score_ascii_from(b"s", "ſx".as_bytes(), CaseFold::Fold, i),
                None
            ));
        }
        assert!(matches!(
            m.score_ascii_from(b"s", "ſxxs".as_bytes(), CaseFold::Fold, 4),
            Some(16)
        ));
        assert!(matches!(
            m.score_ascii_from(&[0x82], "€".as_bytes(), CaseFold::Sensitive, 1),
            None
        ));
        assert!(matches!(
            m.score_ascii_from(&[0xac], "€".as_bytes(), CaseFold::Sensitive, 2),
            None
        ));
        assert!(matches!(
            m.score_ascii_from(&[0x80], "😀".as_bytes(), CaseFold::Sensitive, 3),
            None
        ));
        assert!(matches!(
            m.score_ascii_from(&[0xa9], &[0xc3, 0xa9, 0xa9], CaseFold::Sensitive, 2),
            Some(16)
        ));
        assert!(matches!(
            m.score_ascii_from(&[0xac], &[0xff, 0xac], CaseFold::Sensitive, 1),
            Some(_)
        ));
        Ok(())
    });
}

#[test]
fn raw_bytes_match_only_decoded_unit_boundaries_and_keep_bit_five() {
    rt::testing::check(|| {
        let line: [u8; 14] = [
            0, 255, 128, 192, 175, 47, 65, 97, 224, 240, 254, 169, 98, 224,
        ];
        let cases: [u8; 16] = [
            0, 32, 255, 223, 128, 160, 192, 175, 47, 65, 97, 224, 240, 254, 169, 98,
        ];
        for &mode in MODES.iter() {
            let mut m = Matcher::new(mode);
            for &byte in cases.iter() {
                check_pair(&mut m, &[byte], &line);
            }
            check_pair(&mut m, &[0xc0, 0xaf], &line);
            check_pair(&mut m, &[0, 0xff, 0xe0], &line);
            assert!(matches!(m.score_only(&[0xc3], "é".as_bytes()), None));
            assert!(matches!(m.score_only(&[0xc3], &[97, 0xc3, 98]), Some(16)));
            assert!(matches!(m.score_only(&[0xa9], "é".as_bytes()), None));
            assert!(matches!(m.score_only(&[0xa9], &[97, 169, 98]), Some(16)));
            assert!(matches!(m.score_only(&[0x80], &[0xa0]), None));
            assert!(matches!(m.score_only(&[0], &[32]), None));
            assert!(matches!(
                m.score_ascii_from(&[169], "é".as_bytes(), CaseFold::Fold, 1),
                None
            ));
            assert!(matches!(
                m.score_ascii_from(&[169], &line, CaseFold::Fold, 11),
                Some(16)
            ));
        }
        Ok(())
    });
}

#[test]
fn sparse_traces_and_wide_score_rows_agree_with_scalar_dp() {
    rt::testing::check(|| {
        let gap = rt::text::repeat("x", 1240);
        let dense = rt::text::repeat("aXb", 470);
        for &mode in MODES.iter() {
            let mut m = Matcher::new(mode);
            let widths: [u64; 6] = [16, 22, 31, 32, 48, 64];
            let pad = rt::text::repeat("z", 70);
            for &w in widths.iter() {
                for &n in ["abc", "abcd", "abcde", "abcdef"].iter() {
                    let middle = rt::text::repeat("x", w - n.len() as u64);
                    let window = rt::text(&[&"a", &middle, &&n[1..]]);
                    check_starts(&mut m, n, &window);
                    check_pair(
                        &mut m,
                        n.as_bytes(),
                        rt::text(&[&pad, &window, &pad]).as_bytes(),
                    );
                }
            }
            for size in 33u64..35 {
                let body = rt::text::repeat("b", size - 2);
                let spans: [u64; 2] = [50, 64];
                for &w in spans.iter() {
                    check_pair(
                        &mut m,
                        rt::text(&[&"a", &body, &"c"]).as_bytes(),
                        rt::text(&[&"a", &rt::text::repeat("x", w - size), &body, &"c"]).as_bytes(),
                    );
                }
            }
            let last = rt::text(&[&rt::text::repeat("x", 61), &"abc"]);
            check_pair(&mut m, b"abc", last.as_bytes());
            check_starts(&mut m, "abc", &last);
            let run = rt::text::repeat("a", 140);
            check_pair(&mut m, b"aaab", rt::text(&[&run, &"b"]).as_bytes());
            check_pair(&mut m, b"xaab", rt::text(&[&"x", &run, &"b"]).as_bytes());
            check_pair(
                &mut m,
                b"xyab",
                rt::text(&[&"x", &pad, &"y", &run, &pad, &pad, &"b"]).as_bytes(),
            );
            for hay in [
                rt::text(&[&"maaa", &gap, &"i/axabnb"]),
                rt::text(&[&"Aaa", &dense, &"Bmain"]),
                rt::text(&[&"mAai", &gap, &"aaabn/xxb"]),
            ]
            .iter()
            {
                for &n in ["main", "aaab", "axab", "AaaB", "xxb"].iter() {
                    check_pair(&mut m, n.as_bytes(), hay.as_bytes());
                }
            }
        }
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScanCase {
    pub(crate) pos: u64,
    pub(crate) stop: u64,
    pub(crate) sep: u8,
    pub(crate) fold: CaseFold,
    pub(crate) goal: MatchGoal,
    pub(crate) limit: u64,
}

/// Split byte by byte, then score each record in isolation without consulting skip hints.
pub(crate) fn scan_model(n: &[u8], text: &[u8], c: ScanCase, out: &mut Vec<ScanHit>) -> u64 {
    let stop = c.stop.min(text.len() as u64);
    if c.pos >= stop {
        return c.pos;
    }
    if n.is_empty() {
        return stop;
    }
    let ns = glyphs(n, c.fold);
    let mut cursor = c.pos;
    while cursor < stop {
        let start = cursor;
        while cursor < stop {
            if text[cursor as usize] == c.sep {
                break;
            }
            cursor += 1;
        }
        let mut end = cursor;
        let cr = if cursor == stop || c.sep != b'\n' || end == start {
            false
        } else {
            text[(end - 1) as usize] == b'\r'
        };
        if cr {
            end -= 1;
        }
        if cursor < stop {
            cursor += 1;
        }
        let hs = glyphs(&text[start as usize..end as usize], c.fold);
        if let Some(value) = optimal(&ns, &hs) {
            let len_cr = 2 * (end - start) + (if cr { 1 } else { 0 });
            out.push(ScanHit {
                start,
                len_cr,
                score: value,
            });
        }
    }
    cursor
}

pub(crate) fn check_hint(
    m: &mut Matcher,
    n: &[u8],
    text: &[u8],
    c: ScanCase,
    byte: u8,
    flags: u8,
    expected: &[ScanHit],
    next: u64,
) {
    let mut out: Vec<ScanHit> = Vec::new();
    let got = m.scan_ascii_records(
        n, text, c.pos, c.stop, c.sep, c.fold, c.goal, byte, flags, c.limit, &mut out,
    );
    assert_eq!(got, next);
    assert_eq!(out.len() as u64, expected.len() as u64);
    for i in 0..expected.len() as u64 {
        assert_eq!(out[i as usize].start, expected[i as usize].start);
        assert_eq!(out[i as usize].len_cr, expected[i as usize].len_cr);
        let score: i64 = if matches!(c.goal, MatchGoal::Exists) {
            0
        } else {
            expected[i as usize].score
        };
        assert_eq!(out[i as usize].score, score);
    }
}

pub(crate) fn check_scan(m: &mut Matcher, n: &[u8], text: &[u8], c: ScanCase) {
    check_scans(m, n, text, c, &[c.goal], &[c.limit]);
}

/// All limits select prefixes of the same scored records, including an unterminated tail.
pub(crate) fn check_scans(
    m: &mut Matcher,
    n: &[u8],
    text: &[u8],
    c: ScanCase,
    goals: &[MatchGoal],
    limits: &[u64],
) {
    let mut expected: Vec<ScanHit> = Vec::new();
    let finish = scan_model(n, text, c, &mut expected);
    let stop = c.stop.min(text.len() as u64);
    let variants: u64 =
        if c.pos >= stop || !rt::bytes::is_ascii(&text[c.pos as usize..stop as usize]) {
            1
        } else {
            2
        };
    for &goal in goals.iter() {
        for &limit in limits.iter() {
            let opts = ScanCase {
                pos: c.pos,
                stop: c.stop,
                sep: c.sep,
                fold: c.fold,
                goal,
                limit,
            };
            let mut count = expected.len() as u64;
            let mut next = finish;
            if between(limit, 1, count) {
                count = limit;
                let last = expected[(count - 1) as usize];
                next = stop.min(last.start + (last.len_cr + 1) / 2 + 1);
            }
            check_hints(
                m,
                n,
                text,
                opts,
                &expected[..count as usize],
                next,
                variants,
            );
        }
    }
}

pub(crate) fn check_hints(
    m: &mut Matcher,
    n: &[u8],
    text: &[u8],
    c: ScanCase,
    expected: &[ScanHit],
    next: u64,
    variants: u64,
) {
    for v in 0..variants {
        let base = (8 * v) as u8;
        check_hint(m, n, text, c, 0, base, expected, next);
        check_hint(m, n, text, c, c.sep, base | 1, expected, next);
        check_hint(m, n, text, c, c.sep ^ 32, base | 3, expected, next);
        for i in 0..n.len() as u64 {
            let b = n[i as usize];
            if b >= 128 {
                continue;
            }
            let lo = b | 32;
            let alpha = matches!(c.fold, CaseFold::Fold) && between(lo as u64, 97, 122);
            if matches!(c.fold, CaseFold::Fold) && variants == 1 {
                if lo == b's' || lo == b'k' {
                    continue;
                }
            }
            let flags: u8 = base | (if alpha { 3 } else { 1 });
            check_hint(m, n, text, c, b, flags, expected, next);
            if i == 0 {
                check_hint(m, n, text, c, b, flags | 4, expected, next);
            }
        }
    }
}

pub(crate) const GOALS: [MatchGoal; 2] = [MatchGoal::Score, MatchGoal::Exists];

pub(crate) const LIMITS: [u64; 4] = [0, 1, 2, 5];

#[test]
fn bounded_record_scans_agree_with_scalar_splitting_across_hints_and_limits() {
    fn run(seed: u64) -> TestResult {
        let mut rng = rt::rand::seeded(seed);
        let chars = [
            "a", "A", "b", "s", "k", "x", "/", "\r", "\n", "\r\n", "\0", "é", "É", "ſ", "\u{212a}",
        ];
        let seps: [u8; 3] = [b'\n', 0, b'a'];
        let pad = rt::text::repeat("x", 64);
        let mut m = Matcher::new(CaseMode::Smart);
        for trial in 0u64..24 {
            let mut text = Str::new();
            let count = rng.below(81);
            let sep = seps[(trial % 3) as usize];
            for _ in 0..count {
                let size = rng.below(12);
                if rng.below(8) == 0 {
                    text.push_str(&pad);
                }
                text.push_str(&sample_text(&mut rng, &chars.map(Str::from), size));
                rt::text::push_scalar(&mut text, sep as u32);
            }
            let size = rng.below(6);
            let needle = sample_text(&mut rng, &chars.map(Str::from), size);
            let pos = if trial % 4 == 0 {
                0
            } else {
                rng.below(text.len() as u64 + 8)
            };
            let stop = if trial % 2 == 1 {
                rng.below(text.len() as u64 + 8)
            } else {
                text.len() as u64 + 2
            };
            for &fold in FOLDS.iter() {
                let c = ScanCase {
                    pos,
                    stop,
                    sep,
                    fold,
                    goal: MatchGoal::Score,
                    limit: 0,
                };
                check_scans(
                    &mut m,
                    needle.as_bytes(),
                    text.as_bytes(),
                    c,
                    &GOALS,
                    &LIMITS,
                );
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn scan_stops_clamp_to_eof_and_only_a_visible_newline_strips_cr() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let mut out: Vec<ScanHit> = Vec::new();
        let text = "foo\r\nx";
        let next = m.scan_ascii_records(
            b"foo",
            text.as_bytes(),
            0,
            5,
            b'\n',
            CaseFold::Fold,
            MatchGoal::Score,
            0,
            0,
            1,
            &mut out,
        );
        assert_eq!(next, 5);
        assert_eq!(out.len() as u64, 1);
        assert_eq!(out[0].start, 0);
        assert_eq!(out[0].len_cr, 7);
        assert_eq!(out[0].score, 88);
        let full = m.scan_ascii_records(
            b"x",
            text.as_bytes(),
            5,
            6,
            b'\n',
            CaseFold::Fold,
            MatchGoal::Score,
            0,
            0,
            1,
            &mut out,
        );
        assert_eq!(full, 5);
        assert_eq!(out.len() as u64, 1);
        assert_eq!(out[0].start, 0);
        assert_eq!(out[0].len_cr, 7);
        assert_eq!(out[0].score, 88);
        let resumed = m.scan_ascii_records(
            b"x",
            text.as_bytes(),
            5,
            6,
            b'\n',
            CaseFold::Fold,
            MatchGoal::Score,
            0,
            0,
            2,
            &mut out,
        );
        assert_eq!(resumed, 6);
        assert_eq!(out.len() as u64, 2);
        assert_eq!(out[0].len_cr, 7);
        assert_eq!(out[1].start, 5);
        assert_eq!(out[1].len_cr, 2);
        assert_eq!(out[1].score, 32);
        out.clear();
        let end = m.scan_ascii_records(
            b"foo\r",
            text.as_bytes(),
            0,
            4,
            b'\n',
            CaseFold::Fold,
            MatchGoal::Score,
            0,
            0,
            0,
            &mut out,
        );
        assert_eq!(end, 4);
        assert_eq!(out.len() as u64, 1);
        assert_eq!(out[0].len_cr, 8);
        assert_eq!(out[0].score, 116);
        let pad = rt::text::repeat("x", 64);
        for &fold in FOLDS.iter() {
            for &goal in GOALS.iter() {
                for &n in ["foo", "foo\r", "\r"].iter() {
                    for stop in 4u64..6 {
                        let c = ScanCase {
                            stop,
                            fold,
                            goal,
                            pos: 0,
                            sep: b'\n',
                            limit: 0,
                        };
                        check_scan(
                            &mut m,
                            n.as_bytes(),
                            rt::text(&[&"foo\r\n", &pad]).as_bytes(),
                            c,
                        );
                        check_scan(
                            &mut m,
                            n.as_bytes(),
                            rt::text(&[&"foo\rx\n", &pad]).as_bytes(),
                            c,
                        );
                    }
                    let partial = ScanCase {
                        pos: 3,
                        stop: 7,
                        fold,
                        goal,
                        sep: b'\n',
                        limit: 0,
                    };
                    check_scan(
                        &mut m,
                        n.as_bytes(),
                        rt::text(&[&"zz\nfoo\r\n", &pad]).as_bytes(),
                        partial,
                    );
                }
                for &n in ["é", "é\r"].iter() {
                    let partial = ScanCase {
                        stop: 3,
                        fold,
                        goal,
                        pos: 0,
                        sep: b'\n',
                        limit: 0,
                    };
                    check_scan(&mut m, n.as_bytes(), "é\r\n".as_bytes(), partial);
                    check_scan(&mut m, n.as_bytes(), "é\rx".as_bytes(), partial);
                    check_scan(
                        &mut m,
                        n.as_bytes(),
                        "é\r\nbar".as_bytes(),
                        ScanCase {
                            stop: 4,
                            fold,
                            goal,
                            pos: 0,
                            sep: b'\n',
                            limit: 0,
                        },
                    );
                }
            }
        }
        let data = rt::text(&[&"xfoo\né\n", &pad]);
        for &n in ["", "é", "foo"].iter() {
            let at = m.scan_ascii_records(
                n.as_bytes(),
                data.as_bytes(),
                1,
                data.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut out,
            );
            assert_eq!(at, 1);
            assert_eq!(out.len() as u64, 1);
            assert_eq!(out[0].start, 0);
            assert_eq!(out[0].len_cr, 8);
            assert_eq!(out[0].score, 116);
        }
        let bounds: [[u64; 2]; 7] = [[7, 7], [5, 3], [12, 20], [0, 100], [0, 3], [0, 4], [0, 5]];
        for &pair in bounds.iter() {
            let c = ScanCase {
                pos: pair[0],
                stop: pair[1],
                sep: b'\n',
                fold: CaseFold::Fold,
                goal: MatchGoal::Score,
                limit: 0,
            };
            for &n in ["", "foo", "foo\r", "\r", "x"].iter() {
                check_scan(&mut m, n.as_bytes(), text.as_bytes(), c);
                check_scan(&mut m, n.as_bytes(), b"foo\r", c);
            }
        }
        let long = rt::text(&[&rt::text::repeat("a", 65), &"\r\n"]);
        for stop in 64u64..68 {
            check_scan(
                &mut m,
                b"a\r",
                long.as_bytes(),
                ScanCase {
                    stop,
                    pos: 0,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                    goal: MatchGoal::Score,
                    limit: 0,
                },
            );
            check_scan(
                &mut m,
                b"\r",
                long.as_bytes(),
                ScanCase {
                    stop,
                    pos: 0,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                    goal: MatchGoal::Score,
                    limit: 0,
                },
            );
            check_scan(
                &mut m,
                b"a",
                long.as_bytes(),
                ScanCase {
                    stop,
                    pos: 0,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                    goal: MatchGoal::Score,
                    limit: 0,
                },
            );
        }
        Ok(())
    });
}

#[test]
fn unicode_needles_colliding_skips_and_partial_simd_drains_preserve_hit_cursors() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let pad = rt::text::repeat("x", 70);
        let text = rt::text(&[
            &"é\r\nÉA\nſ\n\u{212a}\r\nあ\nxé\ré\nsK\n🦀\n",
            &pad,
            &"é\r\n",
        ]);
        for &fold in FOLDS.iter() {
            for &goal in GOALS.iter() {
                for &limit in LIMITS.iter() {
                    let c = ScanCase {
                        fold,
                        goal,
                        limit,
                        pos: 0,
                        stop: u64::MAX,
                        sep: b'\n',
                    };
                    for &n in ["é", "Éa", "ſ", "\u{212a}", "🦀"].iter() {
                        check_scan(&mut m, n.as_bytes(), text.as_bytes(), c);
                    }
                    for &collision in ["xaXa", "xaxA", "xaax", "aXax"].iter() {
                        check_scan(
                            &mut m,
                            b"x",
                            collision.as_bytes(),
                            ScanCase {
                                sep: b'a',
                                fold,
                                goal,
                                limit,
                                pos: 0,
                                stop: u64::MAX,
                            },
                        );
                    }
                }
            }
        }
        let stream = rt::text::repeat("s\n\nſ\r\nk\n\u{212a}\nSK\nxx\n", 5);
        for stop in 1u64..70 {
            for &n in ["s", "k", "sk", "x", "xx", "xxx"].iter() {
                check_scan(
                    &mut m,
                    n.as_bytes(),
                    stream.as_bytes(),
                    ScanCase {
                        stop,
                        pos: 0,
                        sep: b'\n',
                        fold: CaseFold::Fold,
                        goal: MatchGoal::Score,
                        limit: 0,
                    },
                );
                check_scan(
                    &mut m,
                    n.as_bytes(),
                    stream.as_bytes(),
                    ScanCase {
                        stop,
                        goal: MatchGoal::Exists,
                        limit: 2,
                        pos: 0,
                        sep: b'\n',
                        fold: CaseFold::Fold,
                    },
                );
            }
        }
        check_scan(
            &mut m,
            &[0xa9],
            &[0xc3, b'x', 0xa9],
            ScanCase {
                pos: 0,
                stop: u64::MAX,
                sep: b'\n',
                fold: CaseFold::Fold,
                goal: MatchGoal::Score,
                limit: 0,
            },
        );
        let expected = [
            ScanHit {
                start: 0,
                len_cr: 2,
                score: 59,
            },
            ScanHit {
                start: 2,
                len_cr: 4,
                score: 60,
            },
        ];
        check_hint(
            &mut m,
            "ſ".as_bytes(),
            "s\nſ".as_bytes(),
            ScanCase {
                pos: 0,
                stop: u64::MAX,
                sep: b'\n',
                fold: CaseFold::Fold,
                goal: MatchGoal::Score,
                limit: 0,
            },
            0xc5,
            1,
            &expected,
            4,
        );
        let hints: [u8; 2] = [1, 5];
        for &flags in hints.iter() {
            check_hint(
                &mut m,
                b"ab",
                b"a\nb\n",
                ScanCase {
                    pos: 0,
                    stop: u64::MAX,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                    goal: MatchGoal::Score,
                    limit: 0,
                },
                b'\n',
                flags,
                &[],
                4,
            );
        }
        for &goal in GOALS.iter() {
            check_scan(
                &mut m,
                b"sss",
                rt::text(&[&"xxx\nſſſ\n", &pad]).as_bytes(),
                ScanCase {
                    goal,
                    pos: 0,
                    stop: u64::MAX,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                    limit: 0,
                },
            );
            check_scan(
                &mut m,
                b"kkk",
                rt::text(&[&"xxx\n\u{212a}\u{212a}\u{212a}\n", &pad]).as_bytes(),
                ScanCase {
                    goal,
                    pos: 0,
                    stop: u64::MAX,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                    limit: 0,
                },
            );
        }
        check_scan(
            &mut m,
            b"s",
            "ſ\n".as_bytes(),
            ScanCase {
                goal: MatchGoal::Exists,
                pos: 0,
                stop: u64::MAX,
                sep: b'\n',
                fold: CaseFold::Fold,
                limit: 0,
            },
        );
        check_scan(
            &mut m,
            b"k",
            "\u{212a}\n".as_bytes(),
            ScanCase {
                goal: MatchGoal::Exists,
                pos: 0,
                stop: u64::MAX,
                sep: b'\n',
                fold: CaseFold::Fold,
                limit: 0,
            },
        );
        let long = rt::text(&[&"ſ\u{212a}\n", &pad, &"ſ\u{212a}\r\n", &pad, &"\u{212a}ſ\n"]);
        for &n in ["s", "k", "sk", "ks"].iter() {
            check_scan(
                &mut m,
                n.as_bytes(),
                long.as_bytes(),
                ScanCase {
                    goal: MatchGoal::Exists,
                    limit: 2,
                    pos: 0,
                    stop: u64::MAX,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                },
            );
        }
        Ok(())
    });
}

#[test]
fn aligned_starts_separator_free_blocks_and_blank_records_cross_the_tail_cutoff() {
    rt::testing::check(|| {
        let pad = rt::text::repeat("x", 61);
        let block = rt::text::repeat("x", 64);
        let text = rt::text(&[
            &"ab",
            &pad,
            &"\n",
            &block,
            &block,
            &"ab",
            &pad,
            &"\n\n\nab",
            &rt::text::repeat("x", 59),
            &"\n",
        ]);
        assert_eq!(text.len() as u64, 320);
        let mut m = Matcher::new(CaseMode::Smart);
        for pos in 0u64..2 {
            let start = pos * 64;
            let stops: [u64; 15] = [
                254, 255, 256, 257, 258, 259, 260, 270, 288, 304, 316, 317, 318, 319, 320,
            ];
            for &stop in stops.iter() {
                for &goal in GOALS.iter() {
                    check_scan(
                        &mut m,
                        b"ab",
                        text.as_bytes(),
                        ScanCase {
                            pos: start,
                            stop,
                            goal,
                            sep: b'\n',
                            fold: CaseFold::Fold,
                            limit: 0,
                        },
                    );
                    check_scan(
                        &mut m,
                        b"xab",
                        text.as_bytes(),
                        ScanCase {
                            pos: start,
                            stop,
                            goal,
                            limit: 1,
                            sep: b'\n',
                            fold: CaseFold::Fold,
                        },
                    );
                }
            }
        }
        let drain = rt::text::repeat("A\nb\n\nab\n", 8);
        assert_eq!(drain.len() as u64, 64);
        for &n in ["a", "ab", "b", "q"].iter() {
            check_scan(
                &mut m,
                n.as_bytes(),
                drain.as_bytes(),
                ScanCase {
                    pos: 0,
                    stop: u64::MAX,
                    sep: b'\n',
                    fold: CaseFold::Fold,
                    goal: MatchGoal::Score,
                    limit: 0,
                },
            );
        }
        Ok(())
    });
}
