//! Translated from `std.hash.WyHash`.
use crate::hash::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hash_fast.blood
impl WyHash {
    /// The digest of everything written: this hasher and `std.hash.wyhash` agree.
    #[inline]
    pub fn finish(self) -> u64 {
        rt::hash::Hasher::finish(&self)
    }
}

// std/hash_fast.blood
impl WyHash {
    #[inline]
    pub fn new(seed: u64) -> WyHash {
        WyHash {
            acc: seed ^ rt::hash::wymix(seed ^ rt::WYP0, rt::WYP1),
            word: 0,
            n: 0,
            len: 0,
        }
    }
}

// std/hash_fast.blood
impl WyHash {
    /// Adds `bytes` to the hash in progress.
    #[inline]
    pub fn update(&mut self, bytes: &[u8]) {
        rt::hash::Hasher::update(self, bytes);
    }
}
