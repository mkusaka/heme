//! Translated from `std.rand`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rand.blood
/// A stream that starts from `seed`; nearby seeds give unrelated streams.
#[inline]
pub fn seeded(seed: u64) -> Rng {
    Rng { state: seed }
}

// std/rand.blood
/// The first `n` bytes of the SplitMix64 stream from `seed`, eight bytes a word, high byte first.
pub fn stream_bytes(seed: u64, n: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(n as usize);
    if n == 0 {
        return out;
    }
    let mut block: [u8; 256] = [0u8; 256];
    let mut r: Rng = rt::rand::seeded(seed);
    let blocks: u64 = n / 256;
    for _k in 0..blocks {
        for j in 0u64..32 {
            store_u64_le(&mut block, j * 8, r.next().swap_bytes());
        }
        out.extend_from_slice(&block);
    }
    let rem: u64 = n % 256;
    let words: u64 = rem / 8;
    for k in 0..words {
        store_u64_le(&mut block, k * 8, r.next().swap_bytes());
    }
    let tail: u64 = rem % 8;
    if tail > 0 {
        let w: u64 = r.next();
        for j in 0..tail {
            block[(words * 8 + j) as usize] = (w >> (56 - 8 * j)) as u8;
        }
    }
    if rem > 0 {
        out.extend_from_slice(&block[..rem as usize]);
    }
    out
}

// std/rand.blood
/// SplitMix64 finalizer (Stafford Mix13): turns a 64-bit state word into a well-mixed output.
#[inline]
pub fn splitmix_mix(z: u64) -> u64 {
    let z1: u64 = (z ^ (z >> 30)).wrapping_mul(13787848793156543929);
    let z2: u64 = (z1 ^ (z1 >> 27)).wrapping_mul(10723151780598845931);
    z2 ^ (z2 >> 31)
}

// std/rand.blood
/// SplitMix64 Weyl increment (`2^64 / phi`, rounded odd): stated once here and shared with
/// `std.rand.splitmix_word`.
pub const SPLITMIX_GAMMA: u64 = 11400714819323198485;
