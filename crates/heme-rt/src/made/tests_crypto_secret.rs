//! Translated from `std.tests.crypto_secret`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/secret_tests.blood
#[test]
#[cfg(test)]
fn bytes_zeroize_and_wipe_for_bytes_zero_the_whole_block_bytes_from_vec_adopted_past_its_length() {
    rt::testing::check(|| {
        // Case 1: a Vec truncated to 3 leaves 0xA5 in [3..40) of the block the Bytes adopts.
        // Case 1: a Vec truncated to 3 leaves 0xA5 in [3..40) of the block the Bytes adopts.
        let mut v: Vec<u8> = Vec::with_capacity(48);
        for _ in 0u64..40 {
            v.push(0xA5);
        }
        v.truncate(3);
        let mut b = v;
        assert!(b.len() == 3);
        rt::bytes::bytes_::zeroize(&mut b);
        assert!(b.is_empty());
        let mut out: Vec<u8> = b;
        // Re-expose the block [0..40) in place (zero realloc since 40 <= cap).
        // Re-expose the block [0..40) in place (zero realloc since 40 <= cap).
        rt::crypto::secret_test_grow_u8(&mut out, 0, 40);
        for i in 0u64..40 {
            assert_eq!(out[i as usize], 0);
        }
        // Case 2: a cleared Vec adopted with len == cap == 0, wiped through Wipe.wipe_in_place.
        // Case 2: a cleared Vec adopted with len == cap == 0, wiped through Wipe.wipe_in_place.
        let mut v2: Vec<u8> = Vec::with_capacity(32);
        for _ in 0u64..24 {
            v2.push(0x5C);
        }
        v2.clear();
        let mut b2 = v2;
        assert_eq!(b2.len() as u64, 0);
        rt::crypto_volatile_zero_vec_u8(&mut b2);
        assert_eq!(b2.len() as u64, 0);
        let mut out2: Vec<u8> = b2;
        rt::crypto::secret_test_grow_u8(&mut out2, 0, 24);
        for i in 0u64..24 {
            assert_eq!(out2[i as usize], 0);
        }
        Ok(())
    });
}
