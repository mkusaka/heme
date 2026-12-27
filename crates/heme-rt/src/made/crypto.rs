//! Translated from `std.crypto`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/ed25519.blood
/// Constant-time 32-byte equality (no early exit).
#[inline]
pub fn ed_key_equal(a: [u8; 32], b: [u8; 32]) -> bool {
    rt::crypto::ct_eq(&a, &b)
}

// std/crypto/sha1.blood
/// SHA-1 of `data` as its 20 big-endian digest bytes.
pub fn sha1(data: &[u8]) -> [u8; 20] {
    assert!((data.len() as u64) < (1u64 << 61));
    let mut out: [u8; 20] = [0u8; 20];
    rt::crypto::sha1_into(data, &mut out);
    out
}

// std/crypto/sha256.blood
/// Computes SHA-256(`data`) in one call, wiping temporary stack state.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut out: [u8; 32] = [0u8; 32];
    rt::crypto::sha256_into(data, &mut out);
    out
}

// std/crypto/sha256.blood
/// Compresses every complete 64-byte block of `blocks` into the 8-word SHA-256 chaining state
/// `state`, ignoring any trailing bytes shorter than one block (`blocks.len >> 6` blocks).
///
/// Dispatches at runtime to x86-64 SHA-NI (`+sha,+ssse3,+sse4.1`, via a one-time atomic CPUID
/// latch) or ARMv8 `FEAT_SHA256` (always on macOS arm64; `AT_HWCAP` latch on Linux arm64),
/// falling back to a scalar FIPS 180-4 compressor when hardware SHA-256 is absent. In the BIR
/// VM (`const`-eval), executes the built-in pure-Blood FIPS 180-4 implementation.
///
/// Wrapped behind a plain `@inline` function so callers can pass `mut arr` for `arr: [u32; 8]`
/// directly via array-to-slice coercion. Stays `priv` to `namespace std.crypto;` for `sha256`,
/// `hmac`, `hkdf`, and tests.
#[inline]
pub(crate) fn sha256_blocks(state: &mut [u32], blocks: &[u8]) {
    assert!(state.len() >= 8);
    rt::sha256::blocks(state, blocks);
}

// std/crypto/sha256.blood
/// Computes SHA-256(`data`) directly into `out` in one call, wiping temporary stack state.
pub fn sha256_into(data: &[u8], out: &mut [u8]) {
    assert!(out.len() == 32);
    let n: u64 = data.len() as u64;
    rt::crypto::sha256_len_ok(n);
    let mut st: [u32; 8] = rt::crypto::SHA256_IV;
    let full: u64 = n & !63;
    if full > 0 {
        rt::crypto::sha256_blocks(&mut st, &data[..full as usize]);
    }
    let rem: u64 = n.wrapping_sub(full);
    let mut blk: [u8; 64] = [0u8; 64];
    rt::crypto::sha512_copy_lt128(&mut blk, 0, &data[full as usize..n as usize]);
    blk[rem as usize] = 0x80;
    if rem >= 56 {
        rt::crypto::sha256_blocks(&mut st, &blk);
        for i in 0u64..7 {
            store_u64_le(&mut blk, i.wrapping_mul(8), 0);
        }
    }
    store_u64_le(&mut blk, 56, n.wrapping_mul(8).swap_bytes());
    rt::crypto::sha256_blocks(&mut st, &blk);
    rt::crypto::sha256_store_digest(st, out);
    rt::volatile_zero(&mut blk);
    rt::crypto::sha_wipe_u32_8(&mut st);
}

// std/crypto/siphash.blood
/// Compute the 64-bit SipHash-1-3 digest of `data` under the 128-bit key `(k0, k1)`.
/// Specialized directly (rather than routed through a shared helper) so rounds stay straight-line
/// and `sip_round` stays within the depth-3 cross-shard `@inline(always)` mirror limit.
#[inline(always)]
pub fn siphash13(k0: u64, k1: u64, data: &[u8]) -> u64 {
    let mut v0: u64 = rt::crypto::SIP_IV0 ^ k0;
    let mut v1: u64 = rt::crypto::SIP_IV1 ^ k1;
    let mut v2: u64 = rt::crypto::SIP_IV2 ^ k0;
    let mut v3: u64 = rt::crypto::SIP_IV3 ^ k1;
    let n: u64 = data.len() as u64;
    if n < 8 {
        rt::crypto::sip_finish_13(
            &mut v0,
            &mut v1,
            &mut v2,
            &mut v3,
            rt::crypto::sip_tail_lt8(data, n),
        )
    } else {
        let blocks: u64 = n >> 3;
        for i in 0..blocks {
            rt::crypto::sip_absorb_1(
                &mut v0,
                &mut v1,
                &mut v2,
                &mut v3,
                load_u64_le(data, i << 3),
            );
        }
        rt::crypto::sip_finish_13(
            &mut v0,
            &mut v1,
            &mut v2,
            &mut v3,
            rt::crypto::sip_tail_ge8(data, n),
        )
    }
}

// std/crypto/siphash.blood
/// Overwrites `SipKey` (`k0`, `k1`) directly in place and passes its address through an opaque
/// `black_box` (`asm sideeffect "" "=r,0,~{memory}"`) barrier so LLVM `-O2`/`-O3` DSE cannot
/// eliminate either zero store before `lifetime.end` or `free`, without byte-offset arithmetic
/// on BIR-VM `CellId`s. Its home here is what lets it touch the key's `priv` fields.
#[inline]
#[cfg(test)]
pub(crate) fn sipkey_volatile_zero(k: &mut SipKey) {
    k.k0 = 0;
    k.k1 = 0;
    let _ = std::hint::black_box::<u64>(std::ptr::from_ref(&*k).addr() as u64);
}

// std/crypto/sha1.blood
pub const SHA1_IV: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];

// std/crypto/sha1.blood
pub(crate) fn sha1_update_blocks(h: &mut Sha1, data: &[u8]) {
    let n: u64 = data.len() as u64;
    let next_total: u64 = h.total + n;
    rt::crypto::sha256_len_ok(next_total);
    let mut at: u64 = 0;
    if h.fill > 0 {
        let room: u64 = 64 - h.fill;
        {
            let dst_at = h.fill;
            rt::crypto::sha512_copy_lt128(&mut h.block, dst_at, &data[..room as usize])
        };
        rt::crypto::sha1_block_one_roll(&mut h.state, &h.block);
        h.fill = 0;
        at = room;
    }
    let full: u64 = (n - at) & !63;
    if full > 0 {
        let end: u64 = at + full;
        rt::crypto::sha1_feed_full(&mut h.state, &data[at as usize..end as usize]);
        at = end;
    }
    if at < n {
        let tail: u64 = n - at;
        rt::crypto::sha512_copy_lt128(&mut h.block, 0, &data[at as usize..n as usize]);
        h.fill = tail;
    }
    h.total = next_total;
}

// std/crypto/sha256.blood
/// Traps when a SHA-256 message reaches 2^61 bytes (the 64-bit bit-length cap, §5.1.2).
#[inline]
pub(crate) fn sha256_len_ok(bytes: u64) {
    assert!(bytes < (1u64 << 61));
}

// std/crypto/sha512.blood
/// Loop-free overlapping copy for `src.len <= 128` into `dst[dst_at..dst_at + src.len]`,
/// preventing `memcpy@plt` synthesis under ThinLTO.
#[inline(always)]
pub(crate) fn sha512_copy_lt128(dst: &mut [u8], dst_at: u64, src: &[u8]) {
    assert!(
        src.len() <= 128
            && dst_at <= dst.len() as u64
            && (src.len() as u64) <= (dst.len() as u64).wrapping_sub(dst_at)
    );
    let n: u64 = src.len() as u64;
    if n >= 64 {
        U8x32::load(src, 0).store(dst, dst_at as usize);
        U8x32::load(src, 32).store(dst, dst_at.wrapping_add(32) as usize);
        U8x32::load(src, n.wrapping_sub(64) as usize)
            .store(dst, dst_at.wrapping_add(n).wrapping_sub(64) as usize);
        U8x32::load(src, n.wrapping_sub(32) as usize)
            .store(dst, dst_at.wrapping_add(n).wrapping_sub(32) as usize);
    } else if n >= 32 {
        U8x32::load(src, 0).store(dst, dst_at as usize);
        U8x32::load(src, n.wrapping_sub(32) as usize)
            .store(dst, dst_at.wrapping_add(n).wrapping_sub(32) as usize);
    } else if n >= 16 {
        U8x16::load(src, 0).store(dst, dst_at as usize);
        U8x16::load(src, n.wrapping_sub(16) as usize)
            .store(dst, dst_at.wrapping_add(n).wrapping_sub(16) as usize);
    } else if n >= 8 {
        store_u64_le(dst, dst_at, load_u64_le(src, 0));
        store_u64_le(
            dst,
            dst_at.wrapping_add(n).wrapping_sub(8),
            load_u64_le(src, n.wrapping_sub(8)),
        );
    } else if n >= 4 {
        store_u32_le(dst, dst_at, load_u32_le(src, 0));
        store_u32_le(
            dst,
            dst_at.wrapping_add(n).wrapping_sub(4),
            load_u32_le(src, n.wrapping_sub(4)),
        );
    } else if n > 0 {
        dst[dst_at as usize] = src[0];
        dst[dst_at.wrapping_add((n >> 1)) as usize] = src[(n >> 1) as usize];
        dst[dst_at.wrapping_add(n).wrapping_sub(1) as usize] = src[n.wrapping_sub(1) as usize];
    }
}

// std/crypto/sha256.blood
/// Writes the 8 big-endian SHA-256 state words into `out[0..32]`.
#[inline(always)]
pub(crate) fn sha256_store_digest(st: [u32; 8], out: &mut [u8]) {
    assert!(out.len() >= 32);
    for i in 0u64..8 {
        store_u32_le(out, i * 4, st[i as usize].swap_bytes());
    }
}

// std/crypto/sha256.blood
/// SHA-256 initial hash value (FIPS 180-4 §5.3.3): fractional parts of `sqrt(p_1..p_8)`.
pub const SHA256_IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

// std/crypto/sha256.blood
pub(crate) fn sha256_update_blocks(h: &mut Sha256, data: &[u8]) {
    let n: u64 = data.len() as u64;
    let next_total: u64 = h.total + n;
    rt::crypto::sha256_len_ok(next_total);
    let mut at: u64 = 0;
    if h.fill > 0 {
        let room: u64 = 64 - h.fill;
        {
            let dst_at = h.fill;
            rt::crypto::sha512_copy_lt128(&mut h.block, dst_at, &data[..room as usize])
        };
        rt::crypto::sha256_blocks(&mut h.state, &h.block);
        h.fill = 0;
        at = room;
    }
    let full: u64 = (n - at) & !63;
    if full > 0 {
        let end: u64 = at + full;
        rt::crypto::sha256_blocks(&mut h.state, &data[at as usize..end as usize]);
        at = end;
    }
    if at < n {
        let tail: u64 = n - at;
        rt::crypto::sha512_copy_lt128(&mut h.block, 0, &data[at as usize..n as usize]);
        h.fill = tail;
    }
    h.total = next_total;
}

// std/crypto/sha256.blood
/// Zeroes SHA-256's 8-word chaining state via volatile memset so LLVM cannot DSE any word.
#[inline(always)]
pub(crate) fn sha_wipe_u32_8(st: &mut [u32; 8]) {
    rt::volatile_zero(st);
}

// std/crypto/siphash.blood
#[inline]
pub(crate) fn sip_load_u64_le_16(b: [u8; 16], at: u64) -> u64 {
    b[at as usize] as u64
        | ((b[at.wrapping_add(1) as usize] as u64) << 8)
        | ((b[at.wrapping_add(2) as usize] as u64) << 16)
        | ((b[at.wrapping_add(3) as usize] as u64) << 24)
        | ((b[at.wrapping_add(4) as usize] as u64) << 32)
        | ((b[at.wrapping_add(5) as usize] as u64) << 40)
        | ((b[at.wrapping_add(6) as usize] as u64) << 48)
        | ((b[at.wrapping_add(7) as usize] as u64) << 56)
}

// std/crypto/siphash.blood
/// ASCII initialization constants: `"somepseudorandomlygeneratedbytes"`.
pub const SIP_IV0: u64 = 0x736f_6d65_7073_6575;

// std/crypto/siphash.blood
pub const SIP_IV1: u64 = 0x646f_7261_6e64_6f6d;

// std/crypto/siphash.blood
pub const SIP_IV2: u64 = 0x6c79_6765_6e65_7261;

// std/crypto/siphash.blood
pub const SIP_IV3: u64 = 0x7465_6462_7974_6573;

// std/crypto/siphash.blood
/// Compute the 64-bit SipHash-2-4 digest of `data` under the 128-bit key `(k0, k1)`.
/// Specialized directly (rather than routed through a shared helper) so rounds stay straight-line
/// and `sip_round` stays within the depth-3 cross-shard `@inline(always)` mirror limit.
#[inline(always)]
pub fn siphash24(k0: u64, k1: u64, data: &[u8]) -> u64 {
    let mut v0: u64 = rt::crypto::SIP_IV0 ^ k0;
    let mut v1: u64 = rt::crypto::SIP_IV1 ^ k1;
    let mut v2: u64 = rt::crypto::SIP_IV2 ^ k0;
    let mut v3: u64 = rt::crypto::SIP_IV3 ^ k1;
    let n: u64 = data.len() as u64;
    if n < 8 {
        rt::crypto::sip_finish_24(
            &mut v0,
            &mut v1,
            &mut v2,
            &mut v3,
            rt::crypto::sip_tail_lt8(data, n),
        )
    } else {
        let blocks: u64 = n >> 3;
        for i in 0..blocks {
            rt::crypto::sip_absorb_2(
                &mut v0,
                &mut v1,
                &mut v2,
                &mut v3,
                load_u64_le(data, i << 3),
            );
        }
        rt::crypto::sip_finish_24(
            &mut v0,
            &mut v1,
            &mut v2,
            &mut v3,
            rt::crypto::sip_tail_ge8(data, n),
        )
    }
}

// std/crypto/ct.blood
/// Whether `a` and `b` hold the same bytes, with no early exit on content or length mismatch.
///
/// Always executes `a.len` iterations without branching on byte contents or `a.len != b.len`.
/// When lengths are public (such as fixed-size MAC tags), argument order does not matter. When
/// `b.len` is secret, pass untrusted input as `a` and note three bounds of this contract:
/// - **Empty `b`:** when `a.len > 0`, one branch selects a 1-byte zero fallback slice instead of
///   `b` so `src[0]` cannot trap, exposing whether `b.len == 0` vs `b.len > 0`.
/// - **Cache-line access pattern:** for `i >= b.len`, the read index clamps branchlessly back to
///   `0`, so memory addresses snap to `b[0]` at `i == b.len`. If `b` spans multiple cache lines,
///   cache-line, TLB, or prefetcher behavior can still reveal `b.len`; callers needing strict
///   secret-length hiding should compare fixed-length keyed digests (such as HMAC) instead.
/// - **Unbounded `a`:** callers must bound untrusted `a.len` because the loop runs `a.len` times.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff: u64 = std::hint::black_box::<u64>((a.len() as u64 ^ b.len() as u64));
    let blen: u64 = b.len() as u64;
    let fallback: [u8; 1] = [0];
    let src: &[u8] = if blen == 0 { &fallback[..] } else { b };
    let blen_bb: u64 = std::hint::black_box::<u64>(blen);
    for i in 0..a.len() as u64 {
        let in_b: u64 = rt::crypto::ct_borrow_u64(i, blen_bb, i.wrapping_sub(blen_bb));
        let m: u64 = rt::crypto::ct_mask_u64(in_b);
        let idx: u64 = rt::crypto::ct_pick_u64(m, i, 0);
        let y: u64 = src[idx as usize] as u64 & m;
        diff = std::hint::black_box::<u64>((diff | (a[i as usize] as u64 ^ y)));
    }
    rt::crypto::ct_is_zero_u64(diff) == 1
}

// std/crypto/sha1.blood
/// Computes SHA-1(`data`) directly into `out` in one call, wiping temporary stack state.
pub fn sha1_into(data: &[u8], out: &mut [u8]) {
    assert!(out.len() == 20);
    let n: u64 = data.len() as u64;
    rt::crypto::sha256_len_ok(n);
    let mut h: [u32; 5] = rt::crypto::SHA1_IV;
    if n < 56 {
        let mut blk: [u8; 64] = [0u8; 64];
        rt::crypto::sha512_copy_lt128(&mut blk, 0, data);
        blk[n as usize] = 0x80;
        store_u64_le(&mut blk, 56, n.wrapping_mul(8).swap_bytes());
        rt::crypto::sha1_block_one_roll(&mut h, &blk);
        rt::volatile_zero(&mut blk);
    } else {
        rt::crypto::sha1_oneshot_long(&mut h, data);
    }
    rt::crypto::sha1_store_digest(h, out);
    rt::volatile_zero(&mut h);
}

// std/crypto/siphash.blood
/// Mix one message block `m` into the state with 1 compression round (SipHash-1-3).
#[inline(always)]
pub(crate) fn sip_absorb_1(v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64, m: u64) {
    *v3 ^= m;
    rt::crypto::sip_round(v0, v1, v2, v3);
    *v0 ^= m;
}

// std/crypto/siphash.blood
/// Mix the final length-tagged block `b` for SipHash-1-3 (1 compression, 3 finalization rounds).
#[inline(always)]
pub(crate) fn sip_finish_13(v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64, b: u64) -> u64 {
    *v3 ^= b;
    rt::crypto::sip_round(v0, v1, v2, v3);
    *v0 ^= b;
    *v2 ^= 0xff;
    rt::crypto::sip_round(v0, v1, v2, v3);
    rt::crypto::sip_round(v0, v1, v2, v3);
    rt::crypto::sip_round(v0, v1, v2, v3);
    *v0 ^ *v1 ^ *v2 ^ *v3
}

// std/crypto/siphash.blood
/// Pack the trailing `0..=7` bytes of `data` (`n == data.len >= 8`) via one overlapping `u64` load.
#[inline(always)]
pub(crate) fn sip_tail_ge8(data: &[u8], n: u64) -> u64 {
    assert!(n == data.len() as u64 && n >= 8);
    let rem: u64 = n & 7;
    let tag: u64 = (n & 0xff) << 56;
    let w: u64 = load_u64_le(data, n.wrapping_sub(8));
    let tail: u64 = if rem == 0 {
        0
    } else {
        w.wrapping_shr((8u64.wrapping_sub(rem) << 3) as u32)
    };
    tag | tail
}

// std/crypto/siphash.blood
/// Pack `0..=7` bytes of a short slice (`n == data.len < 8`) using overlapping `u32` loads for `4..=7`.
#[inline(always)]
pub(crate) fn sip_tail_lt8(data: &[u8], n: u64) -> u64 {
    assert!(n == data.len() as u64 && n < 8);
    let mut b: u64 = n << 56;
    if n >= 4 {
        b | load_u32_le(data, 0) as u64
            | (load_u32_le(data, n.wrapping_sub(4)) as u64)
                .wrapping_shl((n.wrapping_sub(4) << 3) as u32)
    } else {
        if n >= 1 {
            b |= data[0] as u64;
        }
        if n >= 2 {
            b |= (data[1] as u64) << 8;
        }
        if n == 3 {
            b |= (data[2] as u64) << 16;
        }
        b
    }
}

// std/crypto/sha1.blood
/// Compresses the first 64-byte SHA-1 block of `block` via [[sha1_compress_hw]] when available,
/// else [[sha1_block_one_soft]].
#[inline]
pub(crate) fn sha1_block_one_roll(h: &mut [u32; 5], block: &[u8]) {
    assert!(block.len() >= 64);
    if rt::crypto::sha1_compress_hw(h, &block[..64]) {
        return;
    }
    rt::crypto::sha1_block_one_soft(h, block);
}

// std/crypto/sha1.blood
/// Two-block padded finish (`pos > 56`) for [[Sha1.finish_into_wipe]], batching both trailing
/// blocks into one 128-byte `sha1_feed_full` call (one call on hardware SHA-1; the 2-block SIMD
/// schedule on software SHA-1). Marked `@inline(never)` so the `pos <= 56` path keeps its 64-byte
/// frame.
#[inline(never)]
pub(crate) fn sha1_finish_two_blocks(h: &mut Sha1, pos: u64, out: &mut [u8]) {
    assert!(pos > 56 && pos <= 64 && out.len() >= 20);
    let mut pair: [u8; 128] = [0u8; 128];
    rt::crypto::sha512_copy_lt128(&mut pair, 0, &h.block[..pos as usize]);
    store_u64_le(&mut pair, 120, h.total.wrapping_mul(8).swap_bytes());
    rt::crypto::sha1_feed_full(&mut h.state, &pair);
    rt::volatile_zero(&mut pair);
    rt::crypto::sha1_store_digest(h.state, out);
    h.wipe();
}

// std/crypto/sha1.blood
/// Writes the 5 big-endian SHA-1 state words into `out[0..20]`.
#[inline(always)]
pub(crate) fn sha1_store_digest(state: [u32; 5], out: &mut [u8]) {
    assert!(out.len() >= 20);
    for i in 0u64..5 {
        store_u32_le(out, i * 4, state[i as usize].swap_bytes());
    }
}

// std/crypto/sha1.blood
/// Compresses `blocks` (whose length is a multiple of 64) using the 2-block SIMD schedule when
/// at least 128 bytes remain, or a single-block rolling compression for 64 bytes without
/// allocating an 80-word schedule.
#[inline]
pub(crate) fn sha1_feed_full(h: &mut [u32; 5], blocks: &[u8]) {
    if rt::crypto::sha1_compress_hw(h, blocks) {
        return;
    }
    if blocks.len() >= 128 {
        let mut wk0: [u32; 80] = [0u32; 80];
        rt::crypto::sha1_compress_soft(h, &mut wk0, blocks);
        rt::volatile_zero(&mut wk0);
    } else if blocks.len() == 64 {
        rt::crypto::sha1_block_one_soft(h, blocks);
    }
}

// std/crypto/siphash.blood
/// Mix one message block `m` into the state with 2 compression rounds (SipHash-2-4).
#[inline(always)]
pub(crate) fn sip_absorb_2(v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64, m: u64) {
    *v3 ^= m;
    rt::crypto::sip_round(v0, v1, v2, v3);
    rt::crypto::sip_round(v0, v1, v2, v3);
    *v0 ^= m;
}

// std/crypto/siphash.blood
/// Mix the final length-tagged block `b` for SipHash-2-4 (2 compression, 4 finalization rounds).
#[inline(always)]
pub(crate) fn sip_finish_24(v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64, b: u64) -> u64 {
    *v3 ^= b;
    rt::crypto::sip_round(v0, v1, v2, v3);
    rt::crypto::sip_round(v0, v1, v2, v3);
    *v0 ^= b;
    *v2 ^= 0xff;
    rt::crypto::sip_round(v0, v1, v2, v3);
    rt::crypto::sip_round(v0, v1, v2, v3);
    rt::crypto::sip_round(v0, v1, v2, v3);
    rt::crypto::sip_round(v0, v1, v2, v3);
    *v0 ^ *v1 ^ *v2 ^ *v3
}

// std/crypto/ct.blood
/// Branchless borrow out (`0` or `1`) of unsigned `a - b` whose wrapped difference is `diff`.
#[inline]
pub fn ct_borrow_u64(a: u64, b: u64, diff: u64) -> u64 {
    ((!a & b) | ((!a | b) & diff)) >> 63
}

// std/crypto/ct.blood
/// `1` when `x` is zero and `0` otherwise, with no branch.
#[inline(always)]
pub fn ct_is_zero_u64(x: u64) -> u64 {
    let y: u64 = std::hint::black_box::<u64>(x);
    std::hint::black_box::<u64>((((y | 0u64.wrapping_sub(y)) >> 63) ^ 1))
}

// std/crypto/ct.blood
/// Opaque all-ones mask when `bit` is `1` and all-zeros when `bit` is `0`; callers must pass
/// only `0` or `1` (no runtime `requires` guard, to avoid branching on a secret bit).
#[inline(always)]
pub fn ct_mask_u64(bit: u64) -> u64 {
    std::hint::black_box::<u64>(0u64.wrapping_sub(std::hint::black_box::<u64>(bit)))
}

// std/crypto/ct.blood
/// Share one opaque mask from [[ct_mask_u64]] when selecting several words from the same bit.
#[inline(always)]
pub fn ct_pick_u64(mask: u64, a: u64, b: u64) -> u64 {
    (a & mask) | (b & !mask)
}

// std/crypto/sha1.blood
/// Multi-block one-shot path (`data.len >= 56`): batches a 2-block padded tail (or an odd
/// trailing full block paired with a single-block padded tail) into one 128-byte `sha1_feed_full`
/// call so hardware SHA-1 makes one call and software SHA-1 runs the 2-block SIMD schedule.
/// Leaves even full-block counts with `rem < 56` on a 64-byte scratch block.
pub(crate) fn sha1_oneshot_long(h: &mut [u32; 5], data: &[u8]) {
    assert!(data.len() >= 56);
    let n: u64 = data.len() as u64;
    let full: u64 = n & !63;
    let rem: u64 = n.wrapping_sub(full);
    if rem >= 56 {
        if full > 0 {
            rt::crypto::sha1_feed_full(h, &data[..full as usize]);
        }
        let mut blk: [u8; 128] = [0u8; 128];
        rt::crypto::sha512_copy_lt128(&mut blk, 0, &data[full as usize..n as usize]);
        blk[rem as usize] = 0x80;
        store_u64_le(&mut blk, 120, n.wrapping_mul(8).swap_bytes());
        rt::crypto::sha1_feed_full(h, &blk);
        rt::volatile_zero(&mut blk);
    } else if (full & 64) != 0 {
        let even: u64 = full.wrapping_sub(64);
        if even > 0 {
            rt::crypto::sha1_feed_full(h, &data[..even as usize]);
        }
        let mut blk: [u8; 128] = [0u8; 128];
        U8x32::load(data, even as usize).store(&mut blk, 0);
        U8x32::load(data, even.wrapping_add(32) as usize).store(&mut blk, 32);
        rt::crypto::sha512_copy_lt128(&mut blk, 64, &data[full as usize..n as usize]);
        blk[64u64.wrapping_add(rem) as usize] = 0x80;
        store_u64_le(&mut blk, 120, n.wrapping_mul(8).swap_bytes());
        rt::crypto::sha1_feed_full(h, &blk);
        rt::volatile_zero(&mut blk);
    } else {
        rt::crypto::sha1_feed_full(h, &data[..full as usize]);
        let mut blk: [u8; 64] = [0u8; 64];
        rt::crypto::sha512_copy_lt128(&mut blk, 0, &data[full as usize..n as usize]);
        blk[rem as usize] = 0x80;
        store_u64_le(&mut blk, 56, n.wrapping_mul(8).swap_bytes());
        rt::crypto::sha1_block_one_roll(h, &blk);
        rt::volatile_zero(&mut blk);
    }
}

// std/crypto/siphash.blood
/// One SipRound ARX permutation over the 256-bit state `(v0, v1, v2, v3)`.
#[inline(always)]
pub(crate) fn sip_round(v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64) {
    *v0 = (*v0).wrapping_add(*v1);
    *v1 = (*v1).rotate_left(13 as u32);
    *v1 ^= *v0;
    *v0 = (*v0).rotate_left(32 as u32);
    *v2 = (*v2).wrapping_add(*v3);
    *v3 = (*v3).rotate_left(16 as u32);
    *v3 ^= *v2;
    *v0 = (*v0).wrapping_add(*v3);
    *v3 = (*v3).rotate_left(21 as u32);
    *v3 ^= *v0;
    *v2 = (*v2).wrapping_add(*v1);
    *v1 = (*v1).rotate_left(17 as u32);
    *v1 ^= *v2;
    *v2 = (*v2).rotate_left(32 as u32);
}

// std/crypto/sha1.blood
/// Pure-Blood single-block SHA-1 compression using a compact 16-word rolling schedule, wiping the
/// schedule before return.
pub(crate) fn sha1_block_one_soft(h: &mut [u32; 5], block: &[u8]) {
    assert!(block.len() >= 64);
    let mut w: [u32; 16] = [
        load_u32_le(block, 0).swap_bytes(),
        load_u32_le(block, 4).swap_bytes(),
        load_u32_le(block, 8).swap_bytes(),
        load_u32_le(block, 12).swap_bytes(),
        load_u32_le(block, 16).swap_bytes(),
        load_u32_le(block, 20).swap_bytes(),
        load_u32_le(block, 24).swap_bytes(),
        load_u32_le(block, 28).swap_bytes(),
        load_u32_le(block, 32).swap_bytes(),
        load_u32_le(block, 36).swap_bytes(),
        load_u32_le(block, 40).swap_bytes(),
        load_u32_le(block, 44).swap_bytes(),
        load_u32_le(block, 48).swap_bytes(),
        load_u32_le(block, 52).swap_bytes(),
        load_u32_le(block, 56).swap_bytes(),
        load_u32_le(block, 60).swap_bytes(),
    ];
    let mut a: u32 = h[0];
    let mut b: u32 = h[1];
    let mut c: u32 = h[2];
    let mut d: u32 = h[3];
    let mut e: u32 = h[4];
    rt::crypto::sha1_f0(&mut a, &mut b, c, d, &mut e, w[0]);
    rt::crypto::sha1_f0(&mut e, &mut a, b, c, &mut d, w[1]);
    rt::crypto::sha1_f0(&mut d, &mut e, a, b, &mut c, w[2]);
    rt::crypto::sha1_f0(&mut c, &mut d, e, a, &mut b, w[3]);
    rt::crypto::sha1_f0(&mut b, &mut c, d, e, &mut a, w[4]);
    rt::crypto::sha1_f0(&mut a, &mut b, c, d, &mut e, w[5]);
    rt::crypto::sha1_f0(&mut e, &mut a, b, c, &mut d, w[6]);
    rt::crypto::sha1_f0(&mut d, &mut e, a, b, &mut c, w[7]);
    rt::crypto::sha1_f0(&mut c, &mut d, e, a, &mut b, w[8]);
    rt::crypto::sha1_f0(&mut b, &mut c, d, e, &mut a, w[9]);
    rt::crypto::sha1_f0(&mut a, &mut b, c, d, &mut e, w[10]);
    rt::crypto::sha1_f0(&mut e, &mut a, b, c, &mut d, w[11]);
    rt::crypto::sha1_f0(&mut d, &mut e, a, b, &mut c, w[12]);
    rt::crypto::sha1_f0(&mut c, &mut d, e, a, &mut b, w[13]);
    rt::crypto::sha1_f0(&mut b, &mut c, d, e, &mut a, w[14]);
    rt::crypto::sha1_f0(&mut a, &mut b, c, d, &mut e, w[15]);
    rt::crypto::sha1_f0(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 16),
    );
    rt::crypto::sha1_f0(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 17),
    );
    rt::crypto::sha1_f0(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 18),
    );
    rt::crypto::sha1_f0(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 19),
    );
    rt::crypto::sha1_f1(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 20),
    );
    rt::crypto::sha1_f1(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 21),
    );
    rt::crypto::sha1_f1(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 22),
    );
    rt::crypto::sha1_f1(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 23),
    );
    rt::crypto::sha1_f1(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 24),
    );
    rt::crypto::sha1_f1(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 25),
    );
    rt::crypto::sha1_f1(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 26),
    );
    rt::crypto::sha1_f1(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 27),
    );
    rt::crypto::sha1_f1(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 28),
    );
    rt::crypto::sha1_f1(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 29),
    );
    rt::crypto::sha1_f1(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 30),
    );
    rt::crypto::sha1_f1(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 31),
    );
    rt::crypto::sha1_f1(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 32),
    );
    rt::crypto::sha1_f1(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 33),
    );
    rt::crypto::sha1_f1(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 34),
    );
    rt::crypto::sha1_f1(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 35),
    );
    rt::crypto::sha1_f1(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 36),
    );
    rt::crypto::sha1_f1(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 37),
    );
    rt::crypto::sha1_f1(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 38),
    );
    rt::crypto::sha1_f1(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 39),
    );
    rt::crypto::sha1_f2(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 40),
    );
    rt::crypto::sha1_f2(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 41),
    );
    rt::crypto::sha1_f2(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 42),
    );
    rt::crypto::sha1_f2(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 43),
    );
    rt::crypto::sha1_f2(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 44),
    );
    rt::crypto::sha1_f2(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 45),
    );
    rt::crypto::sha1_f2(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 46),
    );
    rt::crypto::sha1_f2(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 47),
    );
    rt::crypto::sha1_f2(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 48),
    );
    rt::crypto::sha1_f2(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 49),
    );
    rt::crypto::sha1_f2(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 50),
    );
    rt::crypto::sha1_f2(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 51),
    );
    rt::crypto::sha1_f2(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 52),
    );
    rt::crypto::sha1_f2(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 53),
    );
    rt::crypto::sha1_f2(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 54),
    );
    rt::crypto::sha1_f2(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 55),
    );
    rt::crypto::sha1_f2(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 56),
    );
    rt::crypto::sha1_f2(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 57),
    );
    rt::crypto::sha1_f2(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 58),
    );
    rt::crypto::sha1_f2(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 59),
    );
    rt::crypto::sha1_f3(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 60),
    );
    rt::crypto::sha1_f3(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 61),
    );
    rt::crypto::sha1_f3(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 62),
    );
    rt::crypto::sha1_f3(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 63),
    );
    rt::crypto::sha1_f3(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 64),
    );
    rt::crypto::sha1_f3(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 65),
    );
    rt::crypto::sha1_f3(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 66),
    );
    rt::crypto::sha1_f3(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 67),
    );
    rt::crypto::sha1_f3(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 68),
    );
    rt::crypto::sha1_f3(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 69),
    );
    rt::crypto::sha1_f3(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 70),
    );
    rt::crypto::sha1_f3(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 71),
    );
    rt::crypto::sha1_f3(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 72),
    );
    rt::crypto::sha1_f3(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 73),
    );
    rt::crypto::sha1_f3(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 74),
    );
    rt::crypto::sha1_f3(
        &mut a,
        &mut b,
        c,
        d,
        &mut e,
        rt::crypto::sha1_step_w(&mut w, 75),
    );
    rt::crypto::sha1_f3(
        &mut e,
        &mut a,
        b,
        c,
        &mut d,
        rt::crypto::sha1_step_w(&mut w, 76),
    );
    rt::crypto::sha1_f3(
        &mut d,
        &mut e,
        a,
        b,
        &mut c,
        rt::crypto::sha1_step_w(&mut w, 77),
    );
    rt::crypto::sha1_f3(
        &mut c,
        &mut d,
        e,
        a,
        &mut b,
        rt::crypto::sha1_step_w(&mut w, 78),
    );
    rt::crypto::sha1_f3(
        &mut b,
        &mut c,
        d,
        e,
        &mut a,
        rt::crypto::sha1_step_w(&mut w, 79),
    );
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    rt::volatile_zero(&mut w);
}

// std/crypto/sha1.blood
/// Compresses the `blocks.len / 64` complete 64-byte blocks of `blocks` into the 5-word chaining
/// state `state` with x86-64 SHA-NI (cached CPUID probe on Linux/macOS/Windows via
/// `@__blood_cpuid_shani`, unless disabled or under `SimdIsa.Generic` / `monotonic_contracts`) or
/// ARMv8 `FEAT_SHA1` (direct on Apple ARM64 `NeonCrypto`, a cached `AT_HWCAP` `HWCAP_SHA1` probe on
/// AArch64 Linux) and answers `true`. Answers `false` without touching `state` everywhere else
/// (Wasm32, Windows ARM64, CPUs without the feature, disabled builds, and the BIR VM), so the caller
/// runs [[sha1_compress_soft]] or the rolling single-block path. The message
/// schedule stays in vector registers, so there is no stack schedule to wipe. Wrapped so callers
/// can pass `mut` on a `[u32; 5]` through array-to-slice coercion.
pub(crate) fn sha1_compress_hw(state: &mut [u32], blocks: &[u8]) -> bool {
    rt::sha1::blocks(state, blocks)
}

// std/crypto/sha1.blood
/// Pure-Blood SHA-1 block compressor over complete 64-byte blocks (2-block interleaved SIMD
/// schedule plus rolling single-block tail), wiping `wk1` before return.
pub(crate) fn sha1_compress_soft(h: &mut [u32; 5], wk0: &mut [u32; 80], blocks: &[u8]) {
    let mut wk1: [u32; 80] = [0u32; 80];
    let k0 = U32x8::splat(0x5A82_7999);
    let k1 = U32x8::splat(0x6ED9_EBA1);
    let k2 = U32x8::splat(0x8F1B_BCDC);
    let k3 = U32x8::splat(0xCA62_C1D6);
    let end128: u64 = blocks.len() as u64 & !127;
    let mut at: u64 = 0;
    while at < end128 {
        let win = &blocks[at as usize..at.wrapping_add(128) as usize];
        let mut w0 = rt::crypto::load8_pair(win, 0);
        rt::crypto::store8_pair(w0 + k0, wk0, &mut wk1, 0);
        let mut w1 = rt::crypto::load8_pair(win, 16);
        rt::crypto::store8_pair(w1 + k0, wk0, &mut wk1, 4);
        let mut w2 = rt::crypto::load8_pair(win, 32);
        rt::crypto::store8_pair(w2 + k0, wk0, &mut wk1, 8);
        let mut w3 = rt::crypto::load8_pair(win, 48);
        rt::crypto::store8_pair(w3 + k0, wk0, &mut wk1, 12);
        let mut a: u32 = h[0];
        let mut b: u32 = h[1];
        let mut c: u32 = h[2];
        let mut d: u32 = h[3];
        let mut e: u32 = h[4];
        let mut w4 = rt::crypto::sched16_8(w0, w1, w2, w3);
        rt::crypto::store8_pair(w4 + k0, wk0, &mut wk1, 16);
        rt::crypto::sha1_r0_4(&mut a, &mut b, &mut c, &mut d, &mut e, *wk0, 0);
        let mut w5 = rt::crypto::sched16_8(w1, w2, w3, w4);
        rt::crypto::store8_pair(w5 + k1, wk0, &mut wk1, 20);
        rt::crypto::sha1_r0_4(&mut b, &mut c, &mut d, &mut e, &mut a, *wk0, 4);
        let mut w6 = rt::crypto::sched16_8(w2, w3, w4, w5);
        rt::crypto::store8_pair(w6 + k1, wk0, &mut wk1, 24);
        rt::crypto::sha1_r0_4(&mut c, &mut d, &mut e, &mut a, &mut b, *wk0, 8);
        let mut w7 = rt::crypto::sched16_8(w3, w4, w5, w6);
        rt::crypto::store8_pair(w7 + k1, wk0, &mut wk1, 28);
        rt::crypto::sha1_r0_4(&mut d, &mut e, &mut a, &mut b, &mut c, *wk0, 12);
        w0 = rt::crypto::sched32_8(w0, w1, w4, w6, w7);
        rt::crypto::store8_pair(w0 + k1, wk0, &mut wk1, 32);
        rt::crypto::sha1_r0_4(&mut e, &mut a, &mut b, &mut c, &mut d, *wk0, 16);
        w1 = rt::crypto::sched32_8(w1, w2, w5, w7, w0);
        rt::crypto::store8_pair(w1 + k1, wk0, &mut wk1, 36);
        rt::crypto::sha1_r1_4(&mut a, &mut b, &mut c, &mut d, &mut e, *wk0, 20);
        w2 = rt::crypto::sched32_8(w2, w3, w6, w0, w1);
        rt::crypto::store8_pair(w2 + k2, wk0, &mut wk1, 40);
        rt::crypto::sha1_r1_4(&mut b, &mut c, &mut d, &mut e, &mut a, *wk0, 24);
        w3 = rt::crypto::sched32_8(w3, w4, w7, w1, w2);
        rt::crypto::store8_pair(w3 + k2, wk0, &mut wk1, 44);
        rt::crypto::sha1_r1_4(&mut c, &mut d, &mut e, &mut a, &mut b, *wk0, 28);
        w4 = rt::crypto::sched32_8(w4, w5, w0, w2, w3);
        rt::crypto::store8_pair(w4 + k2, wk0, &mut wk1, 48);
        rt::crypto::sha1_r1_4(&mut d, &mut e, &mut a, &mut b, &mut c, *wk0, 32);
        w5 = rt::crypto::sched32_8(w5, w6, w1, w3, w4);
        rt::crypto::store8_pair(w5 + k2, wk0, &mut wk1, 52);
        rt::crypto::sha1_r1_4(&mut e, &mut a, &mut b, &mut c, &mut d, *wk0, 36);
        w6 = rt::crypto::sched32_8(w6, w7, w2, w4, w5);
        rt::crypto::store8_pair(w6 + k2, wk0, &mut wk1, 56);
        rt::crypto::sha1_r2_4(&mut a, &mut b, &mut c, &mut d, &mut e, *wk0, 40);
        w7 = rt::crypto::sched32_8(w7, w0, w3, w5, w6);
        rt::crypto::store8_pair(w7 + k3, wk0, &mut wk1, 60);
        rt::crypto::sha1_r2_4(&mut b, &mut c, &mut d, &mut e, &mut a, *wk0, 44);
        w0 = rt::crypto::sched32_8(w0, w1, w4, w6, w7);
        rt::crypto::store8_pair(w0 + k3, wk0, &mut wk1, 64);
        rt::crypto::sha1_r2_4(&mut c, &mut d, &mut e, &mut a, &mut b, *wk0, 48);
        w1 = rt::crypto::sched32_8(w1, w2, w5, w7, w0);
        rt::crypto::store8_pair(w1 + k3, wk0, &mut wk1, 68);
        rt::crypto::sha1_r2_4(&mut d, &mut e, &mut a, &mut b, &mut c, *wk0, 52);
        w2 = rt::crypto::sched32_8(w2, w3, w6, w0, w1);
        rt::crypto::store8_pair(w2 + k3, wk0, &mut wk1, 72);
        rt::crypto::sha1_r2_4(&mut e, &mut a, &mut b, &mut c, &mut d, *wk0, 56);
        w3 = rt::crypto::sched32_8(w3, w4, w7, w1, w2);
        rt::crypto::store8_pair(w3 + k3, wk0, &mut wk1, 76);
        rt::crypto::sha1_r1_4(&mut a, &mut b, &mut c, &mut d, &mut e, *wk0, 60);
        rt::crypto::sha1_r1_4(&mut b, &mut c, &mut d, &mut e, &mut a, *wk0, 64);
        rt::crypto::sha1_r1_4(&mut c, &mut d, &mut e, &mut a, &mut b, *wk0, 68);
        rt::crypto::sha1_r1_4(&mut d, &mut e, &mut a, &mut b, &mut c, *wk0, 72);
        rt::crypto::sha1_r1_4(&mut e, &mut a, &mut b, &mut c, &mut d, *wk0, 76);
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        rt::crypto::sha1_rounds(h, wk1);
        at = at.wrapping_add(128);
    }
    if (blocks.len() as u64).wrapping_sub(at) >= 64 {
        rt::crypto::sha1_block_one_soft(h, &blocks[at as usize..at.wrapping_add(64) as usize]);
    }
    rt::volatile_zero(&mut wk1);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_f0(a: &mut u32, b: &mut u32, c: u32, d: u32, e: &mut u32, x: u32) {
    *e = (*e)
        .wrapping_add(x)
        .wrapping_add(0x5A82_7999)
        .wrapping_add((d ^ (*b & (c ^ d))))
        .wrapping_add((*a).rotate_left(5));
    *b = (*b).rotate_right(2);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_f1(a: &mut u32, b: &mut u32, c: u32, d: u32, e: &mut u32, x: u32) {
    *e = (*e)
        .wrapping_add(x)
        .wrapping_add(0x6ED9_EBA1)
        .wrapping_add((*b ^ c ^ d))
        .wrapping_add((*a).rotate_left(5));
    *b = (*b).rotate_right(2);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_f2(a: &mut u32, b: &mut u32, c: u32, d: u32, e: &mut u32, x: u32) {
    *e = (*e)
        .wrapping_add(x)
        .wrapping_add(0x8F1B_BCDC)
        .wrapping_add(((*b & c) | (d & (*b | c))))
        .wrapping_add((*a).rotate_left(5));
    *b = (*b).rotate_right(2);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_f3(a: &mut u32, b: &mut u32, c: u32, d: u32, e: &mut u32, x: u32) {
    *e = (*e)
        .wrapping_add(x)
        .wrapping_add(0xCA62_C1D6)
        .wrapping_add((*b ^ c ^ d))
        .wrapping_add((*a).rotate_left(5));
    *b = (*b).rotate_right(2);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_step_w(w: &mut [u32; 16], i: u64) -> u32 {
    let idx: u64 = i & 15;
    let v: u32 = (w[(i.wrapping_add(13) & 15) as usize]
        ^ w[(i.wrapping_add(8) & 15) as usize]
        ^ w[(i.wrapping_add(2) & 15) as usize]
        ^ w[idx as usize])
        .rotate_left(1);
    w[idx as usize] = v;
    v
}

// std/crypto/sha1.blood
#[inline]
pub(crate) fn load8_pair(win: &[u8], off: u64) -> U32x8 {
    let lo = U32x4::load_bytes(win, off as usize);
    let hi = U32x4::load_bytes(win, off.wrapping_add(64) as usize);
    let v = U32x8::from_array([
        lo.to_array()[0],
        lo.to_array()[1],
        lo.to_array()[2],
        lo.to_array()[3],
        hi.to_array()[0],
        hi.to_array()[1],
        hi.to_array()[2],
        hi.to_array()[3],
    ]);
    ((v >> U32x8::splat(24)) | (v << U32x8::splat(24)))
        | ((v & U32x8::splat(0x00FF_0000)) >> U32x8::splat(8))
        | ((v & U32x8::splat(0x0000_FF00)) << U32x8::splat(8))
}

// std/crypto/sha1.blood
#[inline]
pub(crate) fn sched16_8(w0: U32x8, w1: U32x8, w2: U32x8, w3: U32x8) -> U32x8 {
    let wm3 = U32x8::from_array([
        w3.to_array()[1],
        w3.to_array()[2],
        w3.to_array()[3],
        0,
        w3.to_array()[5],
        w3.to_array()[6],
        w3.to_array()[7],
        0,
    ]);
    let t = (w0 ^ rt::crypto::align2_8(w0, w1) ^ w2 ^ wm3).rotate_left(1);
    let t1 = t.rotate_left(1);
    t ^ U32x8::from_array([0, 0, 0, t1.to_array()[0], 0, 0, 0, t1.to_array()[4]])
}

// std/crypto/sha1.blood
#[inline]
pub(crate) fn sched32_8(w0: U32x8, w1: U32x8, w4: U32x8, w6: U32x8, w7: U32x8) -> U32x8 {
    (w0 ^ w1 ^ w4 ^ rt::crypto::align2_8(w6, w7)).rotate_left(2)
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_r0_4(
    a: &mut u32,
    b: &mut u32,
    c: &mut u32,
    d: &mut u32,
    e: &mut u32,
    wk: [u32; 80],
    i: u64,
) {
    *e = (*e)
        .wrapping_add(wk[i as usize])
        .wrapping_add((*d ^ (*b & (*c ^ *d))))
        .wrapping_add((*a).rotate_left(5));
    *b = (*b).rotate_right(2);
    *d = (*d)
        .wrapping_add(wk[i.wrapping_add(1) as usize])
        .wrapping_add((*c ^ (*a & (*b ^ *c))))
        .wrapping_add((*e).rotate_left(5));
    *a = (*a).rotate_right(2);
    *c = (*c)
        .wrapping_add(wk[i.wrapping_add(2) as usize])
        .wrapping_add((*b ^ (*e & (*a ^ *b))))
        .wrapping_add((*d).rotate_left(5));
    *e = (*e).rotate_right(2);
    *b = (*b)
        .wrapping_add(wk[i.wrapping_add(3) as usize])
        .wrapping_add((*a ^ (*d & (*e ^ *a))))
        .wrapping_add((*c).rotate_left(5));
    *d = (*d).rotate_right(2);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_r1_4(
    a: &mut u32,
    b: &mut u32,
    c: &mut u32,
    d: &mut u32,
    e: &mut u32,
    wk: [u32; 80],
    i: u64,
) {
    *e = (*e)
        .wrapping_add(wk[i as usize])
        .wrapping_add((*b ^ *c ^ *d))
        .wrapping_add((*a).rotate_left(5));
    *b = (*b).rotate_right(2);
    *d = (*d)
        .wrapping_add(wk[i.wrapping_add(1) as usize])
        .wrapping_add((*a ^ *b ^ *c))
        .wrapping_add((*e).rotate_left(5));
    *a = (*a).rotate_right(2);
    *c = (*c)
        .wrapping_add(wk[i.wrapping_add(2) as usize])
        .wrapping_add((*e ^ *a ^ *b))
        .wrapping_add((*d).rotate_left(5));
    *e = (*e).rotate_right(2);
    *b = (*b)
        .wrapping_add(wk[i.wrapping_add(3) as usize])
        .wrapping_add((*d ^ *e ^ *a))
        .wrapping_add((*c).rotate_left(5));
    *d = (*d).rotate_right(2);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_r2_4(
    a: &mut u32,
    b: &mut u32,
    c: &mut u32,
    d: &mut u32,
    e: &mut u32,
    wk: [u32; 80],
    i: u64,
) {
    *e = (*e)
        .wrapping_add(wk[i as usize])
        .wrapping_add(((*b & *c) | (*d & (*b | *c))))
        .wrapping_add((*a).rotate_left(5));
    *b = (*b).rotate_right(2);
    *d = (*d)
        .wrapping_add(wk[i.wrapping_add(1) as usize])
        .wrapping_add(((*a & *b) | (*c & (*a | *b))))
        .wrapping_add((*e).rotate_left(5));
    *a = (*a).rotate_right(2);
    *c = (*c)
        .wrapping_add(wk[i.wrapping_add(2) as usize])
        .wrapping_add(((*e & *a) | (*b & (*e | *a))))
        .wrapping_add((*d).rotate_left(5));
    *e = (*e).rotate_right(2);
    *b = (*b)
        .wrapping_add(wk[i.wrapping_add(3) as usize])
        .wrapping_add(((*d & *e) | (*a & (*d | *e))))
        .wrapping_add((*c).rotate_left(5));
    *d = (*d).rotate_right(2);
}

// std/crypto/sha1.blood
#[inline(always)]
pub(crate) fn sha1_rounds(h: &mut [u32; 5], wk: [u32; 80]) {
    let mut a: u32 = h[0];
    let mut b: u32 = h[1];
    let mut c: u32 = h[2];
    let mut d: u32 = h[3];
    let mut e: u32 = h[4];
    rt::crypto::sha1_r0_4(&mut a, &mut b, &mut c, &mut d, &mut e, wk, 0);
    rt::crypto::sha1_r0_4(&mut b, &mut c, &mut d, &mut e, &mut a, wk, 4);
    rt::crypto::sha1_r0_4(&mut c, &mut d, &mut e, &mut a, &mut b, wk, 8);
    rt::crypto::sha1_r0_4(&mut d, &mut e, &mut a, &mut b, &mut c, wk, 12);
    rt::crypto::sha1_r0_4(&mut e, &mut a, &mut b, &mut c, &mut d, wk, 16);
    rt::crypto::sha1_r1_4(&mut a, &mut b, &mut c, &mut d, &mut e, wk, 20);
    rt::crypto::sha1_r1_4(&mut b, &mut c, &mut d, &mut e, &mut a, wk, 24);
    rt::crypto::sha1_r1_4(&mut c, &mut d, &mut e, &mut a, &mut b, wk, 28);
    rt::crypto::sha1_r1_4(&mut d, &mut e, &mut a, &mut b, &mut c, wk, 32);
    rt::crypto::sha1_r1_4(&mut e, &mut a, &mut b, &mut c, &mut d, wk, 36);
    rt::crypto::sha1_r2_4(&mut a, &mut b, &mut c, &mut d, &mut e, wk, 40);
    rt::crypto::sha1_r2_4(&mut b, &mut c, &mut d, &mut e, &mut a, wk, 44);
    rt::crypto::sha1_r2_4(&mut c, &mut d, &mut e, &mut a, &mut b, wk, 48);
    rt::crypto::sha1_r2_4(&mut d, &mut e, &mut a, &mut b, &mut c, wk, 52);
    rt::crypto::sha1_r2_4(&mut e, &mut a, &mut b, &mut c, &mut d, wk, 56);
    rt::crypto::sha1_r1_4(&mut a, &mut b, &mut c, &mut d, &mut e, wk, 60);
    rt::crypto::sha1_r1_4(&mut b, &mut c, &mut d, &mut e, &mut a, wk, 64);
    rt::crypto::sha1_r1_4(&mut c, &mut d, &mut e, &mut a, &mut b, wk, 68);
    rt::crypto::sha1_r1_4(&mut d, &mut e, &mut a, &mut b, &mut c, wk, 72);
    rt::crypto::sha1_r1_4(&mut e, &mut a, &mut b, &mut c, &mut d, wk, 76);
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
}

// std/crypto/sha1.blood
#[inline]
pub(crate) fn store8_pair(v: U32x8, wk0: &mut [u32; 80], wk1: &mut [u32; 80], off: u64) {
    let lo = U32x4::from_array([
        v.to_array()[0],
        v.to_array()[1],
        v.to_array()[2],
        v.to_array()[3],
    ]);
    let hi = U32x4::from_array([
        v.to_array()[4],
        v.to_array()[5],
        v.to_array()[6],
        v.to_array()[7],
    ]);
    lo.store(wk0, off as usize);
    hi.store(wk1, off as usize);
}

// std/crypto/sha1.blood
#[inline]
pub(crate) fn align2_8(a: U32x8, b: U32x8) -> U32x8 {
    U32x8::from_array([
        a.to_array()[2],
        a.to_array()[3],
        b.to_array()[0],
        b.to_array()[1],
        a.to_array()[6],
        a.to_array()[7],
        b.to_array()[4],
        b.to_array()[5],
    ])
}

#[cfg(test)]
#[cfg(test)]
pub use rt::grow_u8 as secret_test_grow_u8;

// std/crypto/sha1_hw_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn s1hw_ramp(n: u64) -> Vec<u8> {
    let mut v: Vec<u8> = vec![0; n as usize];
    for i in 0..n {
        v[i as usize] = ((i * 167 + 13) & 0xff) as u8;
    }
    v
}

// std/crypto/sha256_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SHA256_TEST_ABC_WANT: [u32; 8] = [
    0xba7816bf, 0x8f01cfea, 0x414140de, 0x5dae2223, 0xb00361a3, 0x96177a9c, 0xb410ff61, 0xf20015ad,
];

// std/crypto/sha256_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sha256_abc_block() -> [u8; 64] {
    let mut blk: [u8; 64] = [0u8; 64];
    blk[0] = 0x61;
    blk[1] = 0x62;
    blk[2] = 0x63;
    blk[3] = 0x80;
    blk[63] = 24;
    blk
}

// std/crypto/sha256_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sha256_abc_zero_alloc(blk: &[u8]) -> [u32; 8] {
    let _budget = AllocBudget::new(0);
    let mut st: [u32; 8] = rt::crypto::SHA256_TEST_IV;
    rt::crypto::sha256_blocks(&mut st, blk);
    st
}

// std/crypto/sha256_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SHA256_TEST_IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

// std/crypto/sha256_tests.blood
#[cfg(test)]
/// Asserts every secret word and block byte of `h` is zero and its counters and wiped flag are
/// cleared, so a wiped SHA-256 digest holds no message material.
#[cfg(test)]
pub(crate) fn sha256_assert_wiped(h: Sha256) {
    assert!(h.is_wiped());
    assert!(h.wiped);
    assert!(h.fill == 0 && h.total == 0);
    for i in 0u64..8 {
        assert_eq!(h.state[i as usize], 0);
    }
    for i in 0u64..64 {
        assert_eq!(h.block[i as usize], 0);
    }
}

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static SIPHASH_VM_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::crypto::sip_vm_verify());

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SIP_TEST_K0: u64 = 0x0706_0504_0302_0100;

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SIP_TEST_K1: u64 = 0x0f0e_0d0c_0b0a_0908;

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const SIP_TEST_KEY_BYTES: [u8; 16] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
];

// std/crypto/siphash_tests.blood
#[cfg(test)]
/// Official SipHash-1-3 64-bit output vectors (little-endian `u64`) for lengths `0..64`.
#[cfg(test)]
pub const SIP_VECTORS_13: [u64; 64] = [
    0xabac_0158_050f_c4dc,
    0xc9f4_9bf3_7d57_ca93,
    0x82cb_9b02_4dc7_d44d,
    0x8bf8_0ab8_e7dd_f7fb,
    0xcf75_5760_88d3_8328,
    0xdef9_d52f_4953_3b67,
    0xc50d_2b50_c59f_22a7,
    0xd392_7d98_9bb1_1140,
    0x3690_9511_8d29_9a8e,
    0x25a4_8eb3_6c06_3de4,
    0x79de_85ee_92ff_097f,
    0x70c1_18c1_f94d_c352,
    0x78a3_84b1_57b4_d9a2,
    0x306f_760c_1229_ffa7,
    0x605a_a111_c0f9_5d34,
    0xd320_d86d_2a51_9956,
    0xcc4f_dd1a_7d90_8b66,
    0x9cf2_6890_63db_d80c,
    0x8ffc_389c_b473_e63e,
    0xf21f_9de5_8d29_7d1c,
    0xc0dc_2f46_a6cc_e040,
    0xb992_abfe_2b45_f844,
    0x7ffe_7b9b_a320_872e,
    0x525a_0e7f_dae6_c123,
    0xf464_aeb2_6734_9c8c,
    0x45cd_5928_705b_0979,
    0x3a3e_35e3_ca99_13a5,
    0xa91d_c74e_4ade_3b35,
    0xfb0b_ed02_ef6c_d00d,
    0x88d9_3cb4_4ab1_e1f4,
    0x540f_11d6_43c5_e663,
    0x2370_dd1f_8c21_d1bc,
    0x8115_7b6c_16a7_b60d,
    0x4d54_b9e5_7a8f_f9bf,
    0x759f_1278_1f2a_753e,
    0xcea1_a3be_bf18_6b91,
    0x2cf5_08d3_ada2_6206,
    0xb610_1c2d_a3c3_3057,
    0xb3f4_7496_ae3a_36a1,
    0x626b_5754_7b10_8392,
    0xc1d2_3632_99e4_1531,
    0x667c_c192_3f1a_d944,
    0x6570_4ffe_c813_8825,
    0x24f2_80d1_c289_49a6,
    0xc2ca_1ced_faf8_876b,
    0xc216_4bfc_9f04_2196,
    0xa16e_9c93_68b1_d623,
    0x49fb_169c_8b51_14fd,
    0x9f31_43f8_df07_4c46,
    0xc6fd_af24_12cc_86b3,
    0x7eaf_49d1_0a52_098f,
    0x1cf3_1355_9d29_2f9a,
    0xc44a_30dd_a2f4_1f12,
    0x36fa_e989_43a7_1ed0,
    0x318f_b34c_73f0_bce6,
    0xa27a_bf36_70a7_e980,
    0xb4bc_c0db_243c_6d75,
    0x23f8_d852_fdb7_1513,
    0x8f03_5f4d_a67d_8a08,
    0xd89c_d0e5_b7e8_f148,
    0xf6f4_e6bc_f7a6_44ee,
    0xaec5_9ad8_0f18_37f2,
    0xc3b2_f615_4b66_94e0,
    0x9d19_9062_b7bb_b3a8,
];

// std/crypto/siphash_tests.blood
#[cfg(test)]
/// Official SipHash-2-4 64-bit output vectors (little-endian `u64`) for lengths `0..64`.
#[cfg(test)]
pub const SIP_VECTORS_24: [u64; 64] = [
    0x726f_db47_dd0e_0e31,
    0x74f8_39c5_93dc_67fd,
    0x0d6c_8009_d9a9_4f5a,
    0x8567_6696_d7fb_7e2d,
    0xcf27_94e0_2771_87b7,
    0x1876_5564_cd99_a68d,
    0xcbc9_466e_58fe_e3ce,
    0xab02_00f5_8b01_d137,
    0x93f5_f579_9a93_2462,
    0x9e00_82df_0ba9_e4b0,
    0x7a5d_bbc5_94dd_b9f3,
    0xf4b3_2f46_226b_ada7,
    0x751e_8fbc_860e_e5fb,
    0x14ea_5627_c084_3d90,
    0xf723_ca90_8e7a_f2ee,
    0xa129_ca61_49be_45e5,
    0x3f2a_cc7f_57c2_9bdb,
    0x699a_e9f5_2cbe_4794,
    0x4bc1_b3f0_968d_d39c,
    0xbb6d_c91d_a779_61bd,
    0xbed6_5cf2_1aa2_ee98,
    0xd0f2_cbb0_2e3b_67c7,
    0x9353_6795_e3a3_3e88,
    0xa80c_038c_cd5c_cec8,
    0xb8ad_50c6_f649_af94,
    0xbce1_92de_8a85_b8ea,
    0x17d8_35b8_5bbb_15f3,
    0x2f2e_6163_076b_cfad,
    0xde4d_aaac_a71d_c9a5,
    0xa6a2_5066_8795_6571,
    0xad87_a353_5c49_ef28,
    0x32d8_92fa_d841_c342,
    0x7127_512f_72f2_7cce,
    0xa7f3_2346_f959_78e3,
    0x12e0_b01a_bb05_1238,
    0x15e0_34d4_0fa1_97ae,
    0x314d_ffbe_0815_a3b4,
    0x0279_90f0_2962_3981,
    0xcadc_d4e5_9ef4_0c4d,
    0x9abf_d876_6a33_735c,
    0x0e3e_a96b_5304_a7d0,
    0xad0c_42d6_fc58_5992,
    0x1873_06c8_9bc2_15a9,
    0xd4a6_0abc_f379_2b95,
    0xf935_451d_e4f2_1df2,
    0xa953_8f04_1975_5787,
    0xdb9a_cddf_f56c_a510,
    0xd06c_98cd_5c09_75eb,
    0xe612_a3cb_9ecb_a951,
    0xc766_e62c_fcad_af96,
    0xee64_435a_9752_fe72,
    0xa192_d576_b245_165a,
    0x0a87_87bf_8ecb_74b2,
    0x81b3_e73d_20b4_9b6f,
    0x7fa8_220b_a3b2_ecea,
    0x2457_31c1_3ca4_2499,
    0xb78d_bfaf_3a8d_83bd,
    0xea1a_d565_322a_1a0b,
    0x60e6_1c23_a379_5013,
    0x6606_d7e4_4628_2b93,
    0x6ca4_ecb1_5c5f_91e1,
    0x9f62_6da1_5c96_25f3,
    0xe51b_3860_8ef2_5f57,
    0x958a_324c_eb06_4572,
];

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sip_ramp(n: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push((i & 0xff) as u8);
    }
    out
}

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sip_hash_all_zero_alloc(key_bytes: [u8; 16], full: &[u8]) -> u64 {
    let _budget = AllocBudget::new(0);
    let key = rt::SipKey::from_bytes(key_bytes);
    let mut acc: u64 = 0;
    for len in 0u64..64 {
        let part = &full[..len as usize];
        let h13 = key.hash13(part);
        let h24 = key.hash24(part);
        assert_eq!(rt::crypto::siphash13(key.k0, key.k1, part), h13);
        assert_eq!(rt::crypto::siphash24(key.k0, key.k1, part), h24);
        acc ^= h13 ^ h24;
    }
    let full13 = key.hash13(full);
    let full24 = key.hash24(full);
    assert_eq!(rt::crypto::siphash13(key.k0, key.k1, full), full13);
    assert_eq!(rt::crypto::siphash24(key.k0, key.k1, full), full24);
    acc ^ full13 ^ full24
}

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sip_hash13_le_zero_alloc(key: SipKey, v: u64) -> u64 {
    let _budget = AllocBudget::new(0);
    let mut acc: u64 = 0;
    for n in 0u64..9 {
        acc ^= key.hash13_le(v, n);
    }
    acc
}

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn sip_vm_verify() -> bool {
    let key = rt::SipKey::from_bytes(rt::crypto::SIP_TEST_KEY_BYTES);
    if key.k0 != rt::crypto::SIP_TEST_K0 || key.k1 != rt::crypto::SIP_TEST_K1 {
        return false;
    }
    if rt::crypto::siphash24(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, b"")
        != rt::crypto::SIP_VECTORS_24[0]
    {
        return false;
    }
    if rt::crypto::siphash13(rt::crypto::SIP_TEST_K0, rt::crypto::SIP_TEST_K1, b"")
        != rt::crypto::SIP_VECTORS_13[0]
    {
        return false;
    }
    let mut buf: Bytes = Bytes::with_capacity(64);
    for len in 0u64..64 {
        let view = &buf[..];
        if key.hash24(view) != rt::crypto::SIP_VECTORS_24[len as usize] {
            return false;
        }
        if key.hash13(view) != rt::crypto::SIP_VECTORS_13[len as usize] {
            return false;
        }
        rt::push_byte(&mut buf, len as u8);
    }
    for n in 0u64..9 {
        if key.hash13_le(0x0706_0504_0302_0100, n) != rt::crypto::SIP_VECTORS_13[n as usize] {
            return false;
        }
    }
    true
}
