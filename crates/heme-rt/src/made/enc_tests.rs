//! Translated from `std.enc_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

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
