//! Lowers a default-dialect tree to `regex-automata`, which runs it in linear time.
use super::parse::{Bound, INF, Part, Tree};
use super::sets::{RAW_BASE, Set};
use regex_automata::{Anchored, Input, meta, util::captures::Captures};
use regex_syntax::hir::{self, Hir, Look};

/// What the haystack is, which decides how anchors and `\n` are lowered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Haystack {
    /// Any slice made of `\n`-terminated lines: a match never crosses a line, and `^`/`$`/`\A`/`\z`
    /// are line edges. The same program is exact for one line and for a whole buffer.
    Lines,
    /// One haystack searched as written (`-U` buffers and `--null-data` records).
    Whole,
}

fn class(set: &Set, hay: Haystack) -> Hir {
    let without_nl;
    let set = if hay == Haystack::Lines && set.contains(10) {
        without_nl = set.difference(&Set::one(10));
        &without_nl
    } else {
        set
    };
    if let Some(c) = set.single() {
        return if c >= RAW_BASE {
            Hir::literal([(c - RAW_BASE + 128) as u8])
        } else if let Some(c) = char::from_u32(c) {
            Hir::literal(c.encode_utf8(&mut [0; 4]).as_bytes().to_vec())
        } else {
            Hir::fail()
        };
    }
    let unicode = set.to_class();
    if !set.has_raw_bytes() {
        return if unicode.ranges().is_empty() {
            Hir::fail()
        } else {
            Hir::class(hir::Class::Unicode(unicode))
        };
    }
    let mut bytes = hir::ClassBytes::empty();
    let mut wide = hir::ClassUnicode::empty();
    for &(lo, hi) in &set.0 {
        if lo < 128 {
            bytes.push(hir::ClassBytesRange::new(lo as u8, (hi.min(128) - 1) as u8));
        }
        if hi > RAW_BASE {
            let lo = lo.max(RAW_BASE) - RAW_BASE + 128;
            bytes.push(hir::ClassBytesRange::new(
                lo as u8,
                (hi - RAW_BASE + 127) as u8,
            ));
        }
    }
    for r in unicode.ranges() {
        if r.end() as u32 >= 128 {
            wide.push(*r);
        }
    }
    let bytes = Hir::class(hir::Class::Bytes(bytes));
    if wide.ranges().is_empty() {
        bytes
    } else {
        Hir::alternation(vec![bytes, Hir::class(hir::Class::Unicode(wide))])
    }
}

/// `None` when the tree needs the backtracking engine.
fn lower(t: &Tree, id: usize, hay: Haystack) -> Option<Hir> {
    let lines = hay == Haystack::Lines;
    Some(match &t.parts[id] {
        Part::Nothing => Hir::empty(),
        Part::Sym(s) => class(&t.sets[*s], hay),
        Part::AtStart if lines => Hir::look(Look::StartLF),
        Part::AtEnd if lines => Hir::look(Look::EndLF),
        Part::AtStart => Hir::look(Look::Start),
        Part::AtEnd => Hir::look(Look::End),
        Part::LineStart(false) => Hir::look(Look::StartLF),
        Part::LineEnd(false) => Hir::look(Look::EndLF),
        Part::LineStart(true) => Hir::look(Look::StartCRLF),
        Part::LineEnd(true) => Hir::look(Look::EndCRLF),
        Part::Series(kids) => Hir::concat(
            kids.iter()
                .map(|k| lower(t, *k, hay))
                .collect::<Option<_>>()?,
        ),
        Part::Choice(kids) => Hir::alternation(
            kids.iter()
                .map(|k| lower(t, *k, hay))
                .collect::<Option<_>>()?,
        ),
        Part::Repeat {
            body,
            min,
            max,
            possessive: false,
            lazy,
        } => Hir::repetition(hir::Repetition {
            min: u32::try_from(*min).ok()?,
            max: if *max == INF {
                None
            } else {
                Some(u32::try_from(*max).ok()?)
            },
            greedy: !lazy,
            sub: Box::new(lower(t, *body, hay)?),
        }),
        Part::Capture { idx, body } => Hir::capture(hir::Capture {
            index: *idx as u32,
            name: None,
            sub: Box::new(lower(t, *body, hay)?),
        }),
        Part::WordBound { unicode, kind, .. } => Hir::look(match (kind, unicode) {
            (Bound::Boundary, true) => Look::WordUnicode,
            (Bound::Boundary, false) => Look::WordAscii,
            (Bound::NotBoundary, true) => Look::WordUnicodeNegate,
            (Bound::NotBoundary, false) => Look::WordAsciiNegate,
            (Bound::Start, true) => Look::WordStartUnicode,
            (Bound::Start, false) => Look::WordStartAscii,
            (Bound::End, true) => Look::WordEndUnicode,
            (Bound::End, false) => Look::WordEndAscii,
            (Bound::StartHalf, true) => Look::WordStartHalfUnicode,
            (Bound::StartHalf, false) => Look::WordStartHalfAscii,
            (Bound::EndHalf, true) => Look::WordEndHalfUnicode,
            (Bound::EndHalf, false) => Look::WordEndHalfAscii,
        }),
        _ => return None,
    })
}

pub struct Dfa {
    re: meta::Regex,
    /// Every match begins with a Unicode `\b{start-half}`, see [`Dfa::find`].
    half_start: bool,
}

fn starts_with_half_bound(t: &Tree, part: usize) -> bool {
    match &t.parts[part] {
        Part::WordBound { unicode, kind, .. } => *unicode && *kind == Bound::StartHalf,
        Part::Series(v) => v.first().is_some_and(|p| starts_with_half_bound(t, *p)),
        Part::Capture { body, .. } => starts_with_half_bound(t, *body),
        _ => false,
    }
}

/// Whether a half boundary at `at` lacks a whole character before it. `regex-automata` looks past
/// stray continuation bytes to the scalar before them, which bgrep does not. bgrep also cannot see
/// a character that began before `from`, where the search started: an empty match in front of a
/// multi-byte character makes the next search start inside it.
fn no_scalar_before(hay: &[u8], at: usize, from: usize) -> bool {
    if at == 0 || hay[at - 1] < 0x80 {
        return false;
    }
    let (c, w) = bstr::decode_last_utf8(&hay[..at]);
    c.is_none() || (from < at && at - w < from)
}

impl Dfa {
    pub fn new(t: &Tree, hay: Haystack) -> Option<Dfa> {
        let re = meta::Regex::builder()
            .configure(
                meta::Config::new()
                    .utf8_empty(false)
                    .nfa_size_limit(Some(256 << 20))
                    .hybrid_cache_capacity(8 << 20),
            )
            .build_from_hir(&lower(t, t.root, hay)?)
            .ok()?;
        Some(Dfa {
            re,
            half_start: starts_with_half_bound(t, t.root),
        })
    }

    pub fn find(&self, hay: &[u8], mut at: usize) -> Option<(usize, usize)> {
        let from = at;
        while at <= hay.len() {
            let m = self.re.search(&Input::new(hay).range(at..))?;
            if !self.half_start || !no_scalar_before(hay, m.start(), from) {
                return Some((m.start(), m.end()));
            }
            at = m.start() + 1;
        }
        None
    }

    /// The end of some match at or after `at`; cheaper than [`Dfa::find`].
    pub fn find_end(&self, hay: &[u8], at: usize) -> Option<usize> {
        if self.half_start {
            return self.find(hay, at).map(|m| m.1);
        }
        self.re
            .search_half(&Input::new(hay).range(at..))
            .map(|m| m.offset())
    }

    /// Whether the pattern can match the empty string at `at`, even if it prefers a longer match.
    pub fn matches_empty_at(&self, hay: &[u8], at: usize) -> bool {
        let input = Input::new(hay).range(at..at).anchored(Anchored::Yes);
        self.re.search_half(&input).is_some()
    }

    pub fn captures(&self, hay: &[u8], at: usize) -> Option<Vec<Option<(usize, usize)>>> {
        let at = if self.half_start {
            self.find(hay, at)?.0
        } else {
            at
        };
        let mut caps: Captures = self.re.create_captures();
        self.re
            .search_captures(&Input::new(hay).range(at..), &mut caps);
        caps.is_match()
            .then(|| caps.iter().map(|s| s.map(|s| (s.start, s.end))).collect())
    }
}
