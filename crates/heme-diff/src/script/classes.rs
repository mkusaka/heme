//! Lines as small integers, and the filter that drops lines unlikely to match.
use super::{Lines, Mode, root_scale};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Equal lines have equal ids from 1. Zero stands for a line without a match on the other side.
pub struct Classes {
    pub a: Vec<u32>,
    pub b: Vec<u32>,
    /// Occurrences by id; index 0 is unused.
    pub count_a: Vec<u32>,
    pub count_b: Vec<u32>,
}

/// FNV-style mixing eight bytes at a time. Collisions cost time only.
#[derive(Default)]
struct LineHasher(u64);

impl Hasher for LineHasher {
    fn write(&mut self, bytes: &[u8]) {
        const K: u64 = 0xd134_2543_de82_ef95;
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            self.0 = (self.0 ^ u64::from_le_bytes(*w)).wrapping_mul(K);
            self.0 ^= self.0 >> 32;
        }
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.0 = (self.0 ^ u64::from_le_bytes(last) ^ (rest.len() as u64) << 56).wrapping_mul(K);
        self.0 ^= self.0 >> 29;
    }
    fn write_usize(&mut self, _: usize) {}
    fn finish(&self) -> u64 {
        self.0
    }
}

impl Classes {
    /// `None` when the inputs share no line.
    pub fn new(a: Lines, b: Lines) -> Option<Classes> {
        let mut ids: HashMap<&[u8], u32, BuildHasherDefault<LineHasher>> = HashMap::default();
        let mut c = Classes {
            a: Vec::with_capacity(a.len()),
            b: Vec::with_capacity(b.len()),
            count_a: vec![0],
            count_b: Vec::new(),
        };
        // The smaller side is indexed, so the table stays small.
        let swap = a.len() > b.len();
        let (small, large) = if swap { (b, a) } else { (a, b) };
        let mut left = Vec::with_capacity(small.len());
        for i in 0..small.len() {
            let id = *ids.entry(small.at(i)).or_insert_with(|| {
                c.count_a.push(0);
                c.count_a.len() as u32 - 1
            });
            c.count_a[id as usize] += 1;
            left.push(id);
        }
        c.count_b = vec![0; c.count_a.len()];
        let mut shared = false;
        let mut right = Vec::with_capacity(large.len());
        for i in 0..large.len() {
            let id = ids.get(large.at(i)).copied().unwrap_or(0);
            if id != 0 {
                c.count_b[id as usize] += 1;
                shared = true;
            }
            right.push(id);
        }
        (c.a, c.b) = (left, right);
        if swap {
            std::mem::swap(&mut c.a, &mut c.b);
            std::mem::swap(&mut c.count_a, &mut c.count_b);
        }
        shared.then_some(c)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Keep,
    Drop,
    /// Matches so many lines that it is a poor anchor.
    Frequent,
}

/// Removes ids without a match from `ids`, and frequent ones inside changed blocks. Returns which
/// lines were removed. `other` counts the occurrences on the other side.
pub fn compact(ids: &mut Vec<u32>, other: &[u32], mode: Mode) -> Vec<bool> {
    if mode != Mode::Standard {
        return vec![false; ids.len()];
    }
    let many = 5 * root_scale(ids.len() / 64);
    let mut marks: Vec<Mark> = ids
        .iter()
        .map(|id| match other[*id as usize] as usize {
            _ if *id == 0 => Mark::Drop,
            0 => Mark::Drop,
            n if n > many => Mark::Frequent,
            _ => Mark::Keep,
        })
        .collect();
    prune(&mut marks);
    let mut marks = marks.into_iter().map(|m| m != Mark::Keep);
    let dropped: Vec<bool> = marks.by_ref().collect();
    let mut at = dropped.iter();
    ids.retain(|_| at.next() == Some(&false));
    dropped
}

/// Decides about frequent lines. One is dropped only inside a changed block, away from its edges,
/// when it is sparse there and not part of a long frequent run.
fn prune(marks: &mut [Mark]) {
    let mut at = 0;
    while at < marks.len() {
        if marks[at] != Mark::Drop {
            marks[at] = Mark::Keep;
            at += 1;
            continue;
        }
        let lo = at;
        while at < marks.len() && marks[at] != Mark::Keep {
            at += 1;
        }
        let mut hi = at;
        while marks[hi - 1] == Mark::Frequent {
            hi -= 1;
            marks[hi] = Mark::Keep;
        }
        let block = &mut marks[lo..hi];
        let maybe = block.iter().filter(|m| **m == Mark::Frequent).count();
        if maybe == 0 {
            continue;
        }
        let limit = if 4 * maybe > block.len() {
            1
        } else {
            1 + root_scale(block.len() / 4)
        };
        for run in block.chunk_by_mut(|a, b| a == b) {
            if run[0] == Mark::Frequent && run.len() >= limit {
                run.fill(Mark::Keep);
            }
        }
        keep_edge(block.iter_mut());
        keep_edge(block.iter_mut().rev());
    }
}

/// Keeps frequent lines near one end of a block, up to three certain changes in a row.
fn keep_edge<'a>(marks: impl Iterator<Item = &'a mut Mark>) {
    let mut certain = 0;
    for (k, m) in marks.enumerate() {
        if *m == Mark::Drop {
            certain += 1;
            if certain == 3 || k >= 8 {
                return;
            }
        } else {
            *m = Mark::Keep;
            certain = 0;
        }
    }
}

/// Adds the lines the search left unmatched (id 0) to the marks of [`compact`].
pub fn expand(changed: &mut [bool], ids: &[u32]) {
    let mut ids = ids.iter();
    for c in changed.iter_mut().filter(|c| !**c) {
        *c = ids.next() == Some(&0);
    }
}
