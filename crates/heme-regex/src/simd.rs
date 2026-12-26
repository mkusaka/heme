//! 16-, 32- and 64-byte vectors with the operations Blood's `std.simd` offers. AArch64 and x86-64
//! use their intrinsics; everything else, and `swizzle` on x86-64 without SSSE3, uses plain loops.
use std::ops::{BitAnd, BitOr, BitXor, Not, Shr, Sub};

#[cfg(target_arch = "aarch64")]
mod imp {
    use std::arch::aarch64::*;
    pub(super) type Raw = uint8x16_t;

    // SAFETY (every block here): NEON is part of the AArch64 baseline, and the intrinsics take
    // values only, except for the load, whose array reference is valid for 16 bytes.
    macro_rules! lanes {
        ($($name:ident($($arg:ident),*) = $body:expr;)*) => {$(
            #[inline(always)]
            pub(super) fn $name($($arg: Raw),*) -> Raw {
                // SAFETY: see the note at the top of this module.
                unsafe { $body }
            }
        )*};
    }
    lanes! {
        and(a, b) = vandq_u8(a, b);
        or(a, b) = vorrq_u8(a, b);
        xor(a, b) = veorq_u8(a, b);
        not(a) = vmvnq_u8(a);
        eq(a, b) = vceqq_u8(a, b);
        shr(a, by) = vshlq_u8(a, vnegq_s8(vreinterpretq_s8_u8(by)));
        swizzle(table, index) = vqtbl1q_u8(table, index);
        sub(a, b) = vsubq_u8(a, b);
        add(a, b) = vaddq_u8(a, b);
        sat_sub(a, b) = vqsubq_u8(a, b);
        min(a, b) = vminq_u8(a, b);
        after1(before, a) = vextq_u8::<15>(before, a);
        after2(before, a) = vextq_u8::<14>(before, a);
        ge(a, b) = vcgeq_u8(a, b);
        upper(a) = vcltq_u8(vsubq_u8(a, vdupq_n_u8(b'A')), vdupq_n_u8(26));
    }
    #[inline(always)]
    pub(super) fn load(b: &[u8; 16]) -> Raw {
        // SAFETY: the reference is valid for 16 bytes and the load needs no alignment.
        unsafe { vld1q_u8(b.as_ptr()) }
    }
    #[inline(always)]
    pub(super) fn splat(b: u8) -> Raw {
        // SAFETY: see the note at the top of this module.
        unsafe { vdupq_n_u8(b) }
    }
    #[inline(always)]
    pub(super) fn any(m: Raw) -> bool {
        // SAFETY: see the note at the top of this module.
        unsafe { vmaxvq_u8(m) != 0 }
    }
    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    #[inline(always)]
    pub(super) fn bits16(m: Raw) -> u32 {
        bits64(m, splat(0), splat(0), splat(0)) as u32 & 0xffff
    }
    #[inline(always)]
    pub(super) fn bits32(a: Raw, b: Raw) -> u32 {
        // SAFETY: see the note at the top of this module.
        unsafe {
            let w = load(&BITS);
            let p = vpaddq_u8(vandq_u8(a, w), vandq_u8(b, w));
            let p = vpaddq_u8(p, p);
            vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vpaddq_u8(p, p)))
        }
    }
    #[inline(always)]
    pub(super) fn bits64(a: Raw, b: Raw, c: Raw, d: Raw) -> u64 {
        // SAFETY: see the note at the top of this module.
        unsafe {
            let w = load(&BITS);
            let lo = vpaddq_u8(vandq_u8(a, w), vandq_u8(b, w));
            let hi = vpaddq_u8(vandq_u8(c, w), vandq_u8(d, w));
            let p = vpaddq_u8(lo, hi);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(p, p)))
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use std::arch::x86_64::*;
    pub(super) type Raw = __m128i;

    macro_rules! lanes {
        ($($name:ident($($arg:ident),*) = $body:expr;)*) => {$(
            #[inline(always)]
            pub(super) fn $name($($arg: Raw),*) -> Raw {
                // SAFETY: SSE2 is part of the x86-64 baseline and these take values only.
                unsafe { $body }
            }
        )*};
    }
    lanes! {
        and(a, b) = _mm_and_si128(a, b);
        or(a, b) = _mm_or_si128(a, b);
        xor(a, b) = _mm_xor_si128(a, b);
        not(a) = _mm_xor_si128(a, _mm_set1_epi8(-1));
        eq(a, b) = _mm_cmpeq_epi8(a, b);
        sub(a, b) = _mm_sub_epi8(a, b);
        add(a, b) = _mm_add_epi8(a, b);
        sat_sub(a, b) = _mm_subs_epu8(a, b);
        min(a, b) = _mm_min_epu8(a, b);
        after1(before, a) = _mm_or_si128(_mm_srli_si128::<15>(before), _mm_slli_si128::<1>(a));
        after2(before, a) = _mm_or_si128(_mm_srli_si128::<14>(before), _mm_slli_si128::<2>(a));
        ge(a, b) = _mm_cmpeq_epi8(_mm_max_epu8(a, b), a);
        upper(a) = {
            let from_a = _mm_sub_epi8(a, _mm_set1_epi8(b'A' as i8));
            _mm_cmpeq_epi8(_mm_min_epu8(from_a, _mm_set1_epi8(25)), from_a)
        };
    }
    /// Every lane of `by` holds the same count.
    #[inline(always)]
    pub(super) fn shr(a: Raw, by: Raw) -> Raw {
        // SAFETY: SSE2 is part of the x86-64 baseline and these take values only.
        unsafe {
            let n = _mm_cvtsi128_si32(by) & 7;
            let kept = _mm_set1_epi8((0xffu8 >> n) as i8);
            _mm_and_si128(_mm_srl_epi16(a, _mm_cvtsi32_si128(n)), kept)
        }
    }
    #[inline(always)]
    pub(super) fn swizzle(table: Raw, index: Raw) -> Raw {
        #[cfg(target_feature = "ssse3")]
        // SAFETY: the target feature is enabled for the whole build. Adding 0x70 with saturation
        // sets the top bit of every index above 15, which `pshufb` turns into zero.
        unsafe {
            _mm_shuffle_epi8(table, _mm_adds_epu8(index, _mm_set1_epi8(0x70)))
        }
        #[cfg(not(target_feature = "ssse3"))]
        {
            let (t, i) = (to_array(table), to_array(index));
            load(&i.map(|k| if k < 16 { t[k as usize] } else { 0 }))
        }
    }
    #[cfg(not(target_feature = "ssse3"))]
    fn to_array(v: Raw) -> [u8; 16] {
        let mut out = [0; 16];
        // SAFETY: `out` is valid for 16 bytes and the store needs no alignment.
        unsafe { _mm_storeu_si128(out.as_mut_ptr().cast(), v) };
        out
    }
    #[inline(always)]
    pub(super) fn load(b: &[u8; 16]) -> Raw {
        // SAFETY: the reference is valid for 16 bytes and the load needs no alignment.
        unsafe { _mm_loadu_si128(b.as_ptr().cast()) }
    }
    #[inline(always)]
    pub(super) fn splat(b: u8) -> Raw {
        // SAFETY: SSE2 is part of the x86-64 baseline and this takes a value only.
        unsafe { _mm_set1_epi8(b as i8) }
    }
    #[inline(always)]
    pub(super) fn any(m: Raw) -> bool {
        bits16(m) != 0
    }
    #[inline(always)]
    pub(super) fn bits16(m: Raw) -> u32 {
        // SAFETY: SSE2 is part of the x86-64 baseline and this takes a value only.
        unsafe { _mm_movemask_epi8(m) as u32 }
    }
    #[inline(always)]
    pub(super) fn bits32(a: Raw, b: Raw) -> u32 {
        bits16(a) | bits16(b) << 16
    }
    #[inline(always)]
    pub(super) fn bits64(a: Raw, b: Raw, c: Raw, d: Raw) -> u64 {
        bits32(a, b) as u64 | (bits32(c, d) as u64) << 32
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod imp {
    pub(super) type Raw = [u8; 16];

    fn zip(a: Raw, b: Raw, f: impl Fn(u8, u8) -> u8) -> Raw {
        std::array::from_fn(|i| f(a[i], b[i]))
    }
    pub(super) fn and(a: Raw, b: Raw) -> Raw {
        zip(a, b, |x, y| x & y)
    }
    pub(super) fn or(a: Raw, b: Raw) -> Raw {
        zip(a, b, |x, y| x | y)
    }
    pub(super) fn xor(a: Raw, b: Raw) -> Raw {
        zip(a, b, |x, y| x ^ y)
    }
    pub(super) fn not(a: Raw) -> Raw {
        a.map(|x| !x)
    }
    pub(super) fn eq(a: Raw, b: Raw) -> Raw {
        zip(a, b, |x, y| if x == y { 255 } else { 0 })
    }
    pub(super) fn sub(a: Raw, b: Raw) -> Raw {
        zip(a, b, u8::wrapping_sub)
    }
    pub(super) fn add(a: Raw, b: Raw) -> Raw {
        zip(a, b, u8::wrapping_add)
    }
    pub(super) fn sat_sub(a: Raw, b: Raw) -> Raw {
        zip(a, b, u8::saturating_sub)
    }
    pub(super) fn min(a: Raw, b: Raw) -> Raw {
        zip(a, b, u8::min)
    }
    pub(super) fn after1(before: Raw, a: Raw) -> Raw {
        std::array::from_fn(|i| if i < 1 { before[15] } else { a[i - 1] })
    }
    pub(super) fn after2(before: Raw, a: Raw) -> Raw {
        std::array::from_fn(|i| if i < 2 { before[14 + i] } else { a[i - 2] })
    }
    pub(super) fn ge(a: Raw, b: Raw) -> Raw {
        zip(a, b, |x, y| if x >= y { 255 } else { 0 })
    }
    pub(super) fn shr(a: Raw, by: Raw) -> Raw {
        zip(a, by, |x, n| x >> (n & 7))
    }
    pub(super) fn swizzle(table: Raw, index: Raw) -> Raw {
        index.map(|k| if k < 16 { table[k as usize] } else { 0 })
    }
    pub(super) fn upper(a: Raw) -> Raw {
        a.map(|x| if x.is_ascii_uppercase() { 255 } else { 0 })
    }
    pub(super) fn load(b: &[u8; 16]) -> Raw {
        *b
    }
    pub(super) fn splat(b: u8) -> Raw {
        [b; 16]
    }
    pub(super) fn any(m: Raw) -> bool {
        m != [0; 16]
    }
    pub(super) fn bits16(m: Raw) -> u32 {
        (0..16).map(|i| u32::from(m[i] >> 7) << i).sum()
    }
    pub(super) fn bits32(a: Raw, b: Raw) -> u32 {
        bits16(a) | bits16(b) << 16
    }
    pub(super) fn bits64(a: Raw, b: Raw, c: Raw, d: Raw) -> u64 {
        bits32(a, b) as u64 | (bits32(c, d) as u64) << 32
    }
}

#[derive(Clone, Copy, Debug)]
pub struct U8x16(imp::Raw);
/// Lanes that are all ones or all zeros.
#[derive(Clone, Copy, Debug)]
pub struct M8x16(imp::Raw);

macro_rules! bit_ops {
    ($($t:ident)*) => {$(
        impl BitAnd for $t {
            type Output = $t;
            #[inline(always)]
            fn bitand(self, o: $t) -> $t {
                $t(imp::and(self.0, o.0))
            }
        }
        impl BitOr for $t {
            type Output = $t;
            #[inline(always)]
            fn bitor(self, o: $t) -> $t {
                $t(imp::or(self.0, o.0))
            }
        }
        impl BitXor for $t {
            type Output = $t;
            #[inline(always)]
            fn bitxor(self, o: $t) -> $t {
                $t(imp::xor(self.0, o.0))
            }
        }
        impl Not for $t {
            type Output = $t;
            #[inline(always)]
            fn not(self) -> $t {
                $t(imp::not(self.0))
            }
        }
    )*};
}
bit_ops!(U8x16 M8x16);

impl Shr for U8x16 {
    type Output = U8x16;
    /// Shifts each lane; every lane of `by` must hold the same count below 8.
    #[inline(always)]
    fn shr(self, by: U8x16) -> U8x16 {
        U8x16(imp::shr(self.0, by.0))
    }
}

impl Sub for U8x16 {
    type Output = U8x16;
    /// Wraps in each lane.
    #[inline(always)]
    fn sub(self, o: U8x16) -> U8x16 {
        U8x16(imp::sub(self.0, o.0))
    }
}

impl U8x16 {
    /// The 16 bytes at `at`; panics when they run past `d`.
    #[inline(always)]
    pub fn load(d: &[u8], at: usize) -> U8x16 {
        U8x16(imp::load(d[at..at + 16].first_chunk().unwrap()))
    }
    #[inline(always)]
    pub fn from_array(b: [u8; 16]) -> U8x16 {
        U8x16(imp::load(&b))
    }
    #[inline(always)]
    pub fn splat(b: u8) -> U8x16 {
        U8x16(imp::splat(b))
    }
    /// Looks each lane of `index` up in this table; an index above 15 gives 0.
    #[inline(always)]
    pub fn swizzle(self, index: U8x16) -> U8x16 {
        U8x16(imp::swizzle(self.0, index.0))
    }
    /// Lowers `A..=Z`; other bytes stay.
    #[inline(always)]
    pub fn to_ascii_lower(self) -> U8x16 {
        self | (U8x16(imp::upper(self.0)) & U8x16::splat(0x20))
    }
    #[inline(always)]
    pub fn eq(self, o: impl Into<U8x16>) -> M8x16 {
        M8x16(imp::eq(self.0, o.into().0))
    }
    #[inline(always)]
    pub fn ge(self, o: impl Into<U8x16>) -> M8x16 {
        M8x16(imp::ge(self.0, o.into().0))
    }
}

impl M8x16 {
    #[inline(always)]
    pub fn any(self) -> bool {
        imp::any(self.0)
    }
    #[inline(always)]
    pub fn bitmask(self) -> u32 {
        imp::bits16(self.0)
    }
}

macro_rules! doubled {
    ($wide:ident, $mask:ident, $half:ident, $half_mask:ident, $n:literal, $h:literal) => {
        #[derive(Clone, Copy, Debug)]
        pub struct $wide($half, $half);
        #[derive(Clone, Copy, Debug)]
        pub struct $mask($half_mask, $half_mask);
        doubled!(@ops $wide);
        doubled!(@ops $mask);
        impl Shr for $wide {
            type Output = $wide;
            #[inline(always)]
            fn shr(self, by: $wide) -> $wide {
                $wide(self.0 >> by.0, self.1 >> by.1)
            }
        }
        impl Sub for $wide {
            type Output = $wide;
            #[inline(always)]
            fn sub(self, o: $wide) -> $wide {
                $wide(self.0 - o.0, self.1 - o.1)
            }
        }
        impl $wide {
            /// The bytes at `at`; panics when they run past `d`.
            #[inline(always)]
            pub fn load(d: &[u8], at: usize) -> $wide {
                let w: &[u8; $n] = d[at..at + $n].first_chunk().unwrap();
                $wide($half::load(w, 0), $half::load(w, $h))
            }
            #[inline(always)]
            pub fn from_array(b: [u8; $n]) -> $wide {
                $wide::load(&b, 0)
            }
            #[inline(always)]
            pub fn splat(b: u8) -> $wide {
                $wide($half::splat(b), $half::splat(b))
            }
            /// Looks lanes up 16 at a time, each block in its own 16-byte table.
            #[inline(always)]
            pub fn swizzle(self, index: $wide) -> $wide {
                $wide(self.0.swizzle(index.0), self.1.swizzle(index.1))
            }
            #[inline(always)]
            pub fn eq(self, o: impl Into<$wide>) -> $mask {
                let o = o.into();
                $mask(self.0.eq(o.0), self.1.eq(o.1))
            }
            #[inline(always)]
            pub fn ge(self, o: impl Into<$wide>) -> $mask {
                let o = o.into();
                $mask(self.0.ge(o.0), self.1.ge(o.1))
            }
        }
        impl $mask {
            #[inline(always)]
            pub fn any(self) -> bool {
                (self.0 | self.1).any()
            }
        }
    };
    (@ops $t:ident) => {
        impl BitAnd for $t {
            type Output = $t;
            #[inline(always)]
            fn bitand(self, o: $t) -> $t {
                $t(self.0 & o.0, self.1 & o.1)
            }
        }
        impl BitOr for $t {
            type Output = $t;
            #[inline(always)]
            fn bitor(self, o: $t) -> $t {
                $t(self.0 | o.0, self.1 | o.1)
            }
        }
        impl BitXor for $t {
            type Output = $t;
            #[inline(always)]
            fn bitxor(self, o: $t) -> $t {
                $t(self.0 ^ o.0, self.1 ^ o.1)
            }
        }
        impl Not for $t {
            type Output = $t;
            #[inline(always)]
            fn not(self) -> $t {
                $t(!self.0, !self.1)
            }
        }
    };
}
doubled!(U8x32, M8x32, U8x16, M8x16, 32, 16);
doubled!(U8x64, M8x64, U8x32, M8x32, 64, 32);

impl M8x32 {
    #[inline(always)]
    pub fn bitmask(self) -> u32 {
        imp::bits32(self.0.0, self.1.0)
    }
}
impl M8x64 {
    #[inline(always)]
    pub fn bitmask(self) -> usize {
        imp::bits64(self.0.0.0, self.0.1.0, self.1.0.0, self.1.1.0) as usize
    }
}

impl std::ops::BitAndAssign for M8x32 {
    #[inline(always)]
    fn bitand_assign(&mut self, o: M8x32) {
        *self = *self & o;
    }
}
impl std::ops::BitOrAssign for M8x32 {
    #[inline(always)]
    fn bitor_assign(&mut self, o: M8x32) {
        *self = *self | o;
    }
}

macro_rules! from_byte {
    ($($t:ident)*) => {$(
        impl From<u8> for $t {
            #[inline(always)]
            fn from(b: u8) -> $t {
                $t::splat(b)
            }
        }
    )*};
}
from_byte!(U8x16 U8x32 U8x64);

impl std::ops::Add for U8x32 {
    type Output = U8x32;
    /// Wraps in each lane.
    #[inline(always)]
    fn add(self, o: U8x32) -> U8x32 {
        U8x32(
            U8x16(imp::add(self.0.0, o.0.0)),
            U8x16(imp::add(self.1.0, o.1.0)),
        )
    }
}

impl std::ops::AddAssign for U8x32 {
    #[inline(always)]
    fn add_assign(&mut self, o: U8x32) {
        *self = *self + o;
    }
}

impl M8x32 {
    /// The lanes of `yes` where the mask is set and those of `no` elsewhere.
    #[inline(always)]
    pub fn select(self, yes: U8x32, no: U8x32) -> U8x32 {
        let m = U8x32(U8x16(self.0.0), U8x16(self.1.0));
        (m & yes) | (!m & no)
    }
}

impl U8x32 {
    #[inline(always)]
    pub fn to_array(self) -> [u8; 32] {
        let mut out = [0; 32];
        for (half, v) in out.as_chunks_mut::<16>().0.iter_mut().zip([self.0, self.1]) {
            // SAFETY: a raw vector is 16 initialized bytes, and every byte pattern is a `[u8; 16]`.
            half.copy_from_slice(&unsafe { std::mem::transmute::<imp::Raw, [u8; 16]>(v.0) });
        }
        out
    }
    /// Subtracts in each lane and stops at zero.
    #[inline(always)]
    pub fn sat_sub(self, o: U8x32) -> U8x32 {
        U8x32(
            U8x16(imp::sat_sub(self.0.0, o.0.0)),
            U8x16(imp::sat_sub(self.1.0, o.1.0)),
        )
    }
    #[inline(always)]
    pub fn min(self, o: U8x32) -> U8x32 {
        U8x32(
            U8x16(imp::min(self.0.0, o.0.0)),
            U8x16(imp::min(self.1.0, o.1.0)),
        )
    }
    /// The bytes one earlier in the text, where `before` is the block before this one.
    #[inline(always)]
    pub fn after1(self, before: U8x32) -> U8x32 {
        U8x32(
            U8x16(imp::after1(before.1.0, self.0.0)),
            U8x16(imp::after1(self.0.0, self.1.0)),
        )
    }
    /// The bytes two earlier in the text, where `before` is the block before this one.
    #[inline(always)]
    pub fn after2(self, before: U8x32) -> U8x32 {
        U8x32(
            U8x16(imp::after2(before.1.0, self.0.0)),
            U8x16(imp::after2(self.0.0, self.1.0)),
        )
    }
    /// Lowers `A..=Z`; other bytes stay.
    #[inline(always)]
    pub fn to_ascii_lower(self) -> U8x32 {
        U8x32(self.0.to_ascii_lower(), self.1.to_ascii_lower())
    }
}

macro_rules! orderings {
    ($($t:ident $m:ident)*) => {$(
        impl $t {
            #[inline(always)]
            pub fn le(self, o: impl Into<$t>) -> $m {
                o.into().ge(self)
            }
            #[inline(always)]
            pub fn lt(self, o: impl Into<$t>) -> $m {
                !self.ge(o)
            }
            #[inline(always)]
            pub fn gt(self, o: impl Into<$t>) -> $m {
                !self.le(o)
            }
        }
    )*};
}
orderings!(U8x16 M8x16 U8x32 M8x32 U8x64 M8x64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_byte_operations_match_plain_loops() {
        let a: [u8; 32] = std::array::from_fn(|i| (i * 37 + 11) as u8);
        let b: [u8; 32] = std::array::from_fn(|i| (i * 101 + 200) as u8);
        let (x, y) = (U8x32::from_array(a), U8x32::from_array(b));
        let each = |f: fn(u8, u8) -> u8| std::array::from_fn::<u8, 32, _>(|i| f(a[i], b[i]));
        assert_eq!(x.to_array(), a);
        assert_eq!((x + y).to_array(), each(u8::wrapping_add));
        assert_eq!(x.sat_sub(y).to_array(), each(u8::saturating_sub));
        assert_eq!(x.min(y).to_array(), each(u8::min));
        assert_eq!(x.lt(y).select(x, y).to_array(), each(u8::min));
        let joined = [a, b].concat();
        assert_eq!(y.after1(x).to_array()[..], joined[31..63]);
        assert_eq!(y.after2(x).to_array()[..], joined[30..62]);
    }
}
