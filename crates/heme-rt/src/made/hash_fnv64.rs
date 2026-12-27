//! Translated from `std.hash.Fnv64`.
use crate::hash::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hash_fast.blood
impl Fnv64 {
    /// The digest of everything written: this hasher and `std.hash.fnv1a` agree.
    #[inline]
    pub fn finish(self) -> u64 {
        rt::hash::Hasher::finish(&self)
    }
}

// std/hash_fast.blood
impl Fnv64 {
    #[inline]
    pub fn new() -> Fnv64 {
        Fnv64 {
            h: rt::hash::FNV_BASIS,
        }
    }
}

// std/hash_fast.blood
impl Fnv64 {
    /// Adds `bytes` to the hash in progress.
    #[inline]
    pub fn update(&mut self, bytes: &[u8]) {
        rt::hash::Hasher::update(self, bytes);
    }
}
