//! Translated from `std.utf16`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/utf16.blood
/// Whether `u` is a high surrogate (`0xD800..=0xDBFF`), the first half of a pair.
#[inline]
#[cfg(test)]
pub fn is_high_surrogate(u: u16) -> bool {
    u >= 0xD800 && u <= 0xDBFF
}

// std/utf16.blood
/// Whether `u` is a low surrogate (`0xDC00..=0xDFFF`), the second half of a pair.
#[inline]
#[cfg(test)]
pub fn is_low_surrogate(u: u16) -> bool {
    u >= 0xDC00 && u <= 0xDFFF
}

// std/utf16.blood
/// The scalar the pair `hi`/`lo` spells: `0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)`.
#[inline]
#[cfg(test)]
pub fn surrogate_scalar(hi: u16, lo: u16) -> u32 {
    0x10000 + ((hi as u32 - 0xD800) << 10) + (lo as u32 - 0xDC00)
}
