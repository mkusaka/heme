//! `pkg/fuzzy/fuzzy_tests.blood`: the matcher against slow models of it, and pinned results.
//!
//! The functions here have the names and the arguments of the ones that the original tests call.
mod anchors;
mod ascii;
mod limits;
mod query;
mod rank;
mod scan;
mod tables;
mod unicode;

use super::*;
use crate::fuzzy::masks::{Bits, Wide};
use crate::fuzzy::{ADJACENT, Anchor, GAP, Hit, MATCH, Needle, Text};
use crate::query::{Kind, Term};
use crate::units::{bonus, fold, has_upper, is_word, unit};

const MODES: [Case; 3] = [Case::Smart, Case::Sensitive, Case::Insensitive];
const ANCHORS: [Anchor; 5] = [
    Anchor::Exact,
    Anchor::Word,
    Anchor::Prefix,
    Anchor::Suffix,
    Anchor::Whole,
];
/// Whether case is folded.
const FOLDS: [bool; 2] = [true, false];

/// Random numbers that are the same in every run.
struct Tape(u64);

impl Tape {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A number below `n`.
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn bool(&mut self) -> bool {
        self.pick(2) == 1
    }
    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.pick(all.len())]
    }
}

/// Runs a test with the eight seeds that `blood test` uses.
fn seeded(test: impl Fn(Tape)) {
    (0..8).for_each(|seed| test(Tape(seed)));
}

/// `unit` so many times, and then `tail`.
fn repeat_bytes(count: usize, unit: &[u8], tail: &[u8]) -> Vec<u8> {
    [&unit.repeat(count), tail].concat()
}
fn repeat_str(count: usize, unit: &str, tail: &str) -> String {
    unit.repeat(count) + tail
}
fn bytes_with_tail(head: impl AsRef<[u8]>, tail: impl AsRef<[u8]>, pad: usize) -> Vec<u8> {
    [head.as_ref(), tail.as_ref(), &vec![b'x'; pad]].concat()
}
/// `window` between other bytes, with enough of them to load a whole block.
fn pad_window(
    prefix: impl AsRef<[u8]>,
    window: impl AsRef<[u8]>,
    suffix: impl AsRef<[u8]>,
) -> Vec<u8> {
    let parts = [
        prefix.as_ref(),
        window.as_ref(),
        suffix.as_ref(),
        &[b'z'; 64],
    ];
    parts.concat()
}

/// A character in the generated texts. Characters with the same class fold to each other; 0 stands
/// for one that has no other case, and 255 for bytes that are no character.
#[derive(Clone, Copy)]
struct Sym(&'static [u8], u8);

const INVALID: u8 = 255;

/// Adds a random character that `sym` can match.
fn push_fold_partner(t: &mut Tape, syms: &[Sym], sym: Sym, out: &mut Vec<u8>) {
    let same = |s: &&Sym| s.1 == sym.1 && s.1 != 0 && s.1 != INVALID;
    let same: Vec<&Sym> = syms.iter().filter(same).collect();
    match same.len() {
        0 => out.extend(sym.0),
        n => out.extend(same[t.pick(n)].0),
    }
}

fn fold_of(mode: Case, needle: impl AsRef<[u8]>) -> bool {
    match mode {
        Case::Smart => !has_upper(needle.as_ref()),
        Case::Sensitive => false,
        Case::Insensitive => true,
    }
}

/// The score and the positions of the bytes that match.
type Match = (i64, Vec<usize>);

/// A matcher with a mode. An empty needle, which no query has, is in every line.
struct M {
    mode: Case,
    m: Matcher,
}

impl M {
    fn new(mode: Case) -> M {
        M {
            mode,
            m: Matcher::new(),
        }
    }
    fn score_only(&mut self, needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>) -> Option<i64> {
        let folded = fold_of(self.mode, &needle);
        self.score_only_folded(needle, line, folded)
    }
    fn score_only_folded(
        &mut self,
        needle: impl AsRef<[u8]>,
        line: impl AsRef<[u8]>,
        folded: bool,
    ) -> Option<i64> {
        let needle = needle.as_ref();
        if needle.is_empty() {
            return Some(0);
        }
        self.m.score(&Needle::new(needle, folded), line.as_ref())
    }
    fn match_indices(&mut self, needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>) -> Option<Match> {
        let folded = fold_of(self.mode, &needle);
        let mut found = Vec::new();
        let score = self.match_indices_folded_into(needle, line, folded, &mut found)?;
        Some((score, found))
    }
    fn match_indices_folded_into(
        &mut self,
        needle: impl AsRef<[u8]>,
        line: impl AsRef<[u8]>,
        folded: bool,
        found: &mut Vec<usize>,
    ) -> Option<i64> {
        let needle = needle.as_ref();
        if needle.is_empty() {
            return Some(0);
        }
        let needle = Needle::new(needle, folded);
        self.m.trace(&needle, line.as_ref(), found)
    }
    /// The score of the line `text[from..to]` of less than 64 bytes, for which 64 bytes are loaded
    /// at once.
    fn score_window(
        &mut self,
        needle: impl AsRef<[u8]>,
        text: &[u8],
        (from, to): (usize, usize),
        folded: bool,
    ) -> Option<i64> {
        let needle = needle.as_ref();
        if needle.is_empty() {
            return Some(0);
        }
        let needle = Needle::new(needle, folded);
        let line = &text[from..to];
        if !needle.ascii {
            return self.m.score(&needle, line);
        }
        let part = Wide::at(text, from).within(u64::before(line.len()));
        self.m.score_loaded(&needle, line, part)
    }
    /// The score of an ASCII needle in a line whose first match is at `first`.
    fn score_from(
        &mut self,
        needle: impl AsRef<[u8]>,
        line: impl AsRef<[u8]>,
        folded: bool,
        first: usize,
    ) -> Option<i64> {
        let needle = Needle::new(needle.as_ref(), folded);
        self.m.score_from(&needle, line.as_ref(), first)
    }
}

/// Whether `needle` is a subsequence of `line`.
fn is_subseq(needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>, folded: bool) -> bool {
    let needle = needle.as_ref();
    needle.is_empty() || Needle::new(needle, folded).is_in(line.as_ref())
}

fn score_of(needle: &str, line: &str) -> Option<i64> {
    M::new(Case::Smart).score_only(needle, line)
}

type Span = (usize, usize);

fn slot_span(
    needle: impl AsRef<[u8]>,
    line: impl AsRef<[u8]>,
    folded: bool,
    anchor: Anchor,
) -> Option<Span> {
    if needle.as_ref().is_empty() {
        return None;
    }
    let needle = Needle::new(needle.as_ref(), folded);
    Text::new(&needle).find(&needle, line.as_ref(), anchor)
}
fn slot_score(
    needle: impl AsRef<[u8]>,
    line: impl AsRef<[u8]>,
    folded: bool,
    anchor: Anchor,
) -> Option<i64> {
    if needle.as_ref().is_empty() {
        return None;
    }
    let needle = Needle::new(needle.as_ref(), folded);
    Text::new(&needle).score(&needle, line.as_ref(), anchor)
}
fn anchored(
    needle: impl AsRef<[u8]>,
    line: impl AsRef<[u8]>,
    mode: Case,
    anchor: Anchor,
) -> Option<i64> {
    let folded = fold_of(mode, &needle);
    slot_score(needle, line, folded, anchor)
}
fn exact_offset(needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>, folded: bool) -> Option<usize> {
    slot_span(needle, line, folded, Anchor::Exact).map(|s| s.0)
}
fn exact_at(needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>, mode: Case) -> Option<usize> {
    let folded = fold_of(mode, &needle);
    exact_offset(needle, line, folded)
}

/// The index of a line and its score.
type Ranked = (usize, i64);

/// The matching lines, best first. `bfzf` has the same as the library function `rank_lines`.
fn rank_lines(
    mode: Case,
    query: impl AsRef<str>,
    lines: &[impl AsRef<str>],
    limit: usize,
    exact: bool,
) -> Vec<Ranked> {
    let query = Query::parse(query.as_ref(), exact, mode);
    let mut m = Matcher::new();
    let mut hits = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let line = line.as_ref().as_bytes();
        let mut score = |total: i64, group: &Vec<Term>| {
            let first = group.iter().find_map(|t| t.score(&mut m, line));
            first.map(|s| total + s)
        };
        if let Some(score) = query.groups.iter().try_fold(0, &mut score) {
            hits.push(Hit::new(i, line.len(), false, score));
        }
    }
    crate::records::sort(&mut hits, true);
    hits.truncate(if limit == 0 { usize::MAX } else { limit });
    hits.iter().map(|h| (h.start, h.score)).collect()
}
fn order_mode(query: impl AsRef<str>, lines: &[impl AsRef<str>], exact: bool) -> Vec<usize> {
    let ranked = rank_lines(Case::Smart, query, lines, 0, exact);
    ranked.iter().map(|r| r.0).collect()
}
fn order(query: impl AsRef<str>, lines: &[impl AsRef<str>]) -> Vec<usize> {
    order_mode(query, lines, false)
}

// Models of the matcher.

const NEVER: i64 = i64::MIN / 4;

fn gap_cost(gap: usize) -> i64 {
    GAP + gap as i64 - 1
}
fn same(a: u8, b: u8, folded: bool) -> bool {
    a == b || folded && a.eq_ignore_ascii_case(&b)
}

/// The score of an alignment of ASCII bytes.
fn rescore_ascii(needle: &[u8], line: &[u8], at: &[usize]) -> i64 {
    let mut total = 0;
    for (k, &j) in at.iter().enumerate() {
        total += MATCH - i64::from(line[j] != needle[k]);
        total += match k.checked_sub(1).map(|p| j - at[p] - 1) {
            None => bonus(line, j),
            Some(0) => ADJACENT,
            Some(gap) => bonus(line, j) - gap_cost(gap),
        };
    }
    total
}

/// The best score of all alignments, one by one. For small inputs.
fn brute_ascii(needle: &[u8], line: &[u8], folded: bool, last: Option<usize>) -> Option<i64> {
    let Some((want, rest)) = needle.split_first() else {
        return Some(0);
    };
    let from = last.map_or(0, |l| l + 1);
    let starts = (from..line.len()).filter(|j| same(*want, line[*j], folded));
    let scores = starts.filter_map(|j| {
        let step = match last.map(|l| j - l - 1) {
            None => bonus(line, j),
            Some(0) => ADJACENT,
            Some(gap) => bonus(line, j) - gap_cost(gap),
        };
        let after = brute_ascii(rest, line, folded, Some(j))?;
        Some(MATCH - i64::from(line[j] != *want) + step + after)
    });
    scores.max()
}

/// The best score, row by row.
fn ref_dp_ascii(needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>, folded: bool) -> Option<i64> {
    let (needle, line) = (needle.as_ref(), line.as_ref());
    if needle.is_empty() {
        return Some(0);
    }
    let worth = |k: usize, j: usize| MATCH - i64::from(line[j] != needle[k]);
    let row = |k: usize, before: &[i64]| {
        let mut gap = NEVER;
        let mut row = vec![NEVER; line.len()];
        for j in 0..line.len() {
            if j >= 2 {
                gap = (gap - 1).max(before[j - 2] - GAP);
            }
            if j > 0 && same(needle[k], line[j], folded) {
                let best = (before[j - 1] + ADJACENT).max(gap + bonus(line, j));
                row[j] = best + worth(k, j);
            }
        }
        row
    };
    let first = |j: usize| match same(needle[0], line[j], folded) {
        true => worth(0, j) + bonus(line, j),
        false => NEVER,
    };
    let first: Vec<i64> = (0..line.len()).map(first).collect();
    let last = (1..needle.len()).fold(first, |before, k| row(k, &before));
    last.into_iter().max().filter(|s| *s > NEVER / 2)
}

/// Compares every way to match an ASCII needle. `exact` is false when a limit makes the matcher
/// greedy, so that the model does not apply.
fn assert_ascii_parity(m: &mut M, needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>, exact: bool) {
    let (needle, line) = (needle.as_ref(), line.as_ref());
    let folded = match m.mode {
        Case::Smart => !needle.iter().any(u8::is_ascii_uppercase),
        mode => mode == Case::Insensitive,
    };
    assert_eq!(fold_of(m.mode, needle), folded);
    let score = m.score_only(needle, line);
    assert_eq!(m.score_only_folded(needle, line, folded), score);
    let mut into = vec![999];
    let traced = m.match_indices_folded_into(needle, line, folded, &mut into);
    assert_eq!(traced, score);
    if exact {
        assert_eq!(
            score,
            ref_dp_ascii(needle, line, folded),
            "{needle:?} {line:?}"
        );
    }
    if line.len() < 64 {
        let text = pad_window("xx", line, "yy");
        let at = (2, 2 + line.len());
        assert_eq!(m.score_window(needle, &text, at, folded), score);
    }
    assert_eq!(is_subseq(needle, line, folded), score.is_some());
    let found = m.match_indices(needle, line);
    assert_eq!(found.as_ref().map(|f| f.0), score);
    let Some((score, at)) = found else {
        assert_eq!(into, [999]);
        return;
    };
    assert_eq!(into[0], 999);
    assert_eq!(into[1..], at[..]);
    assert_eq!(at.len(), needle.len());
    assert!(at.is_sorted_by(|a, b| a < b));
    for (k, j) in at.iter().enumerate() {
        assert!(same(needle[k], line[*j], folded));
    }
    assert_eq!(rescore_ascii(needle, line, &at), score);
}

/// A character of a line or a needle.
struct Unit {
    raw: u32,
    key: u32,
    start: usize,
    len: usize,
    bonus: i64,
}

fn decode_units(bytes: &[u8], folded: bool) -> Vec<Unit> {
    let mut units = Vec::new();
    let mut start = 0;
    while start < bytes.len() {
        let (raw, len) = unit(bytes, start);
        units.push(Unit {
            raw,
            key: if folded { fold(raw) } else { raw },
            start,
            len,
            bonus: bonus(bytes, start),
        });
        start += len;
    }
    units
}

/// What a character of the needle is worth, whose bytes count like neighbors.
fn unit_worth(needle: &Unit, line: &Unit) -> i64 {
    let len = needle.len as i64;
    MATCH * len + ADJACENT * (len - 1) - i64::from(needle.raw != line.raw)
}

/// What a match at `at` adds after one at `last`. A gap is measured in bytes.
fn unit_step(line: &[Unit], last: Option<usize>, at: usize) -> i64 {
    match last {
        None => line[at].bonus,
        Some(l) if l + 1 == at => ADJACENT,
        Some(l) => line[at].bonus - gap_cost(line[at].start - line[l + 1].start),
    }
}

fn brute_unicode(needle: &[Unit], line: &[Unit], last: Option<usize>) -> Option<i64> {
    let Some((want, rest)) = needle.split_first() else {
        return Some(0);
    };
    let from = last.map_or(0, |l| l + 1);
    let starts = (from..line.len()).filter(|i| line[*i].key == want.key);
    let scores = starts.filter_map(|i| {
        let after = brute_unicode(rest, line, Some(i))?;
        Some(unit_worth(want, &line[i]) + unit_step(line, last, i) + after)
    });
    scores.max()
}

fn ref_dp_units(needle: &[Unit], line: &[Unit]) -> Option<i64> {
    let Some((first, rest)) = needle.split_first() else {
        return Some(0);
    };
    let hit = |want: &Unit, i: usize| line[i].key == want.key;
    let start = |i: usize| match hit(first, i) {
        true => line[i].bonus + unit_worth(first, &line[i]),
        false => NEVER,
    };
    let row: Vec<i64> = (0..line.len()).map(start).collect();
    let last = rest.iter().fold(row, |before, want| {
        let best = |i: usize| {
            let from = (0..i).filter(|p| before[*p] > NEVER / 2);
            let from = from.map(|p| before[p] + unit_step(line, Some(p), i));
            let best = from.max().filter(|_| hit(want, i));
            best.map_or(NEVER, |b| b + unit_worth(want, &line[i]))
        };
        (0..line.len()).map(best).collect()
    });
    last.into_iter().max().filter(|s| *s > NEVER / 2)
}
fn ref_dp_unicode(needle: &[u8], line: &[u8], folded: bool) -> Option<i64> {
    ref_dp_units(&decode_units(needle, folded), &decode_units(line, folded))
}

/// Compares every way to match with the model. `brute` checks the model as well.
fn assert_unicode_parity(m: &mut M, needle: impl AsRef<[u8]>, line: impl AsRef<[u8]>, brute: bool) {
    let (needle, line) = (needle.as_ref(), line.as_ref());
    let folded = fold_of(m.mode, needle);
    let (wanted, units) = (decode_units(needle, folded), decode_units(line, folded));
    let model = ref_dp_units(&wanted, &units);
    if brute {
        assert_eq!(model, brute_unicode(&wanted, &units, None));
    }
    assert_eq!(m.score_only(needle, line), model, "{needle:?} {line:?}");
    assert_eq!(m.score_only_folded(needle, line, folded), model);
    let mut into = vec![999];
    let traced = m.match_indices_folded_into(needle, line, folded, &mut into);
    assert_eq!(traced, model);
    if line.len() < 64 {
        let text = pad_window("xx", line, "yy");
        let at = (2, 2 + line.len());
        assert_eq!(m.score_window(needle, &text, at, folded), model);
    }
    assert_eq!(is_subseq(needle, line, folded), model.is_some());
    let found = m.match_indices(needle, line);
    assert_eq!(found.as_ref().map(|f| f.0), model);
    let Some((score, at)) = found else {
        assert_eq!(into, [999]);
        return;
    };
    assert_eq!(into[1..], at[..]);
    // The positions are those of whole characters, and add up to the score.
    let mut at = &at[..];
    let mut last = None;
    let mut total = 0;
    for want in &wanted {
        let i = units.iter().position(|u| u.start == at[0]).unwrap();
        let bytes: Vec<usize> = (units[i].start..units[i].start + units[i].len).collect();
        assert_eq!(units[i].key, want.key);
        assert_eq!(at[..bytes.len()], bytes);
        at = &at[bytes.len()..];
        total += unit_worth(want, &units[i]) + unit_step(&units, last, i);
        last = Some(i);
    }
    assert!(at.is_empty());
    assert_eq!(total, score);
}

/// Where a term is, and its score, by a look at every place.
fn ref_anchor(needle: &[u8], line: &[u8], folded: bool, anchor: Anchor) -> Option<(Span, i64)> {
    let (wanted, units) = (decode_units(needle, folded), decode_units(line, folded));
    if wanted.is_empty() {
        return None;
    }
    let end = |i: usize| units.get(i).map_or(line.len(), |u| u.start);
    let places = (0..units.len()).filter(|i| {
        let here = units[*i..].iter().take(wanted.len());
        here.len() == wanted.len() && here.zip(&wanted).all(|(a, b)| a.key == b.key)
    });
    let mut places = places.filter(|i| {
        let (start, end) = (end(*i), end(*i + wanted.len()));
        match anchor {
            Anchor::Exact => true,
            Anchor::Word => is_word(line, start, end),
            Anchor::Prefix => start == 0,
            Anchor::Suffix => end == line.len(),
            Anchor::Whole => start == 0 && end == line.len(),
        }
    });
    let at = places.next()?;
    let span = (end(at), end(at + wanted.len()));
    let n = needle.len() as i64;
    let here = units[at..].iter().zip(&wanted);
    let other_case = here.filter(|(a, b)| a.raw != b.raw).count() as i64;
    let score = 32 + MATCH * n + ADJACENT * (n - 1) + bonus(line, span.0) - other_case;
    Some((span, score))
}

fn assert_anchor_all(needle: &[u8], line: &[u8], folded: bool, anchor: Anchor) {
    let want = ref_anchor(needle, line, folded, anchor);
    let shown = || format!("{needle:?} {line:?} {folded} {anchor:?}");
    let span = slot_span(needle, line, folded, anchor);
    assert_eq!(span, want.map(|w| w.0), "{}", shown());
    let score = slot_score(needle, line, folded, anchor);
    assert_eq!(score, want.map(|w| w.1), "{}", shown());
}

/// `line` without the white space that an anchored term leaves out.
fn ref_trim<'l>(line: &'l str, kind: Kind, needle: &str) -> &'l str {
    let mut out = line;
    if matches!(kind, Kind::Prefix | Kind::Whole) && !needle.starts_with(char::is_whitespace) {
        out = out.trim_start();
    }
    if matches!(kind, Kind::Suffix | Kind::Whole) && !needle.ends_with(char::is_whitespace) {
        out = out.trim_end();
    }
    out
}

/// A model of [`rank_lines`] for queries without `|`.
fn ref_rank_lines(
    mode: Case,
    query: &str,
    lines: &[impl AsRef<str>],
    limit: usize,
    exact: bool,
) -> Vec<Ranked> {
    let query = Query::parse(query, exact, mode);
    let score = |term: &Term, line: &str| {
        let text = std::str::from_utf8(term.needle.text()).unwrap();
        let folded = fold_of(mode, text);
        let anchor = match term.kind {
            Kind::Fuzzy => return ref_dp_unicode(text.as_bytes(), line.as_bytes(), folded),
            Kind::Exact => Anchor::Exact,
            Kind::Word => Anchor::Word,
            Kind::Prefix => Anchor::Prefix,
            Kind::Suffix => Anchor::Suffix,
            Kind::Whole => Anchor::Whole,
        };
        let line = ref_trim(line, term.kind, text);
        ref_anchor(text.as_bytes(), line.as_bytes(), folded, anchor).map(|r| r.1)
    };
    let mut out: Vec<(i64, usize, usize)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let line = line.as_ref();
        let total = query.groups.iter().try_fold(0, |total, group| {
            let [term] = &group[..] else {
                panic!("no alternatives");
            };
            match (term.negate, score(term, line)) {
                (false, Some(s)) => Some(total + s),
                (true, None) => Some(total),
                _ => None,
            }
        });
        out.extend(total.map(|t| (-t, line.len(), i)));
    }
    out.sort_unstable();
    out.truncate(if limit == 0 { usize::MAX } else { limit });
    out.into_iter().map(|(score, _, i)| (i, -score)).collect()
}
