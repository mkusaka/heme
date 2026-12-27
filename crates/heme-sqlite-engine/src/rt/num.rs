//! Number parsing and wide multiplication.

use super::ParseError;
pub use super::decimal::decimal_len;

pub use super::float::parse_f64_bytes;
pub use super::int::{parse_i64, parse_i64_bytes, parse_u64, parse_u64_radix};
pub use heme_rt::mul_hi;

#[inline]
pub fn parse_f64(s: &str) -> Result<f64, ParseError> {
    parse_f64_bytes(s.as_bytes())
}
