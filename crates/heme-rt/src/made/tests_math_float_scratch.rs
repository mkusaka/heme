//! Translated from `std.tests.math_float_scratch`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/math/float_scratch_tests.blood
#[test]
#[cfg(test)]
fn big_mul_add_keeps_leading_zero_normalization_when_multiplying_by_zero() {
    rt::testing::check(|| {
        let x = &mut rt::filled::<u32>(0, 4)[..];
        x[0] = 0xdead_beef;
        x[1] = 0x1234_5678;
        assert_eq!(rt::big_mul_add(x, 2, 0, 0), 0);
        x[0] = 0xdead_beef;
        x[1] = 0x1234_5678;
        let len: u64 = rt::big_mul_add(x, 2, 0, 42);
        assert!(len == 1 && x[0] == 42);
        let z: u64 = rt::big_mul_add(x, 0, 0, 0);
        assert_eq!(z, 0);
        let one: u64 = rt::big_mul_add(x, 0, 0, 7);
        assert!(one == 1 && x[0] == 7);
        Ok(())
    });
}

// std/math/float_scratch_tests.blood
#[test]
#[cfg(test)]
fn big_shl_does_not_write_past_exact_output_width_when_top_word_is_zero() {
    rt::testing::check(|| {
        let exact2 = &mut rt::filled::<u32>(0, 2)[..];
        exact2[0] = 0x1111_2222;
        exact2[1] = 0x3333_4444;
        assert_eq!(rt::big_shl(exact2, 2, 0), 2);
        assert!(exact2[0] == 0x1111_2222 && exact2[1] == 0x3333_4444);
        // Shift by 1 bit with top bit clear stays in 2 words without touching index 2.
        // Shift by 1 bit with top bit clear stays in 2 words without touching index 2.
        assert_eq!(rt::big_shl(exact2, 2, 1), 2);
        assert!(exact2[0] == 0x2222_4444 && exact2[1] == 0x6666_8888);
        // Word-aligned shift by 32 into exact 3-word buffer without touching index 3.
        // Word-aligned shift by 32 into exact 3-word buffer without touching index 3.
        let exact3 = &mut rt::filled::<u32>(0, 3)[..];
        exact3[0] = 0xaaaa_bbbb;
        exact3[1] = 0xcccc_dddd;
        assert_eq!(rt::big_shl(exact3, 2, 32), 3);
        assert!(exact3[0] == 0 && exact3[1] == 0xaaaa_bbbb && exact3[2] == 0xcccc_dddd);
        // Carry into new top word still works when buffer has room.
        // Carry into new top word still works when buffer has room.
        let room = &mut rt::filled::<u32>(0, 2)[..];
        room[0] = 0x8000_0001;
        assert_eq!(rt::big_shl(room, 1, 1), 2);
        assert!(room[0] == 2 && room[1] == 1);
        Ok(())
    });
}

// std/math/float_scratch_tests.blood
#[test]
#[cfg(test)]
fn big_set_writes_only_exact_output_words_and_big_mul_pow5_short_circuits_zero_length_or_exponent()
{
    rt::testing::check(|| {
        // Exact-sized buffers for 0, 1-word, and 2-word values (previously trapped on x[0]/x[1]).
        // Exact-sized buffers for 0, 1-word, and 2-word values (previously trapped on x[0]/x[1]).
        let exact0 = &mut rt::filled::<u32>(0, 0)[..];
        assert_eq!(rt::big_set(exact0, 0), 0);
        assert_eq!(rt::big_mul_pow5(exact0, 0, 0), 0);
        assert_eq!(rt::big_mul_pow5(exact0, 0, u64::MAX), 0);
        let exact1 = &mut rt::filled::<u32>(0, 1)[..];
        assert!(rt::big_set(exact1, 1) == 1 && exact1[0] == 1);
        assert!(rt::big_set(exact1, 0xffff_ffff) == 1 && exact1[0] == 0xffff_ffff);
        assert!(rt::big_mul_pow5(exact1, 1, 0) == 1 && exact1[0] == 0xffff_ffff);
        let exact2 = &mut rt::filled::<u32>(0, 2)[..];
        assert!(rt::big_set(exact2, 0x1_0000_0000) == 2 && exact2[0] == 0 && exact2[1] == 1);
        assert!(
            rt::big_set(exact2, u64::MAX) == 2
                && exact2[0] == 0xffff_ffff
                && exact2[1] == 0xffff_ffff
        );
        // big_mul_pow5 exact values across the 5^13 chunk boundary.
        // big_mul_pow5 exact values across the 5^13 chunk boundary.
        let p = &mut rt::filled::<u32>(0, 4)[..];
        let mut plen: u64 = rt::big_set(p, 1);
        plen = rt::big_mul_pow5(p, plen, 14);
        // 5^14 = 6_103_515_625 = 0x1_6bcc_41e9
        // 5^14 = 6_103_515_625 = 0x1_6bcc_41e9
        assert!(plen == 2 && p[0] == 0x6bcc_41e9 && p[1] == 1);
        Ok(())
    });
}
