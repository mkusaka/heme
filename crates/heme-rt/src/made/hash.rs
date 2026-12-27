//! Translated from `std.hash`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hash.blood
/// Bytes in one BLAKE3 chunk (1,024), the unit for [[std.hash.blake3_chunk_cv]] and
/// [[std.hash.blake3_subtree_cv]].
pub const BLAKE3_CHUNK_LEN: u64 = 1_024;

// std/hash_fast.blood
/// 32-bit FNV-1a offset basis (`0x811c_9dc5`).
pub const FNV32_BASIS: u32 = 2166136261;

// std/hash_fast.blood
/// 32-bit FNV-1a prime (`0x0100_0193`).
pub const FNV32_PRIME: u32 = 16777619;

// std/num.blood
pub const FNV_BASIS: u64 = 14695981039346656037;

// std/num.blood
pub const FNV_PRIME: u64 = 1099511628211;

// std/hash_fast.blood
/// The CRC-32 of gzip, PNG and zip (polynomial 0xEDB88320, reflected): `crc32` of the ASCII bytes
/// `123456789` is `0xcbf43926`.
#[inline]
pub fn crc32(d: &[u8]) -> u32 {
    rt::hash::crc32_from(0, d)
}

// std/hash_fast.blood
/// Continues a CRC-32: `crc32_from(crc32(a), b)` is the `crc32` of `a` followed by `b`.
/// Native builds take `@intrinsic("crc32_ieee_update")`: 128-bit carry-less folding with an
/// overlapping final 16-byte fold for 1..15 byte tails and Barrett reduction from 32 bytes up
/// (`pclmulqdq` behind a cached CPUID probe on x86-64, `pmull` on AArch64, direct on Apple silicon
/// and probed once on Linux and Windows). Inputs shorter than 32 bytes take [[crc32_short_from]]
/// (slicing-by-8 over `CRC32_T[0..8]`), staying below the intrinsic call and reduction crossover.
/// Wasm keeps [[std.hash.crc32_tables_from]].
#[inline]
pub fn crc32_from(crc: u32, d: &[u8]) -> u32 {
    if d.len() < 32 {
        rt::crc32_short_from(crc, d)
    } else {
        rt::crc32_ieee_update(crc, d)
    }
}

// std/hash_fast.blood
#[inline]
pub fn fnv1a(d: &[u8]) -> u64 {
    rt::hash::fnv1a_from(rt::hash::FNV_BASIS, d)
}

// std/hash_fast.blood
/// FNV-1a, 32 bits, over the bytes of `d`: starts from [[std.hash.FNV32_BASIS]] and mixes each
/// byte with [[std.hash.FNV32_PRIME]].
#[inline]
pub fn fnv1a32(d: &[u8]) -> u32 {
    rt::hash::fnv1a32_from(rt::hash::FNV32_BASIS, d)
}

// std/hash_fast.blood
/// Continues a 32-bit FNV-1a hash: `fnv1a32_from(fnv1a32(a), b)` is `fnv1a32` of `a` followed
/// by `b`, so a key made of several parts hashes without being joined first.
pub fn fnv1a32_from(start: u32, d: &[u8]) -> u32 {
    let mut h: u32 = start;
    for i in 0..d.len() as u64 {
        h = (h ^ d[i as usize] as u32).wrapping_mul(rt::hash::FNV32_PRIME);
    }
    h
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
/// The fast 64-bit hash of `bytes` under `seed`, direct one-shot path bit-identical to `WyHash`.
#[inline]
pub fn wyhash(bytes: &[u8], seed: u64) -> u64 {
    let len: u64 = bytes.len() as u64;
    let mut acc: u64 = seed ^ rt::hash::wymix(seed ^ rt::WYP0, rt::WYP1);
    let mut at: u64 = 0;
    let full_end: u64 = len & 0xffff_ffff_ffff_fff8;
    while at < full_end {
        acc = rt::hash::wymix(load_u64_le(bytes, at) ^ rt::WYP1, acc);
        at = at.wrapping_add(8);
    }
    let bound: u64 = acc ^ len.wrapping_mul(rt::WYP3);
    let rem: u64 = len.wrapping_sub(at);
    let tail: u64 = if rem > 0 {
        rt::hash::wymix(rt::wyhash_load_tail_le(bytes, at, len) ^ rt::WYP2, bound)
    } else {
        bound
    };
    rt::hash::wymix(tail ^ rt::WYP0, rt::WYP1)
}

// std/hash_fast.blood
/// `wymix(a, b)`: the low and high halves of the 64×64 product, xored. One multiply spreads both
/// operands over every output bit, and it is what each of wyhash's steps is made of.
///
/// Note that `wymix(0, 0) == 0` (and `wymix(a, 0) == 0` for any `a`), so callers mixing potentially
/// zero inputs should XOR in a non-zero salt first.
#[inline]
pub fn wymix(a: u64, b: u64) -> u64 {
    let w: rt::u64_::Wide = rt::u64_::mul_wide(a, b);
    w.lo ^ w.hi
}

// std/hash.blood
/// One-shot 64-bit xxHash (`XXH64`) over `data` with `seed`.
pub fn xxh64(data: &[u8], seed: u64) -> u64 {
    let n: u64 = data.len() as u64;
    if n >= 32 {
        return rt::hash::xxh64_long(data, seed);
    }
    rt::hash::xxh64_finish_tail(data, 0, n, n, seed.wrapping_add(rt::hash::XXH64_P5))
}

// std/hash.blood
pub const XXH64_P5: u64 = 2870177450012600261;

// std/hash.blood
/// Finalizes a `0..=31`-byte trailing slice `tail[at_in..end]` and total length into merged state `h_in`.
/// All callers (`xxh64`, `xxh64_long`, `Xxh64.finish`) maintain `end - at_in < 32`, keeping the
/// argument count at 5 so LLVM does not spill stripe accumulators into `vpmuludq` emulation.
#[inline(always)]
pub(crate) fn xxh64_finish_tail(tail: &[u8], at_in: u64, end: u64, total: u64, h_in: u64) -> u64 {
    assert!(at_in <= end && end <= tail.len() as u64 && end.wrapping_sub(at_in) < 32);
    let mut h: u64 = h_in.wrapping_add(total);
    let mut at: u64 = at_in;
    if at < end {
        if end.wrapping_sub(at) >= 16 {
            h = rt::hash::xxh64_tail_u64(h, load_u64_le(tail, at));
            h = rt::hash::xxh64_tail_u64(h, load_u64_le(tail, at.wrapping_add(8)));
            at = at.wrapping_add(16);
        }
        if end.wrapping_sub(at) >= 8 {
            h = rt::hash::xxh64_tail_u64(h, load_u64_le(tail, at));
            at = at.wrapping_add(8);
        }
        if end.wrapping_sub(at) >= 4 {
            h = (h ^ (load_u32_le(tail, at) as u64).wrapping_mul(rt::hash::XXH64_P1))
                .rotate_left(23 as u32)
                .wrapping_mul(rt::hash::XXH64_P2)
                .wrapping_add(rt::hash::XXH64_P3);
            at = at.wrapping_add(4);
        }
        if at < end {
            h = rt::hash::xxh64_tail_u8(h, tail[at as usize]);
            at = at.wrapping_add(1);
        }
        if at < end {
            h = rt::hash::xxh64_tail_u8(h, tail[at as usize]);
            at = at.wrapping_add(1);
        }
        if at < end {
            h = rt::hash::xxh64_tail_u8(h, tail[at as usize]);
        }
    }
    rt::hash::xxh64_avalanche(h)
}

// std/hash.blood
#[inline(always)]
pub(crate) fn xxh64_merge(a: u64, b: u64, c: u64, d: u64) -> u64 {
    let mut s: u64 = a
        .rotate_left(1 as u32)
        .wrapping_add(b.rotate_left(7 as u32))
        .wrapping_add(c.rotate_left(12 as u32))
        .wrapping_add(d.rotate_left(18 as u32));
    s = (s ^ rt::hash::xxh64_round(0, a))
        .wrapping_mul(rt::hash::XXH64_P1)
        .wrapping_add(rt::hash::XXH64_P4);
    s = (s ^ rt::hash::xxh64_round(0, b))
        .wrapping_mul(rt::hash::XXH64_P1)
        .wrapping_add(rt::hash::XXH64_P4);
    s = (s ^ rt::hash::xxh64_round(0, c))
        .wrapping_mul(rt::hash::XXH64_P1)
        .wrapping_add(rt::hash::XXH64_P4);
    (s ^ rt::hash::xxh64_round(0, d))
        .wrapping_mul(rt::hash::XXH64_P1)
        .wrapping_add(rt::hash::XXH64_P4)
}

// std/hash.blood
// --- XXH64 (RFC 8878 §3.1.1 / Yann Collet xxHash64) ---
pub const XXH64_P1: u64 = 11400714785074694791;

// std/hash.blood
pub const XXH64_P2: u64 = 14029467366897019727;

// std/hash.blood
/// Loop-free overlapping copy of `count <= 64` bytes using 128-bit `xmm`/scalar transfers.
/// Wrapping arithmetic is non-wrapping here: `requires` bounds every offset and subtraction.
#[inline(always)]
pub(crate) fn copy_short_bytes(dst: &mut [u8], dst_off: u64, src: &[u8], src_off: u64, count: u64) {
    assert!(
        count <= rt::hash::BLOCK_LEN
            && src_off <= src.len() as u64
            && count <= (src.len() as u64).wrapping_sub(src_off)
            && dst_off <= dst.len() as u64
            && count <= (dst.len() as u64).wrapping_sub(dst_off)
    );
    if count >= 32 {
        U8x16::load(src, src_off as usize).store(dst, dst_off as usize);
        U8x16::load(src, src_off.wrapping_add(16) as usize)
            .store(dst, dst_off.wrapping_add(16) as usize);
        U8x16::load(src, src_off.wrapping_add(count).wrapping_sub(32) as usize)
            .store(dst, dst_off.wrapping_add(count).wrapping_sub(32) as usize);
        U8x16::load(src, src_off.wrapping_add(count).wrapping_sub(16) as usize)
            .store(dst, dst_off.wrapping_add(count).wrapping_sub(16) as usize);
    } else if count >= 16 {
        U8x16::load(src, src_off as usize).store(dst, dst_off as usize);
        U8x16::load(src, src_off.wrapping_add(count).wrapping_sub(16) as usize)
            .store(dst, dst_off.wrapping_add(count).wrapping_sub(16) as usize);
    } else if count >= 8 {
        store_u64_le(dst, dst_off, load_u64_le(src, src_off));
        store_u64_le(
            dst,
            dst_off.wrapping_add(count).wrapping_sub(8),
            load_u64_le(src, src_off.wrapping_add(count).wrapping_sub(8)),
        );
    } else if count >= 4 {
        store_u32_le(dst, dst_off, load_u32_le(src, src_off));
        store_u32_le(
            dst,
            dst_off.wrapping_add(count).wrapping_sub(4),
            load_u32_le(src, src_off.wrapping_add(count).wrapping_sub(4)),
        );
    } else if count > 0 {
        dst[dst_off as usize] = src[src_off as usize];
        dst[dst_off.wrapping_add((count >> 1u64)) as usize] =
            src[src_off.wrapping_add((count >> 1u64)) as usize];
        dst[dst_off.wrapping_add(count).wrapping_sub(1) as usize] =
            src[src_off.wrapping_add(count).wrapping_sub(1) as usize];
    }
}

// std/hash.blood
#[inline]
pub(crate) fn xxh64_round(acc: u64, value: u64) -> u64 {
    acc.wrapping_add(value.wrapping_mul(rt::hash::XXH64_P2))
        .rotate_left(31 as u32)
        .wrapping_mul(rt::hash::XXH64_P1)
}

// std/hash.blood
/// Consumes full 32-byte XXH64 stripes and returns bytes processed.
/// Kept as a single 32-byte loop (avoiding a manual 256-byte unroll, which causes LLVM's SLP
/// vectorizer on AVX2 to emulate 64-bit multiply with `vpmuludq` and 64-bit rotate with
/// shifts instead of scalar `imul`/`rorx`).
#[inline]
pub(crate) fn xxh64_stripes(
    data: &[u8],
    a: &mut u64,
    b: &mut u64,
    c: &mut u64,
    d: &mut u64,
) -> u64 {
    let n: u64 = data.len() as u64;
    let mut at: u64 = 0;
    if n >= 32 {
        let end32: u64 = n.wrapping_sub(32);
        while at <= end32 {
            *a = rt::hash::xxh64_round(*a, load_u64_le(data, at));
            *b = rt::hash::xxh64_round(*b, load_u64_le(data, at.wrapping_add(8)));
            *c = rt::hash::xxh64_round(*c, load_u64_le(data, at.wrapping_add(16)));
            *d = rt::hash::xxh64_round(*d, load_u64_le(data, at.wrapping_add(24)));
            at = at.wrapping_add(32);
        }
    }
    at
}

// std/hash.blood
/// Kept out of line so one-shot [[std.hash.xxh64]] on `< 32`-byte inputs stays a zero-frame leaf
/// and tail-calls directly here for `>= 32` bytes.
#[inline(never)]
pub(crate) fn xxh64_long(data: &[u8], seed: u64) -> u64 {
    assert!(data.len() >= 32);
    let mut a: u64 = seed
        .wrapping_add(rt::hash::XXH64_P1)
        .wrapping_add(rt::hash::XXH64_P2);
    let mut b: u64 = seed.wrapping_add(rt::hash::XXH64_P2);
    let mut c: u64 = seed;
    let mut d: u64 = seed.wrapping_sub(rt::hash::XXH64_P1);
    let used: u64 = rt::hash::xxh64_stripes(data, &mut a, &mut b, &mut c, &mut d);
    rt::hash::xxh64_finish_tail(
        data,
        used,
        data.len() as u64,
        data.len() as u64,
        rt::hash::xxh64_merge(a, b, c, d),
    )
}

// std/hash.blood
pub const XXH64_P3: u64 = 1609587929392839161;

// std/hash.blood
#[inline(always)]
pub(crate) fn xxh64_avalanche(h_in: u64) -> u64 {
    let mut h: u64 = (h_in ^ (h_in >> 33)).wrapping_mul(rt::hash::XXH64_P2);
    h = (h ^ (h >> 29)).wrapping_mul(rt::hash::XXH64_P3);
    h ^ (h >> 32)
}

// std/hash.blood
#[inline(always)]
pub(crate) fn xxh64_tail_u64(h: u64, v: u64) -> u64 {
    (h ^ rt::hash::xxh64_round(0, v))
        .rotate_left(27 as u32)
        .wrapping_mul(rt::hash::XXH64_P1)
        .wrapping_add(rt::hash::XXH64_P4)
}

// std/hash.blood
#[inline(always)]
pub(crate) fn xxh64_tail_u8(h: u64, b: u8) -> u64 {
    (h ^ (b as u64).wrapping_mul(rt::hash::XXH64_P5))
        .rotate_left(11 as u32)
        .wrapping_mul(rt::hash::XXH64_P1)
}

// std/hash.blood
pub const XXH64_P4: u64 = 9650029242287828579;

// std/hash.blood
/// Bytes in a block, the unit `compress_core` mixes.
pub const BLOCK_LEN: u64 = 64;

// std/hash_fast.blood
/// A 64-bit byte-stream hash: `update` adds bytes any number of times, `finish` reads the digest of
/// everything written so far and leaves the hasher as it was. A table finishes one key at a time,
/// so what it takes is a hasher it can hand a key's parts to, and the choice between a fast one
/// (`WyHash`) and a plain one (`Fnv64`) belongs at the call site rather than in the table.
pub trait Hasher {
    fn update(&mut self, bytes: &[u8]);
    fn finish(&self) -> u64;
}

// std/hash_fast.blood
impl Hasher for Fnv64 {
    #[inline]
    fn update(&mut self, bytes: &[u8]) {
        self.h = rt::hash::fnv1a_from(self.h, bytes);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.h
    }
}

// std/hash_fast.blood
impl Hasher for WyHash {
    fn update(&mut self, bytes: &[u8]) {
        let mut at: u64 = 0;
        let len: u64 = bytes.len() as u64;
        self.len = self.len.wrapping_add(len);
        if self.n > 0 {
            let want: u64 = 8 - self.n;
            let take: u64 = if len < want { len } else { want };
            for i in 0..take {
                self.word = self.word | ((bytes[i as usize] as u64) << (8 * (self.n + i)));
            }
            self.n = self.n + take;
            at = take;
            if self.n == 8 {
                self.acc = rt::hash::wymix(self.word ^ rt::WYP1, self.acc);
                self.word = 0;
                self.n = 0;
            }
        }
        loop {
            if len - at < 8 {
                break;
            }
            self.acc = rt::hash::wymix(load_u64_le(bytes, at) ^ rt::WYP1, self.acc);
            at = at + 8;
            continue;
        }
        for i in 0..len - at {
            self.word = self.word | ((bytes[(at + i) as usize] as u64) << (8 * (self.n + i)));
        }
        self.n = self.n + (len - at);
    }
    #[inline]
    fn finish(&self) -> u64 {
        let bound: u64 = self.acc ^ self.len.wrapping_mul(rt::WYP3);
        let tail: u64 = if self.n > 0 {
            rt::hash::wymix(self.word ^ rt::WYP2, bound)
        } else {
            bound
        };
        rt::hash::wymix(tail ^ rt::WYP0, rt::WYP1)
    }
}
