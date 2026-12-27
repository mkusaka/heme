//! Translated from `std.tests.crypto_ct`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/ct_tests.blood
#[test]
#[cfg(test)]
fn ct_eq_matches_only_identical_byte_sequences_including_unequal_and_empty_lengths() {
    rt::testing::check(|| {
        let a: Vec<u8> = b"transcript".to_vec();
        let same: Vec<u8> = b"transcript".to_vec();
        let last: Vec<u8> = b"transcripu".to_vec();
        let first: Vec<u8> = b"uranscript".to_vec();
        let short: Vec<u8> = b"transcrip".to_vec();
        let longer: Vec<u8> = b"transcript!".to_vec();
        let none: Vec<u8> = Vec::new();
        assert!(rt::crypto::ct_eq(&a, &same));
        assert!(!rt::crypto::ct_eq(&a, &last));
        assert!(!rt::crypto::ct_eq(&a, &first));
        assert!(!rt::crypto::ct_eq(&a, &short));
        assert!(!rt::crypto::ct_eq(&a, &longer));
        assert!(!rt::crypto::ct_eq(&a, &none));
        assert!(!rt::crypto::ct_eq(&none, &a));
        assert!(rt::crypto::ct_eq(&none, &none));
        assert!(rt::crypto::ct_eq(b"Bearer secret", b"Bearer secret"));
        assert!(!rt::crypto::ct_eq(b"Bearer secret", b"Bearer secreu"));
        assert!(!rt::crypto::ct_eq(b"Bearer secret", b"Bearer secrett"));
        assert!(!rt::crypto::ct_eq(b"Bearer secret", b"Bearer secre"));
        assert!(!rt::crypto::ct_eq(b"", b"Bearer secret"));
        assert!(!rt::crypto::ct_eq(b"Bearer secret", b""));
        assert!(rt::crypto::ct_eq(b"", b""));
        Ok(())
    });
}

// std/crypto/ct_tests.blood
#[test]
#[cfg(test)]
fn ct_eq_detects_a_difference_in_any_single_bit() {
    rt::testing::check(|| {
        let a: Vec<u8> = vec![0; 32];
        for at in 0u64..32 {
            for bit in 0u64..8 {
                let mut b: Vec<u8> = vec![0; 32];
                set_at(&mut b, at, 1u8 << bit as u8)?;
                assert!(!rt::crypto::ct_eq(&a, &b));
            }
        }
        Ok(())
    });
}

// std/crypto/ct_tests.blood
#[test]
#[cfg(test)]
fn ct_eq_matches_fixed_size_key_arrays_through_slice_coercion() {
    rt::testing::check(|| {
        let k1: [u8; 32] = [0x5a; 32];
        let k2: [u8; 32] = [0x5a; 32];
        let mut k3: [u8; 32] = [0x5a; 32];
        k3[31] = 0x5b;
        assert!(rt::crypto::ct_eq(&k1, &k2) && rt::crypto::ed_key_equal(k1, k2));
        assert!(!rt::crypto::ct_eq(&k1, &k3) && !rt::crypto::ed_key_equal(k1, k3));
        Ok(())
    });
}

// std/crypto/ct_tests.blood
#[test]
#[cfg(test)]
fn ct_is_zero_u64_returns_1_for_zero_alone() {
    rt::testing::check(|| {
        assert_eq!(rt::crypto::ct_is_zero_u64(0), 1);
        assert_eq!(rt::crypto::ct_is_zero_u64(1), 0);
        assert_eq!(rt::crypto::ct_is_zero_u64(0x8000000000000000), 0);
        assert_eq!(rt::crypto::ct_is_zero_u64(0xffffffffffffffff), 0);
        for bit in 0u64..64 {
            assert_eq!(rt::crypto::ct_is_zero_u64(1u64 << bit), 0);
        }
        Ok(())
    });
}
