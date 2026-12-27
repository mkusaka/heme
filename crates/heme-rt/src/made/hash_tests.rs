//! Translated from `std.hash_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn eq32(a: [u8; 32], b: [u8; 32]) -> bool {
    for i in 0u64..32 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_pattern(n: u64) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(n as usize);
    for i in 0..n {
        rt::push_byte(&mut b, (i % 251) as u8);
    }
    b
}

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_xxh_sanity_buffer(n: u64) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(n as usize);
    let mut gen_: u64 = 2654435761;
    for _ in 0..n {
        rt::push_byte(&mut b, (gen_ >> 56) as u8);
        gen_ = gen_.wrapping_mul(11400714785074694797);
    }
    b
}

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn xxh64_stream_zero_alloc(data: &[u8], seed: u64, step: u64) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut h: Xxh64 = rt::Xxh64::new(seed);
    let mut at: u64 = 0;
    while at < data.len() as u64 {
        let take: u64 = if data.len() as u64 - at < step {
            data.len() as u64 - at
        } else {
            step
        };
        h.update(&data[at as usize..(at + take) as usize]);
        at += take;
    }
    h.finish()
}

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn xxh64_zero_alloc(data: &[u8], seed: u64) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::hash::xxh64(data, seed)
}

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn cv_to_bytes(cv: [u32; 8]) -> [u8; 32] {
    let mut out: [u8; 32] = [0u8; 32];
    for i in 0u64..8 {
        out[(i * 4) as usize] = (cv[i as usize] & 0xff) as u8;
        out[(i * 4 + 1) as usize] = ((cv[i as usize] >> 8u32) & 0xff) as u8;
        out[(i * 4 + 2) as usize] = ((cv[i as usize] >> 16u32) & 0xff) as u8;
        out[(i * 4 + 3) as usize] = ((cv[i as usize] >> 24u32) & 0xff) as u8;
    }
    out
}

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn eq_cv(a: [u32; 8], b: [u32; 8]) -> bool {
    for i in 0u64..8 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

// std/hash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn manual_tree_hash(data: &[u8]) -> [u8; 32] {
    if (data.len() as u64) <= rt::hash::BLAKE3_CHUNK_LEN {
        return rt::hash::blake3(data);
    }
    let mut stack: [[u32; 8]; 54] = [[0u32; 8]; 54];
    let mut depth: u64 = 0;
    let mut chunks: u64 = 0;
    let mut at: u64 = 0;
    while data.len() as u64 - at > rt::hash::BLAKE3_CHUNK_LEN {
        let mut cv: [u32; 8] = rt::hash::blake3_chunk_cv(
            &data[at as usize..(at + rt::hash::BLAKE3_CHUNK_LEN) as usize],
            chunks,
        );
        chunks += 1;
        for _ in 0u64..chunks.trailing_zeros() as u64 {
            depth -= 1;
            cv = rt::hash::blake3_parent_cv(stack[depth as usize], cv);
        }
        stack[depth as usize] = cv;
        depth += 1;
        at += rt::hash::BLAKE3_CHUNK_LEN;
    }
    let mut right: [u32; 8] = rt::hash::blake3_chunk_cv(&data[at as usize..data.len()], chunks);
    while depth > 1 {
        depth -= 1;
        right = rt::hash::blake3_parent_cv(stack[depth as usize], right);
    }
    rt::hash::blake3_parent_root(stack[0], right)
}
