//! Translated from `std.enc_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/enc_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static B64_ENCODE_INTO_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::enc_tests::b64_encode_into_const_ok());

// std/enc_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn budget_base64_encode_into(src: &[u8], alphabet: Base64, dst: &mut [u8]) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::enc::base64_encode_into(src, alphabet, dst)
}

// std/enc_tests.blood
#[cfg(test)]
/// Reference scalar RFC 4648 base64 encoder for byte-for-byte SIMD parity testing.
#[cfg(test)]
pub(crate) fn ref_b64_encode(bytes: &[u8], len: u64, alphabet: Base64) -> Str {
    let alpha: Str =
        if matches!(alphabet, Base64::Standard) || matches!(alphabet, Base64::StandardNoPad) {
            Str::lit("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/")
        } else {
            Str::lit("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_")
        };
    let pads: bool = matches!(alphabet, Base64::Standard) || matches!(alphabet, Base64::Url);
    let groups: u64 = len / 3;
    let rest: u64 = len % 3;
    let mut out: Vec<u8> = Vec::new();
    for g in 0..groups {
        let si: u64 = g * 3;
        let n: u32 = ((bytes[si as usize] as u32) << 16u32)
            | ((bytes[(si + 1) as usize] as u32) << 8u32)
            | bytes[(si + 2) as usize] as u32;
        out.push(alpha.as_bytes()[((n >> 18u32) & 63) as u64 as usize]);
        out.push(alpha.as_bytes()[((n >> 12u32) & 63) as u64 as usize]);
        out.push(alpha.as_bytes()[((n >> 6u32) & 63) as u64 as usize]);
        out.push(alpha.as_bytes()[(n & 63) as u64 as usize]);
    }
    if rest > 0 {
        let si: u64 = groups * 3;
        let n: u32 = ((bytes[si as usize] as u32) << 16u32)
            | (if rest == 2 {
                (bytes[(si + 1) as usize] as u32) << 8u32
            } else {
                0
            });
        out.push(alpha.as_bytes()[((n >> 18u32) & 63) as u64 as usize]);
        out.push(alpha.as_bytes()[((n >> 12u32) & 63) as u64 as usize]);
        if rest == 2 {
            out.push(alpha.as_bytes()[((n >> 6u32) & 63) as u64 as usize]);
            if pads {
                out.push(61);
            }
        } else if pads {
            out.push(61);
            out.push(61);
        }
    }
    Str::from(std::str::from_utf8(&out).unwrap())
}

// std/enc_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static IS_LOWER_HEX_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::enc_tests::is_lower_hex_const_ok());

// std/enc_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_hex_helpers_zero_alloc() {
    let _budget = AllocBudget::new(0);
    assert!(rt::enc::hex_nibble(b'0') == Some(0));
    assert!(rt::enc::hex_nibble(b'a') == Some(10));
    assert!(rt::enc::hex_nibble(b'F') == Some(15));
    assert!(matches!(rt::enc::hex_nibble(b'g'), None));
    assert!(rt::enc::is_lower_hex_byte(b'0'));
    assert!(rt::enc::is_lower_hex_byte(b'f'));
    assert!(!rt::enc::is_lower_hex_byte(b'A'));
    assert!(rt::enc::is_lower_hex(""));
    assert!(rt::enc::is_lower_hex("0123456789abcdef0123456789abcdef"));
    assert!(!rt::enc::is_lower_hex("0123456789abcdef0123456789abcdeF"));
}

// std/enc_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn b64_encode_into_const_ok() -> bool {
    let mut dst: [u8; 8] = [0xA5; 8];
    let n: u64 = rt::enc::base64_encode_into(b"hello", Base64::Standard, &mut dst);
    let mut u: [u8; 8] = [0xA5; 8];
    let un: u64 = rt::enc::base64_encode_into(b"hi", Base64::UrlNoPad, &mut u);
    rt::enc::base64_encoded_len(0, Base64::Standard) == 0
        && rt::enc::base64_encoded_len(1, Base64::Standard) == 4
        && rt::enc::base64_encoded_len(1, Base64::StandardNoPad) == 2
        && rt::enc::base64_encoded_len(2, Base64::Url) == 4
        && rt::enc::base64_encoded_len(2, Base64::UrlNoPad) == 3
        && rt::enc::base64_encoded_len(48, Base64::Standard) == 64
        && n == 8
        && rt::bytes::eq(&dst[..8], b"aGVsbG8=")
        && un == 3
        && rt::bytes::eq(&u[..3], b"aGk")
        && u[3] == 0xA5
}

// std/enc_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn is_lower_hex_const_ok() -> bool {
    rt::enc::is_lower_hex_byte(b'0')
        && rt::enc::is_lower_hex_byte(b'f')
        && !rt::enc::is_lower_hex_byte(b'A')
        && !rt::enc::is_lower_hex_byte(b'g')
        && rt::enc::is_lower_hex("")
        && rt::enc::is_lower_hex("0123456789abcdef")
        && !rt::enc::is_lower_hex("0123456789abcdeF")
        && !rt::enc::is_lower_hex("0xdead")
}
