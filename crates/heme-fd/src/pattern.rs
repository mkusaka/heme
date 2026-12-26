//! How PATTERN is compared. Each kind compiles once to the cheapest matcher that answers it.
use crate::glob;
use crate::regex::{Refused, Regex};
use memchr::memmem;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Literal,
    /// `--exact`: the whole subject, literally.
    Exact,
    Glob,
    Regex,
}

/// The byte range a pattern matched; empty when there is nothing to highlight.
pub type Span = (usize, usize);

enum Matcher {
    Any,
    /// Matches everything, as a whole.
    AnyWhole,
    Literal(Box<memmem::Finder<'static>>),
    /// ASCII case folding; the needle is lowercase.
    Folded(Vec<u8>),
    Whole(Vec<u8>),
    WholeFolded(Vec<u8>),
    /// Unicode case folding, for needles outside ASCII.
    Wide(Box<regex_automata::meta::Regex>),
    WholeWide(Box<regex_automata::meta::Regex>),
    GlobEdges {
        prefix: Vec<u8>,
        suffix: Vec<u8>,
        fold: bool,
    },
    Glob(glob::Matcher),
    Regex(Box<Regex>),
}

pub struct Pattern {
    main: Matcher,
    ands: Vec<Matcher>,
}

fn has_letter(b: &[u8]) -> bool {
    b.iter().any(u8::is_ascii_alphabetic)
}

/// A literal search under simple case folding. Bytes that spell no scalar match only themselves.
fn wide(needle: &[u8]) -> Box<regex_automata::meta::Regex> {
    use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, Hir};
    let mut parts = vec![];
    for chunk in needle.utf8_chunks() {
        for c in chunk.valid().chars() {
            let mut set = ClassUnicode::new([ClassUnicodeRange::new(c, c)]);
            set.case_fold_simple();
            parts.push(Hir::class(Class::Unicode(set)));
        }
        if !chunk.invalid().is_empty() {
            parts.push(Hir::literal(chunk.invalid()));
        }
    }
    let config = regex_automata::meta::Config::new()
        .utf8_empty(false)
        .nfa_size_limit(None);
    let re = regex_automata::meta::Builder::new()
        .configure(config)
        .build_from_hir(&Hir::concat(parts))
        .expect("a sequence of classes always compiles");
    Box::new(re)
}

fn find_folded(t: &[u8], low: &[u8]) -> Option<usize> {
    let last = t.len().checked_sub(low.len())?;
    let (first, rest) = (low[0], &low[1..]);
    let hit = |i: &usize| t[i + 1..i + low.len()].eq_ignore_ascii_case(rest);
    memchr::memchr2_iter(first, first.to_ascii_uppercase(), &t[..=last]).find(hit)
}

fn ends_folded(t: &[u8], suffix: &[u8]) -> bool {
    t.len() >= suffix.len() && t[t.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

fn compile_glob(p: &[u8], fold: bool, leaf_only: bool) -> Matcher {
    let plain = !p.iter().any(|b| b"?[]{}\\/".contains(b));
    if plain && !p.contains(&b'*') {
        return if fold {
            Matcher::WholeFolded(p.to_ascii_lowercase())
        } else {
            Matcher::Whole(p.to_vec())
        };
    }
    if plain && leaf_only {
        let lits: Vec<&[u8]> = p.split(|b| *b == b'*').filter(|s| !s.is_empty()).collect();
        let (lead, trail) = (p[0] != b'*', p[p.len() - 1] != b'*');
        match (&lits[..], lead, trail) {
            ([], ..) => return Matcher::AnyWhole,
            ([a], ..) if lead != trail => {
                let (prefix, suffix) = if lead { (*a, &b""[..]) } else { (&b""[..], *a) };
                return edges(prefix, suffix, fold);
            }
            ([a, b], true, true) => return edges(a, b, fold),
            _ => {}
        }
    }
    Matcher::Glob(glob::Matcher::new(p, fold))
}

fn edges(prefix: &[u8], suffix: &[u8], fold: bool) -> Matcher {
    Matcher::GlobEdges {
        prefix: prefix.to_vec(),
        suffix: suffix.to_vec(),
        fold,
    }
}

fn compile(text: &[u8], kind: Kind, fold: bool, leaf_only: bool) -> Result<Matcher, Refused> {
    if text.is_empty() {
        return Ok(Matcher::Any);
    }
    let wide_fold = fold && !text.is_ascii();
    let fold = fold && has_letter(text);
    Ok(match kind {
        Kind::Literal if wide_fold => Matcher::Wide(wide(text)),
        Kind::Literal if fold => Matcher::Folded(text.to_ascii_lowercase()),
        Kind::Literal => Matcher::Literal(Box::new(memmem::Finder::new(text).into_owned())),
        Kind::Exact if wide_fold => Matcher::WholeWide(wide(text)),
        Kind::Exact if fold => Matcher::WholeFolded(text.to_ascii_lowercase()),
        Kind::Exact => Matcher::Whole(text.to_vec()),
        Kind::Glob => compile_glob(text, fold, leaf_only),
        Kind::Regex => {
            let text = std::str::from_utf8(text).expect("the parser refuses raw regex bytes");
            Matcher::Regex(Box::new(Regex::new(text, fold || wide_fold)?))
        }
    })
}

impl Matcher {
    fn is_match(&self, t: &[u8]) -> bool {
        match self {
            Matcher::Any | Matcher::AnyWhole => true,
            Matcher::Literal(f) => f.find(t).is_some(),
            Matcher::Folded(low) => find_folded(t, low).is_some(),
            Matcher::Whole(n) => t == n,
            Matcher::WholeFolded(n) => t.eq_ignore_ascii_case(n),
            Matcher::Wide(r) => r.is_match(t),
            Matcher::WholeWide(_) => self.find(t).is_some(),
            Matcher::GlobEdges {
                prefix,
                suffix,
                fold,
            } => {
                t.len() >= prefix.len() + suffix.len()
                    && if *fold {
                        ends_folded(t, suffix) && t[..prefix.len()].eq_ignore_ascii_case(prefix)
                    } else {
                        t.ends_with(suffix) && t.starts_with(prefix)
                    }
            }
            Matcher::Glob(g) => g.is_match(t),
            Matcher::Regex(r) => r.is_match(t),
        }
    }

    fn find(&self, t: &[u8]) -> Option<Span> {
        match self {
            Matcher::Any => Some((0, 0)),
            Matcher::Literal(f) => f.find(t).map(|at| (at, at + f.needle().len())),
            Matcher::Folded(low) => find_folded(t, low).map(|at| (at, at + low.len())),
            Matcher::Wide(r) => r.find(t).map(|m| (m.start(), m.end())),
            Matcher::WholeWide(r) => r
                .find(t)
                .map(|m| (m.start(), m.end()))
                .filter(|m| *m == (0, t.len())),
            Matcher::Regex(r) => r.find(t),
            _ => self.is_match(t).then_some((0, t.len())),
        }
    }
}

impl Pattern {
    pub fn new(text: &[u8], kind: Kind, fold: bool, leaf_only: bool) -> Result<Self, Refused> {
        Ok(Pattern {
            main: compile(text, kind, fold, leaf_only)?,
            ands: vec![],
        })
    }

    /// Requires one more pattern on the same subject.
    pub fn and(&mut self, text: &[u8], kind: Kind, fold: bool, leaf: bool) -> Result<(), Refused> {
        self.ands.push(compile(text, kind, fold, leaf)?);
        Ok(())
    }

    /// Whether every entry matches without looking at it.
    pub fn is_any(&self) -> bool {
        matches!(self.main, Matcher::Any) && self.ands.is_empty()
    }

    pub fn is_match(&self, t: &[u8]) -> bool {
        self.main.is_match(t) && self.ands.iter().all(|m| m.is_match(t))
    }

    /// The span to highlight, when every pattern matches.
    pub fn find(&self, t: &[u8]) -> Option<Span> {
        self.ands
            .iter()
            .all(|m| m.is_match(t))
            .then(|| self.main.find(t))
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(p: &str, kind: Kind, fold: bool, t: &[u8]) -> Option<Span> {
        Pattern::new(p.as_bytes(), kind, fold, true)
            .unwrap()
            .find(t)
    }

    #[test]
    fn unicode_folding_reaches_letters_ascii_folds_to() {
        assert_eq!(
            span("CAFÉ", Kind::Literal, true, "a café".as_bytes()),
            Some((2, 7))
        );
        assert_eq!(
            span("Ké", Kind::Exact, true, "\u{212a}é".as_bytes()),
            Some((0, 5))
        );
        assert_eq!(span("k", Kind::Literal, true, "\u{212a}".as_bytes()), None);
    }

    #[test]
    fn folded_search_finds_the_leftmost_hit() {
        assert_eq!(span("ab", Kind::Literal, true, b"xAaB"), Some((2, 4)));
        assert_eq!(span("abc", Kind::Literal, true, b"ab"), None);
    }

    #[test]
    fn specialized_globs_agree_with_the_general_matcher() {
        for p in ["*.rs", "a*", "a*b", "*a*", "*", "**", "ab", "a*b*"] {
            for t in ["a.rs", "ab", "b", "aXb", "A.RS", ""] {
                for fold in [false, true] {
                    let want = glob::Matcher::new(p.as_bytes(), fold).is_match(t.as_bytes());
                    let got = Pattern::new(p.as_bytes(), Kind::Glob, fold, true).unwrap();
                    assert_eq!(got.is_match(t.as_bytes()), want, "{p} {t} {fold}");
                }
            }
        }
    }
}
