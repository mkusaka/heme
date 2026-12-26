//! The query language: `fuzzy`, `'exact`, `'word'`, `^prefix`, `suffix$`, `!not` and `a | b`.
use crate::fuzzy::{Matcher, Needle};
use crate::units::{bonus, fold, has_upper, is_word, space_at, space_before, unit};
use memchr::memmem::Finder;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Fuzzy,
    Exact,
    /// A substring between word boundaries.
    Word,
    Prefix,
    Suffix,
    Whole,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Case {
    /// Case matters for terms with an upper-case letter.
    Smart,
    Sensitive,
    Insensitive,
}

pub struct Term {
    pub kind: Kind,
    pub negate: bool,
    pub text: String,
    pub folded: bool,
    needle: Needle,
    /// The text to search for, in lower case when folding.
    finder: Finder<'static>,
}

pub struct Query {
    /// Every group has to match, by any of its terms.
    pub groups: Vec<Vec<Term>>,
}

/// Splits off the next word, in which `\ ` stands for a space.
fn next_word(query: &str) -> Option<(&str, &str)> {
    let s = query.as_bytes();
    let space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\x0c' | b'\r');
    let start = s.iter().position(|b| !space(b))?;
    let mut end = start;
    while end < s.len() && !space(&s[end]) {
        end += if s[end..].starts_with(b"\\ ") { 2 } else { 1 };
    }
    Some((&query[start..end], &query[end..]))
}

/// Reads the marks around a term. `None` when there is no text besides them.
fn classify(word: &str, exact: bool) -> Option<(Kind, bool, &str)> {
    let mut text = word;
    let negate = text.starts_with('!');
    if negate {
        text = &text[1..];
    }
    let tail = text.len() > 1 && text.ends_with('$');
    if tail {
        text = &text[..text.len() - 1];
    }
    let head = text.starts_with('^');
    let quoted = text.starts_with('\'');
    let bounded = quoted && text.len() > 2 && text.ends_with('\'');
    if head || quoted {
        text = &text[1..];
    }
    if bounded {
        text = &text[..text.len() - 1];
    }
    if text.is_empty() {
        return None;
    }
    let kind = if bounded {
        Kind::Word
    } else if quoted {
        // A quote turns the default around.
        if negate || exact {
            Kind::Fuzzy
        } else {
            Kind::Exact
        }
    } else {
        match (head, tail) {
            (true, true) => Kind::Whole,
            (true, false) => Kind::Prefix,
            (false, true) => Kind::Suffix,
            (false, false) if negate || exact => Kind::Exact,
            (false, false) => Kind::Fuzzy,
        }
    };
    Some((kind, negate, text))
}

impl Query {
    pub fn parse(mut query: &str, exact: bool, case: Case) -> Query {
        let mut groups: Vec<Vec<Term>> = Vec::new();
        let mut join = false;
        let mut after_bar = false;
        while let Some((word, rest)) = next_word(query) {
            query = rest;
            // A bar that joins nothing is a term like any other.
            if word == "|" && !groups.is_empty() && !after_bar {
                join = true;
                after_bar = true;
                continue;
            }
            after_bar = false;
            let word = word.replace("\\ ", " ");
            let Some((kind, negate, text)) = classify(&word, exact) else {
                continue;
            };
            let term = Term::new(kind, negate, text, case);
            match groups.last_mut() {
                Some(group) if join => group.push(term),
                _ => groups.push(vec![term]),
            }
            join = false;
        }
        Query { groups }
    }

    /// The sum of the scores of the matching terms, or `None` when a group does not match.
    pub fn score(&self, m: &mut Matcher, line: &[u8]) -> Option<i64> {
        self.groups.iter().try_fold(0, |sum, group| {
            Some(sum + group.iter().find_map(|t| t.score(m, line))?)
        })
    }

    pub fn is_in(&self, line: &[u8]) -> bool {
        let group = |g: &Vec<Term>| g.iter().any(|t| t.is_in(line) != t.negate);
        self.groups.iter().all(group)
    }

    /// Fills `found` with the bytes that match, in order.
    pub fn highlight(&self, m: &mut Matcher, line: &[u8], found: &mut Vec<usize>) {
        found.clear();
        for group in &self.groups {
            for term in group {
                if term.negate {
                    if !term.is_in(line) {
                        break;
                    }
                } else if term.kind == Kind::Fuzzy {
                    if m.score(&term.needle, line, Some(found)).is_some() {
                        break;
                    }
                } else if let Some(hit) = term.find(line) {
                    found.extend(hit.start..hit.end);
                    break;
                }
            }
        }
        found.sort_unstable();
        found.dedup();
    }
}

struct Hit {
    start: usize,
    end: usize,
    /// The part of the line that was searched.
    from: usize,
    to: usize,
}

impl Term {
    fn new(kind: Kind, negate: bool, text: &str, case: Case) -> Term {
        let folded = match case {
            Case::Smart => !has_upper(text.as_bytes()),
            Case::Sensitive => false,
            Case::Insensitive => true,
        };
        let bytes = text.as_bytes();
        let lower = if folded {
            bytes.to_ascii_lowercase()
        } else {
            bytes.to_vec()
        };
        Term {
            kind,
            negate,
            text: text.into(),
            folded,
            needle: Needle::new(bytes, folded),
            finder: Finder::new(&lower).into_owned(),
        }
    }

    pub fn is_in(&self, line: &[u8]) -> bool {
        match self.kind {
            Kind::Fuzzy => self.needle.is_in(line),
            _ => self.find(line).is_some(),
        }
    }

    fn score(&self, m: &mut Matcher, line: &[u8]) -> Option<i64> {
        if self.negate {
            return (!self.is_in(line)).then_some(0);
        }
        if self.kind == Kind::Fuzzy {
            return m.score(&self.needle, line, None);
        }
        let hit = self.find(line)?;
        let n = self.text.len() as i64;
        let start = bonus(&line[hit.from..hit.to], hit.start - hit.from);
        let case = if self.folded {
            self.other_case(&line[hit.start..hit.end])
        } else {
            0
        };
        Some(32 + 16 * n + 12 * (n - 1) + start - case)
    }

    /// The units of `hit` that match only by case folding.
    fn other_case(&self, hit: &[u8]) -> i64 {
        let text = self.text.as_bytes();
        if hit.len() == text.len() && hit.is_ascii() {
            return hit.iter().zip(text).filter(|(a, b)| a != b).count() as i64;
        }
        let (mut a, mut b, mut n) = (0, 0, 0);
        while a < hit.len() {
            let (x, y) = (unit(hit, a), unit(text, b));
            n += i64::from(x.0 != y.0);
            a += x.1;
            b += y.1;
        }
        n
    }

    /// The first place where a term that is not fuzzy matches.
    fn find(&self, line: &[u8]) -> Option<Hit> {
        let text = self.text.as_bytes();
        let (mut from, mut to) = (0, line.len());
        // White space at the ends of the line does not count, unless the term asks for it.
        if matches!(self.kind, Kind::Prefix | Kind::Whole) && space_at(text, 0) == 0 {
            while from < to && space_at(&line[..to], from) > 0 {
                from += space_at(&line[..to], from);
            }
        }
        if matches!(self.kind, Kind::Suffix | Kind::Whole) && space_before(text, text.len()) == 0 {
            while from < to && space_before(&line[from..to], to - from) > 0 {
                to -= space_before(&line[from..to], to - from);
            }
        }
        let line = &line[from..to];
        let wide = |s: &[u8]| memchr::memchr2(0xc5, 0xe2, s).is_some();
        let by_unit = self.folded && (!text.is_ascii() || wide(line));
        let (start, end) = match self.kind {
            Kind::Prefix | Kind::Whole => {
                let end = if by_unit {
                    self.units_at(line, 0)?
                } else {
                    self.bytes_at(line, 0)?
                };
                (0, end)
            }
            Kind::Suffix if by_unit => (self.suffix_start(line)?, line.len()),
            Kind::Suffix => {
                let start = line.len().checked_sub(text.len())?;
                (start, self.bytes_at(line, start)?)
            }
            _ if by_unit => self.find_units(line)?,
            _ => self.find_bytes(line)?,
        };
        if self.kind == Kind::Whole && end != line.len() {
            return None;
        }
        Some(Hit {
            start: from + start,
            end: from + end,
            from,
            to,
        })
    }

    /// The end of the text at `at`, compared by bytes.
    fn bytes_at(&self, line: &[u8], at: usize) -> Option<usize> {
        let text = self.text.as_bytes();
        let end = at + text.len();
        let here = line.get(at..end)?;
        let same = if self.folded {
            here.eq_ignore_ascii_case(text)
        } else {
            here == text
        };
        same.then_some(end)
    }

    /// The end of the text at `at`, compared by folded units.
    fn units_at(&self, line: &[u8], at: usize) -> Option<usize> {
        let text = self.text.as_bytes();
        let (mut a, mut b) = (at, 0);
        while b < text.len() {
            if a >= line.len() {
                return None;
            }
            let (x, y) = (unit(line, a), unit(text, b));
            if fold(x.0) != fold(y.0) {
                return None;
            }
            a += x.1;
            b += y.1;
        }
        Some(a)
    }

    fn suffix_start(&self, line: &[u8]) -> Option<usize> {
        let n = self.text.chars().count();
        // Start far enough before the end, at the start of a unit.
        let mut at = line.len().saturating_sub(n * 4);
        let mut back = 0;
        while at > 0 && back < 3 && line[at] & 0xc0 == 0x80 {
            at -= 1;
            back += 1;
        }
        let mut starts = Vec::new();
        while at < line.len() {
            starts.push(at);
            at += unit(line, at).1;
        }
        let start = starts[starts.len().checked_sub(n)?];
        (self.units_at(line, start)? == line.len()).then_some(start)
    }

    fn is_bounded(&self, line: &[u8], start: usize, end: usize) -> bool {
        self.kind != Kind::Word || is_word(line, start, end)
    }

    fn find_units(&self, line: &[u8]) -> Option<(usize, usize)> {
        let mut at = 0;
        while at < line.len() {
            if let Some(end) = self.units_at(line, at)
                && self.is_bounded(line, at, end)
            {
                return Some((at, end));
            }
            at += unit(line, at).1;
        }
        None
    }

    fn find_bytes(&self, line: &[u8]) -> Option<(usize, usize)> {
        let lower;
        let hay = if self.folded {
            lower = line.to_ascii_lowercase();
            &lower[..]
        } else {
            line
        };
        let n = self.text.len();
        let mut from = 0;
        while let Some(at) = self.finder.find(&hay[from..]) {
            let start = from + at;
            if self.is_bounded(line, start, start + n) {
                return Some((start, start + n));
            }
            from = start + 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(q: &str, exact: bool) -> Vec<Vec<(Kind, bool, String)>> {
        let q = Query::parse(q, exact, Case::Smart);
        let term = |t: Term| (t.kind, t.negate, t.text);
        let groups = q.groups.into_iter();
        groups.map(|g| g.into_iter().map(term).collect()).collect()
    }

    #[test]
    fn marks_select_the_kind() {
        let one = |q: &str, exact| {
            let (kind, negate, text) = parse(q, exact).remove(0).remove(0);
            (kind, negate, text.leak() as &str)
        };
        assert_eq!(one("a", false), (Kind::Fuzzy, false, "a"));
        assert_eq!(one("a", true), (Kind::Exact, false, "a"));
        assert_eq!(one("'a", true), (Kind::Fuzzy, false, "a"));
        assert_eq!(one("!a", false), (Kind::Exact, true, "a"));
        assert_eq!(one("!'a", false), (Kind::Fuzzy, true, "a"));
        assert_eq!(one("'a'$", false), (Kind::Word, false, "a"));
        assert_eq!(one("''", false), (Kind::Exact, false, "'"));
        assert_eq!(one("$", false), (Kind::Fuzzy, false, "$"));
        assert_eq!(one("^a\\ b$", false), (Kind::Whole, false, "a b"));
        assert!(parse("^ ! '", false).is_empty());
    }

    #[test]
    fn bars_join_their_neighbors() {
        let sizes = |q| parse(q, false).iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!(sizes("a | b c"), [2, 1]);
        assert_eq!(sizes("| b"), [1, 1]);
        assert_eq!(sizes("a |"), [1]);
        assert_eq!(sizes("a | | b"), [2, 1]);
        assert_eq!(sizes("a | ^ b"), [2]);
        assert_eq!(sizes("a | ^ | b"), [2]);
        assert_eq!(sizes("a | ^ | | b"), [2, 1]);
    }
}
