//! The alignment over any sequence, with the bytes that match: for text that is read as units, for
//! lines past the limits, and for long lines that are painted.
use super::{ADJACENT, GAP, MATCH, MAX_NEEDLE, MAX_WINDOW, Needle};
use crate::units::bonus;

/// A line as a sequence that the needle is aligned with.
pub trait Line {
    fn len(&self) -> usize;
    /// The bytes of element `i`.
    fn span(&self, i: usize) -> (usize, usize);
    fn hits(&self, i: usize, k: usize) -> bool;
    /// What needle unit `k` is worth at element `i`, which it hits.
    fn worth(&self, i: usize, k: usize) -> i64;
    fn needle_len(&self) -> usize;
}

pub struct Bytes<'a> {
    pub line: &'a [u8],
    pub needle: &'a Needle,
}

impl Line for Bytes<'_> {
    fn len(&self) -> usize {
        self.line.len()
    }
    fn span(&self, i: usize) -> (usize, usize) {
        (i, i + 1)
    }
    fn hits(&self, i: usize, k: usize) -> bool {
        self.needle.keys[k].hits(self.line[i])
    }
    fn worth(&self, i: usize, k: usize) -> i64 {
        MATCH - i64::from(self.line[i] != self.needle.text[k])
    }
    fn needle_len(&self) -> usize {
        self.needle.keys.len()
    }
}

#[derive(Clone, Copy)]
pub struct LineUnit {
    pub start: usize,
    pub end: usize,
    pub code: u32,
    pub key: u32,
}

pub struct Units<'a> {
    pub line: &'a [LineUnit],
    pub needle: &'a Needle,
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
pub struct Cell {
    start: usize,
    end: usize,
    score: i64,
    /// The cell of the needle unit before.
    from: usize,
}

/// Buffers kept between lines.
#[derive(Default)]
pub struct Buffers {
    cells: Vec<Cell>,
    /// The leftmost and the rightmost element that each needle unit can match.
    first: Vec<usize>,
    last: Vec<usize>,
}

impl Buffers {
    pub fn align<L: Line>(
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
