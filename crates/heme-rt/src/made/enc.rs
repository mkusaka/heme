//! Translated from `std.enc`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/enc.blood
/// The value of each byte a hex decoder can see, 0 to 15 for a digit of either case and 255 for
/// everything else: one load where `std.num.digit_value` ran three range tests.
pub const HEX_VALUES: [u8; 256] = [
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 255, 255, 255,
    255, 255, 255, 255, 10, 11, 12, 13, 14, 15, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 10, 11, 12, 13,
    14, 15, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255,
];

// std/enc.blood
/// The ASCII hex digit for the low four bits of `v` in `case`: the one place std spells a hex
/// digit one at a time, for the fixed-width writers and the percent encoder.
pub fn hex_digit_in(v: u64, case: Case) -> u8 {
    let base: u64 = if matches!(case, Case::Upper) { 16 } else { 0 };
    rt::HEX_DIGITS[(base + (v & 15)) as usize]
}

// std/enc.blood
/// Lowercase ASCII hex digit (`'0'..'9'`, `'a'..'f'`) for the low four bits of `v`.
#[inline]
pub fn hex_digit_lower(v: u64) -> u8 {
    rt::HEX_DIGITS[(v & 15) as usize]
}

// std/enc.blood
/// Uppercase ASCII hex digit (`'0'..'9'`, `'A'..'F'`) for the low four bits of `v`.
#[inline]
pub fn hex_digit_upper(v: u64) -> u8 {
    rt::HEX_DIGITS[(16 + (v & 15)) as usize]
}

// std/enc.blood
/// Numeric value (`0..=15`) of an ASCII hex digit of either case, or `.None` for any other byte.
#[inline]
pub fn hex_nibble(b: u8) -> Option<u8> {
    let v: u8 = rt::enc::HEX_VALUES[b as u64 as usize];
    if v < 16 { Some(v) } else { None }
}

// std/enc/hex.blood
/// `bs` as lowercase hex in one allocation: [[std.enc.push_hex]] without a string to append to.
#[inline]
#[cfg(test)]
pub fn hex_str(bs: &[u8]) -> Str {
    rt::enc::hex_str_in(bs, Case::Lower)
}

// std/enc/hex.blood
/// `bs` as hex in `case` in one allocation: [[std.enc.push_hex_in]] without a string to append to.
#[inline]
#[cfg(test)]
pub fn hex_str_in(bs: &[u8], case: Case) -> Str {
    let len: u64 = bs.len() as u64;
    if len == 0 {
        return Str::new();
    }
    if len <= 11 {
        let mut tmp: [u8; 24] = [0u8; 24];
        rt::enc_hex_scalar(bs, 0, len, &mut tmp, matches!(case, Case::Upper));
        return Str::from(rt::raw_str_view(&tmp[..(2 * len) as usize]));
    }
    rt::enc_hex_alloc_str(bs, len, case)
}

// std/enc/hex.blood
/// Whether every byte of `s` is a lowercase ASCII hexadecimal digit (`'0'..'9'` or `'a'..'f'`).
/// Returns `true` for the empty string `""` (vacuously true, matching [[std.enc.hex_decode]] and
/// `std.bytes.is_ascii`); callers that require a non-empty or fixed-width hex string should also
/// check `s.len()`.
#[cfg(test)]
pub fn is_lower_hex(s: &str) -> bool {
    let sb = s.as_bytes();
    for &b in sb.iter() {
        if !rt::enc::is_lower_hex_byte(b) {
            return false;
        }
    }
    true
}

// std/enc/hex.blood
/// Whether `b` is a lowercase ASCII hexadecimal digit (`'0'..'9'` or `'a'..'f'`).
#[inline]
#[cfg(test)]
pub fn is_lower_hex_byte(b: u8) -> bool {
    (b >= b'0' && b <= b'9') || (b >= b'a' && b <= b'f')
}

// std/enc/hex.blood
/// Decodes hex (either case) into `out`, which needs room for `s.len / 2` bytes. Fails `Malformed`
/// at `s.len` on an odd input length or at `out.len * 2` when `out` is too short (without writing
/// `out`), and at the first invalid byte offset otherwise.
#[cfg(test)]
pub fn hex_decode(s: &str, out: &mut [u8]) -> Result<u64, Malformed> {
    let n: u64 = s.len() as u64;
    if (n & 1) != 0 {
        return Err(Malformed { at: n });
    }
    let half: u64 = n >> 1u64;
    if (out.len() as u64) < half {
        return Err(Malformed {
            at: out.len() as u64 * 2,
        });
    }
    if n == 0 {
        return Ok(0);
    }
    if s.as_bytes()[0] >= 128 {
        return Err(Malformed { at: 0 });
    }
    let sb = s.as_bytes();
    rt::hex_decode_bytes(sb, out, half)
}
