//! Fixed-width lanes the optimizer maps onto vector registers.

use std::ops::{Add, BitAnd, BitOr, Mul, Sub};

macro_rules! lanes {
    ($name:ident, $t:ty, $n:literal, $mask:ident) => {
        #[derive(Clone, Copy, Debug)]
        pub struct $name(pub [$t; $n]);

        #[derive(Clone, Copy, Debug)]
        pub struct $mask(pub [bool; $n]);

        impl $mask {
            /// One bit per lane, lane 0 lowest.
            #[inline(always)]
            pub fn bitmask(self) -> u32 {
                let mut m = 0;
                for i in 0..$n {
                    m |= u32::from(self.0[i]) << i;
                }
                m
            }
        }
        impl BitAnd for $mask {
            type Output = Self;
            #[inline(always)]
            fn bitand(self, o: Self) -> Self {
                Self(std::array::from_fn(|i| self.0[i] & o.0[i]))
            }
        }
        impl BitOr for $mask {
            type Output = Self;
            #[inline(always)]
            fn bitor(self, o: Self) -> Self {
                Self(std::array::from_fn(|i| self.0[i] | o.0[i]))
            }
        }

        impl $name {
            #[inline(always)]
            pub fn splat(v: $t) -> Self {
                Self([v; $n])
            }
            #[inline(always)]
            pub fn load_slice(b: &[$t], at: u64) -> Self {
                Self(*b[at as usize..].first_chunk().expect("load past the end"))
            }
            #[inline(always)]
            fn zip(self, o: Self, f: impl Fn($t, $t) -> $t) -> Self {
                Self(std::array::from_fn(|i| f(self.0[i], o.0[i])))
            }
            #[inline(always)]
            fn test(self, o: Self, f: impl Fn($t, $t) -> bool) -> $mask {
                $mask(std::array::from_fn(|i| f(self.0[i], o.0[i])))
            }
            #[inline(always)]
            pub fn eq_lanes(self, o: Self) -> $mask {
                self.test(o, |a, b| a == b)
            }
            #[inline(always)]
            pub fn ne_lanes(self, o: Self) -> $mask {
                self.test(o, |a, b| a != b)
            }
            #[inline(always)]
            pub fn le_lanes(self, o: Self) -> $mask {
                self.test(o, |a, b| a <= b)
            }
            #[inline(always)]
            pub fn lt_lanes(self, o: Self) -> $mask {
                self.test(o, |a, b| a < b)
            }
            #[inline(always)]
            pub fn ge_lanes(self, o: Self) -> $mask {
                self.test(o, |a, b| a >= b)
            }
            /// `yes` where the mask is set, `no` elsewhere.
            #[inline(always)]
            pub fn select(m: $mask, yes: Self, no: Self) -> Self {
                Self(std::array::from_fn(
                    |i| if m.0[i] { yes.0[i] } else { no.0[i] },
                ))
            }
            /// The wrapping sum of every lane.
            #[inline(always)]
            pub fn reduce_add(self) -> $t {
                self.0.iter().fold(0, |a, &b| a.wrapping_add(b))
            }
        }

        impl Add for $name {
            type Output = Self;
            #[inline(always)]
            fn add(self, o: Self) -> Self {
                self.zip(o, <$t>::wrapping_add)
            }
        }
        impl Sub for $name {
            type Output = Self;
            #[inline(always)]
            fn sub(self, o: Self) -> Self {
                self.zip(o, <$t>::wrapping_sub)
            }
        }
        impl Mul for $name {
            type Output = Self;
            #[inline(always)]
            fn mul(self, o: Self) -> Self {
                self.zip(o, <$t>::wrapping_mul)
            }
        }
        impl BitOr for $name {
            type Output = Self;
            #[inline(always)]
            fn bitor(self, o: Self) -> Self {
                self.zip(o, |a, b| a | b)
            }
        }
    };
}
lanes!(U8x32, u8, 32, M8x32);
lanes!(U8x16, u8, 16, M8x16);
lanes!(U32x8, u32, 8, M32x8);

macro_rules! byte_lanes {
    ($($name:ident),*) => {$(
        impl $name {
            #[inline(always)]
            pub fn load(b: &[u8], at: u64) -> Self {
                Self::load_slice(b, at)
            }
            #[inline(always)]
            pub fn store(self, b: &mut [u8], at: u64) {
                *b[at as usize..].first_chunk_mut().expect("store past the end") = self.0;
            }
            #[inline(always)]
            pub fn to_ascii_lower(self) -> Self {
                Self(self.0.map(|b| b.to_ascii_lowercase()))
            }
        }
    )*};
}
byte_lanes!(U8x32, U8x16);

impl U32x8 {
    /// Eight little-endian words from the bytes at `at`.
    #[inline(always)]
    pub fn load(b: &[u8], at: u64) -> Self {
        let b: &[u8; 32] = b[at as usize..].first_chunk().expect("load past the end");
        Self(std::array::from_fn(|i| {
            u32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
        }))
    }
}
