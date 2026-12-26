//! Fuzzy matching: the best way to find the needle as a subsequence, as a Gotoh alignment.
//!
//! Every matched unit is worth 16. The first one and any one after a gap add the bonus of their
//! position; one right behind its predecessor adds 12 instead. A gap costs 3 plus 1 for every byte
//! after the first. A match in the other case costs 1.
use crate::units::{bonus, fold, unit};

/// A longer needle, or a wider window, is matched greedily.
const MAX_NEEDLE: usize = 256;
const MAX_WINDOW: usize = 4096;

const MATCH: i64 = 16;
const ADJACENT: i64 = 12;
const GAP: i64 = 3;

pub struct Needle {
    text: Vec<u8>,
    folded: bool,
    ascii: bool,
    /// Whether a non-ASCII unit can fold to a unit of the needle: only `ſ` to `s` and `K` to `k`.
    wide_folds: bool,
    /// The ASCII needle as it is compared.
    lower: Vec<u8>,
    units: Vec<NeedleUnit>,
}

struct NeedleUnit {
    code: u32,
    key: u32,
    /// What a match is worth before position and case.
    worth: i64,
}

impl Needle {
    pub fn new(text: &[u8], folded: bool) -> Needle {
        let mut units = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let (code, len) = unit(text, at);
            units.push(NeedleUnit {
                code,
                key: if folded { fold(code) } else { code },
                worth: MATCH * len as i64 + ADJACENT * (len as i64 - 1),
            });
            at += len;
        }
        let ascii = text.is_ascii();
        let sk = |b: &u8| matches!(b | 0x20, b's' | b'k');
        Needle {
            folded,
            ascii,
            wide_folds: ascii && folded && text.iter().any(sk),
            lower: if folded {
                text.to_ascii_lowercase()
            } else {
                text.to_vec()
            },
            text: text.to_vec(),
            units,
        }
    }

    /// Whether `line` has to be read as units rather than bytes. Both give the same result unless
    /// a wide fold is possible or the limits above, counted in bytes or units, are near.
    fn needs_units(&self, line: &[u8]) -> bool {
        !self.ascii
            || self.wide_folds
                && !line.is_ascii()
                && (line.len() > MAX_WINDOW
                    || self.text.len() > MAX_NEEDLE
                    || memchr::memchr2(0xc5, 0xe2, line).is_some())
    }

    /// Whether the needle is a subsequence of `line`.
    pub fn is_in(&self, line: &[u8]) -> bool {
        if !self.needs_units(line) {
            let mut left = &self.lower[..];
            for b in line {
                let b = if self.folded {
                    b.to_ascii_lowercase()
                } else {
                    *b
                };
                match left {
                    [] => break,
                    [want, rest @ ..] if b == *want => left = rest,
                    _ => {}
                }
            }
            return left.is_empty();
        }
        let mut at = 0;
        let mut next = 0;
        while at < line.len() && next < self.units.len() {
            let (code, len) = unit(line, at);
            let key = if self.folded { fold(code) } else { code };
            next += usize::from(key == self.units[next].key);
            at += len;
        }
        next == self.units.len()
    }
}

/// A line as a sequence that the needle is aligned with.
trait Line {
    fn len(&self) -> usize;
    /// The bytes of element `i`.
    fn span(&self, i: usize) -> (usize, usize);
    fn hits(&self, i: usize, k: usize) -> bool;
    /// What needle unit `k` is worth at element `i`, which it hits.
    fn worth(&self, i: usize, k: usize) -> i64;
    fn needle_len(&self) -> usize;
}

struct Bytes<'a> {
    line: &'a [u8],
    needle: &'a Needle,
}

impl Line for Bytes<'_> {
    fn len(&self) -> usize {
        self.line.len()
    }
    fn span(&self, i: usize) -> (usize, usize) {
        (i, i + 1)
    }
    fn hits(&self, i: usize, k: usize) -> bool {
        let b = self.line[i];
        let b = if self.needle.folded {
            b.to_ascii_lowercase()
        } else {
            b
        };
        b == self.needle.lower[k]
    }
    fn worth(&self, i: usize, k: usize) -> i64 {
        MATCH - i64::from(self.line[i] != self.needle.text[k])
    }
    fn needle_len(&self) -> usize {
        self.needle.lower.len()
    }
}

#[derive(Clone, Copy)]
struct LineUnit {
    start: usize,
    end: usize,
    code: u32,
    key: u32,
}

struct Units<'a> {
    line: &'a [LineUnit],
    needle: &'a Needle,
}

impl Line for Units<'_> {
    fn len(&self) -> usize {
        self.line.len()
    }
    fn span(&self, i: usize) -> (usize, usize) {
        (self.line[i].start, self.line[i].end)
    }
    fn hits(&self, i: usize, k: usize) -> bool {
        self.line[i].key == self.needle.units[k].key
    }
    fn worth(&self, i: usize, k: usize) -> i64 {
        let unit = &self.needle.units[k];
        unit.worth - i64::from(self.line[i].code != unit.code)
    }
    fn needle_len(&self) -> usize {
        self.needle.units.len()
    }
}

/// The best alignment that ends with a needle unit at one element.
#[derive(Clone, Copy)]
struct Cell {
    start: usize,
    end: usize,
    score: i64,
    /// The cell of the needle unit before.
    from: usize,
}

/// Buffers kept between lines.
#[derive(Default)]
pub struct Matcher {
    cells: Vec<Cell>,
    /// The leftmost and the rightmost element that each needle unit can match.
    first: Vec<usize>,
    last: Vec<usize>,
    units: Vec<LineUnit>,
}

impl Matcher {
    /// The score of `needle` in `line`. The bytes that match are added to `found`.
    pub fn score(
        &mut self,
        needle: &Needle,
        line: &[u8],
        found: Option<&mut Vec<usize>>,
    ) -> Option<i64> {
        if !needle.needs_units(line) {
            return self.align(line, &Bytes { line, needle }, found);
        }
        let mut units = std::mem::take(&mut self.units);
        units.clear();
        let mut at = 0;
        while at < line.len() {
            let (code, len) = unit(line, at);
            let end = at + len;
            units.push(LineUnit {
                start: at,
                end,
                code,
                key: if needle.folded { fold(code) } else { code },
            });
            at = end;
        }
        let seq = Units {
            line: &units,
            needle,
        };
        let score = self.align(line, &seq, found);
        self.units = units;
        score
    }

    fn align<L: Line>(
        &mut self,
        line: &[u8],
        seq: &L,
        mut found: Option<&mut Vec<usize>>,
    ) -> Option<i64> {
        let n = seq.needle_len();
        self.first.clear();
        for i in 0..seq.len() {
            if seq.hits(i, self.first.len()) {
                self.first.push(i);
                if self.first.len() == n {
                    break;
                }
            }
        }
        if self.first.len() < n {
            return None;
        }
        self.last.clear();
        self.last.resize(n, 0);
        let mut k = n;
        for i in (0..seq.len()).rev() {
            if seq.hits(i, k - 1) {
                k -= 1;
                self.last[k] = i;
                if k == 0 {
                    break;
                }
            }
        }
        if n > 1 && (n > MAX_NEEDLE || self.last[n - 1] - self.first[0] >= MAX_WINDOW) {
            return self.greedy(line, seq, found);
        }
        self.cells.clear();
        let mut previous = 0..0;
        for k in 0..n {
            let row = self.cells.len();
            let mut near = previous.start;
            // The best cell to come from over a gap; the nearest one of equals.
            let mut gap: Option<(i64, usize)> = None;
            for i in self.first[k]..=self.last[k] {
                if !seq.hits(i, k) {
                    continue;
                }
                let (start, end) = seq.span(i);
                let worth = seq.worth(i, k);
                if k == 0 {
                    let score = worth + bonus(line, start);
                    let from = 0;
                    self.cells.push(Cell {
                        start,
                        end,
                        score,
                        from,
                    });
                    continue;
                }
                while near < previous.end && self.cells[near].end < start {
                    let value = self.cells[near].score + self.cells[near].end as i64;
                    if gap.is_none_or(|g| value >= g.0) {
                        gap = Some((value, near));
                    }
                    near += 1;
                }
                let mut best: Option<(i64, usize)> = None;
                if near < previous.end && self.cells[near].end == start {
                    best = Some((self.cells[near].score + ADJACENT, near));
                }
                if let Some((value, from)) = gap {
                    let score = value - start as i64 + 1 - GAP + bonus(line, start);
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, from));
                    }
                }
                if let Some((score, from)) = best {
                    let score = score + worth;
                    self.cells.push(Cell {
                        start,
                        end,
                        score,
                        from,
                    });
                }
            }
            previous = row..self.cells.len();
        }
        let mut best = previous.start;
        for i in previous {
            if self.cells[i].score > self.cells[best].score {
                best = i;
            }
        }
        let score = self.cells[best].score;
        if let Some(found) = &mut found {
            let from = found.len();
            for _ in 0..n {
                let cell = self.cells[best];
                found.extend((cell.start..cell.end).rev());
                best = cell.from;
            }
            found[from..].reverse();
        }
        Some(score)
    }

    /// The better of the alignments that take the next hit each time, from the leftmost and from
    /// the rightmost start.
    fn greedy<L: Line>(&self, line: &[u8], seq: &L, found: Option<&mut Vec<usize>>) -> Option<i64> {
        let walk = |start: usize, mut found: Option<&mut Vec<usize>>| {
            let n = seq.needle_len();
            let (mut k, mut score, mut last) = (0, 0, 0);
            for i in start..seq.len() {
                if k == n {
                    break;
                }
                if !seq.hits(i, k) {
                    continue;
                }
                let (start, end) = seq.span(i);
                score += seq.worth(i, k);
                score += match start - last {
                    _ if k == 0 => bonus(line, start),
                    0 => ADJACENT,
                    gap => bonus(line, start) - GAP - (gap as i64 - 1),
                };
                if let Some(found) = &mut found {
                    found.extend(start..end);
                }
                last = end;
                k += 1;
            }
            (k == n).then_some(score)
        };
        let mut start = self.first[0];
        let mut score = walk(start, None)?;
        if let Some(late) = walk(self.last[0], None).filter(|s| *s > score) {
            (start, score) = (self.last[0], late);
        }
        if found.is_some() {
            walk(start, found);
        }
        Some(score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(needle: &str, line: &str) -> Option<(i64, Vec<usize>)> {
        let mut found = Vec::new();
        let needle = Needle::new(needle.as_bytes(), true);
        let score = Matcher::default().score(&needle, line.as_bytes(), Some(&mut found));
        assert_eq!(score.is_some(), needle.is_in(line.as_bytes()));
        score.map(|s| (s, found))
    }

    #[test]
    fn scores_from_the_upstream_documentation() {
        assert_eq!(run("abc", "a_b_c xabc"), Some((74, vec![0, 2, 4])));
        assert_eq!(run("abc", "xabc"), Some((72, vec![1, 2, 3])));
        assert_eq!(run("abc", "acb"), None);
    }

    #[test]
    fn scalars_match_whole_across_widths() {
        assert_eq!(run("k", "x\u{212a}"), Some((24, vec![1, 2, 3])));
        assert_eq!(run("É", "aé"), Some((43, vec![1, 2])));
    }

    /// Every alignment, one by one.
    fn brute(needle: &[u8], line: &[u8], from: usize, last: Option<usize>) -> Option<i64> {
        let Some((want, rest)) = needle.split_first() else {
            return Some(0);
        };
        let starts = (from..line.len()).filter(|i| line[*i].eq_ignore_ascii_case(want));
        let scores = starts.filter_map(|i| {
            let step = match last {
                Some(l) if l + 1 == i => ADJACENT,
                Some(l) => bonus(line, i) - GAP - (i - l - 2) as i64,
                None => bonus(line, i),
            };
            let after = brute(rest, line, i + 1, Some(i))?;
            Some(MATCH - i64::from(line[i] != *want) + step + after)
        });
        scores.max()
    }

    #[test]
    fn alignment_is_optimal_on_random_lines() {
        let mut seed = 1u32;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % n
        };
        for _ in 0..3000 {
            let line: Vec<u8> = (0..next(16)).map(|_| b"abAB/_"[next(6)]).collect();
            let needle: Vec<u8> = (0..1 + next(4)).map(|_| b"abAB/"[next(5)]).collect();
            let got = Matcher::default().score(&Needle::new(&needle, true), &line, None);
            assert_eq!(got, brute(&needle, &line, 0, None), "{needle:?} {line:?}");
        }
    }
}
