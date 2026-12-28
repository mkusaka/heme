//! Translated from `std.rand`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rand.blood
/// A number in `0..n`, each equally likely: the top `2^64 mod n` words (above
/// `std.u64.MAX - (2^64 mod n)`) are thrown away so the remainder has no bias and all-zero draws
/// succeed on the first try. Try `k` reads word `k` of one `8k`-byte request, so a layer that
/// answers every call from the start of one stream (a test layer) still moves on instead of
/// looping. Fails with `std.os.Errno { code: std.os.EIO }` after 128 consecutive rejected words
/// or when `std.sys.Random.bytes` does not return `8 * k` bytes.
pub fn below(n: u64) -> Result<u64, Errno> {
    let limit = u64::MAX - rt::rejection_skip(n);
    Ok({
        let mut k: u64 = 1;
        loop {
            let need: u64 = 8 * k;
            let mut raw: Vec<u8> = rt::sys::random::bytes(need)?;
            if raw.len() as u64 != need {
                rt::crypto_volatile_zero_vec_u8(&mut raw);
                return Err(Errno { code: libc::EIO });
            }
            let x: u64 = load_u64_be(&raw, need - 8);
            rt::crypto_volatile_zero_vec_u8(&mut raw);
            if x <= limit {
                break x % n;
            } else if k >= rt::RAND_BELOW_MAX_TRIES {
                return Err(Errno { code: libc::EIO });
            } else {
                {
                    k = k + 1;
                    continue;
                };
            }
        }
    })
}

// std/rand.blood
/// A stream that starts from `seed`; nearby seeds give unrelated streams.
#[inline]
pub fn seeded(seed: u64) -> Rng {
    Rng { state: seed }
}

// std/rand.blood
/// Word `k` of the SplitMix64 stream from `seed`, the `k + 1`th `std.rand.Rng.next`, computed
/// directly through `std.rand.splitmix_mix`: SplitMix's state after `k + 1` steps is
/// `seed + (k + 1) * SPLITMIX_GAMMA`.
#[inline]
pub fn splitmix_word(seed: u64, k: u64) -> u64 {
    rt::rand::splitmix_mix(
        seed.wrapping_add(k.wrapping_add(1).wrapping_mul(rt::rand::SPLITMIX_GAMMA)),
    )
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
/// SplitMix64 Weyl increment (`2^64 / phi`, rounded odd): stated once here and shared with
/// `std.rand.splitmix_word`.
pub const SPLITMIX_GAMMA: u64 = 11400714819323198485;

// std/rand.blood
/// Single home for the SplitMix64 finalizer (Stafford Mix13), placed in `std.rt` so runtime
/// paths share the constants without entering step-counted `std.rand`.
#[inline]
pub fn splitmix_mix(z: u64) -> u64 {
    let z1 = (z ^ (z >> 30)).wrapping_mul(13787848793156543929);
    let z2 = (z1 ^ (z1 >> 27)).wrapping_mul(10723151780598845931);
    z2 ^ (z2 >> 31)
}

/// `std.rand.Bound`.
#[inline]
#[cfg(test)]
pub const fn Bound(v: u64) -> u64 {
    assert!(v >= 1, "std.rand.Bound");
    v
}
