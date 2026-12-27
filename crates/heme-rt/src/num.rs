//! `std.num`: what has no body in Blood.
pub use crate::made::num::*;

/// The high 64 bits of a product.
#[inline(always)]
pub fn mul_hi(a: u64, b: u64) -> u64 {
    ((u128::from(a) * u128::from(b)) >> 64) as u64
}
