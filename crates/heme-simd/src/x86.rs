//! x86-64: SSE2 is part of its baseline. A build for a processor with AVX2, such as
//! `-C target-cpu=x86-64-v3`, has registers of 32 bytes.
use crate::raw::Raw;
use std::arch::x86_64::*;

#[derive(Clone, Copy, Debug)]
pub struct R16(__m128i);
#[cfg(not(target_feature = "avx2"))]
pub type R32 = crate::raw::Two<R16>;
#[cfg(target_feature = "avx2")]
#[derive(Clone, Copy, Debug)]
pub struct R32(__m256i);

macro_rules! lanes {
    ($raw:ident: $($name:ident($a:ident $(, $o:ident)*) = $body:expr;)*) => {$(
        #[inline(always)]
        fn $name(self $(, $o: $raw)*) -> $raw {
            let $raw($a) = self;
            $(let $raw($o) = $o;)*
            // SAFETY: the build has the instructions, and only values are used.
            $raw(unsafe { $body })
        }
    )*};
}

/// The mask as a number that the compiler does not look into, as in Blood. LLVM otherwise sees one
/// value for each bit and may carry those from block to block, each in a register of its own.
#[inline(always)]
fn settled(mask: i32) -> u32 {
    #[cfg_attr(miri, expect(unused_mut, reason = "Miri has no assembly"))]
    let mut mask = mask.cast_unsigned();
    #[cfg(not(miri))]
    // SAFETY: there are no instructions, and the register keeps its value.
    unsafe {
        std::arch::asm!("/* {0:e} */", inout(reg) mask, options(pure, nomem, nostack, preserves_flags));
    }
    mask
}

impl Raw for R16 {
    const N: usize = 16;
    type Bytes = [u8; 16];
    const ZERO: [u8; 16] = [0; 16];

    #[inline(always)]
    unsafe fn load(p: *const u8) -> R16 {
        // SAFETY: the caller promises 16 readable bytes.
        R16(unsafe { _mm_loadu_si128(p.cast()) })
    }
    #[inline(always)]
    unsafe fn store(self, p: *mut u8) {
        // SAFETY: the caller promises 16 writable bytes.
        unsafe { _mm_storeu_si128(p.cast(), self.0) }
    }
    #[inline(always)]
    fn splat8(b: u8) -> R16 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        R16(unsafe { _mm_set1_epi8(b as i8) })
    }
    #[inline(always)]
    fn splat16(v: i16) -> R16 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        R16(unsafe { _mm_set1_epi16(v) })
    }
    #[inline(always)]
    fn splat32(v: u32) -> R16 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        R16(unsafe { _mm_set1_epi32(v as i32) })
    }
    lanes! { R16:
        and(a, b) = _mm_and_si128(a, b);
        or(a, b) = _mm_or_si128(a, b);
        xor(a, b) = _mm_xor_si128(a, b);
        and_not(a, b) = _mm_andnot_si128(b, a);
        not(a) = _mm_xor_si128(a, _mm_set1_epi8(-1));
        select(m, a, b) = _mm_or_si128(_mm_and_si128(m, a), _mm_andnot_si128(m, b));
        add8(a, b) = _mm_add_epi8(a, b);
        sub8(a, b) = _mm_sub_epi8(a, b);
        sat_add8(a, b) = _mm_adds_epu8(a, b);
        sat_sub8(a, b) = _mm_subs_epu8(a, b);
        min8(a, b) = _mm_min_epu8(a, b);
        max8(a, b) = _mm_max_epu8(a, b);
        eq8(a, b) = _mm_cmpeq_epi8(a, b);
        ge8(a, b) = _mm_cmpeq_epi8(_mm_max_epu8(a, b), a);
        gt_i8(a, b) = _mm_cmpgt_epi8(a, b);
        // Pairs, then groups of four and of eight bits are added in place.
        popcount8(a) = {
            let part = |v, m: i8| _mm_and_si128(v, _mm_set1_epi8(m));
            let v = _mm_sub_epi8(a, part(_mm_srli_epi16::<1>(a), 0x55));
            let v = _mm_add_epi8(part(v, 0x33), part(_mm_srli_epi16::<2>(v), 0x33));
            part(_mm_add_epi8(v, _mm_srli_epi16::<4>(v)), 15)
        };
        add16(a, b) = _mm_add_epi16(a, b);
        sub16(a, b) = _mm_sub_epi16(a, b);
        mul16(a, b) = _mm_mullo_epi16(a, b);
        shr16_by(a, by) = _mm_srl_epi16(a, _mm_cvtsi32_si128(_mm_cvtsi128_si32(by) & 15));
        shl16_by(a, by) = _mm_sll_epi16(a, _mm_cvtsi32_si128(_mm_cvtsi128_si32(by) & 15));
        madd16(a, b) = _mm_madd_epi16(a, b);
        min16(a, b) = _mm_min_epi16(a, b);
        max16(a, b) = _mm_max_epi16(a, b);
        eq16(a, b) = _mm_cmpeq_epi16(a, b);
        gt16(a, b) = _mm_cmpgt_epi16(a, b);
        eq32(a, b) = _mm_cmpeq_epi32(a, b);
        add32(a, b) = _mm_add_epi32(a, b);
        sub32(a, b) = _mm_sub_epi32(a, b);
        shl32_by(a, by) = _mm_sll_epi32(a, _mm_cvtsi32_si128(_mm_cvtsi128_si32(by) & 31));
        shr32_by(a, by) = _mm_srl_epi32(a, _mm_cvtsi32_si128(_mm_cvtsi128_si32(by) & 31));
    }
    #[inline(always)]
    fn swizzle(self, index: R16) -> R16 {
        if cfg!(target_feature = "ssse3") {
            // Above 15 the highest bit gets set, for which `pshufb` gives 0.
            return self.swizzle_low(index.sat_add8(R16::splat8(0x70)));
        }
        // The baseline has no lookup: all 16 entries are tried, as Blood does it.
        let mut out = R16::splat8(0);
        let mut table = R16::ZERO;
        // SAFETY: the array has room for 16 bytes.
        unsafe { self.store(table.as_mut_ptr()) };
        for (i, b) in table.into_iter().enumerate() {
            out = out.or(index.eq8(R16::splat8(i as u8)).and(R16::splat8(b)));
        }
        out
    }
    #[inline(always)]
    fn swizzle_low(self, index: R16) -> R16 {
        #[cfg(target_feature = "ssse3")]
        // SAFETY: the build has SSSE3.
        return R16(unsafe { _mm_shuffle_epi8(self.0, index.0) });
        #[cfg(not(target_feature = "ssse3"))]
        self.swizzle(index)
    }
    #[inline(always)]
    fn mul32(self, o: R16) -> R16 {
        #[cfg(target_feature = "sse4.1")]
        // SAFETY: the build has SSE4.1.
        return R16(unsafe { _mm_mullo_epi32(self.0, o.0) });
        // The baseline only multiplies every other lane, to 64 bits.
        #[cfg(not(target_feature = "sse4.1"))]
        // SAFETY: SSE2 is part of the x86-64 baseline.
        unsafe {
            let odd = |v| _mm_srli_epi64::<32>(v);
            let (a, b) = (
                _mm_mul_epu32(self.0, o.0),
                _mm_mul_epu32(odd(self.0), odd(o.0)),
            );
            // The lower halves of the products, to the front.
            let low = |v| _mm_shuffle_epi32::<0b10_00>(v);
            R16(_mm_unpacklo_epi32(low(a), low(b)))
        }
    }
    #[inline(always)]
    fn shr8_by(self, by: R16) -> R16 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        unsafe {
            let n = _mm_cvtsi128_si32(by.0) & 7;
            let v = _mm_srl_epi16(self.0, _mm_cvtsi32_si128(n));
            R16(v).and(R16::splat8(0xff >> n))
        }
    }
    #[inline(always)]
    fn shr8<const K: i32>(self) -> R16 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        R16(unsafe { _mm_srli_epi16::<K>(self.0) }).and(R16::splat8(0xff >> K))
    }
    #[inline(always)]
    fn alignr<const K: i32>(prev: R16, cur: R16) -> R16 {
        macro_rules! arms {
            ($($k:literal $rest:literal)*) => {
                match K {
                    0 => prev.0,
                    // SAFETY: SSE2 is part of the x86-64 baseline.
                    $($k => unsafe {
                        _mm_or_si128(_mm_srli_si128::<$k>(prev.0), _mm_slli_si128::<$rest>(cur.0))
                    },)*
                    _ => cur.0,
                }
            };
        }
        R16(arms!(1 15 2 14 3 13 4 12 5 11 6 10 7 9 8 8 9 7 10 6 11 5 12 4 13 3 14 2 15 1))
    }
    #[inline(always)]
    fn bits(self) -> u64 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        settled(unsafe { _mm_movemask_epi8(self.0) }).into()
    }
    #[inline(always)]
    fn bits32(self) -> u32 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        settled(unsafe { _mm_movemask_ps(_mm_castsi128_ps(self.0)) })
    }
    #[inline(always)]
    fn any(self) -> bool {
        self.bits() != 0
    }
    #[inline(always)]
    fn all(self) -> bool {
        self.bits() == 0xffff
    }
    #[inline(always)]
    fn sum8(self) -> u64 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        unsafe {
            let s = _mm_sad_epu8(self.0, _mm_setzero_si128());
            _mm_cvtsi128_si64(_mm_add_epi64(s, _mm_unpackhi_epi64(s, s))) as u64
        }
    }
    #[inline(always)]
    fn sum32(self) -> u32 {
        // SAFETY: SSE2 is part of the x86-64 baseline.
        unsafe {
            let v = _mm_add_epi32(self.0, _mm_shuffle_epi32::<0b01_00_11_10>(self.0));
            let v = _mm_add_epi32(v, _mm_shuffle_epi32::<0b10_11_00_01>(v));
            _mm_cvtsi128_si32(v).cast_unsigned()
        }
    }
    #[inline(always)]
    fn count(self) -> usize {
        self.bits().count_ones() as usize
    }
}

#[cfg(target_feature = "avx2")]
impl Raw for R32 {
    const N: usize = 32;
    type Bytes = [u8; 32];
    const ZERO: [u8; 32] = [0; 32];

    #[inline(always)]
    unsafe fn load(p: *const u8) -> R32 {
        // SAFETY: the build has AVX2, and the caller promises 32 readable bytes.
        R32(unsafe { _mm256_loadu_si256(p.cast()) })
    }
    #[inline(always)]
    unsafe fn store(self, p: *mut u8) {
        // SAFETY: the build has AVX2, and the caller promises 32 writable bytes.
        unsafe { _mm256_storeu_si256(p.cast(), self.0) }
    }
    #[inline(always)]
    fn splat8(b: u8) -> R32 {
        // SAFETY: the build has AVX2.
        R32(unsafe { _mm256_set1_epi8(b as i8) })
    }
    #[inline(always)]
    fn splat16(v: i16) -> R32 {
        // SAFETY: the build has AVX2.
        R32(unsafe { _mm256_set1_epi16(v) })
    }
    #[inline(always)]
    fn splat32(v: u32) -> R32 {
        // SAFETY: the build has AVX2.
        R32(unsafe { _mm256_set1_epi32(v as i32) })
    }
    lanes! { R32:
        and(a, b) = _mm256_and_si256(a, b);
        or(a, b) = _mm256_or_si256(a, b);
        xor(a, b) = _mm256_xor_si256(a, b);
        and_not(a, b) = _mm256_andnot_si256(b, a);
        not(a) = _mm256_xor_si256(a, _mm256_set1_epi8(-1));
        select(m, a, b) = _mm256_blendv_epi8(b, a, m);
        add8(a, b) = _mm256_add_epi8(a, b);
        sub8(a, b) = _mm256_sub_epi8(a, b);
        sat_add8(a, b) = _mm256_adds_epu8(a, b);
        sat_sub8(a, b) = _mm256_subs_epu8(a, b);
        min8(a, b) = _mm256_min_epu8(a, b);
        max8(a, b) = _mm256_max_epu8(a, b);
        eq8(a, b) = _mm256_cmpeq_epi8(a, b);
        ge8(a, b) = _mm256_cmpeq_epi8(_mm256_max_epu8(a, b), a);
        gt_i8(a, b) = _mm256_cmpgt_epi8(a, b);
        popcount8(a) = {
            let part = |v, m: i8| _mm256_and_si256(v, _mm256_set1_epi8(m));
            let v = _mm256_sub_epi8(a, part(_mm256_srli_epi16::<1>(a), 0x55));
            let v = _mm256_add_epi8(part(v, 0x33), part(_mm256_srli_epi16::<2>(v), 0x33));
            part(_mm256_add_epi8(v, _mm256_srli_epi16::<4>(v)), 15)
        };
        add16(a, b) = _mm256_add_epi16(a, b);
        sub16(a, b) = _mm256_sub_epi16(a, b);
        mul16(a, b) = _mm256_mullo_epi16(a, b);
        shr16_by(a, by) = {
            let n = _mm_cvtsi128_si32(_mm256_castsi256_si128(by)) & 15;
            _mm256_srl_epi16(a, _mm_cvtsi32_si128(n))
        };
        shl16_by(a, by) = {
            let n = _mm_cvtsi128_si32(_mm256_castsi256_si128(by)) & 15;
            _mm256_sll_epi16(a, _mm_cvtsi32_si128(n))
        };
        madd16(a, b) = _mm256_madd_epi16(a, b);
        min16(a, b) = _mm256_min_epi16(a, b);
        max16(a, b) = _mm256_max_epi16(a, b);
        eq16(a, b) = _mm256_cmpeq_epi16(a, b);
        gt16(a, b) = _mm256_cmpgt_epi16(a, b);
        eq32(a, b) = _mm256_cmpeq_epi32(a, b);
        add32(a, b) = _mm256_add_epi32(a, b);
        sub32(a, b) = _mm256_sub_epi32(a, b);
        shl32_by(a, by) = {
            let n = _mm_cvtsi128_si32(_mm256_castsi256_si128(by)) & 31;
            _mm256_sll_epi32(a, _mm_cvtsi32_si128(n))
        };
        shr32_by(a, by) = {
            let n = _mm_cvtsi128_si32(_mm256_castsi256_si128(by)) & 31;
            _mm256_srl_epi32(a, _mm_cvtsi32_si128(n))
        };
        mul32(a, b) = _mm256_mullo_epi32(a, b);
        swizzle(t, i) = _mm256_shuffle_epi8(t, _mm256_adds_epu8(i, _mm256_set1_epi8(0x70)));
        swizzle_low(t, i) = _mm256_shuffle_epi8(t, i);
    }
    #[inline(always)]
    fn shr8_by(self, by: R32) -> R32 {
        // SAFETY: the build has AVX2.
        unsafe {
            let n = _mm_cvtsi128_si32(_mm256_castsi256_si128(by.0)) & 7;
            let v = _mm256_srl_epi16(self.0, _mm_cvtsi32_si128(n));
            R32(v).and(R32::splat8(0xff >> n))
        }
    }
    #[inline(always)]
    fn shr8<const K: i32>(self) -> R32 {
        // SAFETY: the build has AVX2.
        R32(unsafe { _mm256_srli_epi16::<K>(self.0) }).and(R32::splat8(0xff >> K))
    }
    #[inline(always)]
    fn alignr<const K: i32>(prev: R32, cur: R32) -> R32 {
        // `vpalignr` works within 16 bytes, so it needs the upper half of `prev` and the lower
        // one of `cur` as well.
        // SAFETY: the build has AVX2.
        let middle = unsafe { _mm256_permute2x128_si256::<0x21>(prev.0, cur.0) };
        macro_rules! arms {
            ($($k:literal $high:literal)*) => {
                match K {
                    0 => prev.0,
                    16 => middle,
                    // SAFETY: the build has AVX2.
                    $($k => unsafe { _mm256_alignr_epi8::<$k>(middle, prev.0) },
                    // SAFETY: the build has AVX2.
                    $high => unsafe { _mm256_alignr_epi8::<$k>(cur.0, middle) },)*
                    _ => cur.0,
                }
            };
        }
        R32(arms!(1 17 2 18 3 19 4 20 5 21 6 22 7 23 8 24 9 25 10 26 11 27 12 28 13 29 14 30 15 31))
    }
    #[inline(always)]
    fn bits(self) -> u64 {
        // SAFETY: the build has AVX2.
        settled(unsafe { _mm256_movemask_epi8(self.0) }).into()
    }
    #[inline(always)]
    fn bits32(self) -> u32 {
        // SAFETY: the build has AVX2.
        settled(unsafe { _mm256_movemask_ps(_mm256_castsi256_ps(self.0)) })
    }
    #[inline(always)]
    fn any(self) -> bool {
        self.bits() != 0
    }
    #[inline(always)]
    fn all(self) -> bool {
        self.bits() == 0xffff_ffff
    }
    #[inline(always)]
    fn sum8(self) -> u64 {
        // SAFETY: the build has AVX2.
        unsafe {
            let s = _mm256_sad_epu8(self.0, _mm256_setzero_si256());
            let s = _mm_add_epi64(_mm256_castsi256_si128(s), _mm256_extracti128_si256::<1>(s));
            _mm_cvtsi128_si64(_mm_add_epi64(s, _mm_unpackhi_epi64(s, s))) as u64
        }
    }
    #[inline(always)]
    fn sum32(self) -> u32 {
        // SAFETY: the build has AVX2.
        let high = R16(unsafe { _mm256_extracti128_si256::<1>(self.0) });
        low(self).add32(high).sum32()
    }
    #[inline(always)]
    fn count(self) -> usize {
        self.bits().count_ones() as usize
    }
}

/// Both registers, with `b` behind `a`.
#[inline(always)]
pub fn join(a: R16, b: R16) -> R32 {
    #[cfg(not(target_feature = "avx2"))]
    return crate::raw::Two(a, b);
    #[cfg(target_feature = "avx2")]
    // SAFETY: the build has AVX2.
    R32(unsafe { _mm256_set_m128i(b.0, a.0) })
}

/// The first 16 bytes.
#[inline(always)]
pub fn low(v: R32) -> R16 {
    #[cfg(not(target_feature = "avx2"))]
    return v.0;
    #[cfg(target_feature = "avx2")]
    // SAFETY: the build has AVX2.
    R16(unsafe { _mm256_castsi256_si128(v.0) })
}

/// Eight bytes, and eight more behind them.
#[inline(always)]
pub fn halves(a: &[u8; 8], b: &[u8; 8]) -> R16 {
    // SAFETY: SSE2 is part of the x86-64 baseline, and both references have 8 bytes.
    unsafe {
        let load = |p: &[u8; 8]| _mm_loadl_epi64(p.as_ptr().cast());
        R16(_mm_unpacklo_epi64(load(a), load(b)))
    }
}

/// Every byte in a lane of 16 bits.
#[inline(always)]
pub fn widen8(v: R16) -> R32 {
    #[cfg(target_feature = "avx2")]
    // SAFETY: the build has AVX2.
    return R32(unsafe { _mm256_cvtepu8_epi16(v.0) });
    #[cfg(not(target_feature = "avx2"))]
    // SAFETY: SSE2 is part of the x86-64 baseline.
    unsafe {
        let zero = _mm_setzero_si128();
        crate::raw::Two(
            R16(_mm_unpacklo_epi8(v.0, zero)),
            R16(_mm_unpackhi_epi8(v.0, zero)),
        )
    }
}

/// The mask of every byte as the mask of a lane of 16 bits.
#[inline(always)]
pub fn widen_mask8(v: R16) -> R32 {
    #[cfg(target_feature = "avx2")]
    // SAFETY: the build has AVX2.
    return R32(unsafe { _mm256_cvtepi8_epi16(v.0) });
    #[cfg(not(target_feature = "avx2"))]
    // SAFETY: SSE2 is part of the x86-64 baseline.
    unsafe {
        crate::raw::Two(
            R16(_mm_unpacklo_epi8(v.0, v.0)),
            R16(_mm_unpackhi_epi8(v.0, v.0)),
        )
    }
}
