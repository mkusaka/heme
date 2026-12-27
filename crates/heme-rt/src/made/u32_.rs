//! Translated from `std.u32`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
#[inline]
pub fn isqrt(n: u32) -> u32 {
    rt::u64_::isqrt((n as u64)) as u32
}
