//! Translated from `std.tests.bits`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u64_bit_clear_lowest_and_mask_below_hold_across_all_0_64_boundaries_and_const_eval() {
    rt::testing::check(|| {
        assert!((*rt::bits_tests::CONST_BITS_PARITY));
        assert_eq!(rt::u64_::clear_lowest(0u64), 0);
        assert_eq!(rt::u64_::mask_below(0u64), 0);
        assert_eq!(rt::u64_::mask_below(64u64), 0xffff_ffff_ffff_ffff);
        assert_eq!(rt::u64_::mask_below(65u64), 0xffff_ffff_ffff_ffff);
        assert_eq!(rt::u64_::mask_below(u64::MAX), 0xffff_ffff_ffff_ffff);
        let mut checked: u64 = 0;
        for i in 0u64..64 {
            let one: u64 = 1u64 << i;
            assert!(rt::u64_::bit(one, i));
            if i > 0 {
                assert!(!rt::u64_::bit(one, i - 1));
            }
            if i + 1 < 64 {
                assert!(!rt::u64_::bit(one, i + 1));
            }
            assert_eq!(rt::u64_::clear_lowest(one), 0);
            let expected_mask: u64 = (1u64 << i) - 1;
            assert_eq!(rt::u64_::mask_below(i), expected_mask);
            assert_eq!(expected_mask.count_ones() as u64, i);
            checked += 1;
        }
        assert_eq!(checked, 64);
        let mut w: u64 = 0x8001_0040_0010_0005;
        let mut popped: u64 = 0;
        let mut prev: u64 = 0;
        let mut first: bool = true;
        while w != 0 {
            let tz: u64 = w.trailing_zeros() as u64;
            assert!(rt::u64_::bit(w, tz));
            if !first {
                assert!(tz > prev);
            }
            prev = tz;
            first = false;
            w = rt::u64_::clear_lowest(w);
            popped += 1;
        }
        assert!(popped == 6 && w == 0);
        Ok(())
    });
}
