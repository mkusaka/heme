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
