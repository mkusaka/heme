//! Translated from `std.tests.crypto_sha1_hw`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/sha1_hw_tests.blood
#[test]
#[cfg(test)]
fn sha1_block_one_roll_only_consumes_the_first_64_bytes_when_given_a_longer_slice() {
    rt::testing::check(|| {
        let msg = rt::crypto::s1hw_ramp(129);
        let mut got: [u32; 5] = rt::crypto::SHA1_IV;
        let mut want: [u32; 5] = rt::crypto::SHA1_IV;
        rt::crypto::sha1_block_one_roll(&mut got, &(&msg)[1..129]);
        rt::crypto::sha1_block_one_soft(&mut want, &(&msg)[1..65]);
        for i in 0u64..5 {
            assert_eq!(got[i as usize], want[i as usize]);
        }
        Ok(())
    });
}
