//! Fuzzy matching: the best way to find the needle as a subsequence, as a Gotoh alignment.
//!
//! Every matched unit is worth 16. The first one and any one after a gap add the bonus of their
//! position; one right behind its predecessor adds 12 instead. A gap costs 3 plus 1 for every byte
//! after the first. A match in the other case costs 1.
//!
//! A line of up to 128 bytes is loaded once, and every needle byte becomes the set of its
//! positions. The sets answer whether the line matches, and the alignment only visits their
//! members. Longer lines are searched first, and the part that matters is aligned by rows of
//! 16-bit lanes.
mod aligned;
mod anchor;
mod dense;
pub mod masks;
mod pair;
pub mod scan;

pub use anchor::{Anchor, Text};

use crate::units::{bonus, fold, frequency, unit};
use aligned::{Buffers, Bytes, LineUnit, Units};
use masks::{Bits, Double, Key, Masks, Narrow, Wide, find};
use memchr::memmem::Finder;

/// A longer needle, or a wider window, is matched greedily.
pub const MAX_NEEDLE: usize = 256;
pub const MAX_WINDOW: usize = 4096;
/// Needles up to this size are matched by sets of positions.
const MAX_SETS: usize = 64;

pub const MATCH: i64 = 16;
pub const ADJACENT: i64 = 12;
pub const GAP: i64 = 3;
/// The bonus after a slash. Only the start of a line gives more.
const PATH: i64 = 10;

pub struct Needle {
    text: Vec<u8>,
    pub folded: bool,
    pub ascii: bool,
    pub keys: Vec<Key>,
    /// Whether a non-ASCII unit can fold to a unit of the needle: only `ſ` to `s` and `K` to `k`.
    pub folds_wide: bool,
    /// Whether every match needs a character that is not ASCII.
    pub needs_wide: bool,
    /// The two rarest different bytes. Without the first one a line needs no further look.
    pub probes: [usize; 2],
    units: Vec<NeedleUnit>,
    finder: Finder<'static>,
}

/// A line that matched.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub start: usize,
    /// The length without the carriage return, times two, plus one when there is one.
    size: usize,
    pub score: i64,
}

impl Hit {
    pub fn new(start: usize, len: usize, cr: bool, score: i64) -> Hit {
        Hit {
            start,
            size: len << 1 | usize::from(cr),
            score,
        }
    }
    /// The length that was matched.
    pub fn len(&self) -> usize {
        self.size >> 1
    }
    pub fn end(&self) -> usize {
        self.start + self.len()
    }
    /// The length that is printed, with the carriage return.
    pub fn raw_len(&self) -> usize {
        self.len() + self.cr()
    }
    pub fn cr(&self) -> usize {
        self.size & 1
    }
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
        let keys: Vec<Key> = text.iter().map(|b| Key::new(*b, folded)).collect();
        // Bytes that can be missing although the line matches come last.
        let rank = |k: Key| frequency(k) as usize + if k.folds_wide() { 200 } else { 0 };
        let first = (0..keys.len()).min_by_key(|i| rank(keys[*i])).unwrap_or(0);
        let others = (0..keys.len()).filter(|i| keys[*i].byte != keys[first].byte);
        Needle {
            folded,
            ascii: text.is_ascii(),
            folds_wide: text.is_ascii() && keys.iter().any(|k| k.folds_wide()),
            needs_wide: units.iter().any(|u| u.key >= 0x80),
            probes: [
                first,
                others.min_by_key(|i| rank(keys[*i])).unwrap_or(first),
            ],
            keys,
            units,
            finder: Finder::new(text).into_owned(),
            text: text.to_vec(),
        }
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn text(&self) -> &[u8] {
        &self.text
    }

    /// Whether a line with other bytes than ASCII has to be read as units after all. Both ways give
    /// the same result unless a wide fold is possible or the limits above, counted in bytes or
    /// units, are near.
    fn differs_by_units(&self, line: &[u8]) -> bool {
        line.len() > MAX_WINDOW
            || self.len() > MAX_NEEDLE
            || memchr::memchr2(0xc5, 0xe2, line).is_some()
    }

    /// The score of a match without gaps, in the same case.
    fn run(&self) -> i64 {
        let n = self.len() as i64;
        MATCH * n + ADJACENT * (n - 1)
    }

    fn case(&self, k: usize, b: u8) -> i64 {
        i64::from(self.text[k] != b)
    }

    /// Whether the needle is a subsequence of `line`.
    pub fn is_in(&self, line: &[u8]) -> bool {
        if !self.ascii {
            return !(self.needs_wide && line.is_ascii()) && self.units_in(line);
        }
        let sets = |m: Option<bool>| m.unwrap_or_else(|| self.is_in_wide(line));
        match line.len() {
            h if h < self.len() => false,
            0..32 => sets(self.sets_in(Narrow::new(line))),
            32..=64 => sets(self.sets_in(Wide::new(line))),
            65..=128 => sets(self.sets_in(Double::new(line))),
            _ if self.folds_wide && !line.is_ascii() => self.is_in_wide(line),
            _ => self.span(line, 0).is_some(),
        }
    }

    /// The same when a wide fold might be there.
    #[cold]
    fn is_in_wide(&self, line: &[u8]) -> bool {
        if self.differs_by_units(line) {
            self.units_in(line)
        } else {
            self.span(line, 0).is_some()
        }
    }

    fn units_in(&self, line: &[u8]) -> bool {
        let (mut at, mut next) = (0, 0);
        while at < line.len() && next < self.units.len() {
            let (code, len) = unit(line, at);
            let key = if self.folded { fold(code) } else { code };
            next += usize::from(key == self.units[next].key);
            at += len;
        }
        next == self.units.len()
    }

    /// `None` when the text has to be looked at in another way.
    #[inline(always)]
    fn sets_in<M: Masks>(&self, m: M) -> Option<bool> {
        if self.folds_wide && m.non_ascii() {
            return None;
        }
        Some(self.sets_in_plain(m))
    }

    #[inline(always)]
    pub fn sets_in_plain<M: Masks>(&self, m: M) -> bool {
        let mut left = M::Bits::ALL;
        self.keys.iter().all(|k| {
            let hits = m.of(*k).both(left);
            let any = hits != M::Bits::NONE;
            if any {
                left = M::Bits::since(hits.lowest() + 1);
            }
            any
        })
    }

    /// The leftmost match from `from` on: the first byte and the end.
    fn span(&self, line: &[u8], from: usize) -> Option<(usize, usize)> {
        let n = self.len();
        let spare = line.len().checked_sub(n)?;
        let (mut first, mut at) = (0, from);
        for (k, key) in self.keys.iter().enumerate() {
            let hit = find(line, at, spare + k + 1, *key)?;
            if k == 0 {
                first = hit;
            }
            at = hit + 1;
        }
        Some((first, at))
    }
}

/// What the sets of positions say about a line.
enum Sets {
    Miss,
    /// The line has to be looked at in another way.
    Units,
    /// The leftmost match: the first byte and the end.
    Hit(usize, usize),
}

/// The best alignment that ends at `at`.
#[derive(Clone, Copy, Default)]
struct End {
    at: u16,
    score: i16,
}

/// Buffers kept between lines.
pub struct Matcher {
    /// The positions of every needle byte, for lines of up to 64 and up to 128 bytes.
    short: [u64; MAX_SETS],
    long: [u128; MAX_SETS],
    rows: [[End; 128]; 2],
    /// Where the best alignments came from, for every needle byte and position.
    from: Vec<u8>,
    dense: dense::Rows,
    buffers: Buffers,
    units: Vec<LineUnit>,
}

/// The buffer for one kind of set.
trait Stored: Bits {
    fn sets(m: &mut Matcher) -> &mut [Self; MAX_SETS];
}

impl Stored for u64 {
    #[inline(always)]
    fn sets(m: &mut Matcher) -> &mut [u64; MAX_SETS] {
        &mut m.short
    }
}

impl Stored for u128 {
    #[inline(always)]
    fn sets(m: &mut Matcher) -> &mut [u128; MAX_SETS] {
        &mut m.long
    }
}

impl Matcher {
    pub fn new() -> Matcher {
        Matcher {
            short: [0; MAX_SETS],
            long: [0; MAX_SETS],
            rows: [[End::default(); 128]; 2],
            from: Vec::new(),
            dense: dense::Rows::default(),
            buffers: Buffers::default(),
            units: Vec::new(),
        }
    }

    /// The score of `needle`, which is not empty, in `line`.
    pub fn score(&mut self, needle: &Needle, line: &[u8]) -> Option<i64> {
        if needle.ascii {
            self.score_ascii(needle, line, needle.folds_wide)
        } else if needle.needs_wide && line.is_ascii() {
            None
        } else {
            self.score_units(needle, line, None)
        }
    }

    /// The score, and the bytes that match, which are added to `found`.
    pub fn trace(&mut self, needle: &Needle, line: &[u8], found: &mut Vec<usize>) -> Option<i64> {
        if needle.ascii && needle.len() <= MAX_SETS {
            let sets = match line.len() {
                h if h < needle.len() => return None,
                0..32 => self.trace_sets(needle, line, Narrow::new(line), found),
                32..=64 => self.trace_sets(needle, line, Wide::new(line), found),
                65..=128 => self.trace_sets(needle, line, Double::new(line), found),
                _ => None,
            };
            if let Some(score) = sets {
                return score;
            }
        }
        if !needle.ascii || needle.folds_wide && !line.is_ascii() && needle.differs_by_units(line) {
            return self.score_units(needle, line, Some(found));
        }
        self.buffers
            .align(line, &Bytes { line, needle }, Some(found))
    }

    #[inline(always)]
    fn trace_sets<M: Masks<Bits: Stored>>(
        &mut self,
        needle: &Needle,
        line: &[u8],
        m: M,
        found: &mut Vec<usize>,
    ) -> Option<Option<i64>> {
        match self.fill(needle, m, needle.probes[0], needle.folds_wide) {
            Sets::Miss => Some(None),
            Sets::Units => None,
            Sets::Hit(first, end) => {
                Some(self.align::<M::Bits>(needle, line, 0, first, end, Some(found)))
            }
        }
    }

    /// `wide` says that a wide fold is possible and nobody made sure yet that there is none.
    fn score_ascii(&mut self, needle: &Needle, line: &[u8], wide: bool) -> Option<i64> {
        let h = line.len();
        if needle.len() > h {
            return None;
        }
        match h {
            0..32 => self.score_sets(needle, line, Narrow::new(line), wide),
            32..=64 => self.score_sets(needle, line, Wide::new(line), wide),
            65..=128 if (3..=MAX_SETS).contains(&needle.len()) => {
                self.score_sets(needle, line, Double::new(line), wide)
            }
            _ => self.score_long(needle, line, wide),
        }
    }

    /// The score in a line that is loaded already.
    #[inline(always)]
    fn score_sets<M: Masks<Bits: Stored>>(
        &mut self,
        needle: &Needle,
        line: &[u8],
        m: M,
        wide: bool,
    ) -> Option<i64> {
        self.score_probed(needle, line, m, needle.probes[0], wide)
    }

    #[inline(always)]
    fn score_probed<M: Masks<Bits: Stored>>(
        &mut self,
        needle: &Needle,
        line: &[u8],
        m: M,
        probe: usize,
        wide: bool,
    ) -> Option<i64> {
        if needle.len() <= 2 {
            if wide && m.non_ascii() {
                return self.score_wide(needle, line);
            }
            let first = m.of(needle.keys[0]);
            if first == M::Bits::NONE {
                return None;
            }
            if needle.len() == 1 {
                return Some(pair::single(needle, line, first));
            }
            return pair::pair(needle, line, first, m.of(needle.keys[1]));
        }
        match self.fill(needle, m, probe, wide) {
            Sets::Miss => None,
            Sets::Units => self.score_wide(needle, line),
            Sets::Hit(first, end) => self.align::<M::Bits>(needle, line, 0, first, end, None),
        }
    }

    /// Finds every needle byte. A position only counts if the needle bytes before fit before it.
    #[inline(always)]
    fn fill<M: Masks<Bits: Stored>>(
        &mut self,
        needle: &Needle,
        m: M,
        probe: usize,
        wide: bool,
    ) -> Sets {
        let key = needle.keys[probe];
        let probed = m.of(key);
        if probed == M::Bits::NONE {
            let maybe = wide && key.folds_wide() && m.non_ascii();
            return if maybe { Sets::Units } else { Sets::Miss };
        }
        if wide && m.non_ascii() {
            return Sets::Units;
        }
        let sets = &mut M::Bits::sets(self)[..needle.keys.len()];
        let mut left = M::Bits::ALL;
        let mut ends = (0, 0);
        for (k, key) in needle.keys.iter().enumerate() {
            let hits = if k == probe { probed } else { m.of(*key) }.both(left);
            if hits == M::Bits::NONE {
                return Sets::Miss;
            }
            sets[k] = hits;
            ends.1 = hits.lowest() + 1;
            if k == 0 {
                ends.0 = ends.1 - 1;
            }
            left = M::Bits::since(ends.1);
        }
        Sets::Hit(ends.0, ends.1)
    }

    /// When a line with a wide character might match by it.
    #[cold]
    fn score_wide(&mut self, needle: &Needle, line: &[u8]) -> Option<i64> {
        if needle.differs_by_units(line) {
            self.score_units(needle, line, None)
        } else {
            self.score_ascii(needle, line, false)
        }
    }

    #[cold]
    fn score_units(
        &mut self,
        needle: &Needle,
        line: &[u8],
        found: Option<&mut Vec<usize>>,
    ) -> Option<i64> {
        self.units.clear();
        let mut at = 0;
        while at < line.len() {
            let (code, len) = unit(line, at);
            self.units.push(LineUnit {
                start: at,
                end: at + len,
                code,
                key: if needle.folded { fold(code) } else { code },
            });
            at += len;
        }
        let seq = Units {
            line: &self.units,
            needle,
        };
        self.buffers.align(line, &seq, found)
    }

    /// A line that is searched before it is aligned.
    fn score_long(&mut self, needle: &Needle, line: &[u8], wide: bool) -> Option<i64> {
        let n = needle.len();
        let probe = needle.probes[0];
        let key = needle.keys[probe];
        if !(wide && key.folds_wide()) {
            find(line, probe, line.len() - (n - 1 - probe), key)?;
        }
        if wide && !line.is_ascii() && needle.differs_by_units(line) {
            return self.score_units(needle, line, None);
        }
        let (first, end) = needle.span(line, 0)?;
        self.score_span(needle, line, first, end)
    }

    /// The score of a line whose first needle byte is known to be at `first`.
    pub fn score_from(&mut self, needle: &Needle, line: &[u8], first: usize) -> Option<i64> {
        if line.len() <= 128 || needle.folds_wide && !line.is_ascii() {
            return self.score(needle, line);
        }
        let (first, end) = needle.span(line, first)?;
        self.score_span(needle, line, first, end)
    }

    /// Whether the needle is at `at` in the same case, right after a slash or at the start of the
    /// line. Hardly anything beats that.
    fn is_top(&self, needle: &Needle, line: &[u8], at: usize) -> bool {
        bonus(line, at) >= PATH && line[at..].starts_with(&needle.text)
    }

    fn score_span(
        &mut self,
        needle: &Needle,
        line: &[u8],
        first: usize,
        end: usize,
    ) -> Option<i64> {
        let n = needle.len();
        if n == 1 {
            return Some(pair::single_long(needle, line, first));
        }
        let limited = n <= MAX_NEEDLE && line.len() - first <= MAX_WINDOW;
        let run = end - n;
        // Only a match that skips one byte at the start of the line can beat a run there.
        if limited && (first > 0 || run != 1) && self.is_top(needle, line, run) {
            return Some(needle.run() + bonus(line, run));
        }
        if n == 2 && line.len() <= MAX_WINDOW {
            return pair::pair_long(needle, line, first);
        }
        let (start, last) = last_places(needle, line, first);
        let width = last + 1 - first;
        if width == n {
            let window = &line[first..=last];
            let case = |k: usize| needle.case(k, window[k]);
            return Some(needle.run() + bonus(line, first) - (0..n).map(case).sum::<i64>());
        }
        if n > MAX_NEEDLE || width > MAX_WINDOW {
            return self.buffers.align(line, &Bytes { line, needle }, None);
        }
        if (4..=64).contains(&n) && width >= 64 {
            // A few places are worth a look before the whole window is aligned.
            let mut from = first;
            for _ in 0..4 {
                let Some(hit) = needle.finder.find(&line[from..=last]) else {
                    break;
                };
                let at = from + hit;
                if (first > 0 || at == 0 || end >= n + 2) && bonus(line, at) >= PATH {
                    return Some(needle.run() + bonus(line, at));
                }
                from = at + 1;
            }
        }
        if width > 64 || n > MAX_SETS {
            let window = dense::Window {
                first,
                start,
                end,
                last,
            };
            return self.dense.score(needle, line, &window);
        }
        let window = &line[first..=last];
        let sets = if width < 32 {
            self.fill(needle, Narrow::new(window), 0, false)
        } else {
            self.fill(needle, Wide::new(window), 0, false)
        };
        match sets {
            Sets::Hit(a, b) => self.align::<u64>(needle, line, first, a, b, None),
            _ => None,
        }
    }

    /// Aligns by the sets of positions, which count from `base`. The leftmost match goes from
    /// `first` to `end`.
    fn align<B: Stored>(
        &mut self,
        needle: &Needle,
        line: &[u8],
        base: usize,
        first: usize,
        end: usize,
        found: Option<&mut Vec<usize>>,
    ) -> Option<i64> {
        let n = needle.len();
        let run = end - n;
        if (base + first > 0 || run != 1) && self.is_top(needle, line, base + run) {
            if let Some(found) = found {
                found.extend(base + run..base + end);
            }
            return Some(needle.run() + bonus(line, base + run));
        }
        // From the right: a position only counts if the needle bytes after it fit behind it.
        let sets = &mut B::sets(self)[..n];
        let mut left = B::ALL;
        let mut last = 0;
        for (k, set) in sets.iter_mut().enumerate().rev() {
            *set = set.both(left);
            let at = set.highest();
            if k + 1 == n {
                last = at;
            }
            left = B::before(at);
        }
        if last + 1 - first == n {
            if let Some(found) = found {
                found.extend(base + first..=base + last);
            }
            let window = &line[base + first..=base + last];
            let case = |k: usize| needle.case(k, window[k]);
            let case: i64 = (0..n).map(case).sum();
            return Some(needle.run() + bonus(line, base + first) - case);
        }
        match found {
            None => {
                let (count, row) = self.sweep::<B, false>(needle, line, base);
                let ends = &self.rows[row][..count];
                ends.iter().map(|e| i64::from(e.score)).max()
            }
            Some(found) => {
                self.from.resize(MAX_SETS * 128, 0);
                let (count, row) = self.sweep::<B, true>(needle, line, base);
                let ends = &self.rows[row][..count];
                // The first one of equals.
                let best = ends.iter().rev().max_by_key(|e| e.score)?;
                let mut at = usize::from(best.at);
                let start = found.len();
                found.push(base + at);
                for k in (1..n).rev() {
                    at = usize::from(self.from[k * 128 + at]);
                    found.push(base + at);
                }
                found[start..].reverse();
                Some(i64::from(best.score))
            }
        }
    }

    /// Computes the best alignment for every end, needle byte by needle byte. Returns the number
    /// of ends and their row.
    #[inline(always)]
    fn sweep<B: Stored, const TRACE: bool>(
        &mut self,
        needle: &Needle,
        line: &[u8],
        base: usize,
    ) -> (usize, usize) {
        /// Lower than any score.
        const NEVER: i32 = i32::MIN / 2;
        let place = |at: usize| bonus(line, base + at) as i32;
        let case = |k: usize, at: usize| needle.case(k, line[base + at]) as i32;
        let mut count = 0;
        let mut set = B::sets(self)[0];
        while set != B::NONE && count < 128 {
            let at = set.lowest();
            set = set.without_lowest();
            self.rows[0][count] = End {
                at: at as u16,
                score: (MATCH as i32 + place(at) - case(0, at)) as i16,
            };
            count += 1;
        }
        let mut row = 0;
        for k in 1..needle.len() {
            let mut set = B::sets(self)[k];
            let [a, b] = &mut self.rows;
            let (previous, current) = if row == 0 { (a, b) } else { (b, a) };
            let previous = &previous[..count];
            let mut near = 0;
            // The best end to come from over a gap, as if the gap started at the line start.
            let (mut gap, mut gap_at) = (NEVER, 0);
            let mut made = 0;
            while set != B::NONE && made < 128 {
                let at = set.lowest();
                set = set.without_lowest();
                if at == 0 {
                    continue;
                }
                while near < previous.len() && usize::from(previous[near].at) + 1 < at {
                    let e = previous[near];
                    let value = i32::from(e.score) + i32::from(e.at);
                    // The nearest one of equals.
                    if value >= gap {
                        (gap, gap_at) = (value, e.at);
                    }
                    near += 1;
                }
                let (mut best, mut from) = (NEVER, at as u16 - 1);
                if near < previous.len() && usize::from(previous[near].at) + 1 == at {
                    best = i32::from(previous[near].score) + ADJACENT as i32;
                }
                if gap > NEVER {
                    let score = gap - at as i32 + 2 - GAP as i32 + place(at);
                    if score > best {
                        (best, from) = (score, gap_at);
                    }
                }
                current[made] = End {
                    at: at as u16,
                    score: (best + MATCH as i32 - case(k, at)) as i16,
                };
                if TRACE {
                    self.from[k * 128 + at] = from as u8;
                }
                made += 1;
            }
            count = made;
            row ^= 1;
        }
        (count, row)
    }
}

/// The rightmost place of the first needle byte in any match, and of the last one.
fn last_places(needle: &Needle, line: &[u8], first: usize) -> (usize, usize) {
    let n = needle.len();
    let mut last = 0;
    let mut left = n;
    let mut back = line.len();
    // Whole vectors from the right. One look answers several needle bytes.
    while back >= first + 64 && left > 0 {
        let base = back - 64;
        let m = Wide::at(line, base);
        let mut within = u64::MAX;
        while left > 0 {
            let hits = m.of(needle.keys[left - 1]) & within;
            if hits == 0 {
                break;
            }
            back = base + hits.highest();
            within = u64::before(hits.highest());
            if left == n {
                last = back;
            }
            left -= 1;
        }
        if left == 0 {
            return (back, last);
        }
        back = base;
    }
    while left > 0 && back > first {
        back -= 1;
        if needle.keys[left - 1].hits(line[back]) {
            if left == n {
                last = back;
            }
            left -= 1;
        }
    }
    (back, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(needle: &str, line: &str) -> Option<(i64, Vec<usize>)> {
        let mut found = Vec::new();
        let needle = Needle::new(needle.as_bytes(), true);
        let mut m = Matcher::new();
        let score = m.trace(&needle, line.as_bytes(), &mut found);
        assert_eq!(m.score(&needle, line.as_bytes()), score);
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
        let mut m = Matcher::new();
        for _ in 0..3000 {
            let line: Vec<u8> = (0..next(16)).map(|_| b"abAB/_"[next(6)]).collect();
            let needle: Vec<u8> = (0..1 + next(4)).map(|_| b"abAB/"[next(5)]).collect();
            let got = m.score(&Needle::new(&needle, true), &line);
            assert_eq!(got, brute(&needle, &line, 0, None), "{needle:?} {line:?}");
        }
    }

    /// Lines of all lengths against the general alignment, which the test above checks.
    #[test]
    fn every_path_gives_the_score_of_the_general_alignment() {
        let mut seed = 7u32;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % n
        };
        let mut m = Matcher::new();
        for round in 0..20_000 {
            let long = [20, 70, 140, 400][round % 4];
            let kinds = 3 + next(12);
            let line: Vec<u8> = (0..next(long))
                .map(|_| b"aAb/_cBsK.xyzdef"[next(kinds)])
                .collect();
            let most = [3, 6, 40, 80][next(4)];
            let size = 1 + next(most);
            let mut needle: Vec<u8> = (0..size)
                .map(|_| b"aAb/_cBsK"[next(kinds.min(9))])
                .collect();
            if next(2) == 0 && line.len() >= size {
                // A real subsequence.
                let mut at: Vec<usize> = (0..line.len()).collect();
                while at.len() > size {
                    at.remove(next(at.len()));
                }
                needle = at.iter().map(|i| line[*i]).collect();
            }
            let needle = Needle::new(&needle, next(2) == 0);
            let mut want = Vec::new();
            let bytes = Bytes {
                line: &line,
                needle: &needle,
            };
            let score = Buffers::default().align(&line, &bytes, Some(&mut want));
            assert_eq!(m.score(&needle, &line), score, "{:?} {line:?}", needle.text);
            let mut found = Vec::new();
            assert_eq!(m.trace(&needle, &line, &mut found), score);
            assert_eq!(found, want, "{:?} {line:?}", needle.text);
            assert_eq!(needle.is_in(&line), score.is_some());
        }
    }
}
