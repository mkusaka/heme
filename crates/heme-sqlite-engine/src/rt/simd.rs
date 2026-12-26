//! The vectors of Blood's `std.simd` the engine is written against, on top of `heme_simd`.
//!
//! The names and the `u64` offsets are the ones the translated code uses.

use std::ops::{Add, BitAnd, BitOr, Mul, Sub};

macro_rules! byte_lanes {
    ($($name:ident $mask:ident;)*) => {$(
        #[derive(Clone, Copy, Debug)]
        pub struct $name(heme_simd::$name);

        #[derive(Clone, Copy, Debug)]
        pub struct $mask(heme_simd::$mask);

        impl $mask {
            /// One bit per lane, lane 0 lowest.
            #[inline(always)]
            pub fn bitmask(self) -> u32 {
                self.0.bitmask()
            }
        }
        impl BitAnd for $mask {
            type Output = Self;
            #[inline(always)]
            fn bitand(self, o: Self) -> Self {
                Self(self.0 & o.0)
            }
        }
        impl BitOr for $mask {
            type Output = Self;
            #[inline(always)]
            fn bitor(self, o: Self) -> Self {
                Self(self.0 | o.0)
            }
        }

        impl $name {
            #[inline(always)]
            pub fn splat(v: u8) -> Self {
                Self(heme_simd::$name::splat(v))
            }
            #[inline(always)]
            pub fn load(b: &[u8], at: u64) -> Self {
                Self(heme_simd::$name::load(b, at as usize))
            }
            #[inline(always)]
            pub fn load_slice(b: &[u8], at: u64) -> Self {
                Self::load(b, at)
            }
            #[inline(always)]
            pub fn store(self, b: &mut [u8], at: u64) {
                self.0.store(b, at as usize);
            }
            #[inline(always)]
            pub fn eq_lanes(self, o: Self) -> $mask {
                $mask(self.0.eq(o.0))
            }
            #[inline(always)]
            pub fn ne_lanes(self, o: Self) -> $mask {
                $mask(!self.0.eq(o.0))
            }
            #[inline(always)]
            pub fn le_lanes(self, o: Self) -> $mask {
                $mask(self.0.le(o.0))
            }
            #[inline(always)]
            pub fn lt_lanes(self, o: Self) -> $mask {
                $mask(self.0.lt(o.0))
            }
            #[inline(always)]
            pub fn ge_lanes(self, o: Self) -> $mask {
                $mask(self.0.ge(o.0))
            }
            /// `yes` where the mask is set, `no` elsewhere.
            #[inline(always)]
            pub fn select(m: $mask, yes: Self, no: Self) -> Self {
                Self(m.0.select(yes.0, no.0))
            }
            /// The wrapping sum of every lane.
            #[inline(always)]
            pub fn reduce_add(self) -> u8 {
                self.0.reduce_add()
            }
            #[inline(always)]
            pub fn to_ascii_lower(self) -> Self {
                Self(self.0.to_ascii_lower())
            }
        }

        impl Add for $name {
            type Output = Self;
            #[inline(always)]
            fn add(self, o: Self) -> Self {
                Self(self.0 + o.0)
            }
        }
        impl Sub for $name {
            type Output = Self;
            #[inline(always)]
            fn sub(self, o: Self) -> Self {
                Self(self.0 - o.0)
            }
        }
        impl BitOr for $name {
            type Output = Self;
            #[inline(always)]
            fn bitor(self, o: Self) -> Self {
                Self(self.0 | o.0)
            }
        }
    )*};
}
byte_lanes! {
    U8x32 M8x32;
    U8x16 M8x16;
}

/// Eight words. Sums and products wrap.
#[derive(Clone, Copy, Debug)]
pub struct U32x8(heme_simd::U32x8);

impl U32x8 {
    #[inline(always)]
    pub fn splat(v: u32) -> Self {
        Self(heme_simd::U32x8::splat(v))
    }
    #[inline(always)]
    pub fn load_slice(b: &[u32], at: u64) -> Self {
        Self(heme_simd::U32x8::load(b, at as usize))
    }
    /// Eight little-endian words from the bytes at `at`.
    #[inline(always)]
    pub fn load(b: &[u8], at: u64) -> Self {
        Self(heme_simd::U32x8::load_bytes(b, at as usize))
    }
    /// The wrapping sum of every lane.
    #[inline(always)]
    pub fn reduce_add(self) -> u32 {
        self.0.reduce_add()
    }
}
impl Add for U32x8 {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        Self(self.0 + o.0)
    }
}
impl Mul for U32x8 {
    type Output = Self;
    #[inline(always)]
    fn mul(self, o: Self) -> Self {
        Self(self.0 * o.0)
    }
}

/// The first place in `$d[$from..$to]` where the lanes `$v` hit, or `$to`. `$c` is the same
/// test for one byte.
macro_rules! search {
    ($d:expr, $from:expr, $to:expr, $v:ident => $hit:expr, $c:ident => $one:expr) => {{
        let d: &[u8] = &$d[..$to as usize];
        let mut i = $from as usize;
        // Finding a near hit costs less than setting up the vectors.
        let near = d.len().min(i.saturating_add(8));
        loop {
            if i >= near {
                break;
            }
            let $c = d[i];
            if $one {
                return i as u64;
            }
            i += 1;
        }
        while d.len() - i >= 64 {
            let $v = heme_simd::U8x64::load(d, i);
            let hit = $hit;
            if hit.any() {
                return i as u64 + u64::from(hit.bitmask().trailing_zeros());
            }
            i += 64;
        }
        while d.len() - i >= 16 {
            let $v = heme_simd::U8x16::load(d, i);
            let hit = $hit.bitmask();
            if hit != 0 {
                return i as u64 + u64::from(hit.trailing_zeros());
            }
            i += 16;
        }
        while i < d.len() {
            let $c = d[i];
            if $one {
                break;
            }
            i += 1;
        }
        i as u64
    }};
}
pub(crate) use search;

#[cfg(test)]
mod tests {
    use super::*;

    /// Every byte against bytes at both ends of the ranges the engine compares with.
    #[test]
    fn lanes_agree_with_bytes() {
        const EDGES: [u8; 13] = [0, 1, 26, 64, 65, 90, 91, 97, 122, 123, 127, 128, 255];
        let all: Vec<u8> = (0..=255).collect();
        for at in (0..=224).step_by(7) {
            let v = U8x32::load(&all, at);
            let lane = |i: usize| all[at as usize + i];
            for y in EDGES {
                let w = U8x32::splat(y);
                let bits =
                    |f: &dyn Fn(u8) -> bool| (0..32).fold(0, |m, i| m | u32::from(f(lane(i))) << i);
                assert_eq!(v.eq_lanes(w).bitmask(), bits(&|x| x == y));
                assert_eq!(v.ne_lanes(w).bitmask(), bits(&|x| x != y));
                assert_eq!(v.le_lanes(w).bitmask(), bits(&|x| x <= y));
                assert_eq!(v.lt_lanes(w).bitmask(), bits(&|x| x < y));
                assert_eq!(v.ge_lanes(w).bitmask(), bits(&|x| x >= y));
                let bytes = |v: U8x32| {
                    let mut b = [0; 32];
                    v.store(&mut b, 0);
                    b
                };
                let each = |f: &dyn Fn(u8) -> u8| std::array::from_fn(|i| f(lane(i)));
                assert_eq!(bytes(v + w), each(&|x| x.wrapping_add(y)));
                assert_eq!(bytes(v - w), each(&|x| x.wrapping_sub(y)));
                assert_eq!(bytes(v | w), each(&|x| x | y));
                assert_eq!(
                    bytes(U8x32::select(v.lt_lanes(w), v, w)),
                    each(&|x| x.min(y))
                );
                assert_eq!(bytes(v.to_ascii_lower()), each(&|x| x.to_ascii_lowercase()));
            }
        }
    }

    #[test]
    fn words_wrap_like_u32() {
        let bytes: Vec<u8> = (0..80u32).map(|i| (i * 157 + 91) as u8).collect();
        let word = |at: usize| u32::from_le_bytes(*bytes[at..].first_chunk().unwrap());
        for at in 0..40 {
            let (a, b) = (U32x8::load(&bytes, at as u64), U32x8::splat(0x9E37_79B9));
            let sum = |f: &dyn Fn(u32) -> u32| {
                let words = (0..8).map(|i| f(word(at + 4 * i)));
                words.fold(0, u32::wrapping_add)
            };
            assert_eq!(a.reduce_add(), sum(&|x| x));
            assert_eq!((a + b).reduce_add(), sum(&|x| x.wrapping_add(0x9E37_79B9)));
            assert_eq!((a * b).reduce_add(), sum(&|x| x.wrapping_mul(0x9E37_79B9)));
        }
        let words: Vec<u32> = (0..12).map(|i| 1 << (2 * i)).collect();
        assert_eq!(U32x8::load_slice(&words, 3).reduce_add(), 0x0015_5540);
    }
}
