//! Clusters of several characters, which do not fit in a cell, stored once each.
use crate::cell::POOLED;

pub(crate) const FNV_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
pub(crate) const FNV_PRIME: u64 = 0x100_0000_01B3;

#[derive(Clone)]
pub(crate) struct Pool {
    pub bytes: Vec<u8>,
    /// Start and length in `bytes`.
    pub spans: Vec<(u32, u32)>,
    pub hashes: Vec<u64>,
    /// Open addressing by hash. Holds an index plus one, or zero.
    slots: Vec<u32>,
    /// Sizes that must be passed before the next look for unused entries.
    pub next_look: (usize, usize),
}

impl Pool {
    pub fn new() -> Pool {
        Pool {
            bytes: vec![],
            spans: vec![],
            hashes: vec![],
            slots: vec![],
            next_look: (256, 4096),
        }
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// The text of a pooled glyph.
    pub fn text(&self, glyph: u32) -> &[u8] {
        let span = self.spans.get((glyph & !POOLED) as usize);
        let (at, len) = span.map_or((0, 0), |s| (s.0 as usize, s.1 as usize));
        self.bytes.get(at..at + len).unwrap_or_default()
    }

    pub fn size_of(&self, index: usize) -> usize {
        self.spans[index].1 as usize
    }

    fn place(slots: &mut [u32], hash: u64, value: u32) {
        let mask = slots.len() - 1;
        let mut i = hash as usize & mask;
        while slots[i] != 0 {
            i = (i + 1) & mask;
        }
        slots[i] = value;
    }

    fn insert(&mut self, hash: u64, text: &[u8]) -> u32 {
        let index = self.spans.len() as u32;
        self.spans
            .push((self.bytes.len() as u32, text.len() as u32));
        self.bytes.extend_from_slice(text);
        self.hashes.push(hash);
        if self.spans.len() * 4 > self.slots.len() * 3 {
            let mut slots = vec![0; (self.slots.len() * 2).max(16)];
            for (i, h) in self.hashes.iter().enumerate() {
                Pool::place(&mut slots, *h, i as u32 + 1);
            }
            self.slots = slots;
        } else {
            Pool::place(&mut self.slots, hash, index + 1);
        }
        POOLED | index
    }

    /// The glyph for `cluster`.
    pub fn intern(&mut self, cluster: &str) -> u32 {
        let text = cluster.as_bytes();
        let hash = text
            .iter()
            .fold(FNV_BASIS, |h, b| (h ^ *b as u64).wrapping_mul(FNV_PRIME));
        if !self.slots.is_empty() {
            let mask = self.slots.len() - 1;
            let mut i = hash as usize & mask;
            while let Some(index) = self.slots[i].checked_sub(1) {
                if self.hashes[index as usize] == hash && self.text(index) == text {
                    return POOLED | index;
                }
                i = (i + 1) & mask;
            }
        }
        self.insert(hash, text)
    }

    /// Copies one entry of `old`.
    pub fn adopt(&mut self, old: &Pool, index: usize) -> u32 {
        self.insert(old.hashes[index], old.text(index as u32))
    }
}
