//! Number parsing and wide multiplication.

use super::ParseError;
pub use super::decimal::decimal_len;

/// The high 64 bits of a 128-bit product.
#[inline(always)]
pub fn mul_hi(a: u64, b: u64) -> u64 {
    ((u128::from(a) * u128::from(b)) >> 64) as u64
}

pub use super::float::parse_f64_bytes;
pub use super::int::{parse_i64, parse_i64_bytes, parse_u64, parse_u64_radix};

#[inline]
pub fn parse_f64(s: &str) -> Result<f64, ParseError> {
    parse_f64_bytes(s.as_bytes())
}
