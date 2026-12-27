//! Everything else: one lane after the other.
use crate::raw::{Raw, Two};
use std::array::from_fn;

#[derive(Clone, Copy, Debug)]
pub struct R16([u8; 16]);
pub type R32 = Two<R16>;

fn lane(on: bool) -> u8 {
    if on { 255 } else { 0 }
}

impl R16 {
    fn word(self, i: usize) -> u32 {
        u32::from_ne_bytes(self.0.as_chunks().0[i])
    }
    fn pair32(self, o: R16, f: impl Fn(u32, u32) -> u32) -> R16 {
        R16(from_fn(|i| {
            f(self.word(i / 4), o.word(i / 4)).to_ne_bytes()[i % 4]
        }))
    }
    fn pair(self, o: R16, f: impl Fn(u8, u8) -> u8) -> R16 {
        R16(from_fn(|i| f(self.0[i], o.0[i])))
    }
    fn pair16(self, o: R16, f: impl Fn(i16, i16) -> i16) -> R16 {
        let at = |v: R16, i: usize| i16::from_ne_bytes([v.0[i & !1], v.0[i | 1]]);
        R16(from_fn(|i| f(at(self, i), at(o, i)).to_ne_bytes()[i & 1]))
    }
}

macro_rules! lanes {
    ($($name:ident = $f:expr;)*) => {$(
        fn $name(self, o: R16) -> R16 {
            self.pair(o, $f)
        }
    )*};
}
macro_rules! lanes16 {
    ($($name:ident = $f:expr;)*) => {$(
        fn $name(self, o: R16) -> R16 {
            self.pair16(o, $f)
        }
    )*};
}

impl Raw for R16 {
    const N: usize = 16;
    type Bytes = [u8; 16];
    const ZERO: [u8; 16] = [0; 16];

    unsafe fn load(p: *const u8) -> R16 {
        // SAFETY: the caller promises 16 readable bytes.
        R16(unsafe { p.cast::<[u8; 16]>().read_unaligned() })
    }
    unsafe fn store(self, p: *mut u8) {
        // SAFETY: the caller promises 16 writable bytes.
        unsafe { p.cast::<[u8; 16]>().write_unaligned(self.0) }
    }
    fn splat8(b: u8) -> R16 {
        R16([b; 16])
    }
    fn splat16(v: i16) -> R16 {
        R16(from_fn(|i| v.to_ne_bytes()[i & 1]))
    }
    fn splat32(v: u32) -> R16 {
        R16(from_fn(|i| v.to_ne_bytes()[i & 3]))
    }
    lanes! {
        and = |a, b| a & b;
        or = |a, b| a | b;
        xor = |a, b| a ^ b;
        and_not = |a, b| a & !b;
        add8 = u8::wrapping_add;
        sub8 = u8::wrapping_sub;
        sat_add8 = u8::saturating_add;
        sat_sub8 = u8::saturating_sub;
        shr8_by = |a, b| a >> (b & 7);
        min8 = u8::min;
        max8 = u8::max;
        eq8 = |a, b| lane(a == b);
        ge8 = |a, b| lane(a >= b);
        gt_i8 = |a, b| lane(a as i8 > b as i8);
    }
    lanes16! {
        add16 = i16::wrapping_add;
        sub16 = i16::wrapping_sub;
        mul16 = i16::wrapping_mul;
        shr16_by = |a, n| (a.cast_unsigned() >> n).cast_signed();
        shl16_by = |a, n| a << n;
        min16 = i16::min;
        max16 = i16::max;
        eq16 = |a, b| -i16::from(a == b);
        gt16 = |a, b| -i16::from(a > b);
    }
    fn not(self) -> R16 {
        R16(self.0.map(|b| !b))
    }
    fn select(self, yes: R16, no: R16) -> R16 {
        self.and(yes).or(no.and_not(self))
    }
    fn popcount8(self) -> R16 {
        R16(self.0.map(|b| b.count_ones() as u8))
    }
    fn shr8<const K: i32>(self) -> R16 {
        R16(self.0.map(|b| b >> K))
    }
    fn madd16(self, o: R16) -> R16 {
        let half =
            |w: u32, i: usize| i32::from(i16::from_ne_bytes(w.to_ne_bytes().as_chunks().0[i]));
        self.pair32(o, |a, b| {
            let product = |i| half(a, i) * half(b, i);
            product(0).wrapping_add(product(1)).cast_unsigned()
        })
    }
    fn add32(self, o: R16) -> R16 {
        self.pair32(o, u32::wrapping_add)
    }
    fn sub32(self, o: R16) -> R16 {
        self.pair32(o, u32::wrapping_sub)
    }
    fn shl32_by(self, by: R16) -> R16 {
        self.pair32(by, |a, n| a << n)
    }
    fn shr32_by(self, by: R16) -> R16 {
        self.pair32(by, |a, n| a >> n)
    }
    fn mul32(self, o: R16) -> R16 {
        self.pair32(o, u32::wrapping_mul)
    }
    fn eq32(self, o: R16) -> R16 {
        let same = |i: usize| self.0[i & !3..][..4] == o.0[i & !3..][..4];
        R16(from_fn(|i| lane(same(i))))
    }
    fn swizzle(self, index: R16) -> R16 {
        R16(index
            .0
            .map(|i| self.0.get(usize::from(i)).copied().unwrap_or(0)))
    }
    fn alignr<const K: i32>(prev: R16, cur: R16) -> R16 {
        let k = K as usize;
        R16(from_fn(|i| {
            if k + i < 16 {
                prev.0[k + i]
            } else {
                cur.0[k + i - 16]
            }
        }))
    }
    fn bits(self) -> u64 {
        (0..16).fold(0, |m, i| m | u64::from(self.0[i] >> 7) << i)
    }
    fn bits32(self) -> u32 {
        (0..4).fold(0, |m, i| m | (self.word(i) >> 31) << i)
    }
    fn any(self) -> bool {
        self.0 != [0; 16]
    }
    fn all(self) -> bool {
        !self.0.contains(&0)
    }
    fn sum32(self) -> u32 {
        (0..4).fold(0, |sum, i| sum.wrapping_add(self.word(i)))
    }
    fn sum8(self) -> u64 {
        self.0.iter().map(|b| u64::from(*b)).sum()
    }
    fn count(self) -> usize {
        self.bits().count_ones() as usize
    }
}

/// Both registers, with `b` behind `a`.
pub fn join(a: R16, b: R16) -> R32 {
    Two(a, b)
}

/// The first 16 bytes.
pub fn low(v: R32) -> R16 {
    v.0
}

/// Eight bytes, and eight more behind them.
pub fn halves(a: &[u8; 8], b: &[u8; 8]) -> R16 {
    R16(from_fn(|i| if i < 8 { a[i] } else { b[i - 8] }))
}

/// Every byte in a lane of 16 bits.
pub fn widen8(v: R16) -> R32 {
    let lane = |i: usize| u16::from(v.0[i / 2]).to_ne_bytes()[i % 2];
    Two(R16(from_fn(lane)), R16(from_fn(|i| lane(16 + i))))
}

/// The mask of every byte as the mask of a lane of 16 bits.
pub fn widen_mask8(v: R16) -> R32 {
    Two(
        R16(from_fn(|i| v.0[i / 2])),
        R16(from_fn(|i| v.0[8 + i / 2])),
    )
}
