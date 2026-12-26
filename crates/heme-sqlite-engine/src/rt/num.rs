//! Number parsing and wide multiplication.
//!
//! Blood's float parser documents the grammar and rounding of Rust's own, so
//! `str::parse` stands in for it.

use super::ParseError;
use std::num::IntErrorKind;

/// The high 64 bits of a 128-bit product.
#[inline(always)]
pub fn mul_hi(a: u64, b: u64) -> u64 {
    ((u128::from(a) * u128::from(b)) >> 64) as u64
}

/// How many decimal digits spell `x`; zero takes one.
#[inline]
pub fn decimal_len(x: u64) -> u64 {
    u64::from(x.checked_ilog10().unwrap_or(0)) + 1
}

impl From<std::num::ParseIntError> for ParseError {
    fn from(e: std::num::ParseIntError) -> Self {
        match e.kind() {
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => Self::Overflow,
            _ => Self::Malformed,
        }
    }
}

fn utf8(b: &[u8]) -> Result<&str, ParseError> {
    std::str::from_utf8(b).map_err(|_| ParseError::Malformed)
}

/// A whole-slice decimal `i64` with an optional sign.
#[inline]
pub fn parse_i64_bytes(b: &[u8]) -> Result<i64, ParseError> {
    parse_i64(utf8(b)?)
}

#[inline]
pub fn parse_i64(s: &str) -> Result<i64, ParseError> {
    Ok(s.parse()?)
}

/// The nearest `f64` to a whole-slice decimal, ties to even.
#[inline]
pub fn parse_f64_bytes(b: &[u8]) -> Result<f64, ParseError> {
    parse_f64(utf8(b)?)
}

#[inline]
pub fn parse_f64(s: &str) -> Result<f64, ParseError> {
    s.parse().map_err(|_| ParseError::Malformed)
}

/// A whole-string decimal `u64` with an optional `+`.
#[inline]
pub fn parse_u64(s: &str) -> Result<u64, ParseError> {
    Ok(s.parse()?)
}

#[inline]
pub fn parse_u64_radix(s: &str, radix: u8) -> Result<u64, ParseError> {
    Ok(u64::from_str_radix(s, u32::from(radix))?)
}
