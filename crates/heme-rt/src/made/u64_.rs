//! Translated from `std.u64`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bits.blood
/// `x` with its lowest set bit cleared (`blsr`); 0 stays 0, and needs no `@overflow(wrap)`.
#[inline]
pub const fn clear_lowest(x: u64) -> u64 {
    x & x.wrapping_sub(1)
}

// std/bits.blood
/// A mask with bits `0..n` set, or all 64 bits when `n >= 64`.
#[inline]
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
#[inline]
#[cfg(test)]
pub fn bit(x: u64, i: u64) -> bool {
    assert!(i < 64);
    ((x >> i) & 1) != 0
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
