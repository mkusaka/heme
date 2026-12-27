//! Translated from `std.tests.crypto_argon2`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/argon2_tests.blood
#[test]
#[cfg(test)]
fn volatile_zero_slice_zeroes_argon2_block_and_vec_u64_buffers() {
    rt::testing::check(|| {
        let mut blk: [u64; 128] = [0xdead_beef_cafe_babe; 128];
        rt::volatile_zero(&mut blk);
        for i in 0u64..128 {
            assert_eq!(blk[i as usize], 0);
        }
        let mut vec_non_pow2: Vec<u64> = vec![0x0123_4567_89ab_cdef; 384];
        rt::volatile_zero(&mut vec_non_pow2);
        let view = &vec_non_pow2[..];
        for i in 0u64..384 {
            assert_eq!(view[i as usize], 0);
        }
        let mut empty: Vec<u64> = Vec::new();
        rt::volatile_zero(&mut empty);
        assert_eq!(empty.len() as u64, 0);
        Ok(())
    });
}
