//! Translated from `std.u8`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
#[inline]
pub fn isqrt(n: u8) -> u8 {
    rt::u64_::isqrt((n as u64)) as u8
}
