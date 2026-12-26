//! Next suffix for each distinct heading slug, laid out as Blood's `std.Map` is: entries in the
//! order of insertion, and a table of 32-bit positions beside them. Only the table is rebuilt
//! when it grows, and each list grows on its own, so there are never two copies of everything.
use hashbrown::HashTable;
use std::hash::{BuildHasher, RandomState};

struct Entry {
    /// End of the slug in `text`. It starts where the one before it ends.
    end: usize,
    next: u64,
}

#[derive(Default)]
pub struct Slugs {
    table: HashTable<u32>,
    text: Vec<u8>,
    entries: Vec<Entry>,
    /// Low half of each entry's hash, so that a rebuild reads no slug again.
    hashes: Vec<u32>,
    hasher: RandomState,
}

/// The table takes positions from the low bits and tags from the high ones.
fn spread(hash: u32) -> u64 {
    u64::from(hash) << 32 | u64::from(hash)
}

impl Slugs {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.table.capacity()
    }

    pub fn clear(&mut self) {
        self.table.clear();
        self.text.clear();
        self.entries.clear();
        self.hashes.clear();
    }

    fn hash(&self, slug: &[u8]) -> u32 {
        self.hasher.hash_one(slug) as u32
    }

    fn slug(&self, i: usize) -> &[u8] {
        let start = i.checked_sub(1).map_or(0, |p| self.entries[p].end);
        &self.text[start..self.entries[i].end]
    }

    /// Position of a known slug.
    pub fn find(&self, slug: &[u8]) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        let hash = self.hash(slug);
        let same = |i: &u32| {
            let i = *i as usize;
            self.hashes[i] == hash && self.slug(i) == slug
        };
        self.table.find(spread(hash), same).map(|i| *i as usize)
    }

    pub fn next(&self, i: usize) -> u64 {
        self.entries[i].next
    }

    pub fn set_next(&mut self, i: usize, next: u64) {
        self.entries[i].next = next;
    }

    /// Adds a slug that is not known yet.
    pub fn insert(&mut self, slug: &[u8], next: u64) {
        let hash = self.hash(slug);
        let i = u32::try_from(self.entries.len()).expect("fewer than 2^32 distinct headings");
        self.text.extend_from_slice(slug);
        self.entries.push(Entry {
            end: self.text.len(),
            next,
        });
        self.hashes.push(hash);
        let hashes = &self.hashes;
        self.table
            .insert_unique(spread(hash), i, |i| spread(hashes[*i as usize]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_every_slug_through_growth_and_reuse() {
        let mut slugs = Slugs::default();
        let next = |slugs: &Slugs, s: &str| slugs.find(s.as_bytes()).map(|i| slugs.next(i));
        for round in 0..2 {
            assert!(slugs.is_empty());
            assert_eq!(next(&slugs, "s-1"), None);
            for i in 0..5_000u64 {
                slugs.insert(format!("s-{i}").as_bytes(), i + round);
            }
            let seven = slugs.find(b"s-7").unwrap();
            slugs.set_next(seven, 1_000_000);
            for i in 0..5_000u64 {
                let want = if i == 7 { 1_000_000 } else { i + round };
                assert_eq!(next(&slugs, &format!("s-{i}")), Some(want));
            }
            assert_eq!(next(&slugs, "s-5000"), None);
            assert_eq!(next(&slugs, "s-"), None);
            slugs.clear();
        }
    }
}
