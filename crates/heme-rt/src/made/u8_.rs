//! Translated from `std.u8`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
/// Floor integer square root `floor(sqrt(n))`, exact over `0..=std.u8.MAX`.
#[inline]
pub fn isqrt(n: u8) -> u8 {
    rt::U8_ISQRT[n as u64 as usize]
}
