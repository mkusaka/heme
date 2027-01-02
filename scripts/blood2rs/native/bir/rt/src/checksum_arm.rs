use super::folding::{Kernel, SHUFFLE, block, run};
use core::arch::aarch64::*;

pub(super) fn has_pmull() -> bool {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        use core::ffi::c_ulong;
        use std::sync::OnceLock;
        unsafe extern "C" {
            fn getauxval(word: c_ulong) -> c_ulong;
        }
        static PMULL: OnceLock<bool> = OnceLock::new();
        *PMULL.get_or_init(|| {
            // SAFETY: AT_HWCAP (16) reads one word from libc's process aux vector.
            (unsafe { getauxval(16) } & 16) != 0
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        cfg!(target_vendor = "apple")
    }
}

struct Arm;

impl Kernel for Arm {
    type Block = uint8x16_t;

    #[inline(always)]
    fn from_bits(bits: u128) -> Self::Block {
        // SAFETY: Both types are 16 bytes and accept all bit patterns. The
        // selected AArch64 target uses the little-endian lane layout.
        unsafe { core::mem::transmute(bits) }
    }

    #[inline(always)]
    fn bits(value: Self::Block) -> u128 {
        // SAFETY: The NEON vector is exactly one little-endian u128 bit pattern.
        unsafe { core::mem::transmute(value) }
    }

    #[inline(always)]
    fn fold(x: Self::Block, d: Self::Block, k: (u64, u64)) -> Self::Block {
        let x = Self::bits(x);
        Self::from_bits(Self::mul(x as u64, k.0) ^ Self::mul((x >> 64) as u64, k.1) ^ Self::bits(d))
    }

    #[inline(always)]
    fn mul(a: u64, b: u64) -> u128 {
        // SAFETY: Arm is private to checksum(), which is entered only under
        // the native profile's PMULL guarantee or successful runtime probe.
        unsafe { vmull_p64(a, b) }
    }

    #[inline(always)]
    fn tail(acc: Self::Block, last: Self::Block, rem: usize) -> Self::Block {
        let low = Self::from_bits(block(&SHUFFLE[rem..]));
        let high = Self::from_bits(block(&SHUFFLE[16 + rem..]));
        // SAFETY: This kernel is called with NEON enabled. Both indices are
        // full 16-byte vectors; TBL supplies zero for an index past the table.
        let (upper, lower) = unsafe {
            let mask = vcltq_s8(vreinterpretq_s8_u8(low), vdupq_n_s8(0));
            let upper = vqtbl1q_u8(acc, low);
            let lower = vbslq_u8(mask, vqtbl1q_u8(acc, high), last);
            (upper, lower)
        };
        Self::fold(upper, lower, (0x1751997d0, 0x0ccaa009e))
    }
}

/// Caller has the selected AArch64 crypto/NEON contract.
#[target_feature(enable = "neon,aes")]
pub(super) unsafe fn checksum(crc: u32, data: &[u8], shuffle: bool) -> u32 {
    if shuffle {
        run::<Arm, 16, true>(crc, data)
    } else {
        run::<Arm, 16, false>(crc, data)
    }
}
