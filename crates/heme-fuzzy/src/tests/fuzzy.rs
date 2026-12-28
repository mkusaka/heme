//! `pkg/fuzzy/fuzzy_tests.blood`.
use crate::*;

pub(crate) const ALL_MODES: [CaseMode; 3] =
    [CaseMode::Smart, CaseMode::Sensitive, CaseMode::Insensitive];

pub(crate) const ALL_FOLDS: [CaseFold; 2] = [CaseFold::Fold, CaseFold::Sensitive];

pub(crate) const ALL_ANCHORS: [Anchor; 5] = [
    Anchor::Exact,
    Anchor::Boundary,
    Anchor::Prefix,
    Anchor::Suffix,
    Anchor::Whole,
];

pub(crate) const ALL_GOALS: [MatchGoal; 2] = [MatchGoal::Score, MatchGoal::Exists];

pub(crate) const EXPECTED_TIER_ORDER: [u64; 12] = [4, 9, 11, 3, 8, 10, 2, 7, 1, 6, 0, 5];

#[derive(Clone, Debug)]
pub(crate) struct ScoreOrder {
    pub(crate) needle: &'static str,
    pub(crate) better: &'static str,
    pub(crate) worse: &'static str,
    pub(crate) mode: CaseMode,
}

#[derive(Clone, Debug)]
pub(crate) struct ScorePin {
    pub(crate) needle: &'static str,
    pub(crate) hay: &'static str,
    pub(crate) mode: CaseMode,
    pub(crate) score: Option<i64>,
}

#[derive(Clone, Debug)]
pub(crate) struct DelimPin {
    pub(crate) hay: &'static str,
    pub(crate) score: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct FoldOfPin {
    pub(crate) mode: CaseMode,
    pub(crate) needle: &'static str,
    pub(crate) want: CaseFold,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SkipRankPin {
    pub(crate) byte: u8,
    pub(crate) fold: CaseFold,
    pub(crate) want: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BadUtf8Pin {
    pub(crate) bytes: [u8; 4],
    pub(crate) len: u64,
}

/// Fold-partner equivalence class or UTF-8 validity tag for a generated symbol slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SymRole {
    Plain,
    FoldA,
    FoldS,
    FoldK,
    FoldE,
    FoldSharpS,
    FoldAlpha,
    Invalid,
}

/// One generated symbol slice paired with its fold-partner or validity role.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sym<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) role: SymRole,
}

#[derive(Clone, Debug)]
pub(crate) struct TokenPin {
    pub(crate) query: &'static str,
    pub(crate) at: u64,
    pub(crate) want: Option<QueryToken>,
}

#[derive(Clone, Debug)]
pub(crate) struct AnchorPin {
    pub(crate) needle: &'static str,
    pub(crate) line: &'static str,
    pub(crate) fold: CaseFold,
    pub(crate) anchor: Anchor,
    pub(crate) score: Option<i64>,
}

#[derive(Clone, Debug)]
pub(crate) struct ExactAtPin {
    pub(crate) needle: &'static str,
    pub(crate) line: &'static str,
    pub(crate) mode: CaseMode,
    pub(crate) want: Option<u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct BoundaryPin {
    pub(crate) needle: &'static str,
    pub(crate) line: &'static str,
    pub(crate) fold: CaseFold,
    pub(crate) score: Option<i64>,
    pub(crate) start: u64,
    pub(crate) end: u64,
}

// ── Shared builders and comparators ──────────────────────────────────────────────────────────────
pub(crate) fn repeat_bytes(count: u64, unit: &[u8], tail: &[u8]) -> Bytes {
    let mut out = Bytes::with_capacity((count * unit.len() as u64 + tail.len() as u64) as usize);
    for _ in 0..count {
        rt::push_bytes(&mut out, unit);
    }
    rt::push_bytes(&mut out, tail);
    out
}

pub(crate) fn repeat_str(count: u64, unit: &str, tail: &str) -> Str {
    rt::text::from_utf8_lossy(&repeat_bytes(count, unit.as_bytes(), tail.as_bytes()))
}

/// Appends `sym.bytes` or, for fold-partner roles, a random symbol from `syms` with the same role (caller passes an element of `syms`).
pub(crate) fn push_fold_partner(t: &mut Tape, syms: &[Sym<'_>], sym: Sym<'_>, out: &mut Vec<u8>) {
    if matches!(sym.role, SymRole::Plain) || matches!(sym.role, SymRole::Invalid) {
        for &b in sym.bytes.iter() {
            out.push(b);
        }
        return;
    }
    let mut count = 0u64;
    for &s in syms.iter() {
        if s.role == sym.role {
            count += 1;
        }
    }
    let want = t.pick(count);
    let mut seen = 0u64;
    for &s in syms.iter() {
        if s.role == sym.role {
            if seen == want {
                for &b in s.bytes.iter() {
                    out.push(b);
                }
                return;
            }
            seen += 1;
        }
    }
}

pub(crate) fn repeat_pair(pairs: u64, a: u8, b: u8, flip_at: u64, extra: u8) -> Str {
    let tail: u64 = if extra != 0 { 1 } else { 0 };
    let cap = pairs * 2 + tail;
    let mut out = Bytes::with_capacity(cap as usize);
    for _ in 0..pairs {
        rt::push_byte(&mut out, a);
        rt::push_byte(&mut out, b);
    }
    if extra != 0 {
        rt::push_byte(&mut out, extra);
    }
    if flip_at < cap {
        out[flip_at as usize] = b;
    }
    rt::text::from_utf8_lossy(&out)
}

pub(crate) fn wrap_mid_and_bnd(needle: &str) -> Str {
    let mut out = Bytes::with_capacity((needle.len() as u64 * 2 + 2) as usize);
    rt::push_byte(&mut out, b'A');
    rt::push_bytes(&mut out, needle.as_bytes());
    rt::push_byte(&mut out, b' ');
    rt::push_bytes(&mut out, needle.as_bytes());
    rt::text::from_utf8_lossy(&out)
}

pub(crate) fn bytes_with_tail(head: &[u8], tail: &[u8], pad_len: u64) -> Bytes {
    let mut out = Bytes::with_capacity((head.len() as u64 + tail.len() as u64 + pad_len) as usize);
    rt::push_bytes(&mut out, head);
    rt::push_bytes(&mut out, tail);
    for _ in 0..pad_len {
        rt::push_byte(&mut out, b'x');
    }
    out
}

pub(crate) fn pad_window(prefix: &[u8], win: &[u8], suffix: &[u8]) -> Bytes {
    let mut out = Bytes::with_capacity(prefix.len() + win.len() + suffix.len() + 64);
    rt::push_bytes(&mut out, prefix);
    rt::push_bytes(&mut out, win);
    rt::push_bytes(&mut out, suffix);
    for _ in 0..64u64 {
        rt::push_byte(&mut out, b'z');
    }
    out
}

/// Haystack of `len` bytes (`4096` or `4097`) whose optimal `/abc` sits in the middle, outside
/// both earliest and latest two-start greedy windows.
pub(crate) fn cap_window_4k(len: u64) -> Vec<u8> {
    let mut b: Vec<u8> = vec![b'x'; len as usize];
    b[0] = b'a';
    b[2000] = b'/';
    b[2001] = b'a';
    b[2002] = b'b';
    b[2003] = b'c';
    b[4080] = b'a';
    b[4088] = b'b';
    b[(len - 1) as usize] = b'c';
    b
}

pub(crate) fn slot_span(
    needle: &[u8],
    line: &[u8],
    fold: CaseFold,
    anchor: Anchor,
) -> Option<ByteSpan> {
    let mut m = Matcher::new(CaseMode::Sensitive);
    let slot = AnchorSlot::new(needle, fold);
    m.anchored_span(&slot, line, anchor)
}

pub(crate) fn slot_score(
    needle: &[u8],
    line: &[u8],
    fold: CaseFold,
    anchor: Anchor,
) -> Option<i64> {
    let mut m = Matcher::new(CaseMode::Sensitive);
    let slot = AnchorSlot::new(needle, fold);
    m.anchored_score(&slot, line, anchor)
}

pub(crate) fn oneshot_span(
    needle: &[u8],
    line: &[u8],
    fold: CaseFold,
    anchor: Anchor,
) -> Option<ByteSpan> {
    let h = anchor_hit_oneshot(needle, line, matches!(fold, CaseFold::Fold), anchor, false)?;
    Some(ByteSpan {
        start: h.start,
        end: h.end,
    })
}

pub(crate) fn oneshot_score(
    needle: &[u8],
    line: &[u8],
    fold: CaseFold,
    anchor: Anchor,
) -> Option<i64> {
    let h = anchor_hit_oneshot(needle, line, matches!(fold, CaseFold::Fold), anchor, true)?;
    Some(anchor_hit_score(line, h, needle.len() as u64))
}

pub(crate) fn exact_offset(needle: &[u8], line: &[u8], fold: CaseFold) -> Option<u64> {
    let sp = slot_span(needle, line, fold, Anchor::Exact)?;
    Some(sp.start)
}

pub(crate) fn score_of(needle: &[u8], hay: &[u8]) -> Option<i64> {
    let mut m = Matcher::new(CaseMode::Smart);
    m.score_only(needle, hay)
}

pub(crate) fn match_of(needle: &[u8], hay: &[u8]) -> Option<Match> {
    let mut m = Matcher::new(CaseMode::Smart);
    m.match_indices(needle, hay)
}

pub(crate) fn order_mode(query: &str, lines: &[Str], mode: QueryMode) -> Vec<u64> {
    let mut m = Matcher::new(CaseMode::Smart);
    let ranked = m.rank_lines(query, lines, 0, mode);
    ranked.iter().map(|&r| r.index).collect::<Vec<_>>()
}

pub(crate) fn order(query: &str, lines: &[Str]) -> Vec<u64> {
    order_mode(query, lines, QueryMode::Fuzzy)
}

pub(crate) fn term_kind_tag(k: TermKind) -> u8 {
    match k {
        TermKind::Fuzzy => 0,
        TermKind::Exact => 1,
        TermKind::Boundary => 2,
        TermKind::Prefix => 3,
        TermKind::Suffix => 4,
        TermKind::Whole => 5,
    }
}

pub(crate) fn match_eq(a: &Option<Match>, b: &Option<Match>) -> bool {
    match (a.clone(), b.clone()) {
        (None, None) => true,
        (Some(x), Some(y)) => x.score == y.score && x.positions == y.positions,
        _ => false,
    }
}

pub(crate) fn assert_ranked_eq(label: &str, got: &[Ranked], want: &[Ranked]) {
    assert!(
        got.len() == want.len(),
        "{}",
        rt::text(&[
            &label,
            &": len ",
            &(got.len() as u64),
            &" != ",
            &(want.len() as u64)
        ])
    );
    for i in 0..got.len() as u64 {
        assert!(
            got[i as usize].index == want[i as usize].index,
            "{}",
            rt::text(&[
                &label,
                &": row ",
                &i,
                &" index ",
                &got[i as usize].index,
                &" != ",
                &want[i as usize].index
            ])
        );
        assert!(
            got[i as usize].score == want[i as usize].score,
            "{}",
            rt::text(&[
                &label,
                &": row ",
                &i,
                &" score ",
                &got[i as usize].score,
                &" != ",
                &want[i as usize].score
            ])
        );
    }
}

pub(crate) fn assert_single_rank(m: &mut Matcher, qs: &str, hs: &str, one: &[Str]) {
    let want = m.score_only(qs.as_bytes(), hs.as_bytes());
    let ranked = m.rank_lines(qs, one, 0, QueryMode::Fuzzy);
    match want {
        Some(ws) => {
            assert_eq!(ranked.len() as u64, 1);
            assert_eq!(ranked[0].index, 0);
            assert_eq!(ranked[0].score, ws);
        }
        None => {
            assert_eq!(ranked.len() as u64, 0);
        }
    }
}

pub(crate) fn assert_scan_hits_eq(label: &str, got: &[ScanHit], want: &[ScanHit]) {
    assert!(
        got.len() == want.len(),
        "{}",
        rt::text(&[
            &label,
            &": len ",
            &(got.len() as u64),
            &" != ",
            &(want.len() as u64)
        ])
    );
    for i in 0..got.len() as u64 {
        assert!(
            got[i as usize].start == want[i as usize].start,
            "{}",
            rt::text(&[
                &label,
                &": hit ",
                &i,
                &" start ",
                &got[i as usize].start,
                &" != ",
                &want[i as usize].start
            ])
        );
        assert!(
            got[i as usize].len_cr == want[i as usize].len_cr,
            "{}",
            rt::text(&[
                &label,
                &": hit ",
                &i,
                &" len_cr ",
                &got[i as usize].len_cr,
                &" != ",
                &want[i as usize].len_cr
            ])
        );
        assert!(
            got[i as usize].score == want[i as usize].score,
            "{}",
            rt::text(&[
                &label,
                &": hit ",
                &i,
                &" score ",
                &got[i as usize].score,
                &" != ",
                &want[i as usize].score
            ])
        );
    }
}

pub(crate) fn assert_match_eq(label: &str, got: &Option<Match>, score: i64, pos: &[u64]) {
    let Some(h) = got else {
        assert!(false, "{}", rt::text(&[&label, &": expected Some"]));
        return;
    };
    assert!(
        h.score == score,
        "{}",
        rt::text(&[&label, &": score ", &h.score, &" != ", &score])
    );
    assert!(
        h.positions.len() == pos.len(),
        "{}",
        rt::text(&[
            &label,
            &": positions len ",
            &(h.positions.len() as u64),
            &" != ",
            &(pos.len() as u64)
        ])
    );
    for i in 0..pos.len() as u64 {
        assert!(
            h.positions[i as usize] == pos[i as usize],
            "{}",
            rt::text(&[
                &label,
                &": pos[",
                &i,
                &"] ",
                &h.positions[i as usize],
                &" != ",
                &pos[i as usize]
            ])
        );
    }
}

pub(crate) fn assert_score_gt(label: &str, hi: Option<i64>, lo: Option<i64>) {
    let Some(hv) = hi else {
        assert!(false, "{}", rt::text(&[&label, &": missing higher score"]));
        return;
    };
    let Some(lv) = lo else {
        assert!(false, "{}", rt::text(&[&label, &": missing lower score"]));
        return;
    };
    assert!(hv > lv, "{}", rt::text(&[&label, &": ", &hv, &" <= ", &lv]));
}

pub(crate) fn assert_term_eq(label: &str, got: &Term, want: &Term) {
    let gk = term_kind_tag(got.kind);
    let wk = term_kind_tag(want.kind);
    assert!(
        gk == wk,
        "{}",
        rt::text(&[&label, &": kind ", &gk, &" != ", &wk])
    );
    assert!(
        got.negate == want.negate,
        "{}",
        rt::text(&[&label, &": negate ", &got.negate, &" != ", &want.negate])
    );
    rt::assert_text(&label, &got.text, &want.text);
}

pub(crate) fn assert_parsed_term(label: &str, got: &Option<Term>, want: &Term) {
    let Some(tm) = got else {
        assert!(false, "{}", rt::text(&[&label, &": expected Some"]));
        return;
    };
    assert_term_eq(label, tm, want);
}

pub(crate) fn assert_terms(label: &str, query: &str, mode: QueryMode, want: &[Term]) {
    let got = parse_terms(query, mode);
    assert!(
        got.len() == want.len(),
        "{}",
        rt::text(&[
            &label,
            &": len ",
            &(got.len() as u64),
            &" != ",
            &(want.len() as u64)
        ])
    );
    for i in 0..got.len() as u64 {
        assert_term_eq(
            &rt::text(&[&label, &"[", &i, &"]"]),
            &got[i as usize],
            &want[i as usize],
        );
    }
}

// ── Reference oracles ────────────────────────────────────────────────────────────────────────────
/// Rescores a returned ASCII byte-position embedding using the named weights (shares `boundary_bonus`).
pub(crate) fn rescore_ascii(needle: &[u8], hay: &[u8], pos: &[u64]) -> i64 {
    let mut total = 0i64;
    for k in 0..pos.len() as u64 {
        let j = pos[k as usize];
        let cpen: i64 = if hay[j as usize] != needle[k as usize] {
            PENALTY_CASE
        } else {
            0
        };
        total += SCORE_MATCH - cpen;
        if k == 0 {
            total += boundary_bonus(hay, j);
        } else {
            let gap = j - pos[(k - 1) as usize] - 1;
            if gap == 0 {
                total += BONUS_CONSECUTIVE;
            } else {
                total += boundary_bonus(hay, j)
                    - (PENALTY_GAP_START + PENALTY_GAP_EXT * (gap - 1) as i64);
            }
        }
    }
    total
}

/// Exhaustive recursive oracle returning the maximum ASCII embedding score for small inputs (shares `boundary_bonus` and `bytes_eq`).
pub(crate) fn brute_ascii(
    needle: &[u8],
    hay: &[u8],
    cf: CaseFold,
    ni: u64,
    start: u64,
    prev: u64,
    acc: i64,
) -> Option<i64> {
    let fold = matches!(cf, CaseFold::Fold);
    if ni == needle.len() as u64 {
        return Some(acc);
    }
    let rem = needle.len() as u64 - ni;
    if start + rem > hay.len() as u64 {
        return None;
    }
    let mut best: Option<i64> = None;
    let limit = hay.len() as u64 - rem + 1;
    for j in start..limit {
        if bytes_eq(needle[ni as usize], hay[j as usize], fold) {
            let cpen: i64 = if fold && hay[j as usize] != needle[ni as usize] {
                PENALTY_CASE
            } else {
                0
            };
            let mut step = SCORE_MATCH - cpen;
            if ni == 0 {
                step += boundary_bonus(hay, j);
            } else {
                let gap = j - prev - 1;
                if gap == 0 {
                    step += BONUS_CONSECUTIVE;
                } else {
                    step += boundary_bonus(hay, j)
                        - (PENALTY_GAP_START + PENALTY_GAP_EXT * (gap - 1) as i64);
                }
            }
            if let Some(cand) = brute_ascii(needle, hay, cf, ni + 1, j + 1, j, acc + step) {
                best = match best {
                    None => Some(cand),
                    Some(cur) => Some(cand.max(cur)),
                };
            }
        }
    }
    best
}

/// Whether `assert_ascii_parity` also compares against `ref_dp_ascii` or only checks internal parity.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ParityCheck {
    Exact,
    Internal,
}

/// Whether `assert_unicode_parity` also cross-checks `ref_dp_unicode_units` against `brute_unicode`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BruteCheck {
    WithBrute,
    OracleOnly,
}

/// Scalar O(n * w) Gotoh DP for ASCII inputs (shares `boundary_bonus` and `bytes_eq`; verified against `brute_ascii`).
pub(crate) fn ref_dp_ascii(needle: &[u8], hay: &[u8], cf: CaseFold) -> Option<i64> {
    let fold = matches!(cf, CaseFold::Fold);
    let n = needle.len() as u64;
    let w = hay.len() as u64;
    if n == 0 {
        return Some(0);
    }
    if n > w {
        return None;
    }
    let mut prev: Vec<i64> = vec![UNREACHABLE; w as usize];
    let mut cur: Vec<i64> = vec![UNREACHABLE; w as usize];
    let nb0 = needle[0];
    for j in 0..w {
        let hc = hay[j as usize];
        if bytes_eq(nb0, hc, fold) {
            let cp: i64 = if hc != nb0 { PENALTY_CASE } else { 0 };
            prev[j as usize] = SCORE_MATCH + boundary_bonus(hay, j) - cp;
        }
    }
    for i in 1..n {
        let nb = needle[i as usize];
        for j in 0..w {
            cur[j as usize] = UNREACHABLE;
        }
        let mut run_gap = UNREACHABLE;
        for j in i..w {
            if j >= 2 {
                if run_gap > REACH_CUT {
                    run_gap -= PENALTY_GAP_EXT;
                }
                let enter = prev[(j - 2) as usize];
                if enter > REACH_CUT {
                    run_gap = run_gap.max(enter - PENALTY_GAP_START);
                }
            }
            let hc = hay[j as usize];
            if !bytes_eq(nb, hc, fold) {
                continue;
            }
            let mut best = UNREACHABLE;
            if prev[(j - 1) as usize] > REACH_CUT {
                best = prev[(j - 1) as usize] + BONUS_CONSECUTIVE;
            }
            if run_gap > REACH_CUT {
                best = best.max(run_gap + boundary_bonus(hay, j));
            }
            if best > REACH_CUT {
                let cp: i64 = if hc != nb { PENALTY_CASE } else { 0 };
                cur[j as usize] = best + SCORE_MATCH - cp;
            }
        }
        for j in 0..w {
            prev[j as usize] = cur[j as usize];
        }
    }
    let mut ans = UNREACHABLE;
    for j in (n - 1)..w {
        ans = ans.max(prev[j as usize]);
    }
    if ans > REACH_CUT { Some(ans) } else { None }
}

/// Checks `score_only`, `score_only_folded`, `match_indices`, `match_indices_folded_into`, and
/// `score_ascii_window` when `hay.len() < 64` (`score_ascii_from` is tested separately). When
/// `check` is `.Exact`, compares against `ref_dp_ascii`; otherwise checks internal parity and rescore.
pub(crate) fn assert_ascii_parity(m: &mut Matcher, needle: &[u8], hay: &[u8], check: ParityCheck) {
    let mut has_upper = false;
    for k in 0..needle.len() as u64 {
        if needle[k as usize] >= b'A' && needle[k as usize] <= b'Z' {
            has_upper = true;
        }
    }
    let cf: CaseFold = match m.mode {
        CaseMode::Sensitive => CaseFold::Sensitive,
        CaseMode::Insensitive => CaseFold::Fold,
        CaseMode::Smart => {
            if has_upper {
                CaseFold::Sensitive
            } else {
                CaseFold::Fold
            }
        }
    };
    assert!(fold_of(m.mode, needle) == cf);
    let fold = matches!(cf, CaseFold::Fold);
    let so = m.score_only(needle, hay);
    let sf = m.score_only_folded(needle, hay, cf);
    let mi = m.match_indices(needle, hay);
    let mut into: Vec<u64> = vec![999];
    let si = m.match_indices_folded_into(needle, hay, cf, &mut into);
    assert!(so == sf);
    assert!(so == si);
    if matches!(check, ParityCheck::Exact) {
        assert!(so == ref_dp_ascii(needle, hay, cf));
    }
    if hay.len() < 64 {
        let wbuf = pad_window(b"xx", hay, b"yy");
        let end = 2 + hay.len() as u64;
        assert!(m.score_ascii_window(needle, &wbuf, 2, end, cf, MatchGoal::Score) == so);
        let want_ex: Option<i64> = if matches!(so, Some(_)) { Some(0) } else { None };
        assert!(m.score_ascii_window(needle, &wbuf, 2, end, cf, MatchGoal::Exists) == want_ex);
    }
    match (so, mi) {
        (None, None) => {
            assert!(into == vec![999]);
        }
        (Some(sv), Some(hit)) => {
            assert_eq!(hit.score, sv);
            assert_eq!(hit.positions.len() as u64, needle.len() as u64);
            assert_eq!(into.len() as u64, 1 + needle.len() as u64);
            assert_eq!(into[0], 999);
            for k in 0..needle.len() as u64 {
                let p = hit.positions[k as usize];
                assert!(p < hay.len() as u64);
                assert!((k == 0 || p > hit.positions[(k - 1) as usize]));
                assert!(bytes_eq(needle[k as usize], hay[p as usize], fold));
                assert_eq!(into[(k + 1) as usize], p);
            }
            assert_eq!(rescore_ascii(needle, hay, &hit.positions), sv);
        }
        _ => {
            assert!(false);
        }
    }
}

/// Single decoded UTF-8 unit with raw/folded codepoints, byte span start/width, and boundary bonus.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DecodedUnit {
    pub(crate) raw: u32,
    pub(crate) folded: u32,
    pub(crate) width: u64,
    pub(crate) offset: u64,
    pub(crate) bonus: i64,
}

/// Decodes `bytes` once into UTF-8 units shared by `ref_dp_unicode`, `brute_unicode`, and rescoring.
pub(crate) fn decode_unicode_units(bytes: &[u8], cf: CaseFold) -> Vec<DecodedUnit> {
    let fold = matches!(cf, CaseFold::Fold);
    let mut units: Vec<DecodedUnit> = Vec::new();
    let mut i = 0u64;
    while i < bytes.len() as u64 {
        let u = decode_utf8_unit(bytes, i);
        let bonus = if units.is_empty() {
            boundary_bonus_utf8(bytes, i)
        } else {
            boundary_after_unit(units[units.len() - 1].raw, u.code)
        };
        units.push(DecodedUnit {
            raw: u.code,
            folded: if fold { fold_unit(u.code) } else { u.code },
            width: u.len,
            offset: i,
            bonus,
        });
        i += u.len;
    }
    units
}

/// Exhaustive scalar oracle over decoded UTF-8 units (shares `unit_base_score` and the helpers used by `decode_unicode_units`; cross-checks `ref_dp_unicode_units`).
pub(crate) fn brute_unicode(
    nu: &[DecodedUnit],
    hu: &[DecodedUnit],
    cf: CaseFold,
    ni: u64,
    hi: u64,
    prev_h: Option<u64>,
    acc: i64,
) -> Option<i64> {
    if ni == nu.len() as u64 {
        return Some(acc);
    }
    let fold = matches!(cf, CaseFold::Fold);
    let mut best: Option<i64> = None;
    for c in hi..hu.len() as u64 {
        if hu[c as usize].folded == nu[ni as usize].folded {
            let base_s = unit_base_score(
                nu[ni as usize].width,
                fold,
                hu[c as usize].raw == nu[ni as usize].raw,
            );
            let step = match prev_h {
                None => hu[c as usize].bonus + base_s,
                Some(ph) => {
                    if c == ph + 1 {
                        BONUS_CONSECUTIVE + base_s
                    } else {
                        let gap = (hu[c as usize].offset - hu[(ph + 1) as usize].offset) as i64;
                        hu[c as usize].bonus + base_s
                            - PENALTY_GAP_START
                            - PENALTY_GAP_EXT * (gap - 1)
                    }
                }
            };
            if let Some(sub) = brute_unicode(nu, hu, cf, ni + 1, c + 1, Some(c), acc + step) {
                best = match best {
                    None => Some(sub),
                    Some(bv) => Some(sub.max(bv)),
                };
            }
        }
    }
    best
}

/// Scalar Gotoh DP over decoded UTF-8 units with byte-based gap penalties (shares `decode_utf8_unit`, `fold_unit`, boundary helpers, and `unit_base_score`; cross-checked against `brute_unicode`).
pub(crate) fn ref_dp_unicode_units(
    nu: &[DecodedUnit],
    hu: &[DecodedUnit],
    cf: CaseFold,
) -> Option<i64> {
    let fold = matches!(cf, CaseFold::Fold);
    let n = nu.len() as u64;
    let w = hu.len() as u64;
    if n == 0 {
        return Some(0);
    }
    if n > w {
        return None;
    }
    let mut prev: Vec<i64> = vec![UNREACHABLE; w as usize];
    let mut cur: Vec<i64> = vec![UNREACHABLE; w as usize];
    for c in 0..w {
        if hu[c as usize].folded == nu[0].folded {
            prev[c as usize] = hu[c as usize].bonus
                + unit_base_score(nu[0].width, fold, hu[c as usize].raw == nu[0].raw);
        }
    }
    for i in 1..n {
        for c in 0..w {
            cur[c as usize] = UNREACHABLE;
        }
        for c in i..w {
            if hu[c as usize].folded != nu[i as usize].folded {
                continue;
            }
            let base_s = unit_base_score(
                nu[i as usize].width,
                fold,
                hu[c as usize].raw == nu[i as usize].raw,
            );
            let mut best = UNREACHABLE;
            for p in 0..c {
                let ps = prev[p as usize];
                if ps <= REACH_CUT {
                    continue;
                }
                let cand = if c == p + 1 {
                    ps + BONUS_CONSECUTIVE + base_s
                } else {
                    let gap = (hu[c as usize].offset - hu[(p + 1) as usize].offset) as i64;
                    ps + hu[c as usize].bonus + base_s
                        - PENALTY_GAP_START
                        - PENALTY_GAP_EXT * (gap - 1)
                };
                best = best.max(cand);
            }
            cur[c as usize] = best;
        }
        for c in 0..w {
            prev[c as usize] = cur[c as usize];
        }
    }
    let mut ans = UNREACHABLE;
    for c in (n - 1)..w {
        ans = ans.max(prev[c as usize]);
    }
    if ans > REACH_CUT { Some(ans) } else { None }
}

pub(crate) fn ref_dp_unicode(needle: &[u8], hay: &[u8], cf: CaseFold) -> Option<i64> {
    let nu = decode_unicode_units(needle, cf);
    let hu = decode_unicode_units(hay, cf);
    ref_dp_unicode_units(&nu, &hu, cf)
}

pub(crate) fn assert_unicode_parity(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    brute_mode: BruteCheck,
) {
    let check_brute = matches!(brute_mode, BruteCheck::WithBrute);
    let cf = fold_of(m.mode, needle);
    let fold = matches!(cf, CaseFold::Fold);
    let nu = decode_unicode_units(needle, cf);
    let hu = decode_unicode_units(hay, cf);
    let oracle = ref_dp_unicode_units(&nu, &hu, cf);
    if check_brute {
        assert!(oracle == brute_unicode(&nu, &hu, cf, 0, 0, None, 0));
    }
    let so = m.score_only(needle, hay);
    let sf = m.score_only_folded(needle, hay, cf);
    let mi = m.match_indices(needle, hay);
    let mut into: Vec<u64> = vec![999];
    let si = m.match_indices_folded_into(needle, hay, cf, &mut into);
    assert!(so == oracle);
    assert!(sf == oracle);
    assert!(si == oracle);
    if hay.len() < 64 {
        let wbuf = pad_window(b"xx", hay, b"yy");
        let end = 2 + hay.len() as u64;
        assert!(m.score_ascii_window(needle, &wbuf, 2, end, cf, MatchGoal::Score) == oracle);
        let want_ex: Option<i64> = if matches!(oracle, Some(_)) {
            Some(0)
        } else {
            None
        };
        assert!(m.score_ascii_window(needle, &wbuf, 2, end, cf, MatchGoal::Exists) == want_ex);
    }
    let Some(ov) = oracle else {
        assert!(matches!(mi, None));
        assert!(into == vec![999]);
        return;
    };
    let Some(hit) = &mi else {
        assert!(false);
        return;
    };
    assert_eq!(hit.score, ov);
    let pos = &hit.positions[..];
    assert_eq!(into.len() as u64, pos.len() as u64 + 1);
    assert_eq!(into[0], 999);
    for j in 0..pos.len() as u64 {
        assert_eq!(into[(j + 1) as usize], pos[j as usize]);
    }
    let mut pi = 0u64;
    let mut search_c = 0u64;
    let mut rescored = 0i64;
    for k in 0..nu.len() as u64 {
        assert!(pi < pos.len() as u64);
        let start_b = pos[pi as usize];
        let mut c = search_c;
        while c < hu.len() as u64 && hu[c as usize].offset < start_b {
            c += 1;
        }
        assert!(c < hu.len() as u64);
        assert_eq!(hu[c as usize].offset, start_b);
        assert_eq!(hu[c as usize].folded, nu[k as usize].folded);
        for want_b in hu[c as usize].offset..(hu[c as usize].offset + hu[c as usize].width) {
            assert!(pi < pos.len() as u64);
            assert_eq!(pos[pi as usize], want_b);
            pi += 1;
        }
        let base_s = unit_base_score(
            nu[k as usize].width,
            fold,
            hu[c as usize].raw == nu[k as usize].raw,
        );
        if k == 0 {
            rescored += hu[c as usize].bonus + base_s;
        } else if c == search_c {
            rescored += BONUS_CONSECUTIVE + base_s;
        } else {
            let gap = (hu[c as usize].offset - hu[search_c as usize].offset) as i64;
            rescored +=
                hu[c as usize].bonus + base_s - PENALTY_GAP_START - PENALTY_GAP_EXT * (gap - 1);
        }
        search_c = c + 1;
    }
    assert_eq!(pi, pos.len() as u64);
    assert_eq!(rescored, ov);
}

/// Scalar anchor oracle: independently scans decoded UTF-8 unit starts for `Suffix`, `Exact`, and `Boundary` and enforces `Whole`/`Suffix` end alignment, while sharing production `region_match_unicode`, `is_boundary_span`, and `decode_utf8_unit` (`assert_anchor_all` also shares `anchor_hit_score`).
pub(crate) fn ref_anchor_hit(
    needle: &[u8],
    line: &[u8],
    cf: CaseFold,
    anchor: Anchor,
) -> Option<AnchorHit> {
    let fold = matches!(cf, CaseFold::Fold);
    if needle.is_empty() {
        return None;
    }
    match anchor {
        Anchor::Prefix => region_match_unicode(needle, line, 0, fold),
        Anchor::Whole => {
            let h = region_match_unicode(needle, line, 0, fold)?;
            if h.end == line.len() as u64 {
                Some(h)
            } else {
                None
            }
        }
        Anchor::Suffix | Anchor::Exact | Anchor::Boundary => {
            let mut i = 0u64;
            while i < line.len() as u64 {
                if let Some(h) = region_match_unicode(needle, line, i, fold) {
                    let ok = match anchor {
                        Anchor::Suffix => h.end == line.len() as u64,
                        Anchor::Boundary => is_boundary_span(line, h.start, h.end),
                        _ => true,
                    };
                    if ok {
                        return Some(h);
                    }
                }
                i += decode_utf8_unit(line, i).len;
            }
            None
        }
    }
}

pub(crate) fn assert_anchor_all(
    m: &mut Matcher,
    needle: &[u8],
    line: &[u8],
    fold: CaseFold,
    anchor: Anchor,
) {
    let want = ref_anchor_hit(needle, line, fold, anchor);
    let want_sp: Option<ByteSpan> = match want {
        Some(h) => Some(ByteSpan {
            start: h.start,
            end: h.end,
        }),
        None => None,
    };
    let want_sc: Option<i64> = match want {
        Some(h) => Some(anchor_hit_score(line, h, needle.len() as u64)),
        None => None,
    };
    let slot = AnchorSlot::new(needle, fold);
    assert!(m.anchored_span(&slot, line, anchor) == want_sp);
    assert!(m.anchored_score(&slot, line, anchor) == want_sc);
    assert!(oneshot_span(needle, line, fold, anchor) == want_sp);
    assert!(oneshot_score(needle, line, fold, anchor) == want_sc);
}

#[derive(Clone, Debug)]
pub(crate) struct AnchorPins {
    pub(crate) exact: Option<ByteSpan>,
    pub(crate) boundary: Option<ByteSpan>,
    pub(crate) prefix: Option<ByteSpan>,
    pub(crate) suffix: Option<ByteSpan>,
    pub(crate) whole: Option<ByteSpan>,
}

/// Check each anchor's expected span via `slot_span` and cross-API parity via `assert_anchor_all`.
pub(crate) fn assert_anchor_pins(
    m: &mut Matcher,
    needle: &[u8],
    line: &[u8],
    fold: CaseFold,
    want: &AnchorPins,
) {
    for &anc in ALL_ANCHORS.iter() {
        let expected = match anc {
            Anchor::Exact => want.exact,
            Anchor::Boundary => want.boundary,
            Anchor::Prefix => want.prefix,
            Anchor::Suffix => want.suffix,
            Anchor::Whole => want.whole,
        };
        assert!(slot_span(needle, line, fold, anc) == expected);
        assert_anchor_all(m, needle, line, fold, anc);
    }
}

/// Independent Unicode `White_Space` edge trim for `ref_rank_lines` over valid UTF-8 `str` inputs.
pub(crate) fn ref_trim_anchor<'a>(line: &'a str, kind: TermKind, needle: &'a str) -> &'a [u8] {
    let bytes = line.as_bytes();
    let n = needle.len() as u64;
    if n == 0 {
        return bytes;
    }
    let mut lo = 0u64;
    let mut hi = line.len() as u64;
    if matches!(kind, TermKind::Prefix | TermKind::Whole)
        && !rt::text::is_whitespace(rt::text::decode_char(needle, 0).c)
    {
        while lo < hi {
            let d = rt::text::decode_char(line, lo);
            if !rt::text::is_whitespace(d.c) {
                break;
            }
            lo += d.len;
        }
    }
    if matches!(kind, TermKind::Suffix | TermKind::Whole) {
        let last_at = rt::text::char_start_before(needle, n);
        if !rt::text::is_whitespace(rt::text::decode_char(needle, last_at).c) {
            while hi > lo {
                let st = rt::text::char_start_before(line, hi);
                if !rt::text::is_whitespace(rt::text::decode_char(line, st).c) {
                    break;
                }
                hi = st;
            }
        }
    }
    &bytes[lo as usize..hi as usize]
}

/// Plain filter-score-insertion-sort model of `Matcher.rank_lines`.
pub(crate) fn ref_rank_lines(
    mode: CaseMode,
    query: &str,
    lines: &[Str],
    limit: u64,
    qmode: QueryMode,
) -> Vec<Ranked> {
    let terms = parse_terms(query, qmode);
    let mut out: Vec<Ranked> = Vec::new();
    for i in 0..lines.len() as u64 {
        let mut total = 0i64;
        let mut keep = true;
        for ti in 0..terms.len() as u64 {
            let tm = &terms[ti as usize];
            let cf = fold_of(mode, tm.text.as_bytes());
            let hit: Option<i64> = match tm.kind {
                TermKind::Fuzzy => {
                    if tm.negate {
                        if is_subseq(tm.text.as_bytes(), lines[i as usize].as_bytes(), cf) {
                            Some(0)
                        } else {
                            None
                        }
                    } else {
                        ref_dp_unicode(tm.text.as_bytes(), lines[i as usize].as_bytes(), cf)
                    }
                }
                TermKind::Exact
                | TermKind::Boundary
                | TermKind::Prefix
                | TermKind::Suffix
                | TermKind::Whole => {
                    let anc: Anchor = match tm.kind {
                        TermKind::Exact => Anchor::Exact,
                        TermKind::Boundary => Anchor::Boundary,
                        TermKind::Prefix => Anchor::Prefix,
                        TermKind::Suffix => Anchor::Suffix,
                        _ => Anchor::Whole,
                    };
                    let sub = ref_trim_anchor(&lines[i as usize], tm.kind, &tm.text);
                    match ref_anchor_hit(tm.text.as_bytes(), sub, cf, anc) {
                        Some(h) => Some(anchor_hit_score(sub, h, tm.text.len() as u64)),
                        None => None,
                    }
                }
            };
            if tm.negate {
                if matches!(hit, Some(_)) {
                    keep = false;
                    break;
                }
            } else {
                match hit {
                    Some(s) => {
                        total += s;
                    }
                    None => {
                        keep = false;
                        break;
                    }
                }
            }
        }
        if keep {
            out.push(Ranked {
                index: i,
                score: total,
            });
            let mut k = out.len() as u64 - 1;
            while k > 0 {
                let a = out[(k - 1) as usize];
                let b = out[k as usize];
                let al = lines[a.index as usize].len() as u64;
                let bl = lines[b.index as usize].len() as u64;
                let swap = a.score < b.score
                    || (a.score == b.score && (al > bl || (al == bl && a.index > b.index)));
                if !swap {
                    break;
                }
                out.swap((k - 1) as usize, k as usize);
                k -= 1;
            }
        }
    }
    if limit > 0 && out.len() as u64 > limit {
        return (0..limit).map(|i| out[i as usize]).collect::<Vec<_>>();
    }
    out
}

/// Scalar record-splitting oracle over `text[pos0..min(stop0, text.len())]` (independently handles delimiter scanning, CRLF trimming, and `max_hits`; delegates `.Score` to `Matcher.score_only_folded` and `.Exists` to `is_subseq`).
pub(crate) fn ref_scan_records(
    needle: &[u8],
    text: &[u8],
    pos0: u64,
    stop0: u64,
    sep: u8,
    fold: CaseFold,
    goal: MatchGoal,
    max_hits: u64,
    out: &mut Vec<ScanHit>,
) -> u64 {
    let stop = stop0.min(text.len() as u64);
    if pos0 >= stop || (max_hits > 0 && out.len() as u64 >= max_hits) {
        return pos0;
    }
    if needle.is_empty() {
        return stop;
    }
    let mut ref_m = Matcher::new(CaseMode::Smart);
    let is_nl = sep == b'\n';
    let mut pos = pos0;
    while pos < stop {
        let mut at = pos;
        while at < stop && text[at as usize] != sep {
            at += 1;
        }
        let has_cr = is_nl && at > pos && at < stop && text[(at - 1) as usize] == b'\r';
        let end = at - (if has_cr { 1 } else { 0 });
        let next = if at < stop { at + 1 } else { stop };
        let line = &text[pos as usize..end as usize];
        let sc: Option<i64> = match goal {
            MatchGoal::Score => ref_m.score_only_folded(needle, line, fold),
            MatchGoal::Exists => {
                if is_subseq(needle, line, fold) {
                    Some(0)
                } else {
                    None
                }
            }
        };
        if let Some(score) = sc {
            out.push(ScanHit {
                start: pos,
                len_cr: ((end - pos) << 1) | (if has_cr { 1 } else { 0 }),
                score,
            });
            if max_hits > 0 && out.len() as u64 >= max_hits {
                return next;
            }
        }
        pos = next;
    }
    stop
}

pub(crate) fn assert_scan_parity(
    label: &str,
    needle: &[u8],
    text: &[u8],
    pos0: u64,
    stop0: u64,
    sep: u8,
    fold: CaseFold,
    goal: MatchGoal,
    skip_byte: u8,
    skip_flags: u8,
    max_hits: u64,
) -> u64 {
    let mut m = Matcher::new(CaseMode::Smart);
    let mut got: Vec<ScanHit> = Vec::new();
    let mut want: Vec<ScanHit> = Vec::new();
    let gp = m.scan_ascii_records(
        needle, text, pos0, stop0, sep, fold, goal, skip_byte, skip_flags, max_hits, &mut got,
    );
    let wp = ref_scan_records(
        needle, text, pos0, stop0, sep, fold, goal, max_hits, &mut want,
    );
    assert!(
        gp == wp,
        "{}",
        rt::text(&[&label, &": pos ", &gp, &" != ", &wp])
    );
    assert_scan_hits_eq(label, &got, &want);
    got.len() as u64
}

// ── 1. ASCII scoring oracles and pinned tables ───────────────────────────────────────────────────
pub(crate) const SCORE_ORDERS: [ScoreOrder; 17] = [
    ScoreOrder {
        needle: "abc",
        better: "abc",
        worse: "/abc",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "/abc",
        worse: "xabc",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "xabc",
        worse: "aXXXXXXXXbXXXXXXXXc",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "fb",
        better: "fooBar",
        worse: "foobar",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "vd",
        better: "cli_verdict",
        worse: "clivordict",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "abc",
        worse: "aBc",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "abc",
        worse: "ABC",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "abc",
        worse: "a/b/c",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "abc",
        worse: "a-b-c",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "src/abc",
        worse: "a/b/c",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "abc",
        better: "src/abc",
        worse: "src/aBc",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "foobar",
        better: "foobar",
        worse: "fooBar",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "foobar",
        better: "foobar",
        worse: "foo_bar_baz",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "foobar",
        better: "foobar",
        worse: "f_o_o_b_a_r",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "cd",
        better: "abCd",
        worse: "abcd",
        mode: CaseMode::Smart,
    },
    ScoreOrder {
        needle: "ABC",
        better: "ABC",
        worse: "abc",
        mode: CaseMode::Insensitive,
    },
    ScoreOrder {
        needle: "a",
        better: "a",
        worse: "A",
        mode: CaseMode::Insensitive,
    },
];

pub(crate) const SCORE_PINS: [ScorePin; 23] = [
    ScorePin {
        needle: "",
        hay: "anything",
        mode: CaseMode::Smart,
        score: Some(0),
    },
    ScorePin {
        needle: "abc",
        hay: "cba",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "abc",
        hay: "ab",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "abcdef",
        hay: "abc",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "Foo",
        hay: "foo",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "foo",
        hay: "FOO",
        mode: CaseMode::Sensitive,
        score: None,
    },
    ScorePin {
        needle: "abc",
        hay: "a_b_c",
        mode: CaseMode::Smart,
        score: Some(74),
    },
    ScorePin {
        needle: "abc",
        hay: "xabc",
        mode: CaseMode::Smart,
        score: Some(72),
    },
    ScorePin {
        needle: "/a",
        hay: "//a",
        mode: CaseMode::Smart,
        score: Some(55),
    },
    ScorePin {
        needle: "/a",
        hay: "///a",
        mode: CaseMode::Smart,
        score: Some(54),
    },
    ScorePin {
        needle: "ab",
        hay: "axxb",
        mode: CaseMode::Sensitive,
        score: Some(44),
    },
    ScorePin {
        needle: "ab",
        hay: "axxbxxxxxxxxxxxx",
        mode: CaseMode::Sensitive,
        score: Some(44),
    },
    ScorePin {
        needle: "A",
        hay: "xxxxxxxxxxxxxxxxa",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "00",
        hay: "01234567",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "000",
        hay: "01123456",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "dd",
        hay: "index.ts",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "dd",
        hay: "code.txt",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "idd",
        hay: "index.ts",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "abb",
        hay: "xxxxxxabc",
        mode: CaseMode::Smart,
        score: None,
    },
    ScorePin {
        needle: "/",
        hay: "x/.01234",
        mode: CaseMode::Smart,
        score: Some(16),
    },
    ScorePin {
        needle: "/",
        hay: "abcdefg/.",
        mode: CaseMode::Smart,
        score: Some(16),
    },
    ScorePin {
        needle: "b",
        hay: "xbC01234",
        mode: CaseMode::Smart,
        score: Some(16),
    },
    ScorePin {
        needle: "ss",
        hay: "src/lib.rs",
        mode: CaseMode::Smart,
        score: Some(38),
    },
];

#[test]
fn ascii_scoring_matches_exhaustive_and_dp_oracles_across_modes_and_simd_widths() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut ms = Matcher::new(CaseMode::Smart);
        let mut mc = Matcher::new(CaseMode::Sensitive);
        let mut mi = Matcher::new(CaseMode::Insensitive);
        // Small sweep cross-checking ref_dp_ascii against brute_ascii and all matcher lanes.
        let small_alpha = "abAB/_-.: \t01";
        for _ in 0..80u64 {
            let hl = t.pick(16);
            let nl = t.pick(6);
            let mut hb: Vec<u8> = Vec::with_capacity(hl as usize);
            let mut nb: Vec<u8> = Vec::with_capacity(nl as usize);
            for _ in 0..hl {
                hb.push(small_alpha.as_bytes()[t.pick(small_alpha.len() as u64) as usize]);
            }
            for _ in 0..nl {
                nb.push(small_alpha.as_bytes()[t.pick(small_alpha.len() as u64) as usize]);
            }
            if hl <= 10 && nl <= 4 {
                assert!(
                    ref_dp_ascii(&nb, &hb, CaseFold::Sensitive)
                        == brute_ascii(&nb, &hb, CaseFold::Sensitive, 0, 0, 0, 0)
                );
                assert!(
                    ref_dp_ascii(&nb, &hb, CaseFold::Fold)
                        == brute_ascii(&nb, &hb, CaseFold::Fold, 0, 0, 0, 0)
                );
            }
            assert_ascii_parity(&mut ms, &nb, &hb, ParityCheck::Exact);
            assert_ascii_parity(&mut mc, &nb, &hb, ParityCheck::Exact);
            assert_ascii_parity(&mut mi, &nb, &hb, ParityCheck::Exact);
        }
        // Width-boundary sweep covering 1..7, SWAR 8..15, SIMD 16..64, 128-bit 65..128, and wide i16 DP.
        let widths: [u64; 20] = [
            1, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 66, 80, 96, 127, 128, 129, 200,
        ];
        let alphas: [Str; 3] = [
            Str::lit("abcdefABCDEF01/_-. "),
            Str::lit("abAB/"),
            Str::lit("01234567/."),
        ];
        let q_alpha = "abcdABCD01/_-.";
        for trial in 0..120u64 {
            let w = widths[(trial % widths.len() as u64) as usize];
            let alpha = &alphas[t.pick(alphas.len() as u64) as usize];
            let mut hb: Vec<u8> = Vec::with_capacity(w as usize);
            for _ in 0..w {
                hb.push(alpha.as_bytes()[t.pick(alpha.len() as u64) as usize]);
            }
            let nl = 1 + t.pick(w.min(8));
            let mut nb: Vec<u8> = Vec::with_capacity(nl as usize);
            if t.pick(5) != 0 {
                let mut pos = 0u64;
                let hit_tail = t.bool();
                let flip = t.bool();
                for k in 0..nl {
                    let rem = nl - k;
                    let max_step = (w - pos - rem) / rem + 1;
                    let p = if k == nl - 1 && hit_tail {
                        w - 1
                    } else {
                        pos + t.pick(max_step)
                    };
                    let mut ch = hb[p as usize];
                    if flip && is_lower(ch | 32) {
                        ch = ch ^ 32;
                    }
                    nb.push(ch);
                    pos = p + 1;
                }
            } else {
                for _ in 0..nl {
                    nb.push(q_alpha.as_bytes()[t.pick(q_alpha.len() as u64) as usize]);
                }
            }
            assert_ascii_parity(&mut ms, &nb, &hb, ParityCheck::Exact);
            assert_ascii_parity(&mut mc, &nb, &hb, ParityCheck::Exact);
            assert_ascii_parity(&mut mi, &nb, &hb, ParityCheck::Exact);
            // score_ascii_from agrees with ref_dp_ascii at the first matching byte and returns None at non-matching offsets or `w` (later valid starts are supported and pinned below).
            for &cf in ALL_FOLDS.iter() {
                let fold = matches!(cf, CaseFold::Fold);
                let mut first = w;
                for j in 0..w {
                    if bytes_eq(nb[0], hb[j as usize], fold) {
                        first = j;
                        break;
                    }
                }
                if first < w {
                    assert!(ms.score_ascii_from(&nb, &hb, cf, first) == ref_dp_ascii(&nb, &hb, cf));
                    if first > 0 {
                        assert!(matches!(ms.score_ascii_from(&nb, &hb, cf, first - 1), None));
                    }
                } else {
                    assert!(matches!(ms.score_ascii_from(&nb, &hb, cf, 0), None));
                }
                assert!(matches!(ms.score_ascii_from(&nb, &hb, cf, w), None));
            }
            // Single-term rank_lines parity when the query carries no syntax metacharacters.
            let mut q_safe = nb[0] != b'!' && nb[0] != b'^' && nb[0] != b'\'';
            for k in 0..nl {
                let c = nb[k as usize];
                if c == b' ' || c == b'$' || c == b'|' || c == b'\\' || c == b'\'' {
                    q_safe = false;
                }
            }
            if q_safe {
                let qs = rt::text::from_utf8_lossy(&nb);
                let hs = rt::text::from_utf8_lossy(&hb);
                let one: [Str; 1] = [hs.clone()];
                assert_single_rank(&mut ms, &qs, &hs, &one);
                assert_single_rank(&mut mc, &qs, &hs, &one);
                assert_single_rank(&mut mi, &qs, &hs, &one);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn scoring_order_exact_baselines_negative_scores_and_into_from_entry_points_hold() {
    rt::testing::check(|| {
        // Pin i16 DP sentinel bounds against MAX_DP_HAYSTACK and MAX_DP_NEEDLE.
        assert!(MAX_DP_HAYSTACK < 65536);
        let max_score = SCORE_MATCH
            + BONUS_FIRST
            + (MAX_DP_NEEDLE - 1) as i64 * (SCORE_MATCH + BONUS_CONSECUTIVE);
        let min_score = -(PENALTY_GAP_START + PENALTY_GAP_EXT * MAX_DP_HAYSTACK as i64)
            - MAX_DP_NEEDLE as i64 * PENALTY_CASE;
        assert!(max_score <= 32767);
        assert!(min_score >= REACH_CUT_I16 as i64);
        assert!(
            UNREACH_I16 as i64 + (MAX_DP_NEEDLE as i64 - 1) * (SCORE_MATCH + BONUS_CONSECUTIVE)
                < REACH_CUT_I16 as i64
        );
        for r in SCORE_ORDERS.iter() {
            let mut m = Matcher::new(r.mode);
            let a = m.score_only(r.needle.as_bytes(), r.better.as_bytes());
            let b = m.score_only(r.needle.as_bytes(), r.worse.as_bytes());
            assert_score_gt(
                &rt::text(&[&r.needle, &": ", &r.better, &" > ", &r.worse]),
                a,
                b,
            );
        }
        assert_eq!(
            order(
                "abc",
                &[
                    Str::lit("aBc"),
                    Str::lit("a/b/c"),
                    Str::lit("a-b-c"),
                    Str::lit("abc")
                ]
            )[0],
            3
        );
        assert_eq!(
            order(
                "foobar",
                &[
                    Str::lit("f_o_o_b_a_r"),
                    Str::lit("foo_bar_baz"),
                    Str::lit("fooBar"),
                    Str::lit("foobar")
                ]
            )[0],
            3
        );
        assert!(
            order(
                "abc",
                &[
                    Str::lit("aXXXXXXXXbXXXXXXXXc"),
                    Str::lit("xabc"),
                    Str::lit("/abc"),
                    Str::lit("abc")
                ]
            ) == vec![3, 2, 1, 0]
        );
        assert!(matches!(score_of(b"foo", b"FOO"), Some(_)));
        let mut m_ci = Matcher::new(CaseMode::Insensitive);
        assert!(matches!(m_ci.score_only(b"Foo", b"foo"), Some(_)));
        let mut ms = Matcher::new(CaseMode::Smart);
        assert!(
            ms.score_only(b"a", b"xxxxxxxxxxxxxxxxA")
                == ms.score_only_folded(b"a", b"xxxxxxxxxxxxxxxxA", CaseFold::Fold)
        );
        for p in SCORE_PINS.iter() {
            let mut m = Matcher::new(p.mode);
            assert!(
                m.score_only(p.needle.as_bytes(), p.hay.as_bytes()) == p.score,
                "{}",
                rt::text(&[&p.needle, &" in ", &p.hay])
            );
        }
        assert_eq!(
            order("dd", &[Str::lit("index.ts"), Str::lit("code.txt")]).len() as u64,
            0
        );
        // Optimal embeddings (not leftmost) and multi-byte UTF-8 positions.
        assert!(matches!(match_of(b"ab", b"aXbXY/ab"), Some(h) if h.positions == vec![6, 7]));
        assert_match_eq(
            "abc in a_b_c xabc",
            &match_of(b"abc", b"a_b_c xabc"),
            74,
            &[0, 2, 4],
        );
        assert!(
            matches!(match_of(b"fzy", b"src/fuzzy/fuzzy.blood"), Some(h) if h.positions.len() == 3)
        );
        let cafe = "café";
        assert_eq!(cafe.len() as u64, 5);
        assert!(
            matches!(match_of("é".as_bytes(), cafe.as_bytes()), Some(h) if h.positions == vec![3, 4])
        );
        // Smart case on 16..64-byte SIMD haystacks plus Unicode smart case.
        let mixed: [Str; 3] = [
            Str::lit("01234_AbCd_01234"),
            Str::lit("01234_AbCd_012345678901234567890"),
            Str::lit("01234_AbCd_01234567890123456789012345678901234567890123456789012"),
        ];
        for hay in mixed.iter() {
            let ex = ms.score_only(b"AbCd", hay.as_bytes());
            let fo = ms.score_only(b"abcd", hay.as_bytes());
            assert_score_gt(&rt::text(&[&"AbCd > abcd in ", &hay]), ex, fo);
            assert!(matches!(ms.score_only(b"ABCD", hay.as_bytes()), None));
        }
        let upper: [Str; 3] = [
            Str::lit("01234_ABCD_01234"),
            Str::lit("01234_ABCD_012345678901234567890"),
            Str::lit("01234_ABCD_01234567890123456789012345678901234567890123456789012"),
        ];
        for hay in upper.iter() {
            let ex = ms.score_only(b"ABCD", hay.as_bytes());
            let fo = ms.score_only(b"abcd", hay.as_bytes());
            assert_score_gt(&rt::text(&[&"ABCD > abcd in ", &hay]), ex, fo);
        }
        assert!(matches!(
            ms.score_only("ÉAbc".as_bytes(), "0123_ÉAbc_01234".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("ÉAbc".as_bytes(), "0123_éAbc_01234".as_bytes()),
            None
        ));
        assert!(matches!(
            ms.score_only("éabc".as_bytes(), "0123_ÉAbc_01234".as_bytes()),
            Some(_)
        ));
        // Negative scores (including -1) remain distinct from None and rank above deeper negatives.
        let h47 = rt::text(&[&"a", &repeat_str(47, "x", "b")]);
        let h100 = rt::text(&[&"a", &repeat_str(100, "x", "b")]);
        assert!(ms.score_only(b"ab", h47.as_bytes()) == Some(-1));
        assert!(ms.score_only(b"ab", h100.as_bytes()) == Some(-54));
        assert_ascii_parity(&mut ms, b"ab", h47.as_bytes(), ParityCheck::Exact);
        assert_ascii_parity(&mut ms, b"ab", h100.as_bytes(), ParityCheck::Exact);
        let neg_lines: [Str; 3] = [h100, h47, Str::lit("nope")];
        let neg_want: [Ranked; 2] = [
            Ranked {
                index: 1,
                score: -1,
            },
            Ranked {
                index: 0,
                score: -54,
            },
        ];
        assert_ranked_eq(
            "negative scores",
            &ms.rank_lines("ab", &neg_lines, 0, QueryMode::Fuzzy),
            &neg_want,
        );
        // Ordered SIMD windows agree with full scoring across gaps, case, and exact path tails.
        let win_lines: [Str; 14] = [
            Str::lit("x/src/controller"),
            Str::lit("c/controller"),
            Str::lit("co/controller"),
            Str::lit("controller"),
            Str::lit("a/Controller"),
            Str::lit("CCCONtroLler"),
            Str::lit("c-o-n-T-r-o-l-l-e-r"),
            Str::lit("ab/ab"),
            Str::lit("ab/aab"),
            Str::lit("cxxc"),
            Str::lit("a_b"),
            Str::lit("c/cc"),
            Str::lit("src/main"),
            Str::lit("a[Z]"),
        ];
        for line in win_lines.iter() {
            let mut wbuf = bytes_with_tail(b"xx", line.as_bytes(), 0);
            for _ in 0..64u64 {
                rt::push_byte(&mut wbuf, b'c');
            }
            for &q in ["controller", "cc", "ab", "aab", "srcmain", "[z]", "c", "C"].iter() {
                for &fold in ALL_FOLDS.iter() {
                    assert!(
                        ms.score_ascii_window(
                            q.as_bytes(),
                            &wbuf,
                            2,
                            2 + line.len() as u64,
                            fold,
                            MatchGoal::Score
                        ) == ms.score_only_folded(q.as_bytes(), line.as_bytes(), fold)
                    );
                }
            }
        }
        // score_ascii_from checks hay[first], continuation bytes, offsets, and 64-byte boundary.
        let mut mc = Matcher::new(CaseMode::Sensitive);
        assert!(matches!(
            mc.score_ascii_from(b"z", b"abc", CaseFold::Sensitive, 0),
            None
        ));
        assert!(matches!(
            mc.score_ascii_from(b"zb", b"abc", CaseFold::Sensitive, 0),
            None
        ));
        assert!(matches!(
            ms.score_ascii_from(b"Z", b"abc", CaseFold::Fold, 0),
            None
        ));
        assert!(
            ms.score_ascii_from(b"a", b"Abc", CaseFold::Fold, 0) == ms.score_only(b"a", b"Abc")
        );
        assert!(matches!(
            mc.score_ascii_from(b"a", b"Abc", CaseFold::Sensitive, 0),
            None
        ));
        assert!(
            ms.score_ascii_from(b"s", "\u{017f}".as_bytes(), CaseFold::Fold, 0)
                == ms.score_only(b"s", "\u{017f}".as_bytes())
        );
        assert!(matches!(
            ms.score_ascii_from(b"s", "\u{017f}x".as_bytes(), CaseFold::Fold, 1),
            None
        ));
        assert!(matches!(
            ms.score_ascii_from(b"s", "\u{017f}x".as_bytes(), CaseFold::Fold, 2),
            None
        ));
        assert!(matches!(
            ms.score_ascii_from(b"s", "\u{017f}x".as_bytes(), CaseFold::Fold, 3),
            None
        ));
        assert!(matches!(
            mc.score_ascii_from(&[0x82], "\u{20ac}".as_bytes(), CaseFold::Sensitive, 1),
            None
        ));
        assert!(matches!(
            mc.score_ascii_from(&[0xAC], "\u{20ac}".as_bytes(), CaseFold::Sensitive, 2),
            None
        ));
        assert!(matches!(
            mc.score_ascii_from(&[0x80], "\u{1f600}".as_bytes(), CaseFold::Sensitive, 3),
            None
        ));
        assert!(matches!(
            mc.score_ascii_from(&[0xAC], &[0xFF, 0xAC], CaseFold::Sensitive, 1),
            Some(_)
        ));
        assert!(ms.score_ascii_from(b"s", "\u{017f}xxs".as_bytes(), CaseFold::Fold, 4) == Some(16));
        assert!(
            mc.score_ascii_from(b"ab", b"abxxabxxxxxxxxxx", CaseFold::Sensitive, 4) == Some(44)
        );
        assert!(
            mc.score_ascii_from(
                b"ab",
                b"abxxabxxxxxxxxxxxxxxxxxxxxxxxxxx",
                CaseFold::Sensitive,
                4
            ) == Some(44)
        );
        let mut mi = Matcher::new(CaseMode::Insensitive);
        let f62 = repeat_bytes(62, b"x", b"abczzzzz");
        assert!(
            mi.score_ascii_from(b"abc", &f62, CaseFold::Fold, 62)
                == ref_dp_ascii(b"abc", &f62, CaseFold::Fold)
        );
        let f64 = repeat_bytes(64, b"x", b"main");
        assert!(
            mi.score_ascii_from(b"main", &f64, CaseFold::Fold, 64)
                == ref_dp_ascii(b"main", &f64, CaseFold::Fold)
        );
        for &hlen in [96u64, 127, 128].iter() {
            let mut buf = Bytes::with_capacity(hlen as usize);
            for i in 0..hlen {
                let ch: u8 = if i == 0 || i == 62 || i == hlen - 3 {
                    b'a'
                } else if i == 10 || i == hlen - 4 {
                    b'm'
                } else if i == 63 {
                    b'b'
                } else if i == 64 {
                    b'c'
                } else if i == 65 {
                    b'/'
                } else if i == hlen - 2 {
                    b'i'
                } else if i == hlen - 1 {
                    b'n'
                } else if (i & 7) == 0 {
                    b't'
                } else if (i & 7) == 1 {
                    b'e'
                } else if (i & 7) == 2 {
                    b's'
                } else {
                    b'z'
                };
                rt::push_byte(&mut buf, ch);
            }
            let hv = &buf[..];
            assert!(
                mi.score_ascii_from(b"main", hv, CaseFold::Fold, 10)
                    == ref_dp_ascii(b"main", hv, CaseFold::Fold)
            );
            assert!(matches!(
                mi.score_ascii_from(b"main", hv, CaseFold::Fold, hlen - 4),
                Some(_)
            ));
            assert!(matches!(
                mi.score_ascii_from(b"main", hv, CaseFold::Fold, 1),
                None
            ));
        }
        // Full 15-byte needle matching the entire 15-byte SWAR window across all case modes.
        assert_ascii_parity(
            &mut ms,
            b"0123456789abcde",
            b"0123456789abcde",
            ParityCheck::Exact,
        );
        assert_ascii_parity(
            &mut mc,
            b"0123456789abcde",
            b"0123456789abcde",
            ParityCheck::Exact,
        );
        assert_ascii_parity(
            &mut mi,
            b"0123456789abcde",
            b"0123456789abcde",
            ParityCheck::Exact,
        );
        // match_indices_folded_into appends without clearing, clears m.found on n=0, and leaves misses untouched.
        let mut out: Vec<u64> = Vec::new();
        assert!(matches!(
            ms.match_indices_folded_into(b"abc", b"a_b_c", CaseFold::Fold, &mut out),
            Some(_)
        ));
        assert!(out == vec![0, 2, 4]);
        out.clear();
        out.push(999);
        assert!(
            ms.match_indices_folded_into(b"", b"anything", CaseFold::Fold, &mut out) == Some(0)
        );
        assert!(out == vec![999]);
        assert_eq!(ms.found.len() as u64, 0);
        for &pad in [0u64, 18, 36, 70].iter() {
            let h1 = if pad == 0 {
                Str::lit("xx/a_a")
            } else {
                repeat_str(pad, "x", "/a_a")
            };
            let want_p: u64 = if pad == 0 { 3 } else { pad + 1 };
            out.clear();
            out.push(777);
            assert!(
                ms.match_indices_folded_into(b"a", h1.as_bytes(), CaseFold::Fold, &mut out)
                    == Some(26)
            );
            assert!(out == vec![777, want_p]);
        }
        for &pad in [16u64, 36, 68].iter() {
            let h3 = repeat_str(pad, "x", "a_b_c");
            out.clear();
            out.push(555);
            assert!(
                ms.match_indices_folded_into(b"abc", h3.as_bytes(), CaseFold::Fold, &mut out)
                    == ms.score_only_folded(b"abc", h3.as_bytes(), CaseFold::Fold)
            );
            assert!(out == vec![555, pad, pad + 2, pad + 4]);
        }
        out.clear();
        out.push(444);
        assert!(matches!(
            ms.match_indices_folded_into(
                b"zzz",
                repeat_str(36, "x", "a_b_c").as_bytes(),
                CaseFold::Fold,
                &mut out
            ),
            None
        ));
        assert!(matches!(
            ms.match_indices_folded_into(
                b"zzz",
                repeat_str(68, "x", "a_b_c").as_bytes(),
                CaseFold::Fold,
                &mut out
            ),
            None
        ));
        assert!(out == vec![444]);
        // 16..=128-byte trace path reuse with base0 >= BONUS_PATH matches fresh Matcher.
        let trace_hays: [Str; 8] = [
            Str::lit("main_0123456789a"),
            Str::lit("src/main/lib.blood"),
            Str::lit("///ab_01234567890123"),
            Str::lit("a/xyz_0123456789abcdef0123456789"),
            Str::lit("0123456789abcdef/parser/check_0123456789abcdef0123456789abcdef01"),
            Str::lit("0123456789abcdef0123456789abcdef/parser/check_0123456789abcdef012"),
            Str::lit(
                "a_b_c_d_0123456789abcdef0123456789abcdef0123456789abcdef/main.rs/0123456789abcdef",
            ),
            Str::lit(
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/parser/main.rs/0123456789abcdef0123456789abcdef0123456789abcdef",
            ),
        ];
        for hy in trace_hays.iter() {
            assert!(hy.len() >= 16);
            assert!(hy.len() <= 128);
            for &nd in ["main", "ab", "/a", "parser", "chk", "abc", "zzz_no_match"].iter() {
                assert_ascii_parity(&mut ms, nd.as_bytes(), hy.as_bytes(), ParityCheck::Exact);
                let mut fresh = Matcher::new(CaseMode::Smart);
                assert!(
                    ms.score_only(b"parser", hy.as_bytes())
                        == fresh.score_only(b"parser", hy.as_bytes())
                );
                assert!(match_eq(
                    &ms.match_indices(nd.as_bytes(), hy.as_bytes()),
                    &fresh.match_indices(nd.as_bytes(), hy.as_bytes())
                ));
            }
        }
        // 128-byte boundary and score_pair crossing byte 64.
        let p64 = bytes_with_tail(&repeat_bytes(62, b"x", b"ab"), b"", 64);
        let pbuf = bytes_with_tail(b"a", &p64, 0);
        assert_ascii_parity(&mut mi, b"ab", &pbuf, ParityCheck::Exact);
        assert_ascii_parity(&mut mc, b"ab", &pbuf, ParityCheck::Exact);
        assert_ascii_parity(&mut mi, b"b", &pbuf, ParityCheck::Exact);
        assert_ascii_parity(
            &mut mi,
            b"ab",
            &bytes_with_tail(&repeat_bytes(64, b"x", b"///ab"), b"", 59),
            ParityCheck::Exact,
        );
        assert_ascii_parity(
            &mut mi,
            b"main",
            &repeat_bytes(124, b"x", b"main"),
            ParityCheck::Exact,
        );
        Ok(())
    });
}

// ── 2. Unicode scoring, folding, malformed UTF-8, and s/k guards ─────────────────────────────────
#[test]
fn unicode_scoring_case_folding_and_malformed_utf_8_match_the_scalar_oracle_on_seeded_inputs() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut ms = Matcher::new(CaseMode::Smart);
        let mut mc = Matcher::new(CaseMode::Sensitive);
        let mut mi = Matcher::new(CaseMode::Insensitive);
        let syms: [Sym<'_>; 26] = [
            Sym {
                bytes: b"a",
                role: SymRole::FoldA,
            },
            Sym {
                bytes: b"A",
                role: SymRole::FoldA,
            },
            Sym {
                bytes: b"s",
                role: SymRole::FoldS,
            },
            Sym {
                bytes: b"S",
                role: SymRole::FoldS,
            },
            Sym {
                bytes: b"k",
                role: SymRole::FoldK,
            },
            Sym {
                bytes: b"K",
                role: SymRole::FoldK,
            },
            Sym {
                bytes: b"/",
                role: SymRole::Plain,
            },
            Sym {
                bytes: b"_",
                role: SymRole::Plain,
            },
            Sym {
                bytes: b"-",
                role: SymRole::Plain,
            },
            Sym {
                bytes: b" ",
                role: SymRole::Plain,
            },
            Sym {
                bytes: "é".as_bytes(),
                role: SymRole::FoldE,
            },
            Sym {
                bytes: "É".as_bytes(),
                role: SymRole::FoldE,
            },
            Sym {
                bytes: "ß".as_bytes(),
                role: SymRole::FoldSharpS,
            },
            Sym {
                bytes: "ẞ".as_bytes(),
                role: SymRole::FoldSharpS,
            },
            Sym {
                bytes: "\u{017f}".as_bytes(),
                role: SymRole::FoldS,
            },
            Sym {
                bytes: "\u{212a}".as_bytes(),
                role: SymRole::FoldK,
            },
            Sym {
                bytes: "α".as_bytes(),
                role: SymRole::FoldAlpha,
            },
            Sym {
                bytes: "Α".as_bytes(),
                role: SymRole::FoldAlpha,
            },
            Sym {
                bytes: "\u{0130}".as_bytes(),
                role: SymRole::Plain,
            },
            Sym {
                bytes: "\u{0131}".as_bytes(),
                role: SymRole::Plain,
            },
            Sym {
                bytes: "\u{03D2}".as_bytes(),
                role: SymRole::Plain,
            },
            Sym {
                bytes: "日".as_bytes(),
                role: SymRole::Plain,
            },
            Sym {
                bytes: "🦀".as_bytes(),
                role: SymRole::Plain,
            },
            Sym {
                bytes: b"\x80",
                role: SymRole::Invalid,
            },
            Sym {
                bytes: b"\xc3",
                role: SymRole::Invalid,
            },
            Sym {
                bytes: b"\xff",
                role: SymRole::Invalid,
            },
        ];
        for _ in 0..120u64 {
            let mut h_idx: [u64; 12] = [0u64; 12];
            let mut hb: Vec<u8> = Vec::with_capacity(48);
            let mut nb: Vec<u8> = Vec::with_capacity(16);
            let hl = 1 + t.pick(12);
            for j in 0..hl {
                let si = t.pick(syms.len() as u64);
                h_idx[j as usize] = si;
                for &b in syms[si as usize].bytes.iter() {
                    hb.push(b);
                }
            }
            let mut nl_units = 0u64;
            if t.pick(5) != 0 && hl >= 2 {
                nl_units = 2 + t.pick(hl.min(4) - 1);
                let mut pos = 0u64;
                for k in 0..nl_units {
                    let rem = nl_units - k;
                    let p = pos + t.pick((hl - pos - rem) / rem + 1);
                    push_fold_partner(&mut t, &syms, syms[h_idx[p as usize] as usize], &mut nb);
                    pos = p + 1;
                }
            } else {
                nl_units = t.pick(5);
                for _ in 0..nl_units {
                    for &b in syms[t.pick(syms.len() as u64) as usize].bytes.iter() {
                        nb.push(b);
                    }
                }
            }
            let brute = hl <= 8 && nl_units <= 3;
            assert_unicode_parity(
                &mut mi,
                &nb,
                &hb,
                if brute {
                    BruteCheck::WithBrute
                } else {
                    BruteCheck::OracleOnly
                },
            );
            assert_unicode_parity(
                &mut ms,
                &nb,
                &hb,
                if brute {
                    BruteCheck::WithBrute
                } else {
                    BruteCheck::OracleOnly
                },
            );
            assert_unicode_parity(
                &mut mc,
                &nb,
                &hb,
                if brute {
                    BruteCheck::WithBrute
                } else {
                    BruteCheck::OracleOnly
                },
            );
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn unicode_scoring_pins_multi_script_cross_width_reverse_fold_and_malformed_utf_8_cases() {
    rt::testing::check(|| {
        let mut ms = Matcher::new(CaseMode::Smart);
        let mut mc = Matcher::new(CaseMode::Sensitive);
        let mut mi = Matcher::new(CaseMode::Insensitive);
        // Pinned multi-script, cross-width, reverse-fold, and mixed-case pairs.
        let pairs: [(Str, Str); 18] = [
            (Str::lit("éa"), Str::lit("É日A")),
            (Str::lit("éa"), Str::lit("É日éa")),
            (Str::lit("ÉA"), Str::lit("É日A")),
            (Str::lit("Éa"), Str::lit("é日A")),
            (Str::lit("ßx"), Str::lit("ẞ日X")),
            (Str::lit("ßx"), Str::lit("ẞx/ßx")),
            (Str::lit("ẞX"), Str::lit("ẞ日X")),
            (Str::lit("ẞx"), Str::lit("ßx/ẞx")),
            (Str::lit("αβ"), Str::lit("Α🦀Β/αβ")),
            (Str::lit("ΑΒ"), Str::lit("Α🦀Β/αβ")),
            (Str::lit("sk"), Str::lit("ſk/sK/SK")),
            (Str::lit("ſK"), Str::lit("sk/ſk/ſK")),
            (Str::lit("Ks"), Str::lit("kſ/KS")),
            (Str::lit("ab"), Str::lit("aééb/ab")),
            (Str::lit("café"), Str::lit("x日CAFÉy")),
            (Str::lit("CAFÉ"), Str::lit("x日CAFÉy")),
            (Str::lit("прв"), Str::lit("ПРИВЕТ/прв")),
            (Str::lit("éa"), Str::lit("cafÉ日a")),
        ];
        for c in pairs.iter() {
            assert_unicode_parity(
                &mut mi,
                c.0.as_bytes(),
                c.1.as_bytes(),
                BruteCheck::WithBrute,
            );
            assert_unicode_parity(
                &mut ms,
                c.0.as_bytes(),
                c.1.as_bytes(),
                BruteCheck::WithBrute,
            );
            assert_unicode_parity(
                &mut mc,
                c.0.as_bytes(),
                c.1.as_bytes(),
                BruteCheck::WithBrute,
            );
        }
        assert_match_eq(
            "éa in É日A",
            &mi.match_indices("éa".as_bytes(), "É日A".as_bytes()),
            69,
            &[0, 1, 5],
        );
        assert_match_eq(
            "ßx in ẞ日X",
            &mi.match_indices("ßx".as_bytes(), "ẞ日X".as_bytes()),
            69,
            &[0, 1, 2, 6],
        );
        // Independent 3- and 4-byte UTF-8 score pins (not derived through production unit_base_score).
        for &mode in ALL_MODES.iter() {
            let mut mm = Matcher::new(mode);
            assert!(mm.score_only("あ".as_bytes(), "日本語/あいう".as_bytes()) == Some(82));
            assert_match_eq(
                "あ in 日本語/あいう",
                &mm.match_indices("あ".as_bytes(), "日本語/あいう".as_bytes()),
                82,
                &[10, 11, 12],
            );
            assert!(mm.score_only("🦀".as_bytes(), "rust🦀/🦀".as_bytes()) == Some(110));
            assert_match_eq(
                "🦀 in rust🦀/🦀",
                &mm.match_indices("🦀".as_bytes(), "rust🦀/🦀".as_bytes()),
                110,
                &[9, 10, 11, 12],
            );
        }
        // Smart-case folding across scripts, uppercase-only U+03D2, and exact-case preference.
        assert!(matches!(
            ms.score_only("café".as_bytes(), "CAFÉ".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            mc.score_only("café".as_bytes(), "CAFÉ".as_bytes()),
            None
        ));
        assert!(matches!(
            ms.score_only("über".as_bytes(), "ÜBER".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("привет".as_bytes(), "ПРИВЕТ".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("αβγ".as_bytes(), "ΑΒΓ".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("cafÉ".as_bytes(), "café".as_bytes()),
            None
        ));
        assert!(matches!(
            ms.score_only("cafÉ".as_bytes(), "cafÉ".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            mi.score_only("cafÉ".as_bytes(), "café".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("Привет".as_bytes(), "привет".as_bytes()),
            None
        ));
        assert!(matches!(
            ms.score_only("Привет".as_bytes(), "Привет".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("\u{03D2}a".as_bytes(), "\u{03D2}a".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("\u{03D2}a".as_bytes(), "\u{03D2}A".as_bytes()),
            None
        ));
        assert!(matches!(
            ms.score_only("ß".as_bytes(), "ẞ".as_bytes()),
            Some(_)
        ));
        assert!(
            order(
                "café",
                &[Str::lit("CAFÉ"), Str::lit("Café"), Str::lit("café")]
            ) == vec![2, 1, 0]
        );
        assert!(
            order(
                "'café",
                &[Str::lit("CAFÉ"), Str::lit("Café"), Str::lit("café")]
            ) == vec![2, 1, 0]
        );
        assert!(
            order("'foo", &[Str::lit("FOO"), Str::lit("Foo"), Str::lit("foo")]) == vec![2, 1, 0]
        );
        assert!(
            order(
                "^foo",
                &[Str::lit("FOObar"), Str::lit("Foobar"), Str::lit("foobar")]
            ) == vec![2, 1, 0]
        );
        // Width-changing folds (U+212A <-> k, U+017F <-> s) and lazy ASCII check on 32-byte haystacks.
        let Some(kh) = ms.match_indices(b"k", "10\u{212a}!".as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        assert!(kh.positions == vec![2, 3, 4]);
        assert!(ms.score_only(b"k", "10\u{212a}!".as_bytes()) == Some(kh.score));
        assert!(matches!(
            mi.score_only("\u{212a}elvin".as_bytes(), b"kelvin"),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only(b"small", "\u{017f}mall".as_bytes()),
            Some(_)
        ));
        let u32 = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\u{212a}";
        assert!(matches!(ms.score_only(b"k", u32.as_bytes()), Some(_)));
        assert!(matches!(ms.score_only(b"xk", u32.as_bytes()), Some(_)));
        assert!(matches!(ms.score_only(b"zk", u32.as_bytes()), None));
        let a32k = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxk";
        assert!(matches!(
            ms.score_only("\u{212a}".as_bytes(), a32k.as_bytes()),
            None
        ));
        assert!(matches!(
            mi.score_only("\u{212a}".as_bytes(), a32k.as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            mi.score_only("z\u{212a}".as_bytes(), a32k.as_bytes()),
            None
        ));
        let a32s = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxs";
        assert!(matches!(
            ms.score_only("\u{017f}".as_bytes(), a32s.as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            ms.score_only("z\u{017f}".as_bytes(), a32s.as_bytes()),
            None
        ));
        assert!(
            ms.score_only_folded(b"s", "\u{017f}".as_bytes(), CaseFold::Fold)
                == ms.score_only(b"s", "\u{017f}".as_bytes())
        );
        assert!(
            ms.score_only_folded(b"k", "\u{212a}".as_bytes(), CaseFold::Fold)
                == ms.score_only(b"k", "\u{212a}".as_bytes())
        );
        assert!(
            ms.score_only_folded("é".as_bytes(), "É".as_bytes(), CaseFold::Fold)
                == ms.score_only("é".as_bytes(), "É".as_bytes())
        );
        let mut k_pos: Vec<u64> = Vec::new();
        assert!(matches!(
            ms.match_indices_folded_into(
                b"k",
                "10\u{212a}!".as_bytes(),
                CaseFold::Fold,
                &mut k_pos
            ),
            Some(_)
        ));
        assert!(k_pos == vec![2, 3, 4]);
        // Cross-scalar isolation and Unicode camelCase bonus after non-ASCII lowercase.
        assert!(matches!(
            ms.score_only("é".as_bytes(), "à©".as_bytes()),
            None
        ));
        assert!(matches!(
            mc.score_only("é".as_bytes(), "à©".as_bytes()),
            None
        ));
        assert!(matches!(
            ms.score_only("é".as_bytes(), "à\u{0129}".as_bytes()),
            None
        ));
        assert!(matches!(
            mc.score_only("é".as_bytes(), "à\u{0129}".as_bytes()),
            None
        ));
        assert!(ms.score_only(b"B", "ßB".as_bytes()) == Some(25));
        assert!(ms.score_only(b"B", "éB".as_bytes()) == Some(25));
        assert!(ms.score_only(b"B", b"1B") == Some(16));
        assert_match_eq(
            "B in éB",
            &ms.match_indices(b"B", "éB".as_bytes()),
            25,
            &[2],
        );
        assert!(mi.score_only(b"b", "éB".as_bytes()) == Some(24));
        assert_match_eq(
            "B in 1B_xéB",
            &ms.match_indices(b"B", "1B_xéB".as_bytes()),
            25,
            &[6],
        );
        let Some(a) = ms.score_only(b"Bar", "éBar".as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        let Some(b) = ms.score_only(b"Bar", b"1Bar") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(a, b + 9);
        let Some(dc) = ms.score_only(b"aB", "a_xéB".as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        let Some(du) = ms.score_only(b"aB", "a_xÉB".as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        let Some(dd) = ms.score_only(b"aB", b"a_x1B") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(dc, du + 9);
        assert!(dc > dd);
        assert!(ms.score_only(b"B", "ÉB".as_bytes()) == Some(16));
        assert!(ms.score_only(b"b", "éb".as_bytes()) == Some(16));
        // Invalid UTF-8 and NUL bytes never panic, never bit-5 fold, and obey decoded-unit boundaries.
        let raw_hay: [u8; 11] = [
            0x00, 0xff, 0x80, 0xc0, 0xaf, 0x2f, b'a', b'B', 0xe0, 0xf0, 0xfe,
        ];
        let rn1: [u8; 4] = [0xff, b'a', b'b', 0xfe];
        let rn2: [u8; 1] = [0xdf];
        let rn3: [u8; 3] = [0x00, 0x80, 0xf0];
        assert_unicode_parity(&mut ms, &rn1, &raw_hay, BruteCheck::WithBrute);
        assert_unicode_parity(&mut mi, &rn1, &raw_hay, BruteCheck::WithBrute);
        assert_unicode_parity(&mut ms, &rn3, &raw_hay, BruteCheck::WithBrute);
        assert!(matches!(ms.score_only(&rn2, &raw_hay), None));
        assert!(matches!(mi.score_only(&rn2, &raw_hay), None));
        assert!(matches!(exact_offset(&rn2, &raw_hay, CaseFold::Fold), None));
        assert!(exact_offset(&[0x2f, b'A', b'b'], &raw_hay, CaseFold::Fold) == Some(5));
        assert!(matches!(mc.score_only(b"\xa9", "é".as_bytes()), None));
        assert!(matches!(mi.score_only(b"\xa9", "é".as_bytes()), None));
        assert!(matches!(mc.score_only(b"\xc3", "é".as_bytes()), None));
        assert!(matches!(mi.score_only(b"\xc3", "é".as_bytes()), None));
        assert!(mc.score_only(b"\xa9", b"a\xa9b") == Some(16));
        assert!(mi.score_only(b"\xa9", b"a\xa9b") == Some(16));
        assert!(mc.score_only(b"\xc3", b"a\xc3b") == Some(16));
        assert!(mi.score_only(b"\xc3", b"a\xc3b") == Some(16));
        // 8..15 B SWAR check_sk bailout and s/k lead-byte bypass against forced Unicode DP.
        let sk_short: [Str; 6] = [
            Str::lit("\u{017f}abcdef"),
            Str::lit("abc\u{212a}de"),
            Str::lit("te\u{017f}t_1234"),
            Str::lit("10\u{212a}_01234"),
            Str::lit("0123456789\u{017f}ab"),
            Str::lit("012345\u{212a}789012"),
        ];
        for hy in sk_short.iter() {
            assert!(hy.len() >= 8);
            assert!(hy.len() <= 15);
            for &nd in ["s", "k", "S", "K", "sk", "test", "as", "ak", "0k"].iter() {
                assert_unicode_parity(
                    &mut mi,
                    nd.as_bytes(),
                    hy.as_bytes(),
                    BruteCheck::OracleOnly,
                );
                assert_unicode_parity(
                    &mut mc,
                    nd.as_bytes(),
                    hy.as_bytes(),
                    BruteCheck::OracleOnly,
                );
            }
        }
        assert!(matches!(
            mi.score_only(b"s", "\u{017f}abcdef".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            mc.score_only(b"s", "\u{017f}abcdef".as_bytes()),
            None
        ));
        assert!(matches!(
            mi.score_only(b"k", "abc\u{212a}de".as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            mc.score_only(b"k", "abc\u{212a}de".as_bytes()),
            None
        ));
        let sk_hays: [&[u8]; 7] = [
            &b"caf\xc3\xa9/test_kit"[..],
            &b"caf\xc3\xa9B/test_kit"[..],
            &b"\xc4\xb0/\xc4\xb1/test"[..],
            &b"\xe6\x97\xa5\xe6\x9c\xac\xe8\xaa\x9e/skip"[..],
            &b"te\xc5\xbft/\xe2\x84\xaait"[..],
            &b"bad\xc5 test"[..],
            &b"bad\xe2 kit"[..],
        ];
        for &base in sk_hays.iter() {
            let long70 = bytes_with_tail(base, b"", 64);
            let fk = bytes_with_tail(base, b"\xe2\x84\xaa", 0);
            let fs = bytes_with_tail(base, b"\xc5\xbf", 0);
            let fk70 = bytes_with_tail(&long70, b"\xe2\x84\xaa", 0);
            let fs70 = bytes_with_tail(&long70, b"\xc5\xbf", 0);
            assert!(
                mi.score_only_folded(b"test", base, CaseFold::Fold)
                    == mi.score_only_folded(b"test", &fk, CaseFold::Fold)
            );
            assert!(
                mi.score_only_folded(b"s", base, CaseFold::Fold)
                    == mi.score_only_folded(b"s", &fk, CaseFold::Fold)
            );
            assert!(
                mi.score_only_folded(b"kit", base, CaseFold::Fold)
                    == mi.score_only_folded(b"kit", &fs, CaseFold::Fold)
            );
            assert!(
                mi.score_only_folded(b"k", base, CaseFold::Fold)
                    == mi.score_only_folded(b"k", &fs, CaseFold::Fold)
            );
            assert!(
                mi.score_only_folded(b"test", &long70, CaseFold::Fold)
                    == mi.score_only_folded(b"test", &fk70, CaseFold::Fold)
            );
            assert!(
                mi.score_only_folded(b"kit", &long70, CaseFold::Fold)
                    == mi.score_only_folded(b"kit", &fs70, CaseFold::Fold)
            );
            assert!(
                mi.score_ascii_window(
                    b"test",
                    &long70,
                    0,
                    base.len() as u64,
                    CaseFold::Fold,
                    MatchGoal::Score
                ) == mi.score_only_folded(b"test", &fk, CaseFold::Fold)
            );
            let mut idx: Vec<u64> = Vec::new();
            assert!(
                mi.match_indices_folded_into(b"test", &long70, CaseFold::Fold, &mut idx)
                    == mi.score_only_folded(b"test", &fk70, CaseFold::Fold)
            );
        }
        assert!(matches!(
            mi.score_only_folded(b"sk", b"te\xc5\xbft/\xe2\x84\xaait", CaseFold::Fold),
            Some(_)
        ));
        // Direct helper predicates.
        assert!(rt::bytes::is_ascii(b"abc123"));
        assert!(!rt::bytes::is_ascii("abé".as_bytes()));
        assert!(has_ascii_sk(b"aKb"));
        assert!(has_ascii_sk(b"xs"));
        assert!(!has_ascii_sk(b"xyz"));
        assert!(requires_non_ascii("é".as_bytes(), CaseFold::Fold));
        assert!(!requires_non_ascii(b"k", CaseFold::Fold));
        assert!(!requires_non_ascii(b"abc", CaseFold::Sensitive));
        assert!(is_subseq(b"ab", b"xAyB", CaseFold::Fold));
        assert!(!is_subseq(b"ab", b"xAyB", CaseFold::Sensitive));
        let sk_long_s = repeat_bytes(70, b"a", b"\xc5\xbf");
        let sk_long_k = repeat_bytes(70, b"a", b"\xe2\x84\xaa");
        assert!(is_subseq(b"s", b"x\xc5\xbf", CaseFold::Fold));
        assert!(!is_subseq(b"s", b"x\xc5\xbf", CaseFold::Sensitive));
        assert!(is_subseq(b"k", b"x\xe2\x84\xaa", CaseFold::Fold));
        assert!(!is_subseq(b"k", b"x\xe2\x84\xaa", CaseFold::Sensitive));
        assert!(is_subseq(b"s", &sk_long_s, CaseFold::Fold));
        assert!(!is_subseq(b"s", &sk_long_s, CaseFold::Sensitive));
        assert!(is_subseq(b"k", &sk_long_k, CaseFold::Fold));
        assert!(!is_subseq(b"k", &sk_long_k, CaseFold::Sensitive));
        Ok(())
    });
}

// ── 3. Warm reuse, needle cache, DP caps, greedy fallback, scratch bounds, and zero-alloc ────────
#[test]
fn warm_matcher_reuse_needle_cache_dp_caps_greedy_fallback_and_scratch_stay_bounded() {
    rt::testing::check(|| {
        let mut big: Vec<u8> = vec![b'x'; 5000];
        big[10] = b'a';
        big[4990] = b'b';
        let mut med: Vec<u8> = vec![b'z'; 600];
        med[120] = b'a';
        med[121] = b'b';
        let mut warm = Matcher::new(CaseMode::Smart);
        let _ = warm.score_only(b"ab", &med);
        assert_ascii_parity(&mut warm, b"ab", &med, ParityCheck::Exact);
        assert_ascii_parity(&mut warm, b"ab", b"ab", ParityCheck::Exact);
        assert_ascii_parity(&mut warm, b"zz", b"ab", ParityCheck::Exact);
        assert_ascii_parity(&mut warm, b"", b"ab", ParityCheck::Exact);
        assert_ascii_parity(&mut warm, b"", b"", ParityCheck::Exact);
        assert_ascii_parity(&mut warm, b"a", b"", ParityCheck::Exact);
        assert_ascii_parity(&mut warm, b"ab", &big, ParityCheck::Internal);
        assert_ascii_parity(&mut warm, b"ab", b"x/aB", ParityCheck::Exact);
        let mut m_sm = Matcher::new(CaseMode::Smart);
        assert!(match_eq(
            &warm.match_indices(b"ab", b"x/aB"),
            &m_sm.match_indices(b"ab", b"x/aB")
        ));
        // Needle cache 17..32 bytes, smart-case fold cache invalidation, and requires_non_ascii fast reject.
        let mut mf = Matcher::new(CaseMode::Insensitive);
        let mut mc = Matcher::new(CaseMode::Sensitive);
        let nc_needles: [Str; 7] = [
            Str::lit("ab"),
            Str::lit("Ab"),
            Str::lit("test"),
            Str::lit("0123456789abcdefg"),
            Str::lit("0123456789abcdef0123456789abcdef"),
            Str::lit("café"),
            Str::lit("CAFÉ"),
        ];
        let nc_hays: [Str; 5] = [
            Str::lit("xx_AB_yy_0123456789abcdef0123456789abcdef_end"),
            Str::lit("xx_ab_yy_0123456789abcdefg"),
            Str::lit("0123456789abcdef"),
            Str::lit("pure_ascii_haystack_for_unicode_reject_check"),
            Str::lit("prefix/CAFÉ/suffix_0123456789"),
        ];
        for nd in nc_needles.iter() {
            for hy in nc_hays.iter() {
                let _ = warm.score_only_folded(nd.as_bytes(), hy.as_bytes(), CaseFold::Sensitive);
                let mut m_ws = Matcher::new(CaseMode::Smart);
                let want_s = m_ws.score_only(nd.as_bytes(), hy.as_bytes());
                assert!(warm.score_only(nd.as_bytes(), hy.as_bytes()) == want_s);
                let _ = warm.score_only_folded(nd.as_bytes(), hy.as_bytes(), CaseFold::Fold);
                assert!(warm.score_only(nd.as_bytes(), hy.as_bytes()) == want_s);
                let mut m_wi = Matcher::new(CaseMode::Insensitive);
                assert!(
                    mf.score_only(nd.as_bytes(), hy.as_bytes())
                        == m_wi.score_only(nd.as_bytes(), hy.as_bytes())
                );
                let mut m_wc = Matcher::new(CaseMode::Sensitive);
                assert!(
                    mc.score_only(nd.as_bytes(), hy.as_bytes())
                        == m_wc.score_only(nd.as_bytes(), hy.as_bytes())
                );
            }
        }
        assert!(matches!(
            mf.score_only("a\u{212a}".as_bytes(), b"xx_ak_yy_0123456789abcdef"),
            Some(_)
        ));
        assert!(matches!(
            warm.score_only("a\u{212a}".as_bytes(), b"xx_ak_yy_0123456789abcdef"),
            None
        ));
        assert!(matches!(
            warm.score_only("a\u{017f}".as_bytes(), b"xx_as_yy_0123456789abcdef"),
            Some(_)
        ));
        // Past MAX_DP_NEEDLE and 10 KB fallback (hit and miss).
        let h10k: Vec<u8> = vec![b'a'; 10240];
        let n500: Vec<u8> = vec![b'a'; 500];
        let Some(s500) = mc.score_only(&n500, &h10k) else {
            assert!(false);
            return Ok(());
        };
        let Some(m500) = mc.match_indices(&n500, &h10k) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(m500.score, s500);
        assert_eq!(m500.positions.len() as u64, 500);
        assert!(matches!(
            mc.score_only(
                b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaz",
                &h10k
            ),
            None
        ));
        let n256: Vec<u8> = vec![b'a'; 256];
        let n257: Vec<u8> = vec![b'a'; 257];
        let mut h260: Vec<u8> = vec![b'a'; 260];
        h260[100] = b'b';
        assert_ascii_parity(&mut mc, &n256, &h260, ParityCheck::Exact);
        assert_ascii_parity(&mut mc, &n257, &h260, ParityCheck::Internal);
        // DP vs two-start greedy boundary at w=4096 vs w=4097 diverges on middle `/abc`.
        let h4096 = cap_window_4k(4096);
        let h4097 = cap_window_4k(4097);
        assert_ascii_parity(&mut mc, b"abc", &h4096, ParityCheck::Internal);
        assert_ascii_parity(&mut mc, b"abc", &h4097, ParityCheck::Internal);
        let Some(dh) = mc.match_indices(b"abc", &h4096) else {
            assert!(false);
            return Ok(());
        };
        let Some(gh) = mc.match_indices(b"abc", &h4097) else {
            assert!(false);
            return Ok(());
        };
        assert!(dh.positions == vec![2001, 2002, 2003]);
        assert!(dh.score > gh.score);
        // Long lines (> 4096 B): tight window stays exact DP; wide window picks early exact hit.
        let mut tight = repeat_bytes(5000, b"z", b"aXbXY/ab");
        for _ in 0..5000u64 {
            rt::push_byte(&mut tight, b'z');
        }
        let Some(th) = warm.match_indices(b"ab", &tight) else {
            assert!(false);
            return Ok(());
        };
        assert!(th.positions == vec![5006, 5007]);
        assert!(warm.score_only(b"ab", &tight) == Some(th.score));
        let mut wide = Bytes::with_capacity(16_000);
        rt::push_bytes(&mut wide, "needle".as_bytes());
        for _ in 0..8000u64 {
            rt::push_byte(&mut wide, b'x');
        }
        for &ch in b"needle".iter() {
            rt::push_byte(&mut wide, ch);
            for _ in 0..200u64 {
                rt::push_byte(&mut wide, b'x');
            }
        }
        let Some(wh) = warm.match_indices(b"needle", &wide) else {
            assert!(false);
            return Ok(());
        };
        assert!(wh.positions == vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(wh.score, 172);
        assert!(warm.score_only(b"needle", &wide) == Some(172));
        let over_ab = rt::text(&[
            &"a",
            &repeat_str(5000, "x", "/ab"),
            &repeat_str(5000, "x", "ab"),
        ]);
        let Some(bs) = warm.score_only(b"ab", over_ab.as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        let Some(bm) = warm.match_indices(b"ab", over_ab.as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(bs, bm.score);
        // Wide-window dp_score and sparse dp_positions tail parity.
        let w_hays: [Str; 3] = [
            rt::text(&[
                &repeat_str(120, "x", "m"),
                &repeat_str(120, "y", "a"),
                &repeat_str(120, "z", "in"),
            ]),
            rt::text(&[&repeat_str(80, "a", "b"), &repeat_str(80, "a", "A")]),
            rt::text(&[&repeat_str(70, "a", "x"), &"/", &repeat_str(70, "a", "b")]),
        ];
        for hy in w_hays.iter() {
            for &nd in ["main", "aaab", "axab", "AaaB", "xxb"].iter() {
                assert_ascii_parity(&mut mf, nd.as_bytes(), hy.as_bytes(), ParityCheck::Exact);
            }
        }
        // Unicode scratch stays bounded on huge irrelevant tails, over-cap windows, and over-cap needles.
        let mut tail_b = Bytes::with_capacity(20_000);
        rt::push_bytes(&mut tail_b, "éa".as_bytes());
        for _ in 0..16_000u64 {
            rt::push_byte(&mut tail_b, b'z');
        }
        let mut mu = Matcher::new(CaseMode::Insensitive);
        assert!(matches!(mu.score_only("éa".as_bytes(), &tail_b), Some(_)));
        assert_eq!(mu.u_hf.len() as u64, 2);
        assert_eq!(mu.u_hr.len() as u64, 2);
        rt::push_byte(&mut tail_b, b'a');
        let mut mu2 = Matcher::new(CaseMode::Insensitive);
        assert!(matches!(mu2.score_only("éa".as_bytes(), &tail_b), Some(_)));
        assert_eq!(mu2.u_hf.len() as u64, 0);
        assert_eq!(mu2.u_hr.len() as u64, 0);
        let n1000 = repeat_str(1000, "é", "");
        let h1000 = rt::text(&[&"É ", &repeat_str(999, "É", "")]);
        let mut mu3 = Matcher::new(CaseMode::Insensitive);
        let Some(us) = mu3.score_only(n1000.as_bytes(), h1000.as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        assert!((mu3.u_nr.len() as u64) <= MAX_DP_NEEDLE);
        assert!((mu3.u_nf.len() as u64) <= MAX_DP_NEEDLE);
        assert!((mu3.u_nw.len() as u64) <= MAX_DP_NEEDLE);
        assert_eq!(mu3.u_hr.len() as u64, 0);
        assert_eq!(mu3.row_a.len() as u64, 0);
        assert_eq!(mu3.row_b.len() as u64, 0);
        let Some(ur) = mu3.match_indices(n1000.as_bytes(), h1000.as_bytes()) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(ur.score, us);
        assert_eq!(ur.positions.len() as u64, 2000);
        assert!((mu3.u_nr.len() as u64) <= MAX_DP_NEEDLE);
        assert!((mu3.u_nf.len() as u64) <= MAX_DP_NEEDLE);
        assert!((mu3.u_nw.len() as u64) <= MAX_DP_NEEDLE);
        // score_unicode_greedy with trace covers both early and late winners (w > 4096).
        let mut mg_s = Matcher::new(CaseMode::Smart);
        let mut mg_i = Matcher::new(CaseMode::Insensitive);
        let early = rt::text(&[&"éa", &repeat_str(4100, "x", "a")]);
        assert_match_eq(
            "éa early",
            &mg_s.match_indices("éa".as_bytes(), early.as_bytes()),
            88,
            &[0, 1, 2],
        );
        assert!(mg_s.score_only("éa".as_bytes(), early.as_bytes()) == Some(88));
        assert_eq!(mg_s.u_hr.len() as u64, 0);
        let late = rt::text(&[
            &"é",
            &repeat_str(2000, "x", "a"),
            &repeat_str(2100, "x", "/ÉA"),
        ]);
        assert_match_eq(
            "éa late",
            &mg_i.match_indices("éa".as_bytes(), late.as_bytes()),
            80,
            &[4104, 4105, 4106],
        );
        assert!(mg_i.score_only("éa".as_bytes(), late.as_bytes()) == Some(80));
        assert_eq!(mg_i.u_hr.len() as u64, 0);
        // Inverse-fuzzy skips DP scratch for both ASCII and Unicode.
        let mut mn = Matcher::new(CaseMode::Insensitive);
        let q_inv = rt::text(&[&"!'", &repeat_str(256, "a", "")]);
        let rn = mn.rank_lines(
            &q_inv,
            &[
                repeat_str(4096, "a", ""),
                Str::lit("keep-me"),
                Str::lit("aaaa"),
            ],
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(rn.len() as u64, 2);
        assert_eq!(rn[0].score, 0);
        assert_eq!(rn[1].score, 0);
        assert_eq!(mn.row_a.len() as u64, 0);
        assert_eq!(mn.row_b.len() as u64, 0);
        assert_eq!(mn.bonus.len() as u64, 0);
        assert_eq!(mn.parents.len() as u64, 0);
        let rnu = mn.rank_lines(
            "!'éé",
            &[Str::lit("xxÉyÉzz"), Str::lit("xxÉzz")],
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(rnu.len() as u64, 1);
        assert_eq!(rnu[0].index, 1);
        assert_eq!(mn.u_nr.len() as u64, 0);
        assert_eq!(mn.u_hr.len() as u64, 0);
        assert_eq!(mn.row_a.len() as u64, 0);
        assert_eq!(mn.row_b.len() as u64, 0);
        // Widest legal SIMD window (width 63) and out-of-window non-ASCII isolation.
        let sb = pad_window(b"zz", &repeat_bytes(62, b"x", b"q"), b"zzz");
        assert!(
            mc.score_ascii_window(b"q", &sb, 2, 65, CaseFold::Sensitive, MatchGoal::Exists)
                == Some(0)
        );
        assert!(matches!(
            mc.score_ascii_window(b"w", &sb, 2, 65, CaseFold::Sensitive, MatchGoal::Exists),
            None
        ));
        assert!(
            mc.score_ascii_window(b"q", &sb, 2, 65, CaseFold::Sensitive, MatchGoal::Score)
                == mc.score_only_folded(b"q", &(&sb)[2..65], CaseFold::Sensitive)
        );
        let pfx = "\u{017f}\u{212a}";
        let mut mw = Matcher::new(CaseMode::Smart);
        let b_ok = pad_window(pfx.as_bytes(), b"ask_s_k", pfx.as_bytes());
        for &q in ["s", "sk", "ask"].iter() {
            assert!(
                mw.score_ascii_window(
                    q.as_bytes(),
                    &b_ok,
                    pfx.len() as u64,
                    pfx.len() as u64 + 7,
                    CaseFold::Fold,
                    MatchGoal::Score
                ) == warm.score_only_folded(q.as_bytes(), b"ask_s_k", CaseFold::Fold)
            );
            assert_eq!(mw.u_nr.len() as u64, 0);
        }
        let b_miss = pad_window(pfx.as_bytes(), b"abc", pfx.as_bytes());
        assert!(matches!(
            mw.score_ascii_window(
                b"s",
                &b_miss,
                pfx.len() as u64,
                pfx.len() as u64 + 3,
                CaseFold::Fold,
                MatchGoal::Score
            ),
            None
        ));
        assert!(matches!(
            mw.score_ascii_window(
                b"s",
                &b_miss,
                pfx.len() as u64,
                pfx.len() as u64 + 3,
                CaseFold::Fold,
                MatchGoal::Exists
            ),
            None
        ));
        assert_eq!(mw.u_nr.len() as u64, 0);
        let b63 = pad_window(
            b"xx",
            repeat_str(62, "x", "s").as_bytes(),
            "\u{017f}".as_bytes(),
        );
        assert!(
            mw.score_ascii_window(b"s", &b63, 2, 65, CaseFold::Fold, MatchGoal::Score)
                == warm.score_only_folded(
                    b"s",
                    repeat_str(62, "x", "s").as_bytes(),
                    CaseFold::Fold
                )
        );
        assert_eq!(mw.u_nr.len() as u64, 0);
        let b_in = pad_window(b"xx", "a\u{017f}".as_bytes(), b"yy");
        assert!(
            mw.score_ascii_window(b"s", &b_in, 2, 5, CaseFold::Fold, MatchGoal::Score)
                == warm.score_only_folded(b"s", "a\u{017f}".as_bytes(), CaseFold::Fold)
        );
        assert_eq!(mw.u_nr.len() as u64, 1);
        let bad_win = pad_window(b"xx", "é".as_bytes(), b"yy");
        assert!(matches!(
            warm.score_ascii_window(
                b"\xa9",
                &bad_win,
                2,
                4,
                CaseFold::Sensitive,
                MatchGoal::Score
            ),
            None
        ));
        assert!(matches!(
            warm.score_ascii_window(
                b"\xa9",
                &bad_win,
                2,
                4,
                CaseFold::Sensitive,
                MatchGoal::Exists
            ),
            None
        ));
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub(crate) struct ZeroAllocProbe {
    pub(crate) a_win_sc: Option<i64>,
    pub(crate) a_win_ex: Option<i64>,
    pub(crate) a_wide_sc: Option<i64>,
    pub(crate) u_sc: Option<i64>,
    pub(crate) sk_ex: Option<i64>,
    pub(crate) sk_miss: Option<i64>,
    pub(crate) sk_cs: Option<i64>,
}

pub(crate) fn zero_alloc_probe(
    warm: &mut Matcher,
    fresh: &mut Matcher,
    ascii_n: &[u8],
    ascii_buf: &[u8],
    ascii_end: u64,
    ascii_wide: &[u8],
    uni_n: &[u8],
    uni_hay: &[u8],
    sk_buf: &[u8],
    q_as: &[u8],
    q_ak: &[u8],
) -> ZeroAllocProbe {
    let _budget = AllocBudget::new(0);
    ZeroAllocProbe {
        a_win_sc: warm.score_ascii_window(
            ascii_n,
            ascii_buf,
            0,
            ascii_end,
            CaseFold::Fold,
            MatchGoal::Score,
        ),
        a_win_ex: warm.score_ascii_window(
            ascii_n,
            ascii_buf,
            0,
            ascii_end,
            CaseFold::Fold,
            MatchGoal::Exists,
        ),
        a_wide_sc: warm.score_only(ascii_n, ascii_wide),
        u_sc: warm.score_only(uni_n, uni_hay),
        sk_ex: fresh.score_ascii_window(q_as, sk_buf, 0, 3, CaseFold::Fold, MatchGoal::Exists),
        sk_miss: fresh.score_ascii_window(q_ak, sk_buf, 0, 3, CaseFold::Fold, MatchGoal::Exists),
        sk_cs: fresh.score_ascii_window(q_as, sk_buf, 0, 3, CaseFold::Sensitive, MatchGoal::Exists),
    }
}

#[test]
fn warm_matcher_and_unicode_exists_window_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut warm = Matcher::new(CaseMode::Smart);
        let mut fresh = Matcher::new(CaseMode::Smart);
        let ascii_win = "xx/a_yy_b_zz_c/end_abc_pad_1234567";
        let ascii_buf = pad_window(b"", ascii_win.as_bytes(), b"");
        let ascii_wide = rt::text(&[&"a", &repeat_str(80, "x", "b"), &repeat_str(20, "y", "c")]);
        let uni_warm_h = rt::text(&[&"CAFÉ_XYZ_", &repeat_str(40, "x", "z")]);
        let sk_buf = pad_window(b"", "a\u{017f}".as_bytes(), b"");
        assert!(matches!(
            warm.score_only(b"abc", ascii_wide.as_bytes()),
            Some(_)
        ));
        assert!(matches!(
            warm.score_ascii_window(
                b"abc",
                &ascii_buf,
                0,
                ascii_win.len() as u64,
                CaseFold::Fold,
                MatchGoal::Score
            ),
            Some(_)
        ));
        assert!(matches!(
            warm.score_only("café_xyz".as_bytes(), uni_warm_h.as_bytes()),
            Some(_)
        ));
        let probe = zero_alloc_probe(
            &mut warm,
            &mut fresh,
            b"abc",
            &ascii_buf,
            ascii_win.len() as u64,
            ascii_wide.as_bytes(),
            "café".as_bytes(),
            "x/CAFÉ_y/café".as_bytes(),
            &sk_buf,
            b"as",
            b"ak",
        );
        assert!(matches!(probe.a_win_sc, Some(_)));
        assert!(probe.a_win_ex == Some(0));
        assert!(matches!(probe.a_wide_sc, Some(_)));
        assert!(matches!(probe.u_sc, Some(_)));
        assert!(probe.sk_ex == Some(0));
        assert!(matches!(probe.sk_miss, None));
        assert!(matches!(probe.sk_cs, None));
        assert_eq!(fresh.u_nr.len() as u64, 0);
        let mut ref_m = Matcher::new(CaseMode::Smart);
        let pairs: [(Str, Str); 6] = [
            (Str::lit("as"), Str::lit("a\u{017f}")),
            (Str::lit("AS"), Str::lit("a\u{017f}")),
            (Str::lit("k"), Str::lit("10\u{212a}!")),
            (Str::lit("K"), Str::lit("10\u{212a}!")),
            (Str::lit("é"), Str::lit("CAFÉ")),
            (Str::lit("É"), Str::lit("café")),
        ];
        for &mode in ALL_MODES.iter() {
            for p in pairs.iter() {
                let fold = fold_of(mode, p.0.as_bytes());
                let wbuf = pad_window(b"", p.1.as_bytes(), b"");
                let want_ex: Option<i64> = if matches!(
                    ref_m.score_only_folded(p.0.as_bytes(), p.1.as_bytes(), fold),
                    Some(_)
                ) {
                    Some(0)
                } else {
                    None
                };
                let mut probe = Matcher::new(mode);
                assert!(
                    probe.score_ascii_window(
                        p.0.as_bytes(),
                        &wbuf,
                        0,
                        p.1.len() as u64,
                        fold,
                        MatchGoal::Exists
                    ) == want_ex
                );
                assert_eq!(probe.u_nr.len() as u64, 0);
            }
        }
        Ok(())
    });
}

// ── 4. Character classes, decoders, CaseFold/QueryMode, and UCD 18.0.0 tables ────────────────────
pub(crate) const DELIM_PINS: [DelimPin; 9] = [
    DelimPin {
        hay: "_a",
        score: 24,
    },
    DelimPin {
        hay: "-a",
        score: 24,
    },
    DelimPin {
        hay: ".a",
        score: 24,
    },
    DelimPin {
        hay: ":a",
        score: 24,
    },
    DelimPin {
        hay: " a",
        score: 24,
    },
    DelimPin {
        hay: "\ta",
        score: 24,
    },
    DelimPin {
        hay: "\na",
        score: 16,
    },
    DelimPin {
        hay: "\ra",
        score: 16,
    },
    DelimPin {
        hay: "\u{00A0}a",
        score: 16,
    },
];

pub(crate) const FOLD_OF_PINS: [FoldOfPin; 4] = [
    FoldOfPin {
        mode: CaseMode::Sensitive,
        needle: "abc",
        want: CaseFold::Sensitive,
    },
    FoldOfPin {
        mode: CaseMode::Insensitive,
        needle: "ABC",
        want: CaseFold::Fold,
    },
    FoldOfPin {
        mode: CaseMode::Smart,
        needle: "abc",
        want: CaseFold::Fold,
    },
    FoldOfPin {
        mode: CaseMode::Smart,
        needle: "aBc",
        want: CaseFold::Sensitive,
    },
];

pub(crate) const SKIP_RANK_PINS: [SkipRankPin; 6] = [
    SkipRankPin {
        byte: b'A',
        fold: CaseFold::Sensitive,
        want: 4,
    },
    SkipRankPin {
        byte: b'a',
        fold: CaseFold::Sensitive,
        want: 40,
    },
    SkipRankPin {
        byte: b'a',
        fold: CaseFold::Fold,
        want: 45,
    },
    SkipRankPin {
        byte: b'A',
        fold: CaseFold::Fold,
        want: 45,
    },
    SkipRankPin {
        byte: b'0',
        fold: CaseFold::Fold,
        want: 36,
    },
    SkipRankPin {
        byte: 0xC3,
        fold: CaseFold::Fold,
        want: 2,
    },
];

pub(crate) const BAD_UTF8_PINS: [BadUtf8Pin; 4] = [
    BadUtf8Pin {
        bytes: [0xE0, 0x80, 0xAF, 0],
        len: 3,
    },
    BadUtf8Pin {
        bytes: [0xED, 0xA0, 0x80, 0],
        len: 3,
    },
    BadUtf8Pin {
        bytes: [0xF0, 0x80, 0x80, 0xAF],
        len: 4,
    },
    BadUtf8Pin {
        bytes: [0xF4, 0x90, 0x80, 0x80],
        len: 4,
    },
];

pub(crate) const ALNUM_YES: [u32; 23] = [
    0x0030, 0x0039, 0x0041, 0x005A, 0x0061, 0x007A, 0x00AA, 0x00B2, 0x00BD, 0x00C9, 0x00E9, 0x017F,
    0x0295, 0x02B0, 0x0661, 0x1F88, 0x212A, 0x2160, 0x4E2D, 0x16EA0, 0x1DF40, 0x3D000, 0x3FC3F,
];

pub(crate) const ALNUM_NO: [u32; 18] = [
    0x0020,
    0x0027,
    0x002D,
    0x002F,
    0x005F,
    0x0301,
    0x0345,
    0x0903,
    0x200D,
    0x203F,
    0x20DD,
    0x24B6,
    0x24D0,
    0x1F600,
    0x3FC40,
    RAW_BYTE_TAG | 0x80,
    RAW_BYTE_TAG | 0xC3,
    RAW_BYTE_TAG | 0xFF,
];

#[test]
fn delimiter_bonus_prev_bon_table_casefold_querymode_and_bad_utf_8_decode_match_spec() {
    rt::testing::check(|| {
        for p in 0u8..128 {
            for c in 0u8..128 {
                let want: i64 = if p == b'/' || p == b'\\' {
                    BONUS_PATH
                } else if is_delim(p) {
                    BONUS_DELIM
                } else if is_lower(p) && is_upper(c) {
                    BONUS_CAMEL
                } else {
                    0
                };
                assert_eq!(boundary_after(p, c), want);
                assert_eq!(boundary_after_u8(p, c) as i64, want);
            }
        }
        let mut ms = Matcher::new(CaseMode::Sensitive);
        for d in DELIM_PINS.iter() {
            assert!(
                ms.score_only(b"a", d.hay.as_bytes()) == Some(d.score),
                "{}",
                rt::text(&[&"delim ", &d.hay])
            );
        }
        for f in FOLD_OF_PINS.iter() {
            assert!(fold_of(f.mode, f.needle.as_bytes()) == f.want);
        }
        for &s in SKIP_RANK_PINS.iter() {
            assert_eq!(byte_skip_rank(s.byte, s.fold), s.want);
        }
        assert_terms(
            "mode fuzzy",
            "foo",
            QueryMode::Fuzzy,
            &[Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("foo"),
            }],
        );
        assert_terms(
            "mode exact",
            "foo",
            QueryMode::Exact,
            &[Term {
                kind: TermKind::Exact,
                negate: false,
                text: Str::lit("foo"),
            }],
        );
        for &b in BAD_UTF8_PINS.iter() {
            let raw: &[u8] = &b.bytes;
            let u = decode_utf8_non_ascii(&raw[..b.len as usize], 0, b.bytes[0]);
            assert_eq!(u.code, (RAW_BYTE_TAG | b.bytes[0] as u32));
            assert_eq!(u.len, 1);
        }
        Ok(())
    });
}

pub(crate) fn is_vdigit_byte(b: u8) -> bool {
    (b >= b'0' && b <= b'9')
        || (b >= b'A' && b <= b'Z')
        || (b >= b'a' && b <= b'z')
        || b == b'+'
        || b == b'/'
}

pub(crate) fn fnv1a_64(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for i in 0..s.len() as u64 {
        h = (h ^ s.as_bytes()[i as usize] as u64).wrapping_mul(0x100000001b3);
    }
    h
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct UcdRange {
    pub(crate) lo: u64,
    pub(crate) hi: u64,
    pub(crate) offset: u64,
    pub(crate) base: u64,
}

pub(crate) fn ranges_contain(ranges: &[UcdRange], cp: u64) -> bool {
    for &r in ranges.iter() {
        if cp < r.lo {
            return false;
        }
        if cp <= r.hi {
            return true;
        }
    }
    false
}

/// Decodes a 5-bit base-64 delta-varint UCD table and verifies range invariants, exact
/// `floor(k * range_count / 16)` checkpoints, counts, FNV-1a-64 digest, and `fz_ucd_contains`
/// parity on every boundary scalar. Returns `0` on success or a nonzero step code on mismatch.
pub(crate) fn verify_ucd_table(
    s: &str,
    chk_cp: [u32; 16],
    chk_off: [u16; 16],
    want_len: u64,
    want_ranges: u64,
    want_scalars: u64,
    want_fnv: u64,
) -> u64 {
    if s.len() as u64 != want_len {
        return 1;
    }
    if fnv1a_64(s) != want_fnv {
        return 2;
    }
    let mut ranges: Vec<UcdRange> = Vec::new();
    let mut at = 0u64;
    let mut prev = 0u64;
    let mut scalars = 0u64;
    while at < s.len() as u64 {
        let start_off = at;
        let base = prev;
        let mut gap = 0u64;
        let mut shg = 0u64;
        loop {
            if at >= s.len() as u64 || shg >= 35 {
                return 3;
            }
            let b = s.as_bytes()[at as usize];
            if !is_vdigit_byte(b) {
                return 4;
            }
            let raw = fz_vdigit(b);
            at += 1;
            gap = gap | ((raw >> 1) << shg);
            if (raw & 1) == 0 {
                break;
            }
            shg += 5;
        }
        let mut span = 0u64;
        let mut shs = 0u64;
        loop {
            if at >= s.len() as u64 || shs >= 35 {
                return 5;
            }
            let b = s.as_bytes()[at as usize];
            if !is_vdigit_byte(b) {
                return 6;
            }
            let raw = fz_vdigit(b);
            at += 1;
            span = span | ((raw >> 1) << shs);
            if (raw & 1) == 0 {
                break;
            }
            shs += 5;
        }
        let lo = prev + gap;
        let hi = lo + span;
        if lo > hi || hi > 0x10_FFFF {
            return 7;
        }
        if lo <= 0xDFFF && hi >= 0xD800 {
            return 8;
        }
        if !ranges.is_empty() && lo <= ranges[ranges.len() - 1].hi + 1 {
            return 9;
        }
        ranges.push(UcdRange {
            lo,
            hi,
            offset: start_off,
            base,
        });
        scalars += hi - lo + 1;
        prev = hi + 1;
    }
    let rv = &ranges[..];
    if rv.len() as u64 != want_ranges {
        return 10;
    }
    if scalars != want_scalars {
        return 11;
    }
    for k in 0..chk_cp.len() as u64 {
        let idx = (k * rv.len() as u64) / chk_cp.len() as u64;
        if chk_cp[k as usize] as u64 != rv[idx as usize].base
            || chk_off[k as usize] as u64 != rv[idx as usize].offset
        {
            return 12;
        }
    }
    for &r in rv.iter() {
        if r.lo > 0 && fz_ucd_contains(s, chk_cp, chk_off, (r.lo - 1) as u32) {
            return 13;
        }
        if !fz_ucd_contains(s, chk_cp, chk_off, r.lo as u32) {
            return 14;
        }
        if !fz_ucd_contains(s, chk_cp, chk_off, r.hi as u32) {
            return 15;
        }
        if r.hi < 0x10_FFFF && fz_ucd_contains(s, chk_cp, chk_off, (r.hi + 1) as u32) {
            return 16;
        }
    }
    for &cp in [0u64, 0xD7FF, 0xE000, 0x10_FFFF].iter() {
        if fz_ucd_contains(s, chk_cp, chk_off, cp as u32) != ranges_contain(rv, cp) {
            return 17;
        }
    }
    for k in 0..chk_cp.len() as u64 {
        let cp = chk_cp[k as usize] as u64;
        if fz_ucd_contains(s, chk_cp, chk_off, cp as u32) != ranges_contain(rv, cp) {
            return 18;
        }
        if cp > 0
            && fz_ucd_contains(s, chk_cp, chk_off, (cp - 1) as u32) != ranges_contain(rv, cp - 1)
        {
            return 19;
        }
    }
    0
}

pub(crate) fn is_greek_titlecase_only(u: u32) -> bool {
    (u >= 0x1F88 && u <= 0x1F8F)
        || (u >= 0x1F98 && u <= 0x1F9F)
        || (u >= 0x1FA8 && u <= 0x1FAF)
        || u == 0x1FBC
        || u == 0x1FCC
        || u == 0x1FFC
}

#[test]
fn non_ascii_folds_covers_every_scalar_with_a_distinct_simple_fold_partner() {
    rt::testing::check(|| {
        assert!(!non_ascii_folds(b"", 0));
        assert!(!non_ascii_folds(b"abc", 3));
        assert!(!non_ascii_folds(b"abc", 99));
        assert!(!non_ascii_folds(b"a", 0));
        let mut fold_target: Vec<u8> = vec![0; 0x11_0000];
        for cp in 0u32..0x11_0000 {
            if cp >= 0xD800 && cp <= 0xDFFF {
                continue;
            }
            let fc = rt::text::fold_char(rt::text::Char(cp));
            if fc != cp {
                fold_target[fc as u64 as usize] = 1;
            }
        }
        let mut buf4 = Bytes::with_capacity(4);
        let mut bad = 0u64;
        let mut checked = 0u64;
        for cp in 128u32..0x11_0000 {
            if cp >= 0xD800 && cp <= 0xDFFF {
                continue;
            }
            let c = rt::text::Char(cp);
            let fc = rt::text::fold_char(c);
            let lc = rt::text::lower_char(c);
            let uc = rt::text::upper_char(c);
            let has_partner = fc != cp || fold_target[cp as u64 as usize] != 0;
            if has_partner || lc != cp || uc != cp || fz_is_inverse_only_fold_target(cp) {
                buf4.clear();
                rt::bytes::bytes_::push_scalar(&mut buf4, cp);
                if non_ascii_folds(&buf4, 0) != has_partner {
                    bad += 1;
                }
                checked += 1;
            }
        }
        assert_eq!(bad, 0);
        assert!(checked > 0);
        assert!(!non_ascii_folds("\u{0130}".as_bytes(), 0));
        assert!(!non_ascii_folds("\u{0131}".as_bytes(), 0));
        assert!(!non_ascii_folds("日".as_bytes(), 0));
        assert!(non_ascii_folds("ß".as_bytes(), 0));
        assert!(non_ascii_folds("\u{017f}".as_bytes(), 0));
        assert!(non_ascii_folds("\u{212a}".as_bytes(), 0));
        assert!(non_ascii_folds("é".as_bytes(), 0));
        Ok(())
    });
}

#[test]
fn ucd_18_0_0_lowercase_uppercase_and_alnum_tables_match_checkpoints_hashes_and_std() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::unicode_version(), "18.0.0");
        assert_eq!(
            verify_ucd_table(
                FZ_UCD_LOWERCASE,
                FZ_UCD_LOWER_CHK_CP,
                FZ_UCD_LOWER_CHK_OFF,
                1460,
                696,
                2740,
                0x407a1527ced825ca
            ),
            0
        );
        assert_eq!(
            verify_ucd_table(
                FZ_UCD_UPPERCASE,
                FZ_UCD_UPPER_CHK_CP,
                FZ_UCD_UPPER_CHK_OFF,
                1415,
                678,
                2026,
                0x02c210b3162cad67
            ),
            0
        );
        assert_eq!(
            verify_ucd_table(
                FZ_UCD_ALNUM,
                FZ_UCD_ALNUM_CHK_CP,
                FZ_UCD_ALNUM_CHK_OFF,
                1883,
                789,
                160419,
                0xd897523aeb873629
            ),
            0
        );
        let mut bad_lo = 0u64;
        let mut bad_hi = 0u64;
        for cp in 0u32..0x11_0000 {
            if cp >= 0xD800 && cp <= 0xDFFF {
                continue;
            }
            let c = rt::text::Char(cp);
            let lc = rt::text::lower_char(c);
            let uc = rt::text::upper_char(c);
            if uc != cp && lc == cp && !is_lower_unit(cp) {
                bad_lo += 1;
            }
            if lc != cp && uc == cp && !is_greek_titlecase_only(cp) && !is_upper_unit(cp) {
                bad_hi += 1;
            }
        }
        assert_eq!(bad_lo, 0);
        assert_eq!(bad_hi, 0);
        assert!(!is_lower_unit(0x0295));
        assert!(!is_upper_unit(0x0295));
        assert!(is_lower_unit(0x1DF1F));
        assert!(!is_upper_unit(0x1DF1F));
        assert!(!is_upper_unit(0x1F88));
        let mut sm = Matcher::new(CaseMode::Smart);
        assert!(matches!(
            sm.score_only("\u{16EA0}".as_bytes(), "\u{16EBB}".as_bytes()),
            None
        ));
        assert!(matches!(
            sm.score_only("\u{A7CE}".as_bytes(), "\u{A7CF}".as_bytes()),
            None
        ));
        assert!(matches!(
            sm.score_only("\u{1DF40}".as_bytes(), "\u{1DF41}".as_bytes()),
            None
        ));
        let mut m_ucd = Matcher::new(CaseMode::Sensitive);
        assert!(m_ucd.score_only(b"B", "\u{16EBB}B".as_bytes()) == Some(25));
        for &cp in ALNUM_YES.iter() {
            assert!(is_alnum_unit(cp), "{}", rt::text(&[&"alnum yes ", &cp]));
        }
        for &cp in ALNUM_NO.iter() {
            assert!(!is_alnum_unit(cp), "{}", rt::text(&[&"alnum no ", &cp]));
        }
        Ok(())
    });
}

// ── 5. Query tokenization and parsing ────────────────────────────────────────────────────────────
pub(crate) const TOKEN_PINS: [TokenPin; 16] = [
    TokenPin {
        query: "",
        at: 0,
        want: None,
    },
    TokenPin {
        query: "   \t\n  ",
        at: 0,
        want: None,
    },
    TokenPin {
        query: "abc",
        at: 9,
        want: None,
    },
    TokenPin {
        query: "é",
        at: 1,
        want: None,
    },
    TokenPin {
        query: "é",
        at: 2,
        want: None,
    },
    TokenPin {
        query: "é",
        at: 99,
        want: None,
    },
    TokenPin {
        query: "é",
        at: u64::MAX,
        want: None,
    },
    TokenPin {
        query: "é foo",
        at: 1,
        want: None,
    },
    TokenPin {
        query: "€",
        at: 1,
        want: None,
    },
    TokenPin {
        query: "€",
        at: 2,
        want: None,
    },
    TokenPin {
        query: "🦀",
        at: 3,
        want: None,
    },
    TokenPin {
        query: "foo\\tbar",
        at: 0,
        want: Some(QueryToken {
            start: 0,
            end: 8,
            has_escape: false,
        }),
    },
    TokenPin {
        query: "foo\\",
        at: 0,
        want: Some(QueryToken {
            start: 0,
            end: 4,
            has_escape: false,
        }),
    },
    TokenPin {
        query: "foo\\ bar",
        at: 0,
        want: Some(QueryToken {
            start: 0,
            end: 8,
            has_escape: true,
        }),
    },
    TokenPin {
        query: "foo\\\\ bar",
        at: 0,
        want: Some(QueryToken {
            start: 0,
            end: 9,
            has_escape: true,
        }),
    },
    TokenPin {
        query: "  \\   ",
        at: 0,
        want: Some(QueryToken {
            start: 2,
            end: 4,
            has_escape: true,
        }),
    },
];

pub(crate) static TERMS_EXT: std::sync::LazyLock<[Term; 7]> = std::sync::LazyLock::new(|| {
    [
        Term {
            kind: TermKind::Exact,
            negate: false,
            text: Str::lit("foo"),
        },
        Term {
            kind: TermKind::Exact,
            negate: false,
            text: Str::lit("^foo"),
        },
        Term {
            kind: TermKind::Exact,
            negate: true,
            text: Str::lit("!bar"),
        },
        Term {
            kind: TermKind::Whole,
            negate: true,
            text: Str::lit("baz"),
        },
        Term {
            kind: TermKind::Suffix,
            negate: false,
            text: Str::lit("café"),
        },
        Term {
            kind: TermKind::Fuzzy,
            negate: false,
            text: Str::lit("$"),
        },
        Term {
            kind: TermKind::Exact,
            negate: true,
            text: Str::lit("$"),
        },
    ]
});

pub(crate) static TERMS_BND_FUZZY: std::sync::LazyLock<[Term; 21]> =
    std::sync::LazyLock::new(|| {
        [
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: true,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: true,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Exact,
                negate: false,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: true,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Exact,
                negate: false,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: true,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: true,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("a"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("a"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("é"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("$"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("!"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("foo$"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("^foo$"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("'foo'"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("foo'"),
            },
            Term {
                kind: TermKind::Whole,
                negate: false,
                text: Str::lit("'foo'"),
            },
        ]
    });

pub(crate) static TERMS_BND_EXACT: std::sync::LazyLock<[Term; 9]> =
    std::sync::LazyLock::new(|| {
        [
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: true,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: true,
                text: Str::lit("foo"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: true,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("'"),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit("a"),
            },
        ]
    });

pub(crate) static TERMS_ESC: std::sync::LazyLock<[Term; 9]> = std::sync::LazyLock::new(|| {
    [
        Term {
            kind: TermKind::Fuzzy,
            negate: false,
            text: Str::lit("foo bar"),
        },
        Term {
            kind: TermKind::Exact,
            negate: false,
            text: Str::lit("foo bar"),
        },
        Term {
            kind: TermKind::Boundary,
            negate: false,
            text: Str::lit("foo bar"),
        },
        Term {
            kind: TermKind::Exact,
            negate: true,
            text: Str::lit("foo bar"),
        },
        Term {
            kind: TermKind::Fuzzy,
            negate: true,
            text: Str::lit("foo bar"),
        },
        Term {
            kind: TermKind::Whole,
            negate: false,
            text: Str::lit("foo bar"),
        },
        Term {
            kind: TermKind::Fuzzy,
            negate: false,
            text: Str::lit("foo\\ bar"),
        },
        Term {
            kind: TermKind::Fuzzy,
            negate: false,
            text: Str::lit("foo\\\\ bar"),
        },
        Term {
            kind: TermKind::Fuzzy,
            negate: false,
            text: Str::lit("foo\\tbar"),
        },
    ]
});

pub(crate) static TERMS_ESC_MISC: std::sync::LazyLock<[Term; 11]> =
    std::sync::LazyLock::new(|| {
        [
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("foo "),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("bar"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("foo  bar"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit(" foo"),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("foo "),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit(" "),
            },
            Term {
                kind: TermKind::Exact,
                negate: false,
                text: Str::lit(" "),
            },
            Term {
                kind: TermKind::Boundary,
                negate: false,
                text: Str::lit(" "),
            },
            Term {
                kind: TermKind::Whole,
                negate: false,
                text: Str::lit(" "),
            },
            Term {
                kind: TermKind::Exact,
                negate: true,
                text: Str::lit(" "),
            },
            Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("café bar"),
            },
        ]
    });

#[test]
fn query_tokenizer_and_parser_round_trip_and_obey_utf_8_boundaries_on_seeded_inputs() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let raw_syms: [Str; 14] = [
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("!"),
            Str::lit("^"),
            Str::lit("'"),
            Str::lit("$"),
            Str::lit("\\"),
            Str::lit(" "),
            Str::lit("\t"),
            Str::lit("\n"),
            Str::lit("|"),
            Str::lit("é"),
            Str::lit("€"),
            Str::lit("🦀"),
        ];
        let safe_syms: [Str; 9] = [
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("0"),
            Str::lit("_"),
            Str::lit(" "),
            Str::lit("\\"),
            Str::lit("é"),
            Str::lit("€"),
            Str::lit("🦀"),
        ];
        let kinds: [TermKind; 6] = [
            TermKind::Fuzzy,
            TermKind::Exact,
            TermKind::Boundary,
            TermKind::Prefix,
            TermKind::Suffix,
            TermKind::Whole,
        ];
        for _ in 0..120u64 {
            let mut qb = Bytes::new();
            let parts = t.pick(20);
            for _ in 0..parts {
                rt::push_bytes(
                    &mut qb,
                    raw_syms[t.pick(raw_syms.len() as u64) as usize].as_bytes(),
                );
            }
            let q = rt::text::from_utf8_lossy(&qb);
            // Tokenization invariants and agreement with parse_terms.
            for &mode in [QueryMode::Fuzzy, QueryMode::Exact].iter() {
                let mut at = 0u64;
                let mut streamed: Vec<Term> = Vec::new();
                while let Some(tok) = next_query_token(&q, at) {
                    assert!(tok.start >= at);
                    assert!(tok.start < tok.end);
                    assert!(tok.end <= q.len() as u64);
                    assert!(rt::text::is_char_boundary(&q, tok.start));
                    assert!(rt::text::is_char_boundary(&q, tok.end));
                    for j in at..tok.start {
                        assert!(rt::text::is_ascii_space(q.as_bytes()[j as usize]));
                    }
                    assert!(
                        (tok.end == q.len() as u64
                            || rt::text::is_ascii_space(q.as_bytes()[tok.end as usize]))
                    );
                    let mut saw_esc = false;
                    let mut j = tok.start;
                    while j + 1 < tok.end {
                        if q.as_bytes()[j as usize] == b'\\'
                            && q.as_bytes()[(j + 1) as usize] == b' '
                        {
                            saw_esc = true;
                        }
                        j += 1;
                    }
                    assert!(tok.has_escape == saw_esc);
                    if let Some(tm) = parse_query_token(&q, tok, mode) {
                        streamed.push(tm);
                    }
                    at = tok.end;
                }
                for j in at..q.len() as u64 {
                    assert!(rt::text::is_ascii_space(q.as_bytes()[j as usize]));
                }
                assert_terms("streamed", &q, mode, &streamed);
            }
            // Random continuation, empty, inverted, and out-of-bounds offsets return None.
            for off in 0..q.len() as u64 {
                if !rt::text::is_char_boundary(&q, off) {
                    assert!(matches!(next_query_token(&q, off), None));
                    for &esc in [false, true].iter() {
                        assert!(matches!(
                            parse_query_token(
                                &q,
                                QueryToken {
                                    start: off,
                                    end: q.len() as u64,
                                    has_escape: esc
                                },
                                QueryMode::Fuzzy
                            ),
                            None
                        ));
                        assert!(matches!(
                            parse_query_token(
                                &q,
                                QueryToken {
                                    start: 0,
                                    end: off,
                                    has_escape: esc
                                },
                                QueryMode::Fuzzy
                            ),
                            None
                        ));
                    }
                }
            }
            assert!(matches!(
                next_query_token(&q, q.len() as u64 + t.pick(8)),
                None
            ));
            assert!(matches!(next_query_token(&q, u64::MAX), None));
            assert!(matches!(
                parse_query_token(
                    &q,
                    QueryToken {
                        start: 0,
                        end: q.len() as u64 + 1,
                        has_escape: false
                    },
                    QueryMode::Fuzzy
                ),
                None
            ));
            assert!(matches!(
                parse_query_token(
                    &q,
                    QueryToken {
                        start: 0,
                        end: u64::MAX,
                        has_escape: false
                    },
                    QueryMode::Fuzzy
                ),
                None
            ));
            if !q.is_empty() {
                assert!(matches!(
                    parse_query_token(
                        &q,
                        QueryToken {
                            start: q.len() as u64,
                            end: 0,
                            has_escape: false
                        },
                        QueryMode::Fuzzy
                    ),
                    None
                ));
            }
            // Round-trip: format safe non-marker words with escaped spaces and parse back identically.
            let mode: QueryMode = if t.bool() {
                QueryMode::Exact
            } else {
                QueryMode::Fuzzy
            };
            let mut want_terms: Vec<Term> = Vec::new();
            let mut wire = Bytes::new();
            let nt = 1 + t.pick(4);
            for ti in 0..nt {
                if ti > 0 {
                    rt::push_byte(&mut wire, if t.bool() { b'\t' } else { b' ' });
                }
                let mut word_b = Bytes::new();
                let wl = 1 + t.pick(6);
                for _ in 0..wl {
                    rt::push_bytes(
                        &mut word_b,
                        safe_syms[t.pick(safe_syms.len() as u64) as usize].as_bytes(),
                    );
                }
                // Keep trailing backslash clear of the following space separator in multi-term wire text.
                if (&word_b)[word_b.len() - 1] == b'\\' {
                    rt::push_byte(&mut word_b, b'x');
                }
                let word = rt::text::from_utf8_lossy(&word_b);
                let esc = rt::text::replace(&word, " ", "\\ ");
                let kind = kinds[t.pick(kinds.len() as u64) as usize];
                let neg = t.bool();
                if neg {
                    rt::push_byte(&mut wire, b'!');
                }
                let flip = neg || matches!(mode, QueryMode::Exact);
                match kind {
                    TermKind::Boundary => {
                        rt::push_byte(&mut wire, b'\'');
                        rt::push_bytes(&mut wire, esc.as_bytes());
                        rt::push_byte(&mut wire, b'\'');
                    }
                    TermKind::Whole => {
                        rt::push_byte(&mut wire, b'^');
                        rt::push_bytes(&mut wire, esc.as_bytes());
                        rt::push_byte(&mut wire, b'$');
                    }
                    TermKind::Prefix => {
                        rt::push_byte(&mut wire, b'^');
                        rt::push_bytes(&mut wire, esc.as_bytes());
                    }
                    TermKind::Suffix => {
                        rt::push_bytes(&mut wire, esc.as_bytes());
                        rt::push_byte(&mut wire, b'$');
                    }
                    TermKind::Fuzzy => {
                        if flip {
                            rt::push_byte(&mut wire, b'\'');
                        }
                        rt::push_bytes(&mut wire, esc.as_bytes());
                    }
                    TermKind::Exact => {
                        if !flip {
                            rt::push_byte(&mut wire, b'\'');
                        }
                        rt::push_bytes(&mut wire, esc.as_bytes());
                    }
                }
                want_terms.push(Term {
                    kind,
                    negate: neg,
                    text: word,
                });
            }
            assert_terms("rt", &rt::text::from_utf8_lossy(&wire), mode, &want_terms);
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn query_tokenizer_and_parser_pin_fzf_0_75_0_syntax_tables_and_escaping() {
    rt::testing::check(|| {
        // Pinned scanner/parser tables and end-to-end ordering checks.
        for p in TOKEN_PINS.iter() {
            assert!(
                next_query_token(p.query, p.at) == p.want,
                "{}",
                rt::text(&[&"tok ", &p.query, &"@", &p.at])
            );
        }
        assert!(matches!(
            parse_query_token(
                "^",
                QueryToken {
                    start: 0,
                    end: 1,
                    has_escape: false
                },
                QueryMode::Fuzzy
            ),
            None
        ));
        assert!(matches!(
            parse_query_token(
                "é",
                QueryToken {
                    start: 0,
                    end: 0,
                    has_escape: false
                },
                QueryMode::Fuzzy
            ),
            None
        ));
        assert!(matches!(
            parse_query_token(
                "é",
                QueryToken {
                    start: 2,
                    end: 2,
                    has_escape: false
                },
                QueryMode::Fuzzy
            ),
            None
        ));
        assert_parsed_term(
            "é foo",
            &parse_query_token(
                "é foo",
                QueryToken {
                    start: 3,
                    end: 6,
                    has_escape: false,
                },
                QueryMode::Fuzzy,
            ),
            &Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("foo"),
            },
        );
        assert!(
            next_query_token("é\\ é", 0)
                == (Some(QueryToken {
                    start: 0,
                    end: 6,
                    has_escape: true
                }))
        );
        assert_parsed_term(
            "é\\ é",
            &parse_query_token(
                "é\\ é",
                QueryToken {
                    start: 0,
                    end: 6,
                    has_escape: true,
                },
                QueryMode::Fuzzy,
            ),
            &Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("é é"),
            },
        );
        assert!(
            next_query_token("^é\\ é$", 0)
                == (Some(QueryToken {
                    start: 0,
                    end: 8,
                    has_escape: true
                }))
        );
        assert_parsed_term(
            "^é\\ é$",
            &parse_query_token(
                "^é\\ é$",
                QueryToken {
                    start: 0,
                    end: 8,
                    has_escape: true,
                },
                QueryMode::Fuzzy,
            ),
            &Term {
                kind: TermKind::Whole,
                negate: false,
                text: Str::lit("é é"),
            },
        );
        assert!(
            next_query_token("\\", 0)
                == (Some(QueryToken {
                    start: 0,
                    end: 1,
                    has_escape: false
                }))
        );
        for &esc in [false, true].iter() {
            assert_parsed_term(
                "slash",
                &parse_query_token(
                    "\\",
                    QueryToken {
                        start: 0,
                        end: 1,
                        has_escape: esc,
                    },
                    QueryMode::Fuzzy,
                ),
                &Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("\\"),
                },
            );
        }
        assert_eq!(
            parse_terms("   \t\n  ! ^ ' ^$ !' !^ !^$ '$ !'$  ", QueryMode::Fuzzy).len() as u64,
            0
        );
        assert_terms(
            "ext",
            "'foo$ '^foo$ !!bar !^baz$ café$ $ !$",
            QueryMode::Fuzzy,
            &(*TERMS_EXT),
        );
        assert_terms(
            "neg",
            "!foo !'foo",
            QueryMode::Fuzzy,
            &[
                Term {
                    kind: TermKind::Exact,
                    negate: true,
                    text: Str::lit("foo"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: true,
                    text: Str::lit("foo"),
                },
            ],
        );
        assert_terms(
            "exact",
            "foo 'foo ^foo foo$",
            QueryMode::Exact,
            &[
                Term {
                    kind: TermKind::Exact,
                    negate: false,
                    text: Str::lit("foo"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("foo"),
                },
                Term {
                    kind: TermKind::Prefix,
                    negate: false,
                    text: Str::lit("foo"),
                },
                Term {
                    kind: TermKind::Suffix,
                    negate: false,
                    text: Str::lit("foo"),
                },
            ],
        );
        let bnd_q = "'foo' 'foo'$ !'foo' !'foo'$ '' !'' ''$ !''$ ''' !''' '''$ 'a' 'a'$ 'é' '$' '!' 'foo$' '^foo$' ''foo'' 'foo'' ^'foo'$";
        assert_terms("bnd fuzzy", bnd_q, QueryMode::Fuzzy, &(*TERMS_BND_FUZZY));
        assert_terms(
            "bnd exact",
            "'foo' 'foo'$ !'foo' !'foo'$ '' !'' ''$ ''' 'a'",
            QueryMode::Exact,
            &(*TERMS_BND_EXACT),
        );
        let esc_q = "foo\\ bar 'foo\\ bar 'foo\\ bar' !foo\\ bar !'foo\\ bar ^foo\\ bar$ foo\\\\ bar foo\\\\\\ bar foo\\tbar";
        assert_terms("esc", esc_q, QueryMode::Fuzzy, &(*TERMS_ESC));
        assert_terms(
            "esc trail",
            "foo\\",
            QueryMode::Fuzzy,
            &[Term {
                kind: TermKind::Fuzzy,
                negate: false,
                text: Str::lit("foo\\"),
            }],
        );
        assert_terms(
            "esc pipe",
            "a \\| b",
            QueryMode::Fuzzy,
            &[
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("a"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("\\|"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("b"),
                },
            ],
        );
        assert_terms(
            "esc bar",
            "a |\\ b",
            QueryMode::Fuzzy,
            &[
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("a"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("| b"),
                },
            ],
        );
        assert_terms(
            "esc misc",
            "foo\\  bar foo\\ \\ bar \\ foo foo\\  \\  '\\  '\\ ' ^\\ $ !\\  café\\ bar",
            QueryMode::Fuzzy,
            &(*TERMS_ESC_MISC),
        );
        assert_terms(
            "esc exact",
            "foo\\ bar 'foo\\ bar 'foo\\ bar'",
            QueryMode::Exact,
            &[
                Term {
                    kind: TermKind::Exact,
                    negate: false,
                    text: Str::lit("foo bar"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("foo bar"),
                },
                Term {
                    kind: TermKind::Boundary,
                    negate: false,
                    text: Str::lit("foo bar"),
                },
            ],
        );
        assert_terms(
            "esc tab",
            "a\tb a\\\tb",
            QueryMode::Fuzzy,
            &[
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("a"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("b"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("a\\"),
                },
                Term {
                    kind: TermKind::Fuzzy,
                    negate: false,
                    text: Str::lit("b"),
                },
            ],
        );
        let dollar_lines: [Str; 2] = [Str::lit("foo"), Str::lit("foo$")];
        assert!(order("'foo$", &dollar_lines) == vec![0, 1]);
        assert!(order("'$", &dollar_lines) == vec![0, 1]);
        assert!(order("!'$", &dollar_lines) == vec![0, 1]);
        assert!(order("$", &dollar_lines) == vec![1]);
        assert!(order("!$", &dollar_lines) == vec![0]);
        let inv_lines: [Str; 3] = [Str::lit("f_o_o"), Str::lit("foo"), Str::lit("bar")];
        assert!(order("!foo", &inv_lines) == vec![2, 0]);
        assert!(order("!'foo", &inv_lines) == vec![2]);
        let ex_lines: [Str; 3] = [Str::lit("foo"), Str::lit("f_o_o"), Str::lit("bar")];
        assert!(order_mode("foo", &ex_lines, QueryMode::Exact) == vec![0]);
        assert!(order_mode("'foo", &ex_lines, QueryMode::Exact) == vec![0, 1]);
        let base: [Str; 4] = [
            Str::lit("foo"),
            Str::lit("xfoo"),
            Str::lit("foo_bar"),
            Str::lit("(foo)"),
        ];
        for &qm in [QueryMode::Fuzzy, QueryMode::Exact].iter() {
            assert!(order_mode("'foo'", &base, qm) == vec![0, 2, 3]);
            assert!(order_mode("'foo'$", &base, qm) == vec![0, 2, 3]);
            assert!(order_mode("!'foo'", &base, qm) == vec![1]);
            assert!(order_mode("!'foo'$", &base, qm) == vec![1]);
        }
        let mix: [Str; 3] = [Str::lit("foo"), Str::lit("xfoo"), Str::lit("f_o_o")];
        assert!(order_mode("'foo'", &mix, QueryMode::Exact) == vec![0]);
        assert!(order_mode("!'foo'", &mix, QueryMode::Exact) == vec![1, 2]);
        let quotes: [Str; 5] = [
            Str::lit("a"),
            Str::lit("'"),
            Str::lit("''"),
            Str::lit("a'b"),
            Str::lit("_'_"),
        ];
        assert_eq!(order("''", &quotes).len() as u64, 4);
        assert_eq!(order_mode("''", &quotes, QueryMode::Exact).len() as u64, 4);
        assert!(order("!''", &quotes) == vec![0]);
        assert!(order("'''", &quotes) == vec![1, 2, 4]);
        assert!(order_mode("'''", &quotes, QueryMode::Exact) == vec![1, 2, 4]);
        assert!(
            order(
                "'a'",
                &[
                    Str::lit("a"),
                    Str::lit("ab"),
                    Str::lit("ba"),
                    Str::lit("_a_"),
                    Str::lit("(a)"),
                    Str::lit("2a"),
                    Str::lit("a2"),
                    Str::lit("'a'")
                ]
            ) == vec![0, 3, 4, 7]
        );
        assert!(
            order(
                "'foo'",
                &[
                    Str::lit("foo"),
                    Str::lit("FOO"),
                    Str::lit("Foo"),
                    Str::lit("xFoo"),
                    Str::lit("_FOO_")
                ]
            ) == vec![0, 2, 1, 4]
        );
        assert!(
            order(
                "'Foo'",
                &[
                    Str::lit("foo"),
                    Str::lit("FOO"),
                    Str::lit("Foo"),
                    Str::lit("xFoo"),
                    Str::lit("_FOO_")
                ]
            ) == vec![2]
        );
        let elines: [Str; 10] = [
            Str::lit("foo bar"),
            Str::lit("bar foo"),
            Str::lit("foobar"),
            Str::lit("fxoxo bxaxr"),
            Str::lit("foo\\ bar"),
            Str::lit("foo\\tbar"),
            Str::lit("foo\\"),
            Str::lit("x foo bar y"),
            Str::lit("xfoo bar"),
            Str::lit("foo barx"),
        ];
        assert!(order_mode("foo\\ bar", &elines, QueryMode::Exact) == vec![0, 9, 7, 8]);
        assert!(order("'foo\\ bar", &elines) == vec![0, 9, 7, 8]);
        assert!(order("'foo\\ bar'", &elines) == vec![0, 7]);
        assert!(order("^foo\\ bar$", &elines) == vec![0]);
        assert!(order_mode("foo\\\\ bar", &elines, QueryMode::Exact) == vec![4]);
        assert!(order_mode("foo\\tbar", &elines, QueryMode::Exact) == vec![5]);
        assert!(order_mode("foo\\", &elines, QueryMode::Exact) == vec![6, 4, 5]);
        assert!(
            order(
                "!foo\\ bar",
                &[
                    Str::lit("foo bar"),
                    Str::lit("bar foo"),
                    Str::lit("fxoxo bxaxr")
                ]
            ) == vec![1, 2]
        );
        assert!(
            order(
                "!'foo\\ bar",
                &[
                    Str::lit("foo bar"),
                    Str::lit("bar foo"),
                    Str::lit("fxoxo bxaxr")
                ]
            ) == vec![1]
        );
        assert!(
            order(
                "foo\\ bar",
                &[
                    Str::lit("foo bar"),
                    Str::lit("bar foo"),
                    Str::lit("foobar"),
                    Str::lit("fxoxo bxaxr")
                ]
            ) == vec![0, 3]
        );
        Ok(())
    });
}

// ── 6. Anchored matching, KMP fallback, and AnchorSlot ownership ─────────────────────────────────
pub(crate) const ANCHOR_PINS: [AnchorPin; 15] = [
    AnchorPin {
        needle: "foo",
        line: "foo",
        fold: CaseFold::Sensitive,
        anchor: Anchor::Exact,
        score: Some(120),
    },
    AnchorPin {
        needle: "foo",
        line: "FOO",
        fold: CaseFold::Fold,
        anchor: Anchor::Exact,
        score: Some(117),
    },
    AnchorPin {
        needle: "foo",
        line: "src/foo",
        fold: CaseFold::Sensitive,
        anchor: Anchor::Exact,
        score: Some(114),
    },
    AnchorPin {
        needle: "foo",
        line: "foobar",
        fold: CaseFold::Sensitive,
        anchor: Anchor::Prefix,
        score: Some(120),
    },
    AnchorPin {
        needle: "foo",
        line: "FOObar",
        fold: CaseFold::Fold,
        anchor: Anchor::Prefix,
        score: Some(117),
    },
    AnchorPin {
        needle: "foo",
        line: "xfoo",
        fold: CaseFold::Fold,
        anchor: Anchor::Prefix,
        score: None,
    },
    AnchorPin {
        needle: "bar",
        line: "foobar",
        fold: CaseFold::Sensitive,
        anchor: Anchor::Suffix,
        score: Some(104),
    },
    AnchorPin {
        needle: "bar",
        line: "foo/bar",
        fold: CaseFold::Fold,
        anchor: Anchor::Suffix,
        score: Some(114),
    },
    AnchorPin {
        needle: "bar",
        line: "fooBAR",
        fold: CaseFold::Fold,
        anchor: Anchor::Suffix,
        score: Some(110),
    },
    AnchorPin {
        needle: "bar",
        line: "barx",
        fold: CaseFold::Sensitive,
        anchor: Anchor::Suffix,
        score: None,
    },
    AnchorPin {
        needle: "foo",
        line: "FOO",
        fold: CaseFold::Fold,
        anchor: Anchor::Whole,
        score: Some(117),
    },
    AnchorPin {
        needle: "foo",
        line: "FOO",
        fold: CaseFold::Sensitive,
        anchor: Anchor::Whole,
        score: None,
    },
    AnchorPin {
        needle: "foo",
        line: "foo ",
        fold: CaseFold::Fold,
        anchor: Anchor::Whole,
        score: None,
    },
    AnchorPin {
        needle: "",
        line: "foo",
        fold: CaseFold::Fold,
        anchor: Anchor::Exact,
        score: None,
    },
    AnchorPin {
        needle: "k",
        line: "10\u{212a}!",
        fold: CaseFold::Fold,
        anchor: Anchor::Exact,
        score: Some(47),
    },
];

pub(crate) const EXACT_AT_PINS: [ExactAtPin; 27] = [
    ExactAtPin {
        needle: "fuzz",
        line: "src/fuzzy/fuzzy.blood",
        mode: CaseMode::Smart,
        want: Some(4),
    },
    ExactAtPin {
        needle: "fuzz",
        line: "src/FUZZY",
        mode: CaseMode::Smart,
        want: Some(4),
    },
    ExactAtPin {
        needle: "FUZZ",
        line: "src/fuzzy",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "FUZZ",
        line: "src/FUZZY",
        mode: CaseMode::Smart,
        want: Some(4),
    },
    ExactAtPin {
        needle: "FUZZ",
        line: "src/fuzzy",
        mode: CaseMode::Insensitive,
        want: Some(4),
    },
    ExactAtPin {
        needle: "zzz",
        line: "src/fuzzy",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "path",
        line: "a path",
        mode: CaseMode::Smart,
        want: Some(2),
    },
    ExactAtPin {
        needle: "",
        line: "abc",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "é",
        line: "café",
        mode: CaseMode::Smart,
        want: Some(3),
    },
    ExactAtPin {
        needle: "aBcD",
        line: "xAbCd",
        mode: CaseMode::Insensitive,
        want: Some(1),
    },
    ExactAtPin {
        needle: "aBcD",
        line: "xAbCd",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "cD",
        line: "aBcD",
        mode: CaseMode::Insensitive,
        want: Some(2),
    },
    ExactAtPin {
        needle: "{a",
        line: "[a",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "[a",
        line: "{a",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "{",
        line: "[",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "{a",
        line: "[a{a",
        mode: CaseMode::Smart,
        want: Some(2),
    },
    ExactAtPin {
        needle: "{A",
        line: "[a",
        mode: CaseMode::Insensitive,
        want: None,
    },
    ExactAtPin {
        needle: "{A",
        line: "{a",
        mode: CaseMode::Insensitive,
        want: Some(0),
    },
    ExactAtPin {
        needle: "@b",
        line: "`b",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "`b",
        line: "@b",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "@b",
        line: "`b@b",
        mode: CaseMode::Smart,
        want: Some(2),
    },
    ExactAtPin {
        needle: "\\x",
        line: "|x",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "|x",
        line: "\\x",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "\\x",
        line: "|x\\x",
        mode: CaseMode::Smart,
        want: Some(2),
    },
    ExactAtPin {
        needle: "éa",
        line: "\u{3042}a",
        mode: CaseMode::Smart,
        want: None,
    },
    ExactAtPin {
        needle: "az",
        line: "AZ",
        mode: CaseMode::Smart,
        want: Some(0),
    },
    ExactAtPin {
        needle: "ZA",
        line: "za",
        mode: CaseMode::Insensitive,
        want: Some(0),
    },
];

pub(crate) const BOUNDARY_PINS: [BoundaryPin; 27] = [
    BoundaryPin {
        needle: "foo",
        line: "foo",
        fold: CaseFold::Sensitive,
        score: Some(120),
        start: 0,
        end: 3,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo_bar",
        fold: CaseFold::Sensitive,
        score: Some(120),
        start: 0,
        end: 3,
    },
    BoundaryPin {
        needle: "foo",
        line: "_foo",
        fold: CaseFold::Sensitive,
        score: Some(112),
        start: 1,
        end: 4,
    },
    BoundaryPin {
        needle: "foo",
        line: "(foo)",
        fold: CaseFold::Sensitive,
        score: Some(104),
        start: 1,
        end: 4,
    },
    BoundaryPin {
        needle: "foo",
        line: "xfoo foo",
        fold: CaseFold::Sensitive,
        score: Some(112),
        start: 5,
        end: 8,
    },
    BoundaryPin {
        needle: "foo",
        line: "xfoo_foo",
        fold: CaseFold::Sensitive,
        score: Some(112),
        start: 5,
        end: 8,
    },
    BoundaryPin {
        needle: "foo",
        line: "xfoo_bar",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo2",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "2foo",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "FOO",
        fold: CaseFold::Fold,
        score: Some(117),
        start: 0,
        end: 3,
    },
    BoundaryPin {
        needle: "foo",
        line: "xFOO Foo",
        fold: CaseFold::Fold,
        score: Some(111),
        start: 5,
        end: 8,
    },
    BoundaryPin {
        needle: "foo",
        line: "éfoo",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "fooé",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "éfoo",
        fold: CaseFold::Fold,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "fooé",
        fold: CaseFold::Fold,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "éfoo foo",
        fold: CaseFold::Sensitive,
        score: Some(112),
        start: 6,
        end: 9,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{00b2}",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{2160}",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{0661}",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{4e2d}",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{0301}",
        fold: CaseFold::Sensitive,
        score: Some(120),
        start: 0,
        end: 3,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{24d0}",
        fold: CaseFold::Sensitive,
        score: Some(120),
        start: 0,
        end: 3,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{0345}",
        fold: CaseFold::Sensitive,
        score: Some(120),
        start: 0,
        end: 3,
    },
    BoundaryPin {
        needle: "foo",
        line: "foo\u{1df40}",
        fold: CaseFold::Sensitive,
        score: None,
        start: 0,
        end: 0,
    },
    BoundaryPin {
        needle: "a-a",
        line: "xa-a-a",
        fold: CaseFold::Sensitive,
        score: Some(112),
        start: 3,
        end: 6,
    },
    BoundaryPin {
        needle: "-",
        line: "a-b _-_ c",
        fold: CaseFold::Sensitive,
        score: Some(56),
        start: 5,
        end: 6,
    },
    BoundaryPin {
        needle: "a",
        line: "ba a",
        fold: CaseFold::Fold,
        score: Some(56),
        start: 3,
        end: 4,
    },
];

#[test]
fn anchored_slot_oneshot_and_exact_at_match_the_scalar_anchor_oracle_on_seeded_inputs() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let mut m = Matcher::new(CaseMode::Sensitive);
        let syms: [Sym<'_>; 19] = [
            Sym {
                bytes: b"a",
                role: SymRole::FoldA,
            },
            Sym {
                bytes: b"A",
                role: SymRole::FoldA,
            },
            Sym {
                bytes: b"s",
                role: SymRole::FoldS,
            },
            Sym {
                bytes: b"S",
                role: SymRole::FoldS,
            },
            Sym {
                bytes: b"k",
                role: SymRole::FoldK,
            },
            Sym {
                bytes: b"K",
                role: SymRole::FoldK,
            },
            Sym {
                bytes: b"/",
                role: SymRole::Plain,
            },
            Sym {
                bytes: b"_",
                role: SymRole::Plain,
            },
            Sym {
                bytes: b" ",
                role: SymRole::Plain,
            },
            Sym {
                bytes: b"-",
                role: SymRole::Plain,
            },
            Sym {
                bytes: b"2",
                role: SymRole::Plain,
            },
            Sym {
                bytes: "é".as_bytes(),
                role: SymRole::FoldE,
            },
            Sym {
                bytes: "É".as_bytes(),
                role: SymRole::FoldE,
            },
            Sym {
                bytes: "\u{017f}".as_bytes(),
                role: SymRole::FoldS,
            },
            Sym {
                bytes: "\u{212a}".as_bytes(),
                role: SymRole::FoldK,
            },
            Sym {
                bytes: "日".as_bytes(),
                role: SymRole::Plain,
            },
            Sym {
                bytes: b"\xa9",
                role: SymRole::Invalid,
            },
            Sym {
                bytes: b"\xc3",
                role: SymRole::Invalid,
            },
            Sym {
                bytes: b"\xff",
                role: SymRole::Invalid,
            },
        ];
        for _ in 0..100u64 {
            let mut h_idx: [u64; 24] = [0u64; 24];
            let mut hb: Vec<u8> = Vec::with_capacity(64);
            let mut nb: Vec<u8> = Vec::with_capacity(24);
            let hl = t.pick(24);
            let mut utf8_ok = true;
            for j in 0..hl {
                let si = t.pick(syms.len() as u64);
                if matches!(syms[si as usize].role, SymRole::Invalid) {
                    utf8_ok = false;
                }
                h_idx[j as usize] = si;
                for &b in syms[si as usize].bytes.iter() {
                    hb.push(b);
                }
            }
            if hl > 0 && t.pick(10) < 7 {
                let nl = 1 + t.pick(hl.min(6));
                let start = t.pick(hl - nl + 1);
                for k in 0..nl {
                    push_fold_partner(
                        &mut t,
                        &syms,
                        syms[h_idx[(start + k) as usize] as usize],
                        &mut nb,
                    );
                }
            } else {
                let nl = 1 + t.pick(4);
                for _ in 0..nl {
                    let sym = syms[t.pick(syms.len() as u64) as usize];
                    if matches!(sym.role, SymRole::Invalid) {
                        utf8_ok = false;
                    }
                    for &b in sym.bytes.iter() {
                        nb.push(b);
                    }
                }
            }
            for &cf in ALL_FOLDS.iter() {
                for &anc in ALL_ANCHORS.iter() {
                    assert_anchor_all(&mut m, &nb, &hb, cf, anc);
                }
                if utf8_ok {
                    let ns = rt::text::from_utf8_lossy(&nb);
                    let ls = rt::text::from_utf8_lossy(&hb);
                    let mode: CaseMode = if matches!(cf, CaseFold::Fold) {
                        CaseMode::Insensitive
                    } else {
                        CaseMode::Sensitive
                    };
                    let want = ref_anchor_hit(&nb, &hb, cf, Anchor::Exact);
                    let want_at: Option<u64> = match want {
                        Some(h) => Some(h.start),
                        None => None,
                    };
                    assert!(exact_at(&ns, &ls, mode) == want_at);
                }
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn anchored_slot_oneshot_and_exact_at_pin_empty_needles_simd_lengths_and_tables() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Sensitive);
        for &mode in ALL_MODES.iter() {
            for &anc in ALL_ANCHORS.iter() {
                assert!(matches!(anchored("", "foo", mode, anc), None));
                assert!(matches!(anchored("", "", mode, anc), None));
                assert!(matches!(anchored("", "a/b", mode, anc), None));
            }
        }
        // SIMD edge lengths for exact_at (full-length shift, folded `ss`/`Ss` tail, and final byte).
        for &len in [15u64, 16, 17, 31, 32, 33, 63, 64, 65].iter() {
            let hay = rt::text(&[&"a", &repeat_str(len - 4, "x", "Ssz")]);
            assert!(exact_at(&hay, &hay, CaseMode::Insensitive) == Some(0));
            assert!(exact_at("ss", &hay, CaseMode::Insensitive) == Some(len - 3));
            assert!(matches!(exact_at("ss", &hay, CaseMode::Sensitive), None));
            assert!(
                exact_at(
                    &Str::from(&hay[(len - 1) as usize..len as usize]),
                    &hay,
                    CaseMode::Insensitive
                ) == Some(len - 1)
            );
        }
        // Pinned tables and edge cases.
        for p in ANCHOR_PINS.iter() {
            assert!(
                slot_score(p.needle.as_bytes(), p.line.as_bytes(), p.fold, p.anchor) == p.score,
                "{}",
                rt::text(&[&"anc ", &p.needle, &"/", &p.line])
            );
        }
        assert!(anchored("k", "10\u{212a}!", CaseMode::Insensitive, Anchor::Exact) == Some(47));
        for p in EXACT_AT_PINS.iter() {
            assert!(
                exact_at(p.needle, p.line, p.mode) == p.want,
                "{}",
                rt::text(&[&"exact_at ", &p.needle, &"/", &p.line])
            );
        }
        assert!(matches!(
            exact_offset(&[0xc3, 0x61], &[0xe3, 0x61], CaseFold::Fold),
            None
        ));
        assert!(matches!(
            exact_offset(&[0xe3, 0x61], &[0xc3, 0x61], CaseFold::Fold),
            None
        ));
        assert!(exact_offset(&[0xc3, 0x61], &[0xe3, 0x61, 0xc3, 0x61], CaseFold::Fold) == Some(2));
        for p in BOUNDARY_PINS.iter() {
            let want_sp: Option<ByteSpan> = if matches!(p.score, Some(_)) {
                Some(ByteSpan {
                    start: p.start,
                    end: p.end,
                })
            } else {
                None
            };
            assert!(
                slot_score(
                    p.needle.as_bytes(),
                    p.line.as_bytes(),
                    p.fold,
                    Anchor::Boundary
                ) == p.score,
                "{}",
                rt::text(&[&"bnd sc ", &p.needle, &"/", &p.line])
            );
            assert!(
                slot_span(
                    p.needle.as_bytes(),
                    p.line.as_bytes(),
                    p.fold,
                    Anchor::Boundary
                ) == want_sp,
                "{}",
                rt::text(&[&"bnd sp ", &p.needle, &"/", &p.line])
            );
        }
        assert!(
            slot_span(
                b"k",
                "10\u{212a}!".as_bytes(),
                CaseFold::Fold,
                Anchor::Exact
            ) == (Some(ByteSpan { start: 2, end: 5 }))
        );
        assert!(
            slot_span(
                b"k",
                "10\u{212a}".as_bytes(),
                CaseFold::Fold,
                Anchor::Suffix
            ) == (Some(ByteSpan { start: 2, end: 5 }))
        );
        assert!(
            slot_span(b"k", "\u{212a}x".as_bytes(), CaseFold::Fold, Anchor::Prefix)
                == (Some(ByteSpan { start: 0, end: 3 }))
        );
        assert!(
            slot_span(b"k", "\u{212a}".as_bytes(), CaseFold::Fold, Anchor::Whole)
                == (Some(ByteSpan { start: 0, end: 3 }))
        );
        assert!(matches!(
            slot_span(b"sss", "\u{017f}".as_bytes(), CaseFold::Fold, Anchor::Exact),
            None
        ));
        assert!(matches!(
            slot_score(
                b"kkkk",
                "\u{212a}".as_bytes(),
                CaseFold::Fold,
                Anchor::Exact
            ),
            None
        ));
        assert!(matches!(
            slot_score(
                b"k",
                "10\u{212a}!".as_bytes(),
                CaseFold::Fold,
                Anchor::Boundary
            ),
            None
        ));
        assert!(
            slot_score(
                b"k",
                " \u{212a}!".as_bytes(),
                CaseFold::Fold,
                Anchor::Boundary
            ) == Some(55)
        );
        assert!(
            slot_span(
                b"k",
                "10\u{212a} \u{212a}!".as_bytes(),
                CaseFold::Fold,
                Anchor::Boundary
            ) == (Some(ByteSpan { start: 6, end: 9 }))
        );
        assert!(
            slot_span(
                b"s",
                "\u{017f}s \u{017f}".as_bytes(),
                CaseFold::Fold,
                Anchor::Boundary
            ) == (Some(ByteSpan { start: 4, end: 6 }))
        );
        assert!(
            slot_span(b"s", "\u{017f}".as_bytes(), CaseFold::Fold, Anchor::Prefix)
                == (Some(ByteSpan { start: 0, end: 2 }))
        );
        assert!(
            slot_span(
                "é".as_bytes(),
                "xé É_b".as_bytes(),
                CaseFold::Fold,
                Anchor::Boundary
            ) == (Some(ByteSpan { start: 4, end: 6 }))
        );
        assert!(matches!(
            slot_span(
                "é".as_bytes(),
                "xé É_b".as_bytes(),
                CaseFold::Sensitive,
                Anchor::Boundary
            ),
            None
        ));
        // Malformed UTF-8 adjacent boundaries and decoded-unit isolation across both fold settings.
        for &cf in ALL_FOLDS.iter() {
            assert!(
                slot_span(
                    b"foo",
                    &[0xA9, b'f', b'o', b'o', 0xFF],
                    cf,
                    Anchor::Boundary
                ) == (Some(ByteSpan { start: 1, end: 4 }))
            );
            assert!(matches!(
                slot_span(
                    b"foo",
                    &[0xC3, 0xA9, b'f', b'o', b'o'],
                    cf,
                    Anchor::Boundary
                ),
                None
            ));
            assert!(
                slot_span(b"foo", &[0xC3, b'f', b'o', b'o'], cf, Anchor::Boundary)
                    == (Some(ByteSpan { start: 1, end: 4 }))
            );
            assert!(
                slot_span(&[0xA9], &[b'a', 0xA9, b'_', 0xA9], cf, Anchor::Boundary)
                    == (Some(ByteSpan { start: 3, end: 4 }))
            );
            let sp01 = ByteSpan { start: 0, end: 1 };
            let sp12 = ByteSpan { start: 1, end: 2 };
            let sp23 = ByteSpan { start: 2, end: 3 };
            let all01 = AnchorPins {
                exact: Some(sp01),
                boundary: Some(sp01),
                prefix: Some(sp01),
                suffix: Some(sp01),
                whole: Some(sp01),
            };
            assert_anchor_pins(
                &mut m,
                b"\xa9",
                "é".as_bytes(),
                cf,
                &AnchorPins {
                    exact: None,
                    boundary: None,
                    prefix: None,
                    suffix: None,
                    whole: None,
                },
            );
            assert_anchor_pins(
                &mut m,
                b"\xc3",
                "é".as_bytes(),
                cf,
                &AnchorPins {
                    exact: None,
                    boundary: None,
                    prefix: None,
                    suffix: None,
                    whole: None,
                },
            );
            assert_anchor_pins(&mut m, b"\xa9", b"\xa9", cf, &all01);
            assert_anchor_pins(&mut m, b"\xc3", b"\xc3", cf, &all01);
            assert_anchor_pins(
                &mut m,
                b"\xa9",
                b"a\xa9b",
                cf,
                &AnchorPins {
                    exact: Some(sp12),
                    boundary: None,
                    prefix: None,
                    suffix: None,
                    whole: None,
                },
            );
            assert_anchor_pins(
                &mut m,
                b"\xc3",
                b"a\xc3b",
                cf,
                &AnchorPins {
                    exact: Some(sp12),
                    boundary: None,
                    prefix: None,
                    suffix: None,
                    whole: None,
                },
            );
            assert_anchor_pins(
                &mut m,
                b"\xc3",
                b"\xc3\xa9\xc3",
                cf,
                &AnchorPins {
                    exact: Some(sp23),
                    suffix: Some(sp23),
                    boundary: None,
                    prefix: None,
                    whole: None,
                },
            );
            assert_anchor_pins(
                &mut m,
                b"\xa9",
                b"\xa9\xc3\xa9",
                cf,
                &AnchorPins {
                    exact: Some(sp01),
                    prefix: Some(sp01),
                    boundary: None,
                    suffix: None,
                    whole: None,
                },
            );
        }
        assert!(matches!(
            slot_score(b"\xa9", "é".as_bytes(), CaseFold::Sensitive, Anchor::Suffix),
            None
        ));
        assert!(slot_score(b"\xa9", b"a\xa9b", CaseFold::Sensitive, Anchor::Exact) == Some(48));
        assert!(matches!(
            exact_offset(b"A\xa9", b"a\xa9", CaseFold::Sensitive),
            None
        ));
        assert!(matches!(
            slot_span(b"A\xa9", b"a\xa9", CaseFold::Sensitive, Anchor::Whole),
            None
        ));
        assert!(
            slot_span(b"A\xa9", b"a\xa9", CaseFold::Fold, Anchor::Whole)
                == (Some(ByteSpan { start: 0, end: 2 }))
        );
        // Anchored bonus exceeds contiguous fuzzy match by ANCHOR_BONUS across word lengths.
        let mut ms = Matcher::new(CaseMode::Smart);
        for &len in [1u64, 4, 9, 10, 20, 40].iter() {
            let w = repeat_str(len, "a", "");
            let Some(fz) = ms.score_only(w.as_bytes(), w.as_bytes()) else {
                assert!(false);
                break;
            };
            for &anc in [Anchor::Exact, Anchor::Prefix, Anchor::Suffix, Anchor::Whole].iter() {
                assert!(anchored(&w, &w, CaseMode::Smart, anc) == Some(fz + ANCHOR_BONUS));
            }
        }
        let tl: [Str; 2] = [Str::lit("test/x"), Str::lit("x/test")];
        let rf = ms.rank_lines("test", &tl, 0, QueryMode::Fuzzy);
        let re = ms.rank_lines("'test", &tl, 0, QueryMode::Fuzzy);
        assert_eq!(rf.len() as u64, 2);
        assert_eq!(re.len() as u64, 2);
        assert!(re[0].score > rf[0].score);
        assert!(order("^test", &tl) == vec![0]);
        assert!(order("test$", &tl) == vec![1]);
        assert!(
            order(
                "'fzz",
                &[Str::lit("f_z_z"), Str::lit("fzz"), Str::lit("/fzz")]
            ) == vec![1, 2]
        );
        // Long line exact match at offset 16384.
        let long16 = repeat_str(16384, "a", "needle");
        assert!(exact_at("needle", &long16, CaseMode::Smart) == Some(16384));
        assert!(exact_at("needle", &long16, CaseMode::Insensitive) == Some(16384));
        assert!(matches!(
            exact_at("needles", &long16, CaseMode::Smart),
            None
        ));
        Ok(())
    });
}

#[test]
fn anchored_kmp_fallback_exact_kmp_cut_and_anchorslot_ownership_hold() {
    rt::testing::check(|| {
        // Adversarial repetitive ASCII, Unicode, and malformed UTF-8 KMP fallback.
        let h_rep = repeat_str(32768, "a", "Ba");
        let n_rep = repeat_str(8192, "a", "ba");
        assert!(exact_offset(n_rep.as_bytes(), h_rep.as_bytes(), CaseFold::Fold) == Some(24576));
        assert!(matches!(
            exact_offset(
                n_rep.as_bytes(),
                repeat_str(32768, "a", "").as_bytes(),
                CaseFold::Fold
            ),
            None
        ));
        let mut multi: Vec<u8> = vec![b'a'; 900];
        multi[400] = b'B';
        multi[700] = b'b';
        assert!(
            exact_offset(
                repeat_str(100, "a", "ba").as_bytes(),
                &multi,
                CaseFold::Fold
            ) == Some(300)
        );
        assert!(
            exact_offset(
                repeat_str(100, "É", "Ü").as_bytes(),
                repeat_str(800, "é", "ü").as_bytes(),
                CaseFold::Fold
            ) == Some(1400)
        );
        let mut kmp_h = repeat_bytes(200, b"\xc3\xa9", b"");
        for _ in 0..200u64 {
            rt::push_byte(&mut kmp_h, 0xA9);
        }
        rt::push_byte(&mut kmp_h, 0xC3);
        let kmp_n = repeat_bytes(50, b"\xa9", b"\xc3");
        assert!(exact_offset(&kmp_n, &kmp_h, CaseFold::Sensitive) == Some(550));
        assert!(exact_offset(&kmp_n, &kmp_h, CaseFold::Fold) == Some(550));
        assert!(
            slot_span(&kmp_n, &kmp_h, CaseFold::Sensitive, Anchor::Exact)
                == (Some(ByteSpan {
                    start: 550,
                    end: 601
                }))
        );
        // Boundary KMP continues past repeated non-boundary matches.
        let an = repeat_str(40, "a", "");
        let ah_miss = repeat_str(400, "a", "");
        let ah_hit = rt::text(&[&ah_miss, &" ", &an]);
        for &cf in ALL_FOLDS.iter() {
            assert!(matches!(
                slot_span(an.as_bytes(), ah_miss.as_bytes(), cf, Anchor::Boundary),
                None
            ));
            assert!(
                slot_span(an.as_bytes(), ah_hit.as_bytes(), cf, Anchor::Boundary)
                    == (Some(ByteSpan {
                        start: 401,
                        end: 441
                    }))
            );
        }
        assert!(order(&rt::text(&[&"'", &an, &"'"]), &[ah_miss, ah_hit]) == vec![1]);
        let un = repeat_str(40, "é", "");
        let uh_miss = repeat_str(300, "é", "");
        let uh_hit = rt::text(&[&uh_miss, &" ", &repeat_str(40, "É", "")]);
        assert!(matches!(
            slot_span(
                un.as_bytes(),
                uh_miss.as_bytes(),
                CaseFold::Fold,
                Anchor::Boundary
            ),
            None
        ));
        assert!(
            slot_span(
                un.as_bytes(),
                uh_hit.as_bytes(),
                CaseFold::Fold,
                Anchor::Boundary
            ) == (Some(ByteSpan {
                start: 601,
                end: 681
            }))
        );
        assert!(matches!(
            slot_span(
                un.as_bytes(),
                uh_hit.as_bytes(),
                CaseFold::Sensitive,
                Anchor::Boundary
            ),
            None
        ));
        assert!(order(&rt::text(&[&"'", &un, &"'"]), &[uh_miss, uh_hit]) == vec![1]);
        // Long case-sensitive near-miss past EXACT_KMP_CUT (65536 vs 131072) and cutoff 64 vs 65.
        let n_long = repeat_pair(32768, b'A', b'B', 65520, 0);
        let h_long_miss = repeat_pair(65536, b'A', b'B', 131072, 0);
        let h_long_hit = wrap_mid_and_bnd(&n_long);
        for &boundary in [false, true].iter() {
            let (hit, resume) =
                find_exact_ascii_core(h_long_miss.as_bytes(), n_long.as_bytes(), boundary);
            assert!(matches!(hit, None));
            assert_eq!(resume, 0);
        }
        assert!(matches!(
            oneshot_span(
                n_long.as_bytes(),
                h_long_miss.as_bytes(),
                CaseFold::Sensitive,
                Anchor::Boundary
            ),
            None
        ));
        assert!(matches!(
            oneshot_span(
                n_long.as_bytes(),
                h_long_miss.as_bytes(),
                CaseFold::Sensitive,
                Anchor::Exact
            ),
            None
        ));
        assert!(matches!(
            oneshot_score(
                n_long.as_bytes(),
                h_long_miss.as_bytes(),
                CaseFold::Sensitive,
                Anchor::Boundary
            ),
            None
        ));
        assert!(matches!(
            oneshot_score(
                n_long.as_bytes(),
                h_long_miss.as_bytes(),
                CaseFold::Sensitive,
                Anchor::Exact
            ),
            None
        ));
        assert!(matches!(
            exact_at(&n_long, &h_long_miss, CaseMode::Sensitive),
            None
        ));
        assert!(
            oneshot_span(
                n_long.as_bytes(),
                h_long_hit.as_bytes(),
                CaseFold::Sensitive,
                Anchor::Exact
            ) == (Some(ByteSpan {
                start: 1,
                end: 65537
            }))
        );
        assert!(
            oneshot_span(
                n_long.as_bytes(),
                h_long_hit.as_bytes(),
                CaseFold::Sensitive,
                Anchor::Boundary
            ) == (Some(ByteSpan {
                start: 65538,
                end: 131074
            }))
        );
        assert!(exact_at(&n_long, &h_long_hit, CaseMode::Sensitive) == Some(1));
        let mut m = Matcher::new(CaseMode::Sensitive);
        let long_lines: [Str; 3] = [h_long_miss.clone(), h_long_miss, h_long_hit];
        let rl_bnd = m.rank_lines(
            &rt::text(&[&"'", &n_long, &"'"]),
            &long_lines,
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(rl_bnd.len() as u64, 1);
        assert_eq!(rl_bnd[0].index, 2);
        assert_eq!(m.q_lps.len() as u64, n_long.len() as u64);
        let rl_ex = m.rank_lines(
            &rt::text(&[&"'", &n_long]),
            &long_lines,
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(rl_ex.len() as u64, 1);
        assert_eq!(rl_ex[0].index, 2);
        assert_eq!(m.q_lps.len() as u64, n_long.len() as u64);
        assert!(rl_bnd[0].score > rl_ex[0].score);
        let n64 = repeat_pair(32, b'A', b'B', 48, 0);
        let n65 = repeat_pair(32, b'A', b'B', 48, b'A');
        let n65_lo = repeat_pair(32, b'a', b'b', 48, b'a');
        let h64_short = repeat_pair(32, b'A', b'B', 64, 0);
        let h_miss = repeat_pair(128, b'A', b'B', 256, 0);
        let h64_hit = wrap_mid_and_bnd(&n64);
        let h65_mid = rt::text(&[&"A", &n65, &"B"]);
        let h65_hit = wrap_mid_and_bnd(&n65);
        assert_eq!(n64.len() as u64, EXACT_KMP_CUT);
        assert_eq!(n65.len() as u64, EXACT_KMP_CUT + 1);
        for &boundary in [false, true].iter() {
            let (hm64, rm64) = find_exact_ascii_core(h_miss.as_bytes(), n64.as_bytes(), boundary);
            assert!(matches!(hm64, None));
            assert_eq!(rm64, h_miss.len() as u64 + 1);
            let (hm65, rm65) = find_exact_ascii_core(h_miss.as_bytes(), n65.as_bytes(), boundary);
            assert!(matches!(hm65, None));
            assert_eq!(rm65, 0);
            let (hs65, rs65) =
                find_exact_ascii_core(h64_short.as_bytes(), n65.as_bytes(), boundary);
            assert!(matches!(hs65, None));
            assert_eq!(rs65, h64_short.len() as u64 + 1);
        }
        let (he64, re64) = find_exact_ascii_core(h64_hit.as_bytes(), n64.as_bytes(), false);
        assert!(he64 == Some(1));
        assert_eq!(re64, h64_hit.len() as u64 + 1);
        let (hb64, rb64) = find_exact_ascii_core(h64_hit.as_bytes(), n64.as_bytes(), true);
        assert!(hb64 == Some(66));
        assert_eq!(rb64, h64_hit.len() as u64 + 1);
        let r64_b = m.rank_lines(
            &rt::text(&[&"'", &n64, &"'"]),
            &[h_miss.clone(), h64_hit.clone()],
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(r64_b.len() as u64, 1);
        assert_eq!(r64_b[0].index, 1);
        assert_eq!(m.q_lps.len() as u64, 0);
        let r64_e = m.rank_lines(
            &rt::text(&[&"'", &n64]),
            &[h_miss.clone(), h64_hit],
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(r64_e.len() as u64, 1);
        assert_eq!(r64_e[0].index, 1);
        assert_eq!(m.q_lps.len() as u64, 0);
        assert_eq!(
            m.rank_lines(
                &rt::text(&[&"'", &n65, &"'"]),
                &[h64_short.clone()],
                0,
                QueryMode::Fuzzy
            )
            .len() as u64,
            0
        );
        assert_eq!(m.q_lps.len() as u64, 0);
        assert_eq!(
            m.rank_lines(&n65, &[h64_short], 0, QueryMode::Exact).len() as u64,
            0
        );
        assert_eq!(m.q_lps.len() as u64, 0);
        let lines65: [Str; 4] = [h_miss, n65_lo, h65_mid, h65_hit];
        let r65_b = m.rank_lines(
            &rt::text(&[&"'", &n65, &"'"]),
            &lines65,
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(r65_b.len() as u64, 1);
        assert_eq!(r65_b[0].index, 3);
        assert_eq!(m.q_lps.len() as u64, 65);
        let r65_e = m.rank_lines(&n65, &lines65, 0, QueryMode::Exact);
        assert_eq!(r65_e.len() as u64, 2);
        assert_eq!(r65_e[0].index, 2);
        assert_eq!(r65_e[1].index, 3);
        assert_eq!(m.q_lps.len() as u64, 65);
        // AnchorSlot owns its needle and KMP tables across distinct matchers and rank_lines calls.
        let slot64 = AnchorSlot::new(n64.as_bytes(), CaseFold::Sensitive);
        let slot65 = AnchorSlot::new(n65.as_bytes(), CaseFold::Sensitive);
        assert_eq!(slot64.lps.len() as u64, 0);
        assert_eq!(slot64.uni_nf.len() as u64, 0);
        assert_eq!(slot65.lps.len() as u64, 65);
        assert_eq!(slot65.uni_nf.len() as u64, 0);
        let want_mid = oneshot_score(
            n65.as_bytes(),
            lines65[2].as_bytes(),
            CaseFold::Sensitive,
            Anchor::Exact,
        );
        for _ in 0..8u64 {
            assert!(m.anchored_score(&slot65, lines65[2].as_bytes(), Anchor::Exact) == want_mid);
        }
        assert_eq!(m.q_lps.len() as u64, 65);
        let mut fresh = Matcher::new(CaseMode::Sensitive);
        assert!(fresh.anchored_score(&slot65, lines65[2].as_bytes(), Anchor::Exact) == want_mid);
        assert_eq!(fresh.q_lps.len() as u64, 0);
        let mut ma = Matcher::new(CaseMode::Sensitive);
        let mut mb = Matcher::new(CaseMode::Insensitive);
        let n65_a = repeat_str(65, "a", "");
        let n67_a = repeat_str(67, "a", "");
        let h66_b = repeat_str(66, "a", "b");
        let n65_ab = repeat_str(64, "a", "b");
        let n65_up = repeat_str(65, "A", "");
        let slot_a = AnchorSlot::new(n65_a.as_bytes(), CaseFold::Sensitive);
        let slot_a67 = AnchorSlot::new(n67_a.as_bytes(), CaseFold::Sensitive);
        let slot_ab = AnchorSlot::new(n65_ab.as_bytes(), CaseFold::Sensitive);
        let slot_fa = AnchorSlot::new(n65_a.as_bytes(), CaseFold::Fold);
        assert_eq!(slot_a.lps.len() as u64, 65);
        assert_eq!(slot_a67.lps.len() as u64, 67);
        assert_eq!(slot_ab.lps.len() as u64, 65);
        assert_eq!(slot_fa.lps.len() as u64, 65);
        let want_a = oneshot_score(
            n65_a.as_bytes(),
            h66_b.as_bytes(),
            CaseFold::Sensitive,
            Anchor::Exact,
        );
        assert!(matches!(want_a, Some(_)));
        assert!(ma.anchored_score(&slot_a, h66_b.as_bytes(), Anchor::Exact) == want_a);
        assert!(matches!(
            ma.anchored_score(&slot_a67, h66_b.as_bytes(), Anchor::Exact),
            None
        ));
        assert!(
            ma.anchored_score(&slot_a67, n67_a.as_bytes(), Anchor::Exact)
                == oneshot_score(
                    n67_a.as_bytes(),
                    n67_a.as_bytes(),
                    CaseFold::Sensitive,
                    Anchor::Exact
                )
        );
        assert!(
            ma.anchored_span(&slot_ab, h66_b.as_bytes(), Anchor::Exact)
                == (Some(ByteSpan { start: 2, end: 67 }))
        );
        assert!(matches!(
            ma.anchored_span(&slot_ab, n65_a.as_bytes(), Anchor::Exact),
            None
        ));
        // Cross-matcher reuse honors the slot's own fold flag.
        assert!(matches!(
            mb.anchored_span(&slot_a, n65_up.as_bytes(), Anchor::Exact),
            None
        ));
        assert!(mb.anchored_score(&slot_a, h66_b.as_bytes(), Anchor::Exact) == want_a);
        assert!(
            mb.anchored_span(&slot_fa, n65_up.as_bytes(), Anchor::Exact)
                == (Some(ByteSpan { start: 0, end: 65 }))
        );
        assert_eq!(ma.q_lps.len() as u64, 0);
        assert_eq!(ma.q_nf.len() as u64, 0);
        assert_eq!(mb.q_lps.len() as u64, 0);
        assert_eq!(mb.q_nf.len() as u64, 0);
        // Empty and short lines reject without KMP; folded s/k builds both ASCII and Unicode tables.
        let slot_empty = AnchorSlot::new(b"", CaseFold::Sensitive);
        assert_eq!(slot_empty.needle.len() as u64, 0);
        assert_eq!(slot_empty.lps.len() as u64, 0);
        assert!(matches!(
            ma.anchored_span(&slot_empty, h66_b.as_bytes(), Anchor::Exact),
            None
        ));
        for &slen in [5u64, 21, 22, 64].iter() {
            assert!(matches!(
                ma.anchored_span(
                    &slot_fa,
                    repeat_str(slen, "a", "").as_bytes(),
                    Anchor::Exact
                ),
                None
            ));
        }
        let k64_kv = repeat_str(64, "k", "\u{212a}");
        let k_miss = repeat_str(130, "k", "\u{212a}x");
        let slot_k65 = AnchorSlot::new(repeat_str(65, "k", "").as_bytes(), CaseFold::Fold);
        assert_eq!(slot_k65.lps.len() as u64, 130);
        assert_eq!(slot_k65.uni_nf.len() as u64, 65);
        assert!(matches!(
            ma.anchored_span(&slot_k65, repeat_str(64, "a", "").as_bytes(), Anchor::Exact),
            None
        ));
        assert!(
            ma.anchored_span(&slot_k65, k64_kv.as_bytes(), Anchor::Exact)
                == (Some(ByteSpan { start: 0, end: 67 }))
        );
        assert!(matches!(
            ma.anchored_span(&slot_k65, k_miss.as_bytes(), Anchor::Boundary),
            None
        ));
        assert!(
            ma.anchored_span(
                &slot_k65,
                rt::text(&[&k_miss, &" ", &k64_kv]).as_bytes(),
                Anchor::Boundary
            ) == (Some(ByteSpan {
                start: 135,
                end: 202
            }))
        );
        assert!(
            ma.anchored_span(
                &AnchorSlot::new("\u{212a}".as_bytes(), CaseFold::Fold),
                b"k",
                Anchor::Whole
            ) == (Some(ByteSpan { start: 0, end: 1 }))
        );
        assert!(matches!(
            ma.anchored_span(
                &AnchorSlot::new("\u{212a}".as_bytes(), CaseFold::Fold),
                b"",
                Anchor::Exact
            ),
            None
        ));
        assert!(matches!(
            ma.anchored_span(
                &AnchorSlot::new("\u{212a}\u{212a}".as_bytes(), CaseFold::Fold),
                b"k",
                Anchor::Exact
            ),
            None
        ));
        assert!(
            ma.anchored_span(
                &AnchorSlot::new("\u{212a}\u{212a}".as_bytes(), CaseFold::Fold),
                b"kk",
                Anchor::Exact
            ) == (Some(ByteSpan { start: 0, end: 2 }))
        );
        assert!(matches!(
            ma.anchored_span(
                &AnchorSlot::new("\u{212a}".as_bytes(), CaseFold::Sensitive),
                b"k",
                Anchor::Exact
            ),
            None
        ));
        assert!(
            ma.anchored_span(
                &AnchorSlot::new("\u{017f}".as_bytes(), CaseFold::Fold),
                b"s",
                Anchor::Exact
            ) == (Some(ByteSpan { start: 0, end: 1 }))
        );
        assert!(matches!(
            ma.anchored_span(
                &AnchorSlot::new(b"xxx", CaseFold::Fold),
                b"xx",
                Anchor::Exact
            ),
            None
        ));
        // Short slot tripping fast-scan budget restores Matcher scratch; Unicode KMP slots own their tables.
        let a16 = repeat_str(16, "a", "");
        let a200 = repeat_str(200, "a", "");
        let slot_a16 = AnchorSlot::new(a16.as_bytes(), CaseFold::Fold);
        assert_eq!(slot_a16.lps.len() as u64, 0);
        assert!(matches!(
            ma.anchored_span(&slot_a16, a200.as_bytes(), Anchor::Boundary),
            None
        ));
        assert!(
            ma.anchored_span(
                &slot_a16,
                rt::text(&[&a200, &" ", &a16]).as_bytes(),
                Anchor::Boundary
            ) == (Some(ByteSpan {
                start: 201,
                end: 217
            }))
        );
        assert_eq!(ma.q_lps.len() as u64, 0);
        assert_eq!(ma.q_nf.len() as u64, 0);
        let u65 = repeat_str(64, "é", "日");
        let u67 = repeat_str(66, "é", "z");
        let hu_miss = repeat_str(130, "é", "x");
        let hu_hit = repeat_str(130, "é", "日");
        let slot_u = AnchorSlot::new(u65.as_bytes(), CaseFold::Fold);
        let slot_u67 = AnchorSlot::new(u67.as_bytes(), CaseFold::Fold);
        assert_eq!(slot_u.uni_nf.len() as u64, 65);
        assert_eq!(slot_u.lps.len() as u64, 65);
        assert_eq!(slot_u67.uni_nf.len() as u64, 67);
        assert_eq!(slot_u67.lps.len() as u64, 67);
        assert!(matches!(
            ma.anchored_span(&slot_u, hu_miss.as_bytes(), Anchor::Exact),
            None
        ));
        assert!(matches!(
            ma.anchored_score(&slot_u67, hu_miss.as_bytes(), Anchor::Exact),
            None
        ));
        assert!(
            ma.anchored_span(&slot_u67, u67.as_bytes(), Anchor::Exact)
                == (Some(ByteSpan {
                    start: 0,
                    end: u67.len() as u64
                }))
        );
        assert!(
            ma.anchored_span(&slot_u, hu_hit.as_bytes(), Anchor::Exact)
                == (Some(ByteSpan {
                    start: 132,
                    end: 263
                }))
        );
        assert_eq!(ma.q_lps.len() as u64, 0);
        assert_eq!(ma.q_nf.len() as u64, 0);
        assert_eq!(
            ma.rank_lines(&n65_a, &[h66_b.clone()], 0, QueryMode::Exact)
                .len() as u64,
            1
        );
        assert_eq!(ma.q_lps.len() as u64, 65);
        assert!(ma.anchored_score(&slot_a, h66_b.as_bytes(), Anchor::Exact) == want_a);
        assert_eq!(ma.q_lps.len() as u64, 65);
        assert!(matches!(
            ma.anchored_span(&slot_a16, a200.as_bytes(), Anchor::Boundary),
            None
        ));
        assert_eq!(ma.q_lps.len() as u64, 65);
        assert_eq!(
            ma.rank_lines(
                "abc",
                &[Str::lit("xabcy"), Str::lit("zzz")],
                0,
                QueryMode::Fuzzy
            )
            .len() as u64,
            1
        );
        assert_eq!(ma.q_lps.len() as u64, 0);
        assert_eq!(ma.q_nf.len() as u64, 0);
        assert!(ma.anchored_score(&slot_a, h66_b.as_bytes(), Anchor::Exact) == want_a);
        assert_eq!(ma.q_lps.len() as u64, 0);
        assert!(
            ma.anchored_span(&slot_u, hu_hit.as_bytes(), Anchor::Exact)
                == (Some(ByteSpan {
                    start: 132,
                    end: 263
                }))
        );
        assert_eq!(ma.q_nf.len() as u64, 0);
        // Unicode suffix and KMP reuse across candidates in rank_lines.
        let rep_n = repeat_str(20, "é", "b");
        let rep_h = repeat_str(80, "É", "");
        let mut mk = Matcher::new(CaseMode::Insensitive);
        let rk = mk.rank_lines(
            &rep_n,
            &[rep_h.clone(), rt::text(&[&rep_h, &"B"]), rep_h],
            0,
            QueryMode::Exact,
        );
        assert_eq!(rk.len() as u64, 1);
        assert_eq!(rk[0].index, 1);
        assert_eq!(
            mk.rank_lines(
                "éa$",
                &[Str::lit("xxÉA"), Str::lit("xxÉAx"), Str::lit("éa")],
                0,
                QueryMode::Fuzzy
            )
            .len() as u64,
            2
        );
        Ok(())
    });
}

// ── 7. rank_lines model, sorting, tier ordering, and fast-path guards ────────────────────────────
#[test]
fn rank_lines_matches_the_filter_score_sort_model_on_seeded_queries_and_corpora() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let syms: [Str; 12] = [
            Str::lit("a"),
            Str::lit("b"),
            Str::lit("s"),
            Str::lit("k"),
            Str::lit("A"),
            Str::lit("/"),
            Str::lit("_"),
            Str::lit(" "),
            Str::lit("é"),
            Str::lit("É"),
            Str::lit("\u{017f}"),
            Str::lit("\u{212a}"),
        ];
        let prefixes: [Str; 10] = [
            Str::new(),
            Str::lit("'"),
            Str::lit("^"),
            Str::lit("!"),
            Str::lit("!'"),
            Str::lit("!^"),
            Str::new(),
            Str::new(),
            Str::new(),
            Str::new(),
        ];
        for _ in 0..60u64 {
            let mode = ALL_MODES[t.pick(ALL_MODES.len() as u64) as usize];
            let qmode: QueryMode = if t.bool() {
                QueryMode::Exact
            } else {
                QueryMode::Fuzzy
            };
            let mut m = Matcher::new(mode);
            let nlines = t.pick(40);
            let mut lines = Vec::with_capacity(nlines as usize);
            for _ in 0..nlines {
                let mut lb = Bytes::new();
                let ll = t.pick(16);
                for _ in 0..ll {
                    rt::push_bytes(&mut lb, syms[t.pick(syms.len() as u64) as usize].as_bytes());
                }
                lines.push(rt::text::from_utf8_lossy(&lb));
            }
            let mut qb = Bytes::new();
            let nt = t.pick(5);
            for ti in 0..nt {
                if ti > 0 {
                    rt::push_byte(&mut qb, b' ');
                }
                rt::push_bytes(
                    &mut qb,
                    prefixes[t.pick(prefixes.len() as u64) as usize].as_bytes(),
                );
                let mut word = Bytes::new();
                let wl = t.pick(4);
                for _ in 0..wl {
                    rt::push_bytes(&mut word, syms[t.pick(10) as usize].as_bytes());
                }
                let ws = rt::text::from_utf8_lossy(&word);
                rt::push_bytes(&mut qb, rt::text::replace(&ws, " ", "\\ ").as_bytes());
                if t.pick(5) == 0 {
                    rt::push_byte(&mut qb, b'$');
                }
            }
            let query = rt::text::from_utf8_lossy(&qb);
            let limits: [u64; 6] = [0, 1, 2, 5, nlines, nlines + 3];
            let lim = limits[t.pick(limits.len() as u64) as usize];
            let got = m.rank_lines(&query, &lines, lim, qmode);
            let want = ref_rank_lines(mode, &query, &lines, lim, qmode);
            assert_ranked_eq("rank_model", &got, &want);
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn rank_lines_pins_tie_breaks_limits_anchors_negation_and_cross_width_fast_paths() {
    rt::testing::check(|| {
        // Core semantics: empty query/corpus, tie-breaks, limits, anchors, negation, tier invariance.
        let mut ms = Matcher::new(CaseMode::Smart);
        let empty: Vec<Str> = Vec::new();
        assert_eq!(
            ms.rank_lines("abc", &empty, 0, QueryMode::Fuzzy).len() as u64,
            0
        );
        assert!(order("", &[Str::lit("b"), Str::lit("a"), Str::lit("cc")]) == vec![0, 1, 2]);
        assert!(order("", &[Str::new(), Str::lit("a"), Str::new()]) == vec![0, 2, 1]);
        assert!(order("!a", &[Str::new(), Str::lit("a"), Str::new()]) == vec![0, 2]);
        assert!(
            order(
                "a",
                &[Str::lit("b/a/deep/path"), Str::lit("a/b"), Str::lit("a/c")]
            ) == vec![1, 2, 0]
        );
        let syn: [Str; 4] = [
            Str::lit("src/fuzzy/fuzzy.txt"),
            Str::lit("tests/fuzzy_test.md"),
            Str::lit("blood"),
            Str::lit("srv/blood"),
        ];
        assert!(order("^src", &syn) == vec![0]);
        assert!(order("blood$", &syn) == vec![2, 3]);
        assert!(order("'fuzzy", &syn) == vec![0, 1]);
        assert!(order("^blood$", &syn) == vec![2]);
        assert!(
            order(
                "blood !test",
                &[
                    Str::lit("compiler blood"),
                    Str::lit("compiler test"),
                    Str::lit("blood test")
                ]
            ) == vec![0]
        );
        assert!(
            order(
                "compiler blood",
                &[
                    Str::lit("compiler blood"),
                    Str::lit("compiler"),
                    Str::lit("blood"),
                    Str::lit("compiler blood test")
                ]
            ) == vec![0, 3]
        );
        let lim_lines: [Str; 5] = [
            Str::lit("abc"),
            Str::lit("/abc"),
            Str::lit("xabc"),
            Str::lit("aXbXc"),
            Str::lit("zzz"),
        ];
        let full = ms.rank_lines("abc", &lim_lines, 0, QueryMode::Fuzzy);
        assert_eq!(full.len() as u64, 4);
        assert_ranked_eq(
            "limit 2",
            &ms.rank_lines("abc", &lim_lines, 2, QueryMode::Fuzzy),
            &(&full)[..2],
        );
        assert_ranked_eq(
            "limit len",
            &ms.rank_lines("abc", &lim_lines, 5, QueryMode::Fuzzy),
            &full,
        );
        assert_ranked_eq(
            "limit over",
            &ms.rank_lines("abc", &lim_lines, 8, QueryMode::Fuzzy),
            &full,
        );
        let corpus: [Str; 4] = [
            Str::lit("src/a_test"),
            Str::lit("src/a"),
            Str::lit("test/a"),
            Str::lit("src/bad_a"),
        ];
        assert!(order("a !^test !_test$ !'bad", &corpus) == vec![1]);
        assert_eq!(
            ms.rank_lines("a !^test !_test$ !'bad", &corpus, 99, QueryMode::Fuzzy)
                .len() as u64,
            1
        );
        let tier_lines: [Str; 4] = [
            Str::lit("pkg/fuzzy/score_test.blood"),
            Str::lit("pkg/fuzzy/score.blood"),
            Str::lit("std/text/score.blood"),
            Str::lit("pkg/my score.blood"),
        ];
        let tier_want = ref_rank_lines(
            CaseMode::Smart,
            "pkg 'score !test",
            &tier_lines,
            0,
            QueryMode::Fuzzy,
        );
        let r1 = ms.rank_lines("pkg 'score !test", &tier_lines, 0, QueryMode::Fuzzy);
        let r2 = ms.rank_lines("!test 'score pkg", &tier_lines, 0, QueryMode::Fuzzy);
        assert_eq!(r1.len() as u64, 2);
        assert_eq!(r1[0].index, 1);
        assert_eq!(r1[1].index, 3);
        assert_ranked_eq("tier ref", &r1, &tier_want);
        assert_ranked_eq("tier perm", &r2, &tier_want);
        assert!(order("my\\ score ^pkg/", &tier_lines) == vec![3]);
        let fast_lines: [Str; 5] = [
            Str::new(),
            Str::lit("main"),
            Str::lit("src/0123456789/main.blood"),
            Str::lit("src/0123456789/MAIN.blood"),
            Str::lit("pkg/0123456789/0123456789/0123456789/0123456789/0123456789/main.blood"),
        ];
        assert_eq!(order("'main", &fast_lines).len() as u64, 4);
        assert_eq!(order("'Main", &fast_lines).len() as u64, 0);
        assert_ranked_eq(
            "single exact",
            &ms.rank_lines("main", &fast_lines, 0, QueryMode::Exact),
            &ms.rank_lines("'main", &fast_lines, 0, QueryMode::Fuzzy),
        );
        assert_eq!(order("'", &fast_lines).len() as u64, 5);
        assert_eq!(order("", &fast_lines).len() as u64, 5);
        assert!(order(".blood$", &fast_lines) == vec![2, 3, 4]);
        assert!(order("^src/", &fast_lines) == vec![2, 3]);
        assert!(order("^main$", &fast_lines) == vec![1]);
        // Counting sort (160 rows) and heapsort fallback (max_l > 1024 on 70 rows).
        let mut pool: Vec<Str> = vec![
            Str::lit("ab"),
            Str::lit("ab_x"),
            Str::lit("x/ab"),
            Str::lit("ab/z"),
        ];
        for i in 0..156u64 {
            let r = i % 5;
            if r == 0 {
                pool.push(Str::lit("compiler/ab.blood"));
            } else if r == 1 {
                pool.push(Str::lit("compiler/longer_ab_name.blood"));
            } else if r == 2 {
                pool.push(Str::lit("COMPILER/AB.blood"));
            } else if r == 3 {
                pool.push(Str::lit("pkg/ab/0123456789abcdef.blood"));
            } else {
                pool.push(Str::lit("x/y/z.txt"));
            }
        }
        let pv = &pool[..];
        let e_all = ms.rank_lines("", pv, 0, QueryMode::Fuzzy);
        assert_eq!(e_all.len() as u64, 160);
        assert_eq!(e_all[0].index, 0);
        assert_eq!(e_all[1].index, 1);
        for &q in [
            "ab",
            "abc",
            "compiler",
            "^compiler/",
            ".blood$",
            "'ab.blood",
            "'ab",
            "",
        ]
        .iter()
        {
            let pf = ref_rank_lines(CaseMode::Smart, q, pv, 0, QueryMode::Fuzzy);
            assert_ranked_eq(
                &rt::text(&[&"pool ", &q, &"/all"]),
                &ms.rank_lines(q, pv, 0, QueryMode::Fuzzy),
                &pf,
            );
            for &lim in [1u64, 3, 10, 40, 100].iter() {
                let k = lim.min(pf.len() as u64);
                assert_ranked_eq(
                    &rt::text(&[&"pool ", &q, &"/", &lim]),
                    &ms.rank_lines(q, pv, lim, QueryMode::Fuzzy),
                    &(&pf)[..k as usize],
                );
            }
        }
        let long_row = repeat_str(1100, "a", "b");
        let mut big: Vec<Str> = Vec::new();
        let mut big_sc: Vec<i64> = Vec::new();
        for i in 0..70u64 {
            let r = i % 5;
            let row = if r == 0 {
                long_row.clone()
            } else if r == 1 {
                Str::lit("ab")
            } else if r == 2 {
                Str::lit("aab")
            } else if r == 3 {
                Str::lit("x/ab")
            } else {
                Str::lit("AB")
            };
            let Some(s) = ms.score_only(b"ab", row.as_bytes()) else {
                assert!(false);
                break;
            };
            big_sc.push(s);
            big.push(row);
        }
        let br = ms.rank_lines("ab", &big, 0, QueryMode::Fuzzy);
        assert_eq!(br.len() as u64, 70);
        let mut seen = vec![false; 70];
        for k in 0..70u64 {
            let cur = br[k as usize];
            assert!(cur.index < 70);
            assert!(!seen[cur.index as usize]);
            assert_eq!(cur.score, big_sc[cur.index as usize]);
            seen[cur.index as usize] = true;
            if k > 0 {
                let prev = br[(k - 1) as usize];
                let pl = big[prev.index as usize].len() as u64;
                let cl = big[cur.index as usize].len() as u64;
                assert!(
                    (prev.score > cur.score
                        || (prev.score == cur.score
                            && (pl < cl || (pl == cl && prev.index < cur.index))))
                );
            }
        }
        assert_ranked_eq(
            "heapsort top69",
            &ms.rank_lines("ab", &big, 69, QueryMode::Fuzzy),
            &(&br)[..69],
        );
        // s/k non-ASCII fold guards across n=1, n=2, leading-s/k n>=3, hoisted tail, and anchors.
        let mut mc = Matcher::new(CaseMode::Sensitive);
        let sk_cases: [(Str, Str, Str); 8] = [
            (Str::lit("s"), Str::lit("s"), Str::lit("\u{017f}")),
            (Str::lit("k"), Str::lit("k"), Str::lit("\u{212a}")),
            (Str::lit("as"), Str::lit("as"), Str::lit("a\u{017f}")),
            (Str::lit("sa"), Str::lit("sa"), Str::lit("\u{017f}a")),
            (Str::lit("ak"), Str::lit("ak"), Str::lit("a\u{212a}")),
            (Str::lit("ka"), Str::lit("ka"), Str::lit("\u{212a}a")),
            (Str::lit("sab"), Str::lit("sab"), Str::lit("\u{017f}ab")),
            (Str::lit("kab"), Str::lit("kab"), Str::lit("\u{212a}ab")),
        ];
        for c in sk_cases.iter() {
            let mut ls: Vec<Str> = Vec::new();
            for &p in [0u64, 18, 36, 70].iter() {
                ls.push(repeat_str(p, "x", &c.1));
                ls.push(repeat_str(p, "x", &c.2));
                ls.push(repeat_str(p, "x", "é"));
            }
            let rs = ms.rank_lines(&c.0, &ls, 0, QueryMode::Fuzzy);
            assert_eq!(rs.len() as u64, 8);
            for &r in (&rs).iter() {
                assert!((r.index % 3) != 2);
                assert!(score_of(c.0.as_bytes(), ls[r.index as usize].as_bytes()) == Some(r.score));
            }
            let rc = mc.rank_lines(&c.0, &ls, 0, QueryMode::Fuzzy);
            assert_eq!(rc.len() as u64, 4);
            let mut m_rc = Matcher::new(CaseMode::Sensitive);
            for &r in (&rc).iter() {
                assert_eq!((r.index % 3), 0);
                assert!(
                    m_rc.score_only(c.0.as_bytes(), ls[r.index as usize].as_bytes())
                        == Some(r.score)
                );
            }
        }
        let tail_sk: [Str; 6] = [
            repeat_str(20, "x", "abss"),
            repeat_str(20, "x", "ab\u{017f}s"),
            repeat_str(40, "x", "abss"),
            repeat_str(40, "x", "ab\u{017f}s"),
            repeat_str(40, "x", "ssab"),
            repeat_str(40, "x", "\u{017f}sab"),
        ];
        let rt = ms.rank_lines("abss", &tail_sk, 0, QueryMode::Fuzzy);
        assert_eq!(rt.len() as u64, 4);
        for &r in (&rt).iter() {
            assert!(score_of(b"abss", tail_sk[r.index as usize].as_bytes()) == Some(r.score));
        }
        let sk_lines: [Str; 3] = [
            Str::lit("\u{017f}rc/main.blood"),
            Str::lit("src/0123456789/foo\u{212a}"),
            Str::lit("src/0123456789/bar"),
        ];
        assert_eq!(order("^src/", &sk_lines).len() as u64, 3);
        assert!(order("k$", &sk_lines) == vec![1]);
        assert!(order("'fook", &sk_lines) == vec![1]);
        assert_eq!(
            order(
                "k$",
                &[
                    Str::lit("\u{212A}"),
                    Str::lit("a\u{212A}"),
                    Str::lit("x"),
                    Str::lit("0123456789abcdef\u{212A}")
                ]
            )
            .len() as u64,
            3
        );
        assert_eq!(
            order(
                "s$",
                &[
                    Str::lit("\u{017F}"),
                    Str::lit("a\u{017F}"),
                    Str::lit("café"),
                    Str::lit("0123456789abcdef\u{017F}")
                ]
            )
            .len() as u64,
            3
        );
        assert_eq!(
            order(
                "ka$",
                &[Str::lit("\u{212A}a"), Str::lit("ka"), Str::lit("xa")]
            )
            .len() as u64,
            2
        );
        assert_eq!(
            order(
                "ks$",
                &[
                    Str::lit("\u{212A}s"),
                    Str::lit("k\u{017F}"),
                    Str::lit("\u{212A}\u{017F}"),
                    Str::lit("ks"),
                    Str::lit("kx")
                ]
            )
            .len() as u64,
            4
        );
        assert_eq!(
            order(
                "^s",
                &[Str::lit("\u{017F}rc"), Str::lit("src"), Str::lit("xrc")]
            )
            .len() as u64,
            2
        );
        assert_eq!(
            order(
                "^k$",
                &[Str::lit("\u{212A}"), Str::lit("k"), Str::lit("kk")]
            )
            .len() as u64,
            2
        );
        assert_eq!(
            order(
                "'test",
                &[
                    Str::lit("0123456789abc_te\u{017F}t"),
                    Str::lit("0123456789abc_café_test"),
                    Str::lit("0123456789abc_none")
                ]
            )
            .len() as u64,
            2
        );
        assert!(
            order(
                "'test'",
                &[
                    Str::lit("0123456789abc/étest"),
                    Str::lit("0123456789abc/test"),
                    Str::lit("0123456789abc/testx")
                ]
            ) == vec![1]
        );
        // Impossible-length ASCII term fast-reject (before is_ascii), preserving Kelvin fold.
        let k1024 = repeat_str(1024, "k", "");
        let short_a = repeat_str(1023, "k", "");
        let short_u = rt::text(&[&"é", &repeat_str(1021, "k", "")]);
        let q_pos = rt::text(&[&"^", &k1024]);
        let q_neg = rt::text(&[&"!^", &k1024]);
        assert!(order(&q_pos, &[short_a.clone(), short_u.clone(), k1024.clone()]) == vec![2]);
        let rn = ms.rank_lines(
            &q_neg,
            &[short_a, short_u.clone(), k1024],
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(rn.len() as u64, 2);
        assert_eq!(rn[0].index, 0);
        assert_eq!(rn[1].index, 1);
        assert_eq!(rn[0].score, 0);
        assert_eq!(rn[1].score, 0);
        let ord0: [u64; 1] = [0];
        let tp = parse_terms(&q_pos, QueryMode::Fuzzy);
        let mut pp: Vec<TermPrep> = vec![make_term_prep(tp[0].text.as_bytes(), true)];
        ms.q_lps.clear();
        ms.q_nf.clear();
        assert!(pp[0].is_ascii);
        assert!(pp[0].need_hay_ascii);
        assert!(matches!(
            rank_one(&mut ms, &tp, &ord0, &mut pp, short_u.as_bytes()),
            None
        ));
        assert_eq!(ms.q_lps.len() as u64, 0);
        assert_eq!(ms.q_nf.len() as u64, 0);
        let tn = parse_terms(&q_neg, QueryMode::Fuzzy);
        let mut pn: Vec<TermPrep> = vec![make_term_prep(tn[0].text.as_bytes(), true)];
        assert!(rank_one(&mut ms, &tn, &ord0, &mut pn, short_u.as_bytes()) == Some(0));
        assert_eq!(ms.q_lps.len() as u64, 0);
        assert_eq!(ms.q_nf.len() as u64, 0);
        let tk = parse_terms("^k", QueryMode::Fuzzy);
        let mut pk: Vec<TermPrep> = vec![make_term_prep(tk[0].text.as_bytes(), true)];
        assert!(matches!(
            rank_one(&mut ms, &tk, &ord0, &mut pk, "\u{212a}".as_bytes()),
            Some(_)
        ));
        let tkk = parse_terms("^kk", QueryMode::Fuzzy);
        let mut pkk: Vec<TermPrep> = vec![make_term_prep(tkk[0].text.as_bytes(), true)];
        assert!(matches!(
            rank_one(&mut ms, &tkk, &ord0, &mut pkk, "\u{212a}".as_bytes()),
            None
        ));
        let t4k = parse_terms("^kkkk", QueryMode::Fuzzy);
        let mut p4k: Vec<TermPrep> = vec![make_term_prep(t4k[0].text.as_bytes(), true)];
        assert!(matches!(
            rank_one(&mut ms, &t4k, &ord0, &mut p4k, "\u{212a}".as_bytes()),
            None
        ));
        assert!(order("^k", &[Str::lit("\u{212a}")]) == vec![0]);
        assert_eq!(order("^kk", &[Str::lit("\u{212a}")]).len() as u64, 0);
        let mut mi = Matcher::new(CaseMode::Insensitive);
        assert_eq!(
            mi.rank_lines("^\u{212a}", &[Str::lit("k")], 0, QueryMode::Fuzzy)
                .len() as u64,
            1
        );
        // Folded non-ASCII ceil(n/3) min-len reject and edge-only anchored s/k inspection.
        let long_eq = repeat_str(8192, "é", "$");
        let mut eq_lines = Vec::with_capacity(201);
        for _ in 0..200u64 {
            eq_lines.push(Str::lit("a"));
        }
        eq_lines.push(repeat_str(8192, "É", ""));
        let req = mi.rank_lines(&long_eq, &eq_lines, 0, QueryMode::Fuzzy);
        assert_eq!(req.len() as u64, 1);
        assert_eq!(req[0].index, 200);
        assert_eq!(
            mi.rank_lines(
                "\u{212a}\u{212a}\u{212a}$",
                &[Str::lit("kk"), Str::lit("kkk"), Str::lit("xxkkk")],
                0,
                QueryMode::Fuzzy
            )
            .len() as u64,
            2
        );
        let pa = repeat_str(4096, "a", "");
        let pl: [Str; 3] = [
            rt::text(&[&"src", &pa, &"é"]),
            rt::text(&[&"\u{017f}rc", &pa]),
            rt::text(&[&"x", &pa]),
        ];
        let sl: [Str; 3] = [
            rt::text(&[&"é", &pa, &"src"]),
            rt::text(&[&pa, &"\u{017f}rc"]),
            rt::text(&[&pa, &"x"]),
        ];
        let wl: [Str; 3] = [
            Str::lit("\u{017f}rc"),
            rt::text(&[&"src", &pa]),
            Str::lit("SRC"),
        ];
        assert_eq!(
            ms.rank_lines("^src", &pl, 0, QueryMode::Fuzzy).len() as u64,
            2
        );
        assert_eq!(
            ms.rank_lines("src$", &sl, 0, QueryMode::Fuzzy).len() as u64,
            2
        );
        assert_eq!(
            mi.rank_lines("^src$", &wl, 0, QueryMode::Fuzzy).len() as u64,
            2
        );
        // ASCII prefix must not poison ascii_state for a later fuzzy s/k term.
        let rmz = mi.rank_lines(
            "^src z",
            &[
                rt::text(&[&"src", &pa, &"\u{017f}"]),
                rt::text(&[&"src", &pa, &"z"]),
            ],
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(rmz.len() as u64, 1);
        assert_eq!(rmz[0].index, 1);
        let rmk = mi.rank_lines(
            "^src_ k",
            &[
                rt::text(&[&"src_", &pa, &"\u{212a}"]),
                rt::text(&[&"src_", &pa, &"z"]),
            ],
            0,
            QueryMode::Fuzzy,
        );
        assert_eq!(rmk.len() as u64, 1);
        assert_eq!(rmk[0].index, 0);
        let slot_p = AnchorSlot::new(b"src", CaseFold::Fold);
        assert!(
            ms.anchored_span(&slot_p, pl[0].as_bytes(), Anchor::Prefix)
                == (Some(ByteSpan { start: 0, end: 3 }))
        );
        assert!(
            ms.anchored_span(&slot_p, pl[1].as_bytes(), Anchor::Prefix)
                == (Some(ByteSpan { start: 0, end: 4 }))
        );
        assert!(matches!(
            ms.anchored_span(&slot_p, pl[2].as_bytes(), Anchor::Prefix),
            None
        ));
        assert!(matches!(
            ms.anchored_span(&slot_p, sl[0].as_bytes(), Anchor::Suffix),
            Some(_)
        ));
        assert!(matches!(
            ms.anchored_span(&slot_p, sl[1].as_bytes(), Anchor::Suffix),
            Some(_)
        ));
        assert!(matches!(
            ms.anchored_span(&slot_p, sl[2].as_bytes(), Anchor::Suffix),
            None
        ));
        assert!(
            oneshot_span(
                b"k",
                rt::text(&[&"\u{212a}", &pa]).as_bytes(),
                CaseFold::Fold,
                Anchor::Prefix
            ) == (Some(ByteSpan { start: 0, end: 3 }))
        );
        assert!(matches!(
            oneshot_score(b"src", wl[1].as_bytes(), CaseFold::Fold, Anchor::Whole),
            None
        ));
        assert!(matches!(
            oneshot_score(b"src", wl[0].as_bytes(), CaseFold::Fold, Anchor::Whole),
            Some(_)
        ));
        Ok(())
    });
}

#[test]
fn rank_lines_trims_unicode_whitespace_on_anchored_edges_like_fzf() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        // Issue #3051 repro: ^, $, ^...$, and negated !^ / !$.
        let fruit: [Str; 5] = [
            Str::lit("apple"),
            Str::lit("  apple"),
            Str::lit("apple  "),
            Str::lit("pineapple"),
            Str::lit("fig"),
        ];
        assert!(order("^apple", &fruit) == vec![0, 1, 2]);
        assert!(order("apple$", &fruit) == vec![0, 2, 1, 3]);
        assert!(order("^apple$", &fruit) == vec![0, 1, 2]);
        assert!(order("!^apple", &fruit) == vec![4, 3]);
        assert!(order("!apple$", &fruit) == vec![4]);
        assert!(order("!^apple$", &fruit) == vec![4, 3]);
        // Trimmed ^ and ^...$ score with BONUS_FIRST at offset 0; ties break on raw line length.
        let tied: [Str; 3] = [Str::lit(" foo  "), Str::lit("foo"), Str::lit(" foo ")];
        let rt = m.rank_lines("^foo$", &tied, 0, QueryMode::Fuzzy);
        assert_eq!(rt.len() as u64, 3);
        assert!(rt[0].index == 1 && rt[1].index == 2 && rt[2].index == 0);
        assert!(rt[0].score == rt[1].score && rt[1].score == rt[2].score);
        let rp = m.rank_lines(
            "^foo",
            &[Str::lit("  foo"), Str::lit("foo")],
            0,
            QueryMode::Fuzzy,
        );
        assert!(rp.len() == 2 && rp[0].index == 1 && rp[1].index == 0);
        assert_eq!(rp[0].score, rp[1].score);
        // ASCII and Unicode White_Space scalars are trimmed; non-White_Space (U+001C, U+FEFF) are not.
        let ws_lines: [Str; 10] = [
            Str::lit(" foo "),
            Str::lit("\tfoo\t"),
            Str::lit("\u{000b}foo\u{000c}"),
            Str::lit("\rfoo\n"),
            Str::lit("\u{00a0}foo\u{00a0}"),
            Str::lit("\u{2003}foo\u{3000}"),
            Str::lit("\u{001c}foo"),
            Str::lit("\u{feff}foo"),
            Str::lit("foo\u{001c}"),
            Str::lit("foo\u{feff}"),
        ];
        assert_eq!(order("^foo", &ws_lines).len() as u64, 8);
        assert_eq!(order("foo$", &ws_lines).len() as u64, 8);
        assert_eq!(order("^foo$", &ws_lines).len() as u64, 6);
        assert_eq!(order("!^foo$", &ws_lines).len() as u64, 4);
        // Leading/trailing whitespace in the term itself disables trimming on that edge only.
        let pad: [Str; 6] = [
            Str::lit(" foo "),
            Str::lit("  foo"),
            Str::lit("foo "),
            Str::lit("foo  "),
            Str::lit(" foo  "),
            Str::lit("foo"),
        ];
        assert!(order("^\\ foo", &pad) == vec![0, 4]);
        assert!(order("^\\ foo$", &pad) == vec![0, 4]);
        assert!(order("foo\\ $", &pad) == vec![2, 0]);
        assert!(order("^foo\\ $", &pad) == vec![2, 0]);
        assert!(
            order(
                "^\\ $",
                &[Str::new(), Str::lit(" "), Str::lit("  "), Str::lit("\t")]
            ) == vec![1]
        );
        assert!(
            order(
                "^\u{00a0}foo",
                &[
                    Str::lit("\u{00a0}foo"),
                    Str::lit(" \u{00a0}foo"),
                    Str::lit("foo")
                ]
            ) == vec![0]
        );
        assert!(
            order(
                "foo\u{00a0}$",
                &[
                    Str::lit("foo\u{00a0}"),
                    Str::lit("foo\u{00a0} "),
                    Str::lit("foo")
                ]
            ) == vec![0]
        );
        // Empty and all-whitespace lines.
        let blanks: [Str; 4] = [
            Str::new(),
            Str::lit(" "),
            Str::lit("   "),
            Str::lit("\t\u{00a0}"),
        ];
        assert_eq!(order("^foo", &blanks).len() as u64, 0);
        assert_eq!(order("foo$", &blanks).len() as u64, 0);
        assert_eq!(order("^foo$", &blanks).len() as u64, 0);
        assert!(order("!^foo", &blanks) == vec![0, 1, 2, 3]);
        assert!(order("!foo$", &blanks) == vec![0, 1, 2, 3]);
        assert!(order("!^foo$", &blanks) == vec![0, 1, 2, 3]);
        // Multi-term AND queries, non-ASCII needles, and cross-width s/k folds.
        let code: [Str; 4] = [
            Str::lit("    fn run() {"),
            Str::lit("\tfn skip() {  "),
            Str::lit("  let x = 1  "),
            Str::lit("fn run() { //"),
        ];
        assert!(order("^fn {$", &code) == vec![0, 1]);
        assert!(order("^fn {$ !skip", &code) == vec![0]);
        assert!(order("^fn !{$", &code) == vec![3]);
        let uni: [Str; 4] = [
            Str::lit("\u{00a0}\u{212a}\u{00a0}"),
            Str::lit("  \u{017f}rc  "),
            Str::lit("\tÉa\u{3000}"),
            Str::lit("  x  "),
        ];
        assert!(order("^k$", &uni) == vec![0]);
        assert!(order("^s", &uni) == vec![1]);
        assert!(order("k$", &uni) == vec![0]);
        assert!(order("^éa$", &uni) == vec![2]);
        assert!(order("^é", &uni) == vec![2]);
        assert!(order("éa$", &uni) == vec![2]);
        // Whole with trimmed non-ASCII whitespace: ASCII body (sub.len == tlen == 3) and wider
        // folded body (sub.len == 4 != 3), plus equal-byte-length non-ASCII body ("\u{017f}a", 3B)
        // followed by a fuzzy s term so ascii_state stays accurate across both branches.
        assert!(
            order(
                "^src$ s",
                &[
                    Str::lit("\u{00a0}src\u{00a0}"),
                    Str::lit("\u{00a0}\u{017f}rc\u{00a0}"),
                    Str::lit("x")
                ]
            ) == vec![0, 1]
        );
        assert!(
            order(
                "!^sxx$ s",
                &[
                    Str::lit("\u{00a0}sxx\u{00a0}"),
                    Str::lit("\u{00a0}\u{017f}a\u{00a0}"),
                    Str::lit("abc")
                ]
            ) == vec![1]
        );
        // Invalid UTF-8 and truncated multi-byte boundaries stop trimming instead of being skipped.
        assert!(&trim_anchor_line(b" \xfffoo", EdgeTrim::Left)[..] == b"\xfffoo");
        assert!(&trim_anchor_line(b"foo\xff ", EdgeTrim::Right)[..] == b"foo\xff");
        assert!(&trim_anchor_line(b"foo\xc2\xa0\x80", EdgeTrim::Right)[..] == b"foo\xc2\xa0\x80");
        assert!(&trim_anchor_line(b"\x80\xc2\xa0foo", EdgeTrim::Left)[..] == b"\x80\xc2\xa0foo");
        assert!(&trim_anchor_line(b" \xc2\xa0foo\xc2\xa0 ", EdgeTrim::Both)[..] == b"foo");
        assert!(matches!(whitespace_width_at(b"\xc2\xa0", 0, 1), None));
        assert!(matches!(
            whitespace_width_before(b"foo\xc2\xa0", 0, 4),
            None
        ));
        // Single-term fast path matches rank_one and ref_rank_lines identically (indices and scores).
        let parity_lines: [Str; 7] = [
            Str::new(),
            Str::lit("   "),
            Str::lit("  src  "),
            Str::lit("\u{00a0}\u{017f}rc\t"),
            Str::lit("src"),
            Str::lit(" src"),
            Str::lit("src "),
        ];
        let parity_qs: [Str; 8] = [
            Str::lit("^src"),
            Str::lit("src$"),
            Str::lit("^src$"),
            Str::lit("^\\ src"),
            Str::lit("src\\ $"),
            Str::lit("^\\ src$"),
            Str::lit("^s"),
            Str::lit("c$"),
        ];
        let ord0: [u64; 1] = [0];
        for q in parity_qs.iter() {
            let got = m.rank_lines(q, &parity_lines, 0, QueryMode::Fuzzy);
            let want = ref_rank_lines(CaseMode::Smart, q, &parity_lines, 0, QueryMode::Fuzzy);
            assert_ranked_eq(&rt::text(&[&"trim parity ", &q]), &got, &want);
            let ts = parse_terms(q, QueryMode::Fuzzy);
            let mut tp0 = make_term_prep(
                ts[0].text.as_bytes(),
                matches!(
                    fold_of(CaseMode::Smart, ts[0].text.as_bytes()),
                    CaseFold::Fold
                ),
            );
            tp0.trim = edge_trim_of(ts[0].kind, ts[0].text.as_bytes());
            let mut ps: Vec<TermPrep> = vec![tp0];
            let mut seen = 0u64;
            for i in 0..parity_lines.len() as u64 {
                let ro = rank_one(
                    &mut m,
                    &ts,
                    &ord0,
                    &mut ps,
                    parity_lines[i as usize].as_bytes(),
                );
                if let Some(sc) = ro {
                    seen += 1;
                    let mut found = false;
                    for &r in (&got).iter() {
                        if r.index == i {
                            assert_eq!(r.score, sc);
                            found = true;
                        }
                    }
                    assert!(found);
                }
            }
            assert_eq!(seen, got.len() as u64);
        }
        // Direct Anchor helpers remain exact (untrimmed).
        let slot = AnchorSlot::new(b"foo", CaseFold::Fold);
        assert!(matches!(
            m.anchored_score(&slot, b" foo", Anchor::Prefix),
            None
        ));
        assert!(matches!(
            m.anchored_score(&slot, b"foo ", Anchor::Suffix),
            None
        ));
        assert!(matches!(
            m.anchored_score(&slot, b" foo ", Anchor::Whole),
            None
        ));
        assert!(matches!(
            m.anchored_span(&slot, b" foo", Anchor::Prefix),
            None
        ));
        assert!(matches!(
            anchored("foo", " foo", CaseMode::Smart, Anchor::Prefix),
            None
        ));
        Ok(())
    });
}

#[test]
fn term_order_by_tier_and_rank_lines_stay_linear_and_stable_across_20k_terms() {
    rt::testing::check(|| {
        let no_terms: Vec<Term> = Vec::new();
        assert_eq!(term_order_by_tier(&no_terms).len() as u64, 0);
        let mix = parse_terms(
            "a1 !'b1 !c1 'd1 ^e1 a2 !'b2 !c2 'd2 e2$ 'd3' ^e3$",
            QueryMode::Fuzzy,
        );
        let ord = term_order_by_tier(&mix);
        assert_eq!(ord.len() as u64, EXPECTED_TIER_ORDER.len() as u64);
        for i in 0..ord.len() as u64 {
            assert_eq!(ord[i as usize], EXPECTED_TIER_ORDER[i as usize]);
        }
        let mut qb = Bytes::with_capacity(60_000);
        for i in 0..10_000u64 {
            if i > 0 {
                rt::push_byte(&mut qb, b' ');
            }
            rt::push_byte(&mut qb, b'a');
        }
        for _ in 0..10_000u64 {
            rt::push_bytes(&mut qb, " ^b".as_bytes());
        }
        let q20k = rt::text::from_utf8_lossy(&qb);
        let ts20k = parse_terms(&q20k, QueryMode::Fuzzy);
        let ord20k = term_order_by_tier(&ts20k);
        assert_eq!(ts20k.len() as u64, 20_000);
        assert_eq!(ord20k.len() as u64, 20_000);
        for i in 0..10_000u64 {
            assert_eq!(ord20k[i as usize], 10_000 + i);
            assert_eq!(ord20k[(10_000 + i) as usize], i);
        }
        let mut m = Matcher::new(CaseMode::Smart);
        let empty: Vec<Str> = Vec::new();
        assert_eq!(
            m.rank_lines(&q20k, &empty, 0, QueryMode::Fuzzy).len() as u64,
            0
        );
        let rh = m.rank_lines(&q20k, &[Str::lit("ba")], 0, QueryMode::Fuzzy);
        assert_eq!(rh.len() as u64, 1);
        assert_eq!(rh[0].index, 0);
        assert_eq!(
            m.rank_lines(&q20k, &[Str::lit("ab")], 0, QueryMode::Fuzzy)
                .len() as u64,
            0
        );
        Ok(())
    });
}

// ── 8. Record scanning oracle and CRLF / skip-hint / bounds pins ─────────────────────────────────
/// Skip-hint generation strategy for seeded `scan_ascii_records` tests.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SkipHintKind {
    None,
    SepCollision,
    AlphaSepCollision,
    NeedleByte,
}

pub(crate) const SKIP_HINTS: [SkipHintKind; 4] = [
    SkipHintKind::None,
    SkipHintKind::SepCollision,
    SkipHintKind::AlphaSepCollision,
    SkipHintKind::NeedleByte,
];

#[test]
fn scan_ascii_records_matches_the_scalar_reference_on_seeded_inputs() {
    fn run(seed: u64) -> TestResult {
        let mut t = Tape::fresh(seed);
        let syms: [&[u8]; 15] = [
            b"a",
            b"b",
            b"s",
            b"k",
            b"x",
            b"A",
            b"B",
            b"\r",
            b"\n",
            b"\r\n",
            &[0],
            "é".as_bytes(),
            "É".as_bytes(),
            "\u{017f}".as_bytes(),
            "\u{212a}".as_bytes(),
        ];
        for _ in 0..80u64 {
            let mut tb = Bytes::new();
            let parts = t.pick(80);
            for _ in 0..parts {
                rt::push_bytes(&mut tb, syms[t.pick(syms.len() as u64) as usize]);
            }
            let body_len = tb.len() as u64;
            if t.bool() {
                for _ in 0..64u64 {
                    rt::push_byte(&mut tb, b'x');
                }
            }
            let tv = &tb[..];
            let seps: [u8; 3] = [b'\n', 0, b'a'];
            let sep = seps[t.pick(seps.len() as u64) as usize];
            let pos0 = t.pick(body_len + 4);
            let stop0 = t.pick(tv.len() as u64 + 8);
            let mut nb = Bytes::new();
            let nl = t.pick(6);
            for _ in 0..nl {
                rt::push_bytes(&mut nb, syms[t.pick(13) as usize]);
            }
            let nv = &nb[..];
            let fold = ALL_FOLDS[t.pick(ALL_FOLDS.len() as u64) as usize];
            let goal = ALL_GOALS[t.pick(ALL_GOALS.len() as u64) as usize];
            let max_hit_opts: [u64; 4] = [0, 1, 2, 5];
            let max_hits = max_hit_opts[t.pick(max_hit_opts.len() as u64) as usize];
            let mut skip_byte = 0u8;
            let mut skip_flags = 0u8;
            match SKIP_HINTS[t.pick(SKIP_HINTS.len() as u64) as usize] {
                SkipHintKind::None => {}
                SkipHintKind::SepCollision => {
                    skip_byte = sep;
                    skip_flags = 1;
                }
                SkipHintKind::AlphaSepCollision => {
                    skip_byte = sep ^ 32;
                    skip_flags = 3;
                }
                SkipHintKind::NeedleByte => {
                    if !nv.is_empty()
                        && rt::bytes::is_ascii(nv)
                        && matches!(fold, CaseFold::Sensitive)
                    {
                        let k = t.pick(nv.len() as u64);
                        skip_byte = nv[k as usize];
                        skip_flags = if k == 0 && t.bool() { 5 } else { 1 };
                    }
                }
            }
            let clamped = stop0.min(tv.len() as u64);
            if pos0 < clamped
                && rt::bytes::is_ascii(&tv[pos0 as usize..clamped as usize])
                && t.bool()
            {
                skip_flags = skip_flags | 8;
            }
            let _ = assert_scan_parity(
                "seeded", nv, tv, pos0, stop0, sep, fold, goal, skip_byte, skip_flags, max_hits,
            );
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn scan_ascii_records_handles_non_ascii_needles_crlf_bounds_skip_hints_and_folded_exists() {
    rt::testing::check(|| {
        // Non-ASCII needles across short SIMD and long paths, split UTF-8, CRLF, and max_hits = 1.
        let records: [Vec<u8>; 9] = [
            b"s".to_vec(),
            b"\xc3\xa9".to_vec(),
            b"\xc3\x89".to_vec(),
            b"\xc3x\xa9".to_vec(),
            b"\xc3\x89xab".to_vec(),
            b"\xc3\xa9ab".to_vec(),
            b"abcdefghijklmnop\xc3\x89".to_vec(),
            repeat_str(70, "z", "Éxab").as_bytes().to_vec(),
            b"\xc3\x89xab".to_vec(),
        ];
        let mut text = Bytes::new();
        for i in 0..records.len() as u64 {
            rt::push_bytes(&mut text, &records[i as usize]);
            if i == 2 {
                rt::push_byte(&mut text, b'\r');
            }
            if i + 1 < records.len() as u64 {
                rt::push_byte(&mut text, b'\n');
            }
        }
        let uni_needles: [Vec<u8>; 5] = [
            b"\xa9".to_vec(),
            b"\xc3\xa9".to_vec(),
            b"\xc5\xbf".to_vec(),
            b"\xc3\xa9ab".to_vec(),
            b"abcdefghijklmnop\xc3\xa9".to_vec(),
        ];
        for q in uni_needles.iter() {
            for &fold in ALL_FOLDS.iter() {
                for &goal in ALL_GOALS.iter() {
                    let _ = assert_scan_parity(
                        "uni_rec",
                        q,
                        &text,
                        0,
                        text.len() as u64,
                        b'\n',
                        fold,
                        goal,
                        0xC5,
                        1,
                        0,
                    );
                }
            }
        }
        let mut m = Matcher::new(CaseMode::Smart);
        let mut one: Vec<ScanHit> = Vec::new();
        assert_eq!(
            m.scan_ascii_records(
                b"\xc5\xbf",
                &text,
                0,
                text.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut one
            ),
            2
        );
        assert_eq!(one.len() as u64, 1);
        assert_eq!(one[0].start, 0);
        // Lone trailing CR preserved at bounded stop; CRLF stripped only when stop is past LF.
        let simd_x = bytes_with_tail(b"foo\r", b"x\n", 64);
        let simd_nl = bytes_with_tail(b"foo\r", b"\n", 64);
        let long_x = bytes_with_tail(b"foo\r", b"x", 64);
        let long_nl = bytes_with_tail(&repeat_bytes(65, b"a", b"\r\n"), b"", 64);
        let cr_qs: [&[u8]; 3] = [&b"foo\r"[..], &b"\r"[..], &b"foo"[..]];
        let cr_uqs: [&[u8]; 2] = [&b"\xc3\xa9\r"[..], &b"\xc3\xa9"[..]];
        for &goal in ALL_GOALS.iter() {
            for &fold in ALL_FOLDS.iter() {
                for &q in cr_qs.iter() {
                    assert_eq!(
                        assert_scan_parity("cr_sx", q, &simd_x, 0, 4, b'\n', fold, goal, 0, 0, 0),
                        1
                    );
                    assert_eq!(
                        assert_scan_parity("cr_sn", q, &simd_nl, 0, 4, b'\n', fold, goal, 0, 0, 0),
                        1
                    );
                    assert_eq!(
                        assert_scan_parity("cr_tx", q, b"foo\rx", 0, 4, b'\n', fold, goal, 0, 0, 0),
                        1
                    );
                    assert_eq!(
                        assert_scan_parity(
                            "cr_tn", q, b"foo\r\n", 0, 4, b'\n', fold, goal, 0, 0, 0
                        ),
                        1
                    );
                }
                assert_eq!(
                    assert_scan_parity(
                        "cr_lx", b"foo\r", &long_x, 0, 4, b'\n', fold, goal, 0, 0, 0
                    ),
                    1
                );
                assert_eq!(
                    assert_scan_parity(
                        "cr_ln", b"a\r", &long_nl, 0, 66, b'\n', fold, goal, 0, 0, 0
                    ),
                    1
                );
                for &q in cr_uqs.iter() {
                    assert_eq!(
                        assert_scan_parity(
                            "cr_ux",
                            q,
                            b"\xc3\xa9\rx",
                            0,
                            3,
                            b'\n',
                            fold,
                            goal,
                            0,
                            0,
                            0
                        ),
                        1
                    );
                    assert_eq!(
                        assert_scan_parity(
                            "cr_un",
                            q,
                            b"\xc3\xa9\r\n",
                            0,
                            3,
                            b'\n',
                            fold,
                            goal,
                            0,
                            0,
                            0
                        ),
                        1
                    );
                }
            }
        }
        let mut hits: Vec<ScanHit> = Vec::new();
        assert_eq!(
            m.scan_ascii_records(
                b"foo",
                &simd_nl,
                0,
                4,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0,
                &mut hits
            ),
            4
        );
        assert_eq!(hits.len() as u64, 1);
        assert_eq!(hits[0].start, 0);
        assert_eq!(hits[0].len_cr, (4u64 << 1));
        hits.clear();
        assert_eq!(
            m.scan_ascii_records(
                b"\xc3\xa9",
                b"\xc3\xa9\r\n",
                0,
                3,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0,
                &mut hits
            ),
            3
        );
        assert_eq!(hits.len() as u64, 1);
        assert_eq!(hits[0].len_cr, (3u64 << 1));
        hits.clear();
        assert_eq!(
            m.scan_ascii_records(
                b"foo\r",
                b"zz\nfoo\r\n",
                3,
                7,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0,
                &mut hits
            ),
            7
        );
        assert_eq!(hits.len() as u64, 1);
        assert_eq!(hits[0].start, 3);
        assert_eq!(hits[0].len_cr, (4u64 << 1));
        let crlf_simd = bytes_with_tail(b"foo\r\nbar", b"", 64);
        hits.clear();
        assert_eq!(
            m.scan_ascii_records(
                b"foo",
                b"foo\r\nbar",
                0,
                5,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0,
                &mut hits
            ),
            5
        );
        assert_eq!(hits.len() as u64, 1);
        assert_eq!(hits[0].len_cr, ((3u64 << 1) | 1));
        assert_eq!(
            assert_scan_parity(
                "crlf_8",
                b"foo",
                b"foo\r\nbar",
                0,
                8,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "crlf_r",
                b"foo\r",
                b"foo\r\nbar",
                0,
                5,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "crlf_s",
                b"foo",
                &crlf_simd,
                0,
                5,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "crlf_sr",
                b"foo\r",
                &crlf_simd,
                0,
                5,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        hits.clear();
        assert_eq!(
            m.scan_ascii_records(
                b"\xc3\xa9",
                b"\xc3\xa9\r\nbar",
                0,
                4,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0,
                &mut hits
            ),
            4
        );
        assert_eq!(hits.len() as u64, 1);
        assert_eq!(hits[0].len_cr, ((2u64 << 1) | 1));
        assert_eq!(
            assert_scan_parity(
                "crlf_ur",
                b"\xc3\xa9\r",
                b"\xc3\xa9\r\nbar",
                0,
                4,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        // Separator-colliding skip hints disabled and bounds clamped.
        assert_eq!(
            assert_scan_parity(
                "skip_nl",
                b"ab",
                b"a\nb\n",
                0,
                4,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                b'\n',
                1,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "skip_nl5",
                b"ab",
                b"a\nb\n",
                0,
                4,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                b'\n',
                5,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "skip_simd",
                b"ab",
                &bytes_with_tail(b"a\nb\n", b"", 64),
                0,
                4,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                b'\n',
                1,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "skip_hit",
                b"ab",
                b"a\nb\nab\n",
                0,
                7,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                b'\n',
                1,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "skip_star",
                b"ab",
                b"a\nb\nab\n",
                0,
                7,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                b'*',
                3,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "skip_alpha",
                b"xy",
                b"xayaxy",
                0,
                6,
                b'a',
                CaseFold::Sensitive,
                MatchGoal::Score,
                b'A',
                3,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "skip_nul",
                b"ab",
                b"a\x00b\x00",
                0,
                4,
                0,
                CaseFold::Sensitive,
                MatchGoal::Score,
                b' ',
                3,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "oob_eq",
                b"foo",
                b"foo\nbar",
                7,
                7,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "oob_inv",
                b"foo",
                b"foo\nbar",
                5,
                3,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "oob_past",
                b"foo",
                b"foo\nbar",
                12,
                20,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "oob_emp_i",
                b"",
                b"foo\nbar",
                5,
                3,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "oob_emp",
                b"",
                b"foo\nbar",
                0,
                100,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            0
        );
        assert_eq!(
            assert_scan_parity(
                "oob_clamp",
                b"bar",
                b"foo\nbar",
                0,
                100,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "oob_uni",
                b"\xc3\xa9",
                b"a\n\xc3\xa9",
                0,
                100,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                0
            ),
            1
        );
        // Pre-reached max_hits returns pos0 without scanning.
        let mut pre: Vec<ScanHit> = vec![ScanHit {
            start: 99,
            len_cr: 2,
            score: 1,
        }];
        assert_eq!(
            m.scan_ascii_records(
                b"a",
                b"a\nb\n",
                0,
                4,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut pre
            ),
            0
        );
        assert_eq!(
            m.scan_ascii_records(
                b"a",
                b"xx\na\nb\n",
                3,
                7,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut pre
            ),
            3
        );
        assert_eq!(
            m.scan_ascii_records(
                b"\xc3\xa9",
                b"\xc3\xa9\n",
                0,
                3,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut pre
            ),
            0
        );
        let simd_pre = bytes_with_tail(b"foo\nbar", b"", 64);
        assert_eq!(
            m.scan_ascii_records(
                b"foo",
                &simd_pre,
                0,
                simd_pre.len() as u64,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut pre
            ),
            0
        );
        assert_eq!(
            m.scan_ascii_records(
                b"",
                b"a\n",
                0,
                2,
                b'\n',
                CaseFold::Sensitive,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut pre
            ),
            0
        );
        assert_eq!(pre.len() as u64, 1);
        assert_eq!(pre[0].start, 99);
        // Branchless multi-line skip sweep and 64-byte multi-record drain.
        let raw = bytes_with_tail(
            b"aaa\nbbb\r\n\nccc\nddd\nmain\r\neee\nfff\n",
            b"ggg\nte\xc5\xbft\nhhh\n\xe2\x84\xaa\niii\njjj\n",
            64,
        );
        let sw_qs: [&[u8]; 7] = [
            &b"main"[..],
            &b"test"[..],
            &b"zzz"[..],
            &b"s\r"[..],
            &b"bbb"[..],
            &b"kkk"[..],
            &b"sss"[..],
        ];
        for &nd in sw_qs.iter() {
            for st in 1..70u64 {
                let _ = assert_scan_parity(
                    "skip_sw",
                    nd,
                    &raw,
                    0,
                    st,
                    b'\n',
                    CaseFold::Fold,
                    MatchGoal::Score,
                    0,
                    0,
                    0,
                );
                let _ = assert_scan_parity(
                    "skip_sw",
                    nd,
                    &raw,
                    0,
                    st,
                    b'\n',
                    CaseFold::Sensitive,
                    MatchGoal::Exists,
                    0,
                    0,
                    0,
                );
            }
        }
        let long_rec = repeat_bytes(80, b"x", b"\nmain\nzzzz\n");
        hits.clear();
        assert_eq!(
            m.scan_ascii_records(
                b"main",
                &long_rec,
                0,
                long_rec.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Score,
                0,
                0,
                1,
                &mut hits
            ),
            86
        );
        assert_eq!(hits.len() as u64, 1);
        assert_eq!(hits[0].start, 81);
        let drain =
            "a\r\nab\nb\r\nxa\r\nxb\nabc\r\n\u{017f}\n0123456789012345678901234567890123456789\n"
                .as_bytes();
        for &nd in ["a", "ab", "s", "abc"].iter() {
            let _ = assert_scan_parity(
                "drain",
                nd.as_bytes(),
                drain,
                0,
                drain.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Score,
                0,
                0,
                0,
            );
            let _ = assert_scan_parity(
                "drain",
                nd.as_bytes(),
                drain,
                0,
                drain.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Exists,
                0,
                0,
                0,
            );
        }
        // Short (< 16 B) and long (> 64 B) folded Exists scans must reach forward_scan_unicode with fold=true.
        let short_s = "\u{017f}\n".as_bytes();
        let short_k = "\u{212a}\n".as_bytes();
        let long_s = repeat_bytes(70, b"x", b"\xc5\xbf\n");
        let long_k = repeat_bytes(70, b"x", b"\xe2\x84\xaa\n");
        assert_eq!(
            assert_scan_parity(
                "sk_short_s",
                b"s",
                short_s,
                0,
                short_s.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Exists,
                0,
                0,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "sk_short_k",
                b"k",
                short_k,
                0,
                short_k.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Exists,
                0,
                0,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "sk_long_s",
                b"s",
                &long_s,
                0,
                long_s.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Exists,
                0,
                0,
                0
            ),
            1
        );
        assert_eq!(
            assert_scan_parity(
                "sk_long_k",
                b"k",
                &long_k,
                0,
                long_k.len() as u64,
                b'\n',
                CaseFold::Fold,
                MatchGoal::Exists,
                0,
                0,
                0
            ),
            1
        );
        hits.clear();
        let _ = m.scan_ascii_records(
            b"a",
            drain,
            0,
            drain.len() as u64,
            b'\n',
            CaseFold::Fold,
            MatchGoal::Score,
            0,
            0,
            2,
            &mut hits,
        );
        assert_eq!(hits.len() as u64, 2);
        assert_eq!(hits[0].start, 0);
        Ok(())
    });
}
