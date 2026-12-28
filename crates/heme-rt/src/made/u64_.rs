//! Translated from `std.u64`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bits.blood
/// Adds `a`, `b`, and an incoming carry (`0` when `carry == 0`, else `1`), returning
/// `(low_sum, carry_out)` where `carry_out` is always `0` or `1`.
#[inline]
pub fn add_carry(a: u64, b: u64, carry: u64) -> (u64, u64) {
    let (lo, cout) = rt::carrying_add(a, b, carry != 0);
    let (c, _) = rt::carrying_add(0, 0, cout);
    (lo, c)
}

// std/bits.blood
/// Whether bit `i` (`0..64`, least significant 0) of `x` is set.
#[inline(always)]
pub fn bit(x: u64, i: u64) -> bool {
    assert!(i < 64);
    ((x >> i) & 1) != 0
}

// std/bits.blood
/// `x` with its lowest set bit cleared (`blsr`); 0 stays 0, and needs no `@overflow(wrap)`.
#[inline(always)]
pub const fn clear_lowest(x: u64) -> u64 {
    x & x.wrapping_sub(1)
}

// std/bits.blood
/// Exact `(quotient, remainder)` of `(w.hi * 2^64 + w.lo) / d`, failing `std.DivByZero` when
/// `d == 0` and `std.Overflow` when `w.hi >= d` (quotient would not fit in `u64`).
/// For a full 128-bit quotient when `w.hi >= d`, divide the high half first:
/// `let (q_hi, r_hi) = (w.hi / d, w.hi % d)` then `std.u64.div_rem_wide(std.u64.Wide { hi: r_hi, lo: w.lo }, d)?`.
#[inline]
pub fn div_rem_wide(
    w: rt::u64_::Wide,
    d: u64,
) -> Result<(u64, u64), rt::OneOf2<DivByZero, Overflow>> {
    if d == 0 {
        return Err(rt::OneOf2::A(DivByZero {}));
    }
    if w.hi >= d {
        return Err(rt::OneOf2::B(Overflow {}));
    }
    if w.hi == 0 {
        return Ok((w.lo / d, w.lo % d));
    }
    Ok(rt::div_rem_wide_nonzero_hi(w.hi, w.lo, d))
}

// std/num.blood
/// Floor integer square root `floor(sqrt(n))`. Total over `0..=std.u64.MAX` with no overflow:
/// folds the first Heron step from `2^ceil(bits(n)/2)` into a shift, then steps downward via
/// Heron's method.
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let shift: u64 = (65 - n.leading_zeros() as u64) >> 1u64;
    // n < 2^(2*shift), so n >> shift < 1 << shift and '|' equals the first Heron sum.
    // n < 2^(2*shift), so n >> shift < 1 << shift and '|' equals the first Heron sum.
    let mut x: u64 = ((1u64 << shift) | (n >> shift)) >> 1u64;
    while x > 1 {
        // 2 <= x < 2^32, so x + n / x < 2^32 + 2^63 < 2^64.
        // 2 <= x < 2^32, so x + n / x < 2^32 + 2^63 < 2^64.
        let y: u64 = x.wrapping_add(n / x) >> 1u64;
        if y >= x {
            return x;
        }
        x = y;
    }
    x
}

// std/bits.blood
/// A mask with bits `0..n` set, or all 64 bits when `n >= 64`.
#[inline(always)]
pub fn mask_below(n: u64) -> u64 {
    if n >= 64 {
        0xffff_ffff_ffff_ffff
    } else {
        (1u64 << n) - 1
    }
}

// std/bits.blood
pub fn mul_wide(lhs: u64, rhs: u64) -> rt::u64_::Wide {
    rt::u64_::Wide {
        hi: mul_hi(lhs, rhs),
        lo: lhs.wrapping_mul(rhs),
    }
}

// std/bits.blood
#[inline]
pub const fn reverse_bits(x: u64) -> u64 {
    let mut v: u64 = ((x & 0x5555_5555_5555_5555) << 1) | ((x >> 1) & 0x5555_5555_5555_5555);
    v = ((v & 0x3333_3333_3333_3333) << 2) | ((v >> 2) & 0x3333_3333_3333_3333);
    v = ((v & 0x0f0f_0f0f_0f0f_0f0f) << 4) | ((v >> 4) & 0x0f0f_0f0f_0f0f_0f0f);
    v.swap_bytes()
}

// std/bits.blood
/// Cumulative XOR parity across bits `0..64`: bit `i` is the parity of bits `0..=i` in `x`,
/// turning paired delimiter bits (such as quote masks) into interior region masks.
#[inline]
#[cfg(test)]
pub fn prefix_xor(x: u64) -> u64 {
    rt::clmul_u64(x, 0xffff_ffff_ffff_ffff)
}

// std/bits.blood
/// A `u64`×`u64` product split into its high and low halves: `hi * 2^64 + lo` is the exact
/// product, the closest the language has to a `u128`.
#[derive(Clone, Copy, Debug)]
pub struct Wide {
    pub hi: u64,
    pub lo: u64,
}
