//! Lines as small integers, and the filter that drops lines unlikely to match.
use super::{HASH_MIX, Lines, Mode, root_scale};
use crate::simd::{common_prefix, half, same, word};

/// Equal lines have equal ids from 1 (0 is a line without a match). The class of id `n` is item
/// `n - 1`.
#[derive(Clone, Copy)]
pub struct Class {
    /// The first line of this class on the indexed side, and its length.
    line: u32,
    len: u32,
    /// Occurrences on the indexed and on the other side.
    pub indexed: u32,
    pub probed: u32,
}

/// A filter only: equal lines are always confirmed by their bytes.
#[inline(always)]
pub fn hash_line(d: &[u8]) -> u64 {
    let n = d.len();
    let mut h = 0xcbf2_9ce4_8422_2325 ^ n as u64;
    let mut mix = |a: u64, b: u64| h = (h ^ a ^ b.rotate_left(29)).wrapping_mul(HASH_MIX);
    if n >= 16 {
        let mut i = 0;
        while i < n - 16 {
            mix(word(d, i), word(d, i + 8));
            i += 16;
        }
        mix(word(d, n - 16), word(d, n - 8));
    } else if n >= 8 {
        mix(word(d, 0), word(d, n - 8));
    } else if n >= 4 {
        mix(u64::from(half(d, 0)) | u64::from(half(d, n - 4)) << 32, 0);
    } else if n > 0 {
        mix(three(d), 0);
    }
    h
}

/// The first, middle and last byte of up to three.
#[inline(always)]
pub fn three(d: &[u8]) -> u64 {
    let n = d.len();
    u64::from(d[0]) | u64::from(d[n / 2]) << 8 | u64::from(d[n - 1]) << 16
}

#[inline(always)]
fn tag_of(line: &[u8]) -> u64 {
    hash_line(line).wrapping_mul(HASH_MIX) >> 32
}

/// A table slot: some hash bits and an id. Zero is free.
trait Slot: Copy + Default + PartialEq {
    fn new(tag: u64, id: u32) -> Self;
    fn hit(self, tag: u64) -> bool;
    fn id(self) -> u32;
}

/// Twelve hash bits and a 20-bit id, for up to a million lines.
impl Slot for u32 {
    #[inline(always)]
    fn new(tag: u64, id: u32) -> u32 {
        tag as u32 & 0xfff0_0000 | id
    }
    #[inline(always)]
    fn hit(self, tag: u64) -> bool {
        (self ^ tag as u32) & 0xfff0_0000 == 0
    }
    #[inline(always)]
    fn id(self) -> u32 {
        self & 0x000f_ffff
    }
}

impl Slot for u64 {
    #[inline(always)]
    fn new(tag: u64, id: u32) -> u64 {
        tag << 32 | u64::from(id)
    }
    #[inline(always)]
    fn hit(self, tag: u64) -> bool {
        self >> 32 == tag
    }
    #[inline(always)]
    fn id(self) -> u32 {
        self as u32
    }
}

/// Open addressing with linear probing. It grows with the number of different lines, not with the
/// size of the input, and its memory is used again for the next range.
#[derive(Default)]
pub struct Dictionary {
    pub small: Vec<u32>,
    large: Vec<u64>,
    pub items: Vec<Class>,
}

/// Lines from this many on need the larger slots.
const SMALL_LIMIT: usize = 0x000f_ffff;
/// The number of different lines is estimated after this many.
const SAMPLE: usize = 4096;

fn clear<S: Slot>(slots: &mut Vec<S>, cap: usize) {
    slots.clear();
    slots.resize(cap, S::default());
}

#[cold]
fn grow<S: Slot>(slots: &mut Vec<S>, cap: usize, items: &[Class], a: Lines) {
    clear(slots, cap);
    let mask = cap - 1;
    for (id, c) in (1..).zip(items) {
        let tag = tag_of(a.at(c.line as usize));
        let mut at = tag as usize & mask;
        while slots[at] != S::default() {
            at = (at + 1) & mask;
        }
        slots[at] = S::new(tag, id);
    }
}

fn index<S: Slot>(slots: &mut Vec<S>, items: &mut Vec<Class>, a: Lines, ids: &mut Vec<u32>) {
    let n = a.len();
    let mut cap = 16;
    while cap < 16384 && cap >> 1 <= n {
        cap <<= 1;
    }
    clear(slots, cap);
    items.clear();
    items.reserve(n.min(SAMPLE));
    let room = |cap: usize| (cap * 2).div_ceil(3);
    let mut i = 0;
    while i < n {
        if i == SAMPLE && n > 2 * SAMPLE {
            let expected = items.len() * n / SAMPLE;
            let want = (expected * 2).max(64).next_power_of_two();
            if want > cap {
                cap = want;
                grow(slots, cap, items, a);
            }
            items.reserve(expected.saturating_sub(items.len()));
        }
        if items.len() >= room(cap) {
            cap *= 2;
            grow(slots, cap, items, a);
        }
        let end = if n > 2 * SAMPLE && i < SAMPLE {
            SAMPLE
        } else {
            n
        };
        let full = room(cap);
        let slots = &mut slots[..cap];
        let mask = slots.len() - 1;
        while i < end && items.len() < full {
            let line = a.at(i);
            let tag = tag_of(line);
            let mut at = tag as usize & mask;
            loop {
                let slot = slots[at];
                if slot == S::default() {
                    items.push(Class {
                        line: i as u32,
                        len: line.len() as u32,
                        indexed: 1,
                        probed: 0,
                    });
                    let id = items.len() as u32;
                    slots[at] = S::new(tag, id);
                    ids.push(id);
                    break;
                }
                if slot.hit(tag) {
                    let c = &mut items[slot.id() as usize - 1];
                    if c.len as usize == line.len() && same(a.at(c.line as usize), line) {
                        c.indexed += 1;
                        ids.push(slot.id());
                        break;
                    }
                }
                at = (at + 1) & mask;
            }
            i += 1;
        }
    }
}

/// Takes the ids of a run of lines that follows the last match on both sides, without hashing.
#[inline(always)]
fn synchronized(
    a: Lines,
    b: Lines,
    left: &[u32],
    items: &mut [Class],
    right: &mut Vec<u32>,
    next: &mut usize,
    j: &mut usize,
) -> bool {
    let mut take = |next: &mut usize, j: &mut usize| {
        let id = left[*next];
        items[id as usize - 1].probed += 1;
        right.push(id);
        *next += 1;
        *j += 1;
    };
    if !a.same(*next, b, *j) {
        return false;
    }
    take(next, j);
    let (n, m) = (a.len(), b.len());
    if *next < n && *j < m && a.same(*next, b, *j) {
        // A second line in a row: find the end of the run in one go.
        let from = a.starts[*next];
        let end = from + common_prefix(a.bytes(*next, n), b.bytes(*j, m));
        while *next < n && *j < m && a.starts[*next + 1] <= end && a.width(*next) == b.width(*j) {
            take(next, j);
        }
    }
    true
}

/// Gives every line of `b` the id of its match. Whether there was any.
fn probe<S: Slot>(
    slots: &[S],
    items: &mut [Class],
    a: Lines,
    b: Lines,
    left: &[u32],
    right: &mut Vec<u32>,
) -> bool {
    let (n, m) = (a.len(), b.len());
    let mask = slots.len() - 1;
    let mut shared = false;
    // The line of `a` after the last match; `n` when there is none to expect.
    let (mut next, mut j) = (0, 0);
    while j < m {
        if next < n && synchronized(a, b, left, items, right, &mut next, &mut j) {
            shared = true;
            continue;
        }
        let line = b.at(j);
        let tag = tag_of(line);
        let mut at = tag as usize & mask;
        let mut found = 0;
        next = n;
        while slots[at] != S::default() {
            let slot = slots[at];
            if slot.hit(tag) {
                let c = &mut items[slot.id() as usize - 1];
                if c.len as usize == line.len() && same(a.at(c.line as usize), line) {
                    c.probed += 1;
                    found = slot.id();
                    next = c.line as usize + 1;
                    shared = true;
                    break;
                }
            }
            at = (at + 1) & mask;
        }
        right.push(found);
        j += 1;
    }
    shared
}

impl Dictionary {
    /// Numbers the lines of `a`, then those of `b`. Whether the two share a line. Neither side is
    /// empty.
    pub fn classify(
        &mut self,
        a: Lines,
        b: Lines,
        left: &mut Vec<u32>,
        right: &mut Vec<u32>,
    ) -> bool {
        if a.len() < SMALL_LIMIT {
            index(&mut self.small, &mut self.items, a, left);
            probe(&self.small, &mut self.items, a, b, left, right)
        } else {
            index(&mut self.large, &mut self.items, a, left);
            probe(&self.large, &mut self.items, a, b, left, right)
        }
    }
}

/// What happens to a line: it stays, it is changed, or it matches so many lines that it is a poor
/// anchor.
pub const KEEP: u8 = 0;
pub const DROP: u8 = 1;
pub const FREQUENT: u8 = 2;

/// Removes ids without a match from `ids`, and frequent ones inside changed blocks, and marks
/// their lines. `indexed` tells which side of the dictionary `ids` are.
pub fn compact(
    ids: &mut Vec<u32>,
    items: &[Class],
    indexed: bool,
    mode: Mode,
    marks: &mut Vec<u8>,
) {
    marks.clear();
    marks.resize(ids.len(), KEEP);
    if mode != Mode::Standard {
        return;
    }
    let many = 5 * root_scale(ids.len() / 64);
    for (m, id) in marks.iter_mut().zip(ids.iter()) {
        *m = if *id == 0 {
            DROP
        } else {
            let c = &items[*id as usize - 1];
            match if indexed { c.probed } else { c.indexed } as usize {
                0 => DROP,
                n if n > many => FREQUENT,
                _ => KEEP,
            }
        };
    }
    prune(marks);
    let mut kept = 0;
    for (i, m) in marks.iter().enumerate() {
        if *m == KEEP {
            ids[kept] = ids[i];
            kept += 1;
        }
    }
    ids.truncate(kept);
}

/// Decides about frequent lines. One is dropped only inside a changed block, away from its edges,
/// when it is sparse there and not part of a long frequent run.
pub fn prune(marks: &mut [u8]) {
    let mut at = 0;
    while at < marks.len() {
        if marks[at] != DROP {
            marks[at] = KEEP;
            at += 1;
            continue;
        }
        let lo = at;
        let mut maybe = 0;
        while at < marks.len() && marks[at] != KEEP {
            maybe += usize::from(marks[at] == FREQUENT);
            at += 1;
        }
        let mut hi = at;
        while marks[hi - 1] == FREQUENT {
            hi -= 1;
            marks[hi] = KEEP;
            maybe -= 1;
        }
        if maybe == 0 {
            continue;
        }
        let block = &mut marks[lo..hi];
        let limit = if 4 * maybe > block.len() {
            1
        } else {
            1 + root_scale(block.len() / 4)
        };
        for run in block.chunk_by_mut(|a, b| a == b) {
            if run[0] == FREQUENT && run.len() >= limit {
                run.fill(KEEP);
            }
        }
        keep_edge(block.iter_mut());
        keep_edge(block.iter_mut().rev());
    }
}

/// Keeps frequent lines near one end of a block, up to three certain changes in a row.
fn keep_edge<'a>(marks: impl Iterator<Item = &'a mut u8>) {
    let mut certain = 0;
    for (k, m) in marks.enumerate() {
        if *m == DROP {
            certain += 1;
            if certain == 3 || k >= 8 {
                return;
            }
        } else {
            *m = KEEP;
            certain = 0;
        }
    }
}

/// Adds the lines the search left unmatched (id 0) to the marks of [`compact`].
pub fn expand(marks: &mut [u8], ids: &[u32]) {
    let mut ids = ids.iter();
    for m in marks.iter_mut().filter(|m| **m == KEEP) {
        if ids.next() == Some(&0) {
            *m = DROP;
        }
    }
}
