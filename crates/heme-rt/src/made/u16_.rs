//! Translated from `std.u16`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
#[inline]
pub fn isqrt(n: u16) -> u16 {
    rt::u64_::isqrt((n as u64)) as u16
}
