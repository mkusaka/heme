//! Translated from `std.u16`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
/// Floor integer square root `floor(sqrt(n))`, exact over `0..=std.u16.MAX`.
#[inline]
pub fn isqrt(n: u16) -> u16 {
    // Every u16 is exact in f32 (24-bit significand), and for 1 <= k <= 256 the gap
    // k - sqrt(k^2 - 1) > 1/(2k) >= 2^-9 exceeds f32's 2^-16 ULP below 256.
    // Every u16 is exact in f32 (24-bit significand), and for 1 <= k <= 256 the gap
    // k - sqrt(k^2 - 1) > 1/(2k) >= 2^-9 exceeds f32's 2^-16 ULP below 256.
    (n as f32).sqrt() as u16
}
