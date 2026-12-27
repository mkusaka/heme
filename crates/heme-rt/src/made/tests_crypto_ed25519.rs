//! Translated from `std.tests.crypto_ed25519`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/ed25519_tests.blood
#[test]
#[cfg(test)]
fn ed_key_equal_checks_every_byte_position_without_early_exit() {
    rt::testing::check(|| {
        let base: [u8; 32] = [0x5a; 32];
        assert!(rt::crypto::ed_key_equal(base, base));
        for pos in 0u64..32 {
            let mut alt = base;
            alt[pos as usize] = alt[pos as usize] ^ 1;
            assert!(!rt::crypto::ed_key_equal(base, alt));
        }
        Ok(())
    });
}
