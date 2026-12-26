//! Terms that match as a whole: at an edge of the line, or anywhere in it.
use super::Needle;
use super::masks::{Key, Masks, Narrow, Wide, find};
use crate::units::{bonus, fold, is_word, unit};

/// Where the text of a term has to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    /// The first place in the line.
    Exact,
    /// The first place between word boundaries.
    Word,
    Prefix,
    Suffix,
    Whole,
}

/// A place in the line, and how many units match only by case folding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Place {
    start: usize,
    end: usize,
    other_case: usize,
}

/// A search that takes too long goes on with tables. Longer texts than this always use them.
const DIRECT_MAX: usize = 64;

/// The text of an anchored term with the tables for searching it.
pub struct Text {
    bytes: Vec<Key>,
    /// The same as units, folded if the term is.
    units: Vec<u32>,
    byte_table: Vec<usize>,
    unit_table: Vec<usize>,
    /// Whether every line has to be read as units.
    by_unit: bool,
}

/// For every prefix the length of the longest proper prefix that also ends it.
fn borders<T: PartialEq>(s: &[T]) -> Vec<usize> {
    let mut table = vec![0; s.len()];
    let mut n = 0;
    for i in 1..s.len() {
        while n > 0 && s[i] != s[n] {
            n = table[n - 1];
        }
        n += usize::from(s[i] == s[n]);
        table[i] = n;
    }
    table
}

/// What a search with a budget found.
enum Found {
    At(usize),
    Nothing,
    /// The budget is spent. Nothing starts before this place.
    From(usize),
}

impl Text {
    pub fn new(needle: &Needle) -> Text {
        let units: Vec<u32> = needle.units.iter().map(|u| u.key).collect();
        let invalid = std::str::from_utf8(&needle.text).is_err();
        Text {
            byte_table: borders(&needle.keys),
            unit_table: borders(&units),
            bytes: needle.keys.clone(),
            units,
            by_unit: if needle.folded {
                !needle.ascii
            } else {
                invalid
            },
        }
    }

    /// The bytes from `start` to `end` that match.
    pub fn find(&self, needle: &Needle, line: &[u8], anchor: Anchor) -> Option<(usize, usize)> {
        let p = self.place(needle, line, anchor)?;
        Some((p.start, p.end))
    }

    pub fn score(&self, needle: &Needle, line: &[u8], anchor: Anchor) -> Option<i64> {
        let p = self.place(needle, line, anchor)?;
        Some(32 + needle.run() + bonus(line, p.start) - p.other_case as i64)
    }

    fn place(&self, needle: &Needle, line: &[u8], anchor: Anchor) -> Option<Place> {
        let n = needle.len();
        // A folded character can be up to three times as long as the one it matches.
        let least = if needle.folded && !needle.ascii {
            n.div_ceil(3)
        } else {
            n
        };
        if line.len() < least {
            return None;
        }
        let wide = needle.folds_wide
            && match anchor {
                Anchor::Prefix => wide_in(&line[..n]),
                Anchor::Suffix => {
                    !line[line.len() - n..].is_ascii()
                        && wide_in(&line[line.len() - line.len().min(n + 2)..])
                }
                Anchor::Whole => line.len() != n || wide_in(line),
                Anchor::Exact | Anchor::Word => wide_in(line),
            };
        if self.by_unit || wide {
            return self.place_units(needle, line, anchor);
        }
        let at = match anchor {
            Anchor::Whole if line.len() != n => return None,
            Anchor::Whole | Anchor::Prefix => self.is_at(line, 0).then_some(0),
            Anchor::Suffix => self.is_at(line, line.len() - n).then_some(line.len() - n),
            Anchor::Exact => self.search(needle, line, false),
            Anchor::Word => self.search(needle, line, true),
        }?;
        let here = line[at..at + n].iter().zip(&needle.text);
        Some(Place {
            start: at,
            end: at + n,
            other_case: here.filter(|(a, b)| a != b).count(),
        })
    }

    #[inline(always)]
    fn is_at(&self, line: &[u8], at: usize) -> bool {
        let here = line[at..].iter().zip(&self.bytes);
        here.len() == self.bytes.len() && here.into_iter().all(|(b, k)| k.hits(*b))
    }

    fn search(&self, needle: &Needle, line: &[u8], word: bool) -> Option<usize> {
        let n = self.bytes.len();
        let fits = |at: usize| !word || is_word(line, at, at + n);
        let found = if !needle.folded {
            self.search_exact(needle, line, fits)
        } else {
            match line.len() {
                0..16 => self.search_long(line, fits),
                16..32 => self.search_sets(line, Narrow::new(line), fits),
                32..=64 => self.search_sets(line, Wide::new(line), fits),
                _ => self.search_long(line, fits),
            }
        };
        match found {
            Found::At(at) => Some(at),
            Found::Nothing => None,
            Found::From(at) => self.search_by_table(line, at, fits),
        }
    }

    fn search_exact(&self, needle: &Needle, line: &[u8], fits: impl Fn(usize) -> bool) -> Found {
        let n = self.bytes.len();
        if n > DIRECT_MAX {
            return Found::From(0);
        }
        let budget = line.len() + 64;
        let (mut from, mut work) = (0, 0);
        while let Some(hit) = needle.finder.find(&line[from..]) {
            let at = from + hit;
            if fits(at) {
                return Found::At(at);
            }
            work += n;
            from = at + 1;
            if work > budget {
                return Found::From(from);
            }
        }
        Found::Nothing
    }

    /// The candidates have the right first and last byte.
    #[inline(always)]
    fn search_sets<M: Masks<Bits = u64>>(
        &self,
        line: &[u8],
        m: M,
        fits: impl Fn(usize) -> bool,
    ) -> Found {
        let last = self.bytes.len() - 1;
        let mut set = m.of(self.bytes[0]);
        if set != 0 {
            set &= m.of(self.bytes[last]) >> last;
        }
        while set != 0 {
            let at = set.trailing_zeros() as usize;
            set &= set - 1;
            if self.is_at(line, at) && fits(at) {
                return Found::At(at);
            }
        }
        Found::Nothing
    }

    /// The same for 64 places at a time.
    fn search_long(&self, line: &[u8], fits: impl Fn(usize) -> bool) -> Found {
        let last = self.bytes.len() - 1;
        let limit = line.len() - last;
        let budget = line.len() + 64;
        let mut work = 0;
        let mut at = 0;
        while limit - at >= 64 {
            let mut set = Wide::at(line, at).of(self.bytes[0]);
            if set != 0 {
                set &= Wide::at(line, at + last).of(self.bytes[last]);
            }
            while set != 0 {
                let here = at + set.trailing_zeros() as usize;
                set &= set - 1;
                if self.is_at(line, here) && fits(here) {
                    return Found::At(here);
                }
                work += last;
                if work > budget {
                    return Found::From(here + 1);
                }
            }
            at += 64;
        }
        while let Some(here) = find(line, at, limit, self.bytes[0]) {
            if self.is_at(line, here) && fits(here) {
                return Found::At(here);
            }
            at = here + 1;
        }
        Found::Nothing
    }

    /// Knuth, Morris and Pratt's search, whose time does not depend on the text.
    #[cold]
    fn search_by_table(
        &self,
        line: &[u8],
        from: usize,
        fits: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let mut n = 0;
        for (i, b) in line.iter().enumerate().skip(from) {
            while n > 0 && !self.bytes[n].hits(*b) {
                n = self.byte_table[n - 1];
            }
            n += usize::from(self.bytes[n].hits(*b));
            if n == self.bytes.len() {
                let at = i + 1 - n;
                if fits(at) {
                    return Some(at);
                }
                n = self.byte_table[n - 1];
            }
        }
        None
    }

    #[cold]
    fn place_units(&self, needle: &Needle, line: &[u8], anchor: Anchor) -> Option<Place> {
        let whole = |p: Place| (p.end == line.len()).then_some(p);
        match anchor {
            Anchor::Prefix => place_at(needle, line, 0),
            Anchor::Whole => place_at(needle, line, 0).and_then(whole),
            Anchor::Suffix => {
                // Start far enough before the end, at the start of a unit.
                let n = self.units.len();
                let mut at = line.len().saturating_sub(n * 4);
                let mut back = 0;
                while at > 0 && back < 3 && line[at] & 0xc0 == 0x80 {
                    at -= 1;
                    back += 1;
                }
                let count = |mut at: usize| {
                    let mut n = 0;
                    while at < line.len() {
                        at += unit(line, at).1;
                        n += 1;
                    }
                    n
                };
                for _ in 0..usize::checked_sub(count(at), n)? {
                    at += unit(line, at).1;
                }
                place_at(needle, line, at).and_then(whole)
            }
            Anchor::Exact => self.search_units(needle, line, false),
            Anchor::Word => self.search_units(needle, line, true),
        }
    }

    fn search_units(&self, needle: &Needle, line: &[u8], word: bool) -> Option<Place> {
        let budget = line.len() + 64;
        let mut work = 0;
        let mut at = 0;
        while at < line.len() {
            if work > budget {
                return self.search_units_by_table(needle, line, at, word);
            }
            if let Some(p) = place_at(needle, line, at)
                && (!word || is_word(line, p.start, p.end))
            {
                return Some(p);
            }
            let (c, len) = unit(line, at);
            if key(needle, c) == self.units[0] {
                work += self.units.len();
            }
            at += len;
        }
        None
    }

    #[cold]
    fn search_units_by_table(
        &self,
        needle: &Needle,
        line: &[u8],
        from: usize,
        word: bool,
    ) -> Option<Place> {
        // The starts of the last units, in a ring.
        let mut starts = vec![0; self.units.len()];
        let (mut n, mut seen, mut at) = (0, 0, from);
        while at < line.len() {
            let (c, len) = unit(line, at);
            let c = key(needle, c);
            starts[seen % self.units.len()] = at;
            seen += 1;
            while n > 0 && self.units[n] != c {
                n = self.unit_table[n - 1];
            }
            n += usize::from(self.units[n] == c);
            if n == self.units.len() {
                let start = starts[(seen - n) % n];
                if !word || is_word(line, start, at + len) {
                    return place_at(needle, line, start);
                }
                n = self.unit_table[n - 1];
            }
            at += len;
        }
        None
    }
}

/// Whether a character that folds to ASCII might be here.
fn wide_in(d: &[u8]) -> bool {
    !d.is_ascii() && memchr::memchr2(0xc5, 0xe2, d).is_some()
}

fn key(needle: &Needle, c: u32) -> u32 {
    if needle.folded { fold(c) } else { c }
}

/// The needle at `at`, compared unit by unit.
fn place_at(needle: &Needle, line: &[u8], start: usize) -> Option<Place> {
    let (mut end, mut other_case) = (start, 0);
    for u in &needle.units {
        if end >= line.len() {
            return None;
        }
        let (c, len) = unit(line, end);
        if key(needle, c) != u.key {
            return None;
        }
        other_case += usize::from(c != u.code);
        end += len;
    }
    Some(Place {
        start,
        end,
        other_case,
    })
}
