//! Needles of one and two bytes, which need no rows.
use super::masks::{Bits, Key, Masks, Wide};
use super::{ADJACENT, GAP, MATCH, Needle, PATH};
use crate::units::bonus;

/// The best place for one byte at one of the positions in `set`, which has some.
pub fn single<B: Bits>(needle: &Needle, line: &[u8], mut set: B) -> i64 {
    let mut best = i64::MIN;
    while set != B::NONE {
        let at = set.lowest();
        set = set.without_lowest();
        best = best.max(MATCH + bonus(line, at) - needle.case(0, line[at]));
        if best >= MATCH + PATH {
            // Only the start of the line gives more, and that comes first.
            break;
        }
    }
    best
}

/// The positions of a key in 64 bytes of a line from `at` on. The last block overlaps the one
/// before.
#[inline(always)]
fn block(line: &[u8], at: usize) -> (Wide, u32) {
    let base = at.min(line.len() - 64);
    (Wide::at(line, base), (at - base) as u32)
}

/// The same for a line of more than 64 bytes whose first hit is at `first`.
pub fn single_long(needle: &Needle, line: &[u8], first: usize) -> i64 {
    let mut best = i64::MIN;
    let mut at = first;
    while at < line.len() && best < MATCH + PATH {
        let (m, skip) = block(line, at);
        let mut set = m.of(needle.keys[0]) >> skip;
        while set != 0 {
            let hit = at + set.lowest();
            set = set.without_lowest();
            best = best.max(MATCH + bonus(line, hit) - needle.case(0, line[hit]));
            if best >= MATCH + PATH {
                break;
            }
        }
        at += 64 - skip as usize;
    }
    best
}

/// Two bytes, whose positions come in blocks from the left.
struct Pair<'a> {
    needle: &'a Needle,
    line: &'a [u8],
    /// The best first byte to come from over a gap, as if the gap started at the line start.
    gap: i64,
    best: i64,
    /// Nothing can be better.
    ceiling: i64,
    /// A first byte that can still have a direct neighbor, and its score.
    near: Option<(usize, i64)>,
}

const NEVER: i64 = i64::MIN / 2;

impl<'a> Pair<'a> {
    fn new(needle: &'a Needle, line: &'a [u8], first: usize) -> Pair<'a> {
        let place = if first == 0 { bonus(line, 0) } else { PATH };
        Pair {
            needle,
            line,
            gap: NEVER,
            best: NEVER,
            ceiling: MATCH + place + ADJACENT + MATCH,
            near: None,
        }
    }

    fn open(&mut self, at: usize, score: i64) {
        self.gap = self.gap.max(score + at as i64);
    }

    #[inline(always)]
    fn start(&self, at: usize) -> i64 {
        MATCH + bonus(self.line, at) - self.needle.case(0, self.line[at])
    }

    /// Whether the positions of the first and the second byte, from `base` on, end the search.
    #[inline(always)]
    fn feed<B: Bits>(&mut self, base: usize, mut first: B, mut second: B) -> bool {
        while second != B::NONE {
            let at = base + second.lowest();
            second = second.without_lowest();
            while first != B::NONE && base + first.lowest() < at {
                let start = base + first.lowest();
                first = first.without_lowest();
                if let Some((near, score)) = self.near.replace((start, self.start(start))) {
                    self.open(near, score);
                }
            }
            let mut score = NEVER;
            if let Some((near, start)) = self.near
                && near + 1 == at
            {
                score = start + ADJACENT;
            } else if let Some((near, start)) = self.near.take() {
                self.open(near, start);
            }
            if self.gap > NEVER {
                score = score.max(self.gap - at as i64 + 2 - GAP + bonus(self.line, at));
            }
            self.best = self
                .best
                .max(score + MATCH - self.needle.case(1, self.line[at]));
            if self.best >= self.ceiling {
                return true;
            }
        }
        while first != B::NONE {
            let start = base + first.lowest();
            first = first.without_lowest();
            if let Some((near, score)) = self.near.replace((start, self.start(start))) {
                self.open(near, score);
            }
        }
        false
    }

    fn score(&self) -> Option<i64> {
        (self.best > NEVER / 2).then_some(self.best)
    }
}

pub fn pair<B: Bits>(needle: &Needle, line: &[u8], first: B, second: B) -> Option<i64> {
    let second = second.both(B::since(first.lowest() + 1));
    if second == B::NONE {
        return None;
    }
    let mut p = Pair::new(needle, line, first.lowest());
    p.feed(0, first, second);
    p.score()
}

/// The same for a line of more than 64 bytes whose first hit is at `first`.
pub fn pair_long(needle: &Needle, line: &[u8], first: usize) -> Option<i64> {
    let mut p = Pair::new(needle, line, first);
    let mut at = first;
    while at < line.len() {
        let (m, skip) = block(line, at);
        let of = |k: Key| m.of(k) >> skip;
        if p.feed(at, of(needle.keys[0]), of(needle.keys[1])) {
            break;
        }
        at += 64 - skip as usize;
    }
    p.score()
}
