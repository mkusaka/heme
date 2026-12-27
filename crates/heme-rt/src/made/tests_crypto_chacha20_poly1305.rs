//! Translated from `std.tests.crypto_chacha20_poly1305`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/chacha20_poly1305_tests.blood
#[test]
#[cfg(test)]
fn volatile_zero_slice_zeroes_every_limb_and_word_element_including_the_final_entry() {
    rt::testing::check(|| {
        let mut limbs: [u64; 3] = [
            0x1111_2222_3333_4444,
            0x5555_6666_7777_8888,
            0x9999_aaaa_bbbb_cccc,
        ];
        rt::volatile_zero(&mut limbs);
        assert!(limbs[0] == 0 && limbs[1] == 0 && limbs[2] == 0);
        let mut words: [u32; 16] = [
            1,
            2,
            3,
            4,
            5,
            6,
            7,
            8,
            9,
            10,
            11,
            12,
            13,
            14,
            15,
            0xffff_ffff,
        ];
        rt::volatile_zero(&mut words);
        for i in 0u64..16 {
            assert_eq!(words[i as usize], 0);
        }
        Ok(())
    });
}
