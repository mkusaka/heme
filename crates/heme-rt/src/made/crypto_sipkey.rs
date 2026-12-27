//! Translated from `std.crypto.SipKey`.
use crate::crypto::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/siphash.blood
impl SipKey {
    /// Construct a `SipKey` from 16 little-endian bytes (`key[0..8]` as `k0`, `key[8..16]` as `k1`).
    pub fn from_bytes(key: [u8; 16]) -> SipKey {
        SipKey {
            k0: rt::crypto::sip_load_u64_le_16(key, 0),
            k1: rt::crypto::sip_load_u64_le_16(key, 8),
        }
    }
}

// std/crypto/siphash.blood
impl SipKey {
    /// Compute the 64-bit SipHash-1-3 digest of `data` under key `k`.
    #[inline]
    pub fn hash13(self, data: &[u8]) -> u64 {
        rt::crypto::siphash13(self.k0, self.k1, data)
    }
}

// std/crypto/siphash.blood
impl SipKey {
    /// Compute the 64-bit SipHash-1-3 digest of the low `n` (`0..=8`) little-endian bytes of `v`.
    /// Expands the SipRound steps directly with no helper call (depth 1): under `BLOOD_LTO=off`, only
    /// direct `@inline(always)` callees bypass the cross-shard mirror budget, so a nested
    /// `sip_round(mut v0..v3)` call can be forced out-of-line once a shard's mirror budget fills,
    /// spilling `v0..v3` (`key ^ IV`) onto the caller's stack frame without wiping them.
    #[inline(always)]
    pub fn hash13_le(self, v: u64, n: u64) -> u64 {
        assert!(n <= 8);
        let mut v0: u64 = rt::crypto::SIP_IV0 ^ self.k0;
        let mut v1: u64 = rt::crypto::SIP_IV1 ^ self.k1;
        let mut v2: u64 = rt::crypto::SIP_IV2 ^ self.k0;
        let mut v3: u64 = rt::crypto::SIP_IV3 ^ self.k1;
        let b: u64 = if n == 8 {
            v3 ^= v;
            v0 = v0.wrapping_add(v1);
            v1 = v1.rotate_left(13 as u32) ^ v0;
            v0 = v0.rotate_left(32 as u32);
            v2 = v2.wrapping_add(v3);
            v3 = v3.rotate_left(16 as u32) ^ v2;
            v0 = v0.wrapping_add(v3);
            v3 = v3.rotate_left(21 as u32) ^ v0;
            v2 = v2.wrapping_add(v1);
            v1 = v1.rotate_left(17 as u32) ^ v2;
            v2 = v2.rotate_left(32 as u32);
            v0 ^= v;
            8u64 << 56
        } else {
            let mask: u64 = 1u64.wrapping_shl((n << 3) as u32).wrapping_sub(1);
            (n << 56) | (v & mask)
        };
        v3 ^= b;
        v0 = v0.wrapping_add(v1);
        v1 = v1.rotate_left(13 as u32) ^ v0;
        v0 = v0.rotate_left(32 as u32);
        v2 = v2.wrapping_add(v3);
        v3 = v3.rotate_left(16 as u32) ^ v2;
        v0 = v0.wrapping_add(v3);
        v3 = v3.rotate_left(21 as u32) ^ v0;
        v2 = v2.wrapping_add(v1);
        v1 = v1.rotate_left(17 as u32) ^ v2;
        v2 = v2.rotate_left(32 as u32);
        v0 ^= b;
        v2 ^= 0xff;
        v0 = v0.wrapping_add(v1);
        v1 = v1.rotate_left(13 as u32) ^ v0;
        v0 = v0.rotate_left(32 as u32);
        v2 = v2.wrapping_add(v3);
        v3 = v3.rotate_left(16 as u32) ^ v2;
        v0 = v0.wrapping_add(v3);
        v3 = v3.rotate_left(21 as u32) ^ v0;
        v2 = v2.wrapping_add(v1);
        v1 = v1.rotate_left(17 as u32) ^ v2;
        v2 = v2.rotate_left(32 as u32);
        v0 = v0.wrapping_add(v1);
        v1 = v1.rotate_left(13 as u32) ^ v0;
        v0 = v0.rotate_left(32 as u32);
        v2 = v2.wrapping_add(v3);
        v3 = v3.rotate_left(16 as u32) ^ v2;
        v0 = v0.wrapping_add(v3);
        v3 = v3.rotate_left(21 as u32) ^ v0;
        v2 = v2.wrapping_add(v1);
        v1 = v1.rotate_left(17 as u32) ^ v2;
        v2 = v2.rotate_left(32 as u32);
        v0 = v0.wrapping_add(v1);
        v1 = v1.rotate_left(13 as u32) ^ v0;
        v0 = v0.rotate_left(32 as u32);
        v2 = v2.wrapping_add(v3);
        v3 = v3.rotate_left(16 as u32) ^ v2;
        v0 = v0.wrapping_add(v3);
        v3 = v3.rotate_left(21 as u32) ^ v0;
        v2 = v2.wrapping_add(v1);
        v1 = v1.rotate_left(17 as u32) ^ v2;
        v2 = v2.rotate_left(32 as u32);
        v0 ^ v1 ^ v2 ^ v3
    }
}

// std/crypto/siphash.blood
impl SipKey {
    /// Compute the 64-bit SipHash-2-4 digest of `data` under key `k`.
    #[inline]
    pub fn hash24(self, data: &[u8]) -> u64 {
        rt::crypto::siphash24(self.k0, self.k1, data)
    }
}

// std/crypto/siphash.blood
impl SipKey {
    /// Draw a fresh 128-bit `SipKey` from OS entropy (`std.sys.Random`) and wipe the scratch buffer.
    pub fn random() -> Result<SipKey, Errno> {
        let mut raw = rt::sys::random::bytes(16)?;
        let end_1__ = 'defer_1: {
            if raw.len() != 16 {
                break 'defer_1 Err(Errno { code: libc::EIO });
            }
            let view = &raw[..];
            Ok(SipKey {
                k0: load_u64_le(view, 0),
                k1: load_u64_le(view, 8),
            })
        };
        rt::crypto_volatile_zero_vec_u8(&mut raw);
        end_1__
    }
}
