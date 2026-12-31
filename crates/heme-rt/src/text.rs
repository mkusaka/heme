//! `std.text`: what has no body in Blood.
pub use crate::made::text::*;

/// The text of one scalar, or of U+FFFD when `c` is none.
pub fn from_scalar(c: u32) -> crate::Str {
    char::from_u32(c)
        .unwrap_or(char::REPLACEMENT_CHARACTER)
        .into()
}

/// The byte at `i`.
pub fn byte(s: &str, i: u64) -> u8 {
    s.as_bytes()[i as usize]
}

// The converter lowers direct calls to these functions to Rust methods. A method on
// `&u8` cannot be passed where Blood's skip/map functions expect `fn(u8) -> ...`.
/// `std.text.is_ascii_digit` as a function value.
#[inline]
pub const fn is_ascii_digit(b: u8) -> bool {
    b.is_ascii_digit()
}

/// `std.text.is_ascii_alpha` as a function value.
#[inline]
pub const fn is_ascii_alpha(b: u8) -> bool {
    b.is_ascii_alphabetic()
}

/// `std.text.ascii_lower` as a function value.
#[inline]
pub const fn ascii_lower(b: u8) -> u8 {
    b.to_ascii_lowercase()
}

/// `std.text.ascii_upper` as a function value.
#[inline]
pub const fn ascii_upper(b: u8) -> u8 {
    b.to_ascii_uppercase()
}
