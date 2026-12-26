//! The query language: `fuzzy`, `'exact`, `'word'`, `^prefix`, `suffix$`, `!not` and `a | b`.
use crate::fuzzy::{Anchor, Matcher, Needle, Text};
use crate::units::{has_upper, space_at, space_before};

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
    pub needle: Needle,
    /// For all kinds but `Fuzzy`.
    text: Option<(Anchor, Text)>,
    /// White space at the start or the end of the line does not count.
    trim: (bool, bool),
    /// No line of the input can match by a character that is not ASCII.
    pub plain: bool,
}

pub struct Query {
    /// Every group has to match, by any of its terms.
    pub groups: Vec<Vec<Term>>,
}

/// Splits off the next word, in which `\ ` stands for a space.
pub fn next_word(query: &str) -> Option<(&str, &str)> {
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
pub fn classify(word: &str, exact: bool) -> Option<(Kind, bool, &str)> {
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

    /// Fills `found` with the bytes that match, in order.
    pub fn highlight(&self, m: &mut Matcher, line: &[u8], found: &mut Vec<usize>) {
        found.clear();
        if let [group] = &self.groups[..]
            && let [term] = &group[..]
            && term.kind == Kind::Fuzzy
            && !term.negate
        {
            // These come in order.
            m.trace(&term.needle, line, found);
            return;
        }
        for group in &self.groups {
            for term in group {
                if term.negate {
                    if !term.is_in(line) {
                        break;
                    }
                } else if term.kind == Kind::Fuzzy {
                    if m.trace(&term.needle, line, found).is_some() {
                        break;
                    }
                } else if let Some(hit) = term.find(line) {
                    found.extend(hit.0..hit.1);
                    break;
                }
            }
        }
        found.sort_unstable();
        found.dedup();
    }
}

impl Term {
    pub fn new(kind: Kind, negate: bool, text: &str, case: Case) -> Term {
        let folded = match case {
            Case::Smart => !has_upper(text.as_bytes()),
            Case::Sensitive => false,
            Case::Insensitive => true,
        };
        let bytes = text.as_bytes();
        let needle = Needle::new(bytes, folded);
        let anchor = match kind {
            Kind::Fuzzy => None,
            Kind::Exact => Some(Anchor::Exact),
            Kind::Word => Some(Anchor::Word),
            Kind::Prefix => Some(Anchor::Prefix),
            Kind::Suffix => Some(Anchor::Suffix),
            Kind::Whole => Some(Anchor::Whole),
        };
        let start = matches!(kind, Kind::Prefix | Kind::Whole);
        let end = matches!(kind, Kind::Suffix | Kind::Whole);
        Term {
            kind,
            negate,
            text: anchor.map(|a| (a, Text::new(&needle))),
            // Unless the term asks for it.
            trim: (
                start && space_at(bytes, 0) == 0,
                end && space_before(bytes, bytes.len()) == 0,
            ),
            plain: needle.ascii && !needle.folds_wide,
            needle,
        }
    }

    pub fn is_in(&self, line: &[u8]) -> bool {
        match self.text {
            None => self.needle.is_in(line),
            Some(_) => self.find(line).is_some(),
        }
    }

    pub fn score(&self, m: &mut Matcher, line: &[u8]) -> Option<i64> {
        if self.negate {
            return (!self.is_in(line)).then_some(0);
        }
        if self.text.is_none() {
            return m.score(&self.needle, line);
        }
        self.anchored_score(line)
    }

    /// The score of a term that is not fuzzy.
    pub fn anchored_score(&self, line: &[u8]) -> Option<i64> {
        let (anchor, text) = self.text.as_ref()?;
        let (from, to) = self.window(line);
        text.score(&self.needle, &line[from..to], *anchor)
    }

    /// The part of the line in which an anchored term is looked for.
    #[inline(always)]
    pub fn window(&self, line: &[u8]) -> (usize, usize) {
        let (mut from, mut to) = (0, line.len());
        // A visible ASCII character is no white space.
        let visible = |b: Option<&u8>| b.is_none_or(u8::is_ascii_graphic);
        if self.trim.0 && !visible(line.first()) {
            while from < to && space_at(line, from) > 0 {
                from += space_at(line, from);
            }
        }
        if self.trim.1 && !visible(line.last()) {
            while from < to && space_before(&line[from..to], to - from) > 0 {
                to -= space_before(&line[from..to], to - from);
            }
        }
        (from, to)
    }

    /// The first place where a term that is not fuzzy matches.
    fn find(&self, line: &[u8]) -> Option<(usize, usize)> {
        let (anchor, text) = self.text.as_ref()?;
        let (from, to) = self.window(line);
        let (start, end) = text.find(&self.needle, &line[from..to], *anchor)?;
        Some((from + start, from + end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(q: &str, exact: bool) -> Vec<Vec<(Kind, bool, String)>> {
        let q = Query::parse(q, exact, Case::Smart);
        let term = |t: Term| {
            let text = String::from_utf8(t.needle.text().to_vec()).unwrap();
            (t.kind, t.negate, text)
        };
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
