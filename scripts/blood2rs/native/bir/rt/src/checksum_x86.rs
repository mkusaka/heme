use super::folding::{Kernel, SHUFFLE, block, run};
use core::arch::x86_64::*;

struct X86;

impl Kernel for X86 {
    type Block = __m128i;

    #[inline(always)]
    fn from_bits(bits: u128) -> Self::Block {
        // SAFETY: The x86 vector and u128 accept the same 16 bytes in order.
        unsafe { core::mem::transmute(bits) }
    }

    #[inline(always)]
    fn bits(value: Self::Block) -> u128 {
        // SAFETY: Every bit pattern in this 16-byte integer vector is a u128.
        unsafe { core::mem::transmute(value) }
    }

    #[inline(always)]
    fn fold(x: Self::Block, d: Self::Block, k: (u64, u64)) -> Self::Block {
        // SAFETY: The caller checked PCLMULQDQ and x86-64 always has SSE2.
        unsafe {
            let keys = _mm_set_epi64x(k.1 as i64, k.0 as i64);
            let a = _mm_clmulepi64_si128::<0>(x, keys);
            let b = _mm_clmulepi64_si128::<17>(x, keys);
            _mm_xor_si128(_mm_xor_si128(a, b), d)
        }
    }

    #[inline(always)]
    fn mul(a: u64, b: u64) -> u128 {
        // SAFETY: X86 is entered only after the native CPUID feature check.
        unsafe {
            Self::bits(_mm_clmulepi64_si128::<0>(
                _mm_set_epi64x(0, a as i64),
                _mm_set_epi64x(0, b as i64),
            ))
        }
    }

    #[inline(always)]
    fn tail(acc: Self::Block, last: Self::Block, rem: usize) -> Self::Block {
        let low = Self::from_bits(block(&SHUFFLE[rem..]));
        let high = Self::from_bits(block(&SHUFFLE[16 + rem..]));
        // SAFETY: This tail is selected only by the checked SSSE3 profile.
        // pshufb interprets each high-bit-set lookup index as a zero byte.
        let (upper, lower) = unsafe {
            let mask = _mm_cmpgt_epi8(_mm_setzero_si128(), low);
            let upper = _mm_shuffle_epi8(acc, low);
            let shifted = _mm_shuffle_epi8(acc, high);
            let lower = _mm_or_si128(_mm_and_si128(mask, shifted), _mm_andnot_si128(mask, last));
            (upper, lower)
        };
        Self::fold(upper, lower, (0x1751997d0, 0x0ccaa009e))
    }
}

#[target_feature(enable = "pclmulqdq,ssse3")]
unsafe fn checksum_shuffled(crc: u32, data: &[u8]) -> u32 {
    run::<X86, 8, true>(crc, data)
}

/// Caller has checked PCLMULQDQ and the profile's optional SSSE3 feature.
#[target_feature(enable = "pclmulqdq")]
pub(super) unsafe fn checksum(crc: u32, data: &[u8], shuffle: bool) -> u32 {
    if shuffle {
        // SAFETY: The checked profile requires SSSE3 for this branch.
        unsafe { checksum_shuffled(crc, data) }
    } else {
        run::<X86, 8, false>(crc, data)
    }
}
