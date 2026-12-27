//! Translated from `std.hash`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
pub const FNV_BASIS: u64 = 14695981039346656037;

// std/num.blood
pub const FNV_PRIME: u64 = 1099511628211;

// std/hash_fast.blood
#[inline]
pub fn fnv1a(d: &[u8]) -> u64 {
    rt::hash::fnv1a_from(rt::hash::FNV_BASIS, d)
}

// std/hash_fast.blood
/// Continues an FNV-1a hash: `fnv1a_from(fnv1a(a), b)` is `fnv1a` of `a` followed by `b`, so a key
/// made of several parts hashes without being joined first.
pub fn fnv1a_from(start: u64, d: &[u8]) -> u64 {
    let mut h: u64 = start;
    for i in 0..d.len() as u64 {
        h = (h ^ d[i as usize] as u64).wrapping_mul(rt::hash::FNV_PRIME);
    }
    h
}

// std/hash_fast.blood
/// Scrambles a word so every input bit reaches every output bit (MurmurHash3's finisher): hashes
/// an integer key, or finishes a weaker hash before its low bits index a table. `mix64(0)` is 0.
#[inline]
pub fn mix64(x: u64) -> u64 {
    let a: u64 = (x ^ (x >> 33)).wrapping_mul(18397679294719823053);
    let b: u64 = (a ^ (a >> 33)).wrapping_mul(14181476777654086739);
    b ^ (b >> 33)
}

// std/hash_fast.blood
/// A 64-bit byte-stream hash: `update` adds bytes any number of times, `finish` reads the digest of
/// everything written so far and leaves the hasher as it was. A table finishes one key at a time,
/// so what it takes is a hasher it can hand a key's parts to, and the choice between a fast one
/// (`WyHash`) and a plain one (`Fnv64`) belongs at the call site rather than in the table.
pub trait Hasher {
    fn update(&mut self, bytes: &[u8]);
    fn finish(&self) -> u64;
}
