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

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u64_prefix_xor_matches_bit_by_bit_cumulative_parity_on_paired_adjacent_and_odd_quote_masks() {
    rt::testing::check(|| {
        assert_eq!(rt::u64_::prefix_xor(0u64), 0);
        assert_eq!(
            rt::u64_::prefix_xor(0xffff_ffff_ffff_ffffu64),
            0x5555_5555_5555_5555
        );
        let mut pairs_checked: u64 = 0;
        for a in 0u64..64 {
            let single: u64 = 1u64 << a;
            let ps: u64 = rt::u64_::prefix_xor(single);
            assert_eq!(ps, rt::bits_tests::ref_prefix_xor(single));
            assert!(rt::u64_::bit(ps, 63));
            for b in (a + 1)..64 {
                let pair: u64 = (1u64 << a) | (1u64 << b);
                let got: u64 = rt::u64_::prefix_xor(pair);
                let span_mask: u64 = rt::u64_::mask_below(b) & !rt::u64_::mask_below(a);
                assert_eq!(got, span_mask);
                assert!(!rt::u64_::bit(got, 63));
                pairs_checked += 1;
            }
        }
        assert_eq!(pairs_checked, 2016);
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u64_add_carry_returns_the_low_sum_and_a_0_or_1_carry_across_its_boundary_table() {
    rt::testing::check(|| {
        let (const_lo, const_cout): (u64, u64) = (*rt::bits_tests::CONST_ADD_CARRY_MAX);
        assert_eq!(const_lo, u64::MAX);
        assert_eq!(const_cout, 1);
        assert!((*rt::bits_tests::CONST_ADD_CARRY_NORM) == (0, 1));
        assert!(
            rt::u64_::add_carry(
                std::hint::black_box::<u64>(u64::MAX),
                std::hint::black_box::<u64>(1u64),
                std::hint::black_box::<u64>(0u64)
            ) == (0, 1)
        );
        let mut rows: u64 = 0;
        for i in 0..rt::bits_tests::ADD_CARRY_CASES.len() as u64 {
            let (a, b, carry, want_lo, want_carry): (u64, u64, u64, u64, u64) =
                rt::bits_tests::ADD_CARRY_CASES[i as usize];
            let (lo, cout) = rt::u64_::add_carry(a, b, carry);
            assert_eq!(lo, want_lo);
            assert_eq!(cout, want_carry);
            assert!(cout <= 1);
            rows += 1;
        }
        assert_eq!(rows, 10);
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn reverse_bits_on_u8_and_i8_matches_bit_by_bit_oracle_and_is_an_involution_for_all_256_values() {
    rt::testing::check(|| {
        assert!((*rt::bits_tests::CONST_REVERSE_BITS_PARITY));
        let mut checked: u64 = 0;
        for i in 0u64..256 {
            let x: u8 = std::hint::black_box::<u8>(i as u8);
            let want: u8 = rt::bits_tests::ref_reverse_bits(i, 8) as u8;
            let r: u8 = x.reverse_bits();
            assert_eq!(r, want);
            assert_eq!(r.reverse_bits(), x);
            assert_eq!(r.leading_zeros() as u8, x.trailing_zeros() as u8);
            assert_eq!(r.count_ones() as u8, x.count_ones() as u8);
            let sx: i8 = std::hint::black_box::<i8>(x as i8);
            let sr: i8 = sx.reverse_bits();
            assert_eq!(sr, want as i8);
            assert_eq!(sr.reverse_bits(), sx);
            checked += 1;
        }
        assert_eq!(checked, 256);
        assert_eq!(std::hint::black_box::<u8>(0).reverse_bits(), 0);
        assert_eq!(std::hint::black_box::<u8>(u8::MAX).reverse_bits(), u8::MAX);
        assert_eq!(std::hint::black_box::<u8>(0xaa).reverse_bits(), 0x55);
        assert_eq!(std::hint::black_box::<u8>(0x55).reverse_bits(), 0xaa);
        assert_eq!(std::hint::black_box::<i8>(i8::MIN).reverse_bits(), 1);
        assert_eq!(std::hint::black_box::<i8>(i8::MAX).reverse_bits(), -2);
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn reverse_bits_on_u16_and_i16_matches_edges_single_bit_sweep_and_mixed_values() {
    rt::testing::check(|| {
        let edges: [(u16, u16); 9] = [
            (0, 0),
            (1, 0x8000),
            (0x8000, 1),
            (u16::MAX, u16::MAX),
            (0x7fff, 0xfffe),
            (0xaaaa, 0x5555),
            (0x5555, 0xaaaa),
            (0x0123, 0xc480),
            (0x1234, 0x2c48),
        ];
        for i in 0..edges.len() as u64 {
            let (x_raw, want): (u16, u16) = edges[i as usize];
            let x: u16 = std::hint::black_box::<u16>(x_raw);
            let r: u16 = x.reverse_bits();
            assert_eq!(r, want);
            assert_eq!(r.reverse_bits(), x);
            assert_eq!(
                std::hint::black_box::<i16>(x as i16).reverse_bits(),
                want as i16
            );
        }
        assert_eq!(std::hint::black_box::<i16>(i16::MIN).reverse_bits(), 1);
        assert_eq!(std::hint::black_box::<i16>(i16::MAX).reverse_bits(), -2);
        assert_eq!(std::hint::black_box::<i16>(-1).reverse_bits(), -1);
        for bit in 0u64..16 {
            let x: u16 = std::hint::black_box::<u16>(1u16 << bit as u16);
            let want: u16 = 1u16 << (15 - bit) as u16;
            assert_eq!(x.reverse_bits(), want);
            assert_eq!(
                std::hint::black_box::<i16>(x as i16).reverse_bits(),
                want as i16
            );
        }
        let mut s: u64 = std::hint::black_box::<u64>(0x243f_6a88_85a3_08d3);
        for _i in 0u64..128 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let x: u16 = std::hint::black_box::<u16>(s as u16);
            let want: u16 = rt::bits_tests::ref_reverse_bits(x as u64, 16) as u16;
            assert_eq!(x.reverse_bits(), want);
            assert_eq!(want.reverse_bits(), x);
        }
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn reverse_bits_on_u32_and_i32_matches_edges_single_bit_sweep_and_mixed_values() {
    rt::testing::check(|| {
        let edges: [(u32, u32); 9] = [
            (0, 0),
            (1, 0x8000_0000),
            (0x8000_0000, 1),
            (u32::MAX, u32::MAX),
            (0x7fff_ffff, 0xffff_fffe),
            (0xaaaa_aaaa, 0x5555_5555),
            (0x5555_5555, 0xaaaa_aaaa),
            (0x0123_4567, 0xe6a2_c480),
            (0x1234_5678, 0x1e6a_2c48),
        ];
        for i in 0..edges.len() as u64 {
            let (x_raw, want): (u32, u32) = edges[i as usize];
            let x: u32 = std::hint::black_box::<u32>(x_raw);
            let r: u32 = x.reverse_bits();
            assert_eq!(r, want);
            assert_eq!(r.reverse_bits(), x);
            assert_eq!(
                std::hint::black_box::<i32>(x as i32).reverse_bits(),
                want as i32
            );
        }
        assert_eq!(std::hint::black_box::<i32>(i32::MIN).reverse_bits(), 1);
        assert_eq!(std::hint::black_box::<i32>(i32::MAX).reverse_bits(), -2);
        assert_eq!(std::hint::black_box::<i32>(-1).reverse_bits(), -1);
        for bit in 0u64..32 {
            let x: u32 = std::hint::black_box::<u32>(1u32 << bit as u32);
            let want: u32 = 1u32 << (31 - bit) as u32;
            assert_eq!(x.reverse_bits(), want);
            assert_eq!(
                std::hint::black_box::<i32>(x as i32).reverse_bits(),
                want as i32
            );
        }
        let mut s: u64 = std::hint::black_box::<u64>(0x1319_8a2e_0370_7344);
        for _i in 0u64..128 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let x: u32 = std::hint::black_box::<u32>(s as u32);
            let want: u32 = rt::bits_tests::ref_reverse_bits(x as u64, 32) as u32;
            assert_eq!(x.reverse_bits(), want);
            assert_eq!(want.reverse_bits(), x);
        }
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn reverse_bits_on_u64_and_i64_matches_edges_single_bit_sweep_and_mixed_values() {
    rt::testing::check(|| {
        let edges: [(u64, u64); 9] = [
            (0, 0),
            (1, 0x8000_0000_0000_0000),
            (0x8000_0000_0000_0000, 1),
            (u64::MAX, u64::MAX),
            (0x7fff_ffff_ffff_ffff, 0xffff_ffff_ffff_fffe),
            (0xaaaa_aaaa_aaaa_aaaa, 0x5555_5555_5555_5555),
            (0x5555_5555_5555_5555, 0xaaaa_aaaa_aaaa_aaaa),
            (0x0123_4567_89ab_cdef, 0xf7b3_d591_e6a2_c480),
            (0x1234_5678_9abc_def0, 0x0f7b_3d59_1e6a_2c48),
        ];
        for i in 0..edges.len() as u64 {
            let (x_raw, want): (u64, u64) = edges[i as usize];
            let x: u64 = std::hint::black_box::<u64>(x_raw);
            let r: u64 = x.reverse_bits();
            assert_eq!(r, want);
            assert_eq!(r.reverse_bits(), x);
            assert_eq!(
                std::hint::black_box::<i64>(x as i64).reverse_bits(),
                want as i64
            );
        }
        assert_eq!(std::hint::black_box::<i64>(i64::MIN).reverse_bits(), 1);
        assert_eq!(std::hint::black_box::<i64>(i64::MAX).reverse_bits(), -2);
        assert_eq!(std::hint::black_box::<i64>(-1).reverse_bits(), -1);
        for bit in 0u64..64 {
            let x: u64 = std::hint::black_box::<u64>(1u64 << bit);
            let want: u64 = 1u64 << (63 - bit);
            assert_eq!(x.reverse_bits(), want);
            assert_eq!(
                std::hint::black_box::<i64>(x as i64).reverse_bits(),
                want as i64
            );
        }
        let mut s: u64 = std::hint::black_box::<u64>(0xa409_3822_299f_31d0);
        for _i in 0u64..128 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let x: u64 = std::hint::black_box::<u64>(s);
            let want: u64 = rt::bits_tests::ref_reverse_bits(x, 64);
            assert_eq!(x.reverse_bits(), want);
            assert_eq!(want.reverse_bits(), x);
        }
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u64_div_rem_wide_fails_divbyzero_on_zero_divisor_and_overflow_when_hi_d() {
    rt::testing::check(|| {
        assert!((*rt::bits_tests::CONST_DIV_REM_WIDE_PARITY));
        let max: u64 = u64::MAX;
        let top: u64 = 1u64 << 63;
        // d == 0 always reports DivByZero, including when hi > 0 (where hi >= d also holds).
        // d == 0 always reports DivByZero, including when hi > 0 (where hi >= d also holds).
        assert!(rt::bits_tests::expect_div_rem_wide_zero(0, 0));
        assert!(rt::bits_tests::expect_div_rem_wide_zero(0, 5));
        assert!(rt::bits_tests::expect_div_rem_wide_zero(1, 0));
        assert!(rt::bits_tests::expect_div_rem_wide_zero(max, max));
        // hi >= d fails Overflow because the quotient does not fit in u64.
        // hi >= d fails Overflow because the quotient does not fit in u64.
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(1, 0, 1));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(2, 0, 1));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(7, 0, 7));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(7, max, 7));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(8, 0, 7));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(top, 0, top));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(
            top + 1,
            max,
            top
        ));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(max, 0, max));
        assert!(rt::bits_tests::expect_div_rem_wide_overflow(max, max, max));
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u64_div_rem_wide_handles_hi_0_fast_path_and_hi_d_1_maximum_quotient_boundaries() {
    rt::testing::check(|| {
        let max: u64 = u64::MAX;
        let top: u64 = 1u64 << 63;
        // hi == 0 fast path.
        // hi == 0 fast path.
        assert!(rt::bits_tests::expect_div_rem_wide_eq(0, 0, 1, 0, 0));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(0, 0, max, 0, 0));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(0, 7, 3, 2, 1));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(0, 3, 7, 0, 3));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(0, max, 1, max, 0));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(0, max, max, 1, 0));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(
            0,
            max,
            max - 1,
            1,
            1
        ));
        // (d - 1) * 2^64 + MAX == d * MAX + (d - 1) for every d >= 1.
        // (d - 1) * 2^64 + MAX == d * MAX + (d - 1) for every d >= 1.
        let divisors: [u64; 9] = [1, 2, 3, 7, 1u64 << 32, top, top + 1, max - 1, max];
        for i in 0..divisors.len() as u64 {
            let d: u64 = std::hint::black_box::<u64>(divisors[i as usize]);
            assert!(rt::bits_tests::expect_div_rem_wide_eq(
                std::hint::black_box::<u64>(d - 1),
                std::hint::black_box::<u64>(max),
                d,
                max,
                d - 1
            ));
        }
        // Top-bit carry and exact near-MAX identities.
        // Top-bit carry and exact near-MAX identities.
        assert!(rt::bits_tests::expect_div_rem_wide_eq(1, 0, 2, top, 0));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(1, 1, 2, top, 1));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(
            top,
            0,
            top + 1,
            max - 1,
            2
        ));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(
            top,
            max,
            max,
            top + 1,
            top
        ));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(
            max - 1,
            0,
            max,
            max - 1,
            max - 1
        ));
        assert!(rt::bits_tests::expect_div_rem_wide_eq(
            max - 1,
            1,
            max,
            max,
            0
        ));
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u64_div_rem_wide_round_trips_mul_wide_products_with_remainders_and_two_step_128_bit_division() {
    rt::testing::check(|| {
        let max: u64 = u64::MAX;
        let top: u64 = 1u64 << 63;
        let divs: [u64; 12] = [
            1,
            2,
            3,
            7,
            1u64 << 31,
            1u64 << 32,
            (1u64 << 32) + 1,
            0x0123_4567_89ab_cdef,
            top,
            top + 1,
            max - 1,
            max,
        ];
        let quots: [u64; 9] = [
            0,
            1,
            2,
            3,
            1u64 << 32,
            0xfedc_ba98_7654_3210,
            top,
            max - 1,
            max,
        ];
        let mut checked: u64 = 0;
        for i in 0..divs.len() as u64 {
            let a: u64 = std::hint::black_box::<u64>(divs[i as usize]);
            for j in 0..quots.len() as u64 {
                let b: u64 = std::hint::black_box::<u64>(quots[j as usize]);
                let p: rt::u64_::Wide = rt::u64_::mul_wide(a, b);
                assert!(rt::bits_tests::expect_div_rem_wide_eq(p.hi, p.lo, a, b, 0));
                checked += 1;
                if a > 1 {
                    let rems: [u64; 3] = [1, a / 2, a - 1];
                    for k in 0..rems.len() as u64 {
                        let r: u64 = rems[k as usize];
                        let (lo, c): (u64, u64) = rt::u64_::add_carry(p.lo, r, 0);
                        assert!(rt::bits_tests::expect_div_rem_wide_eq(
                            p.hi + c,
                            lo,
                            a,
                            b,
                            r
                        ));
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 12 * 9 + 11 * 9 * 3);
        // Deterministic xorshift round-trip across 64 mixed runtime triples.
        // Deterministic xorshift round-trip across 64 mixed runtime triples.
        let mut s: u64 = std::hint::black_box::<u64>(0x9e37_79b9_7f4a_7c15);
        for _i in 0u64..64 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let a: u64 = if s == 0 { 1 } else { s };
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let b: u64 = s;
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let r: u64 = s % a;
            let p: rt::u64_::Wide = rt::u64_::mul_wide(a, b);
            let (lo, c): (u64, u64) = rt::u64_::add_carry(p.lo, r, 0);
            assert!(rt::bits_tests::expect_div_rem_wide_eq(
                p.hi + c,
                lo,
                a,
                b,
                r
            ));
        }
        // Two-step 128-bit quotient decomposition when w.hi >= d.
        // Two-step 128-bit quotient decomposition when w.hi >= d.
        rt::bits_tests::check_wide_decomp(100, 7, 10);
        rt::bits_tests::check_wide_decomp(max, max, 3);
        rt::bits_tests::check_wide_decomp(max, max, 7);
        rt::bits_tests::check_wide_decomp(max, max, 10);
        rt::bits_tests::check_wide_decomp(top, 0x1234_5678_9abc_def0, 5);
        rt::bits_tests::check_wide_decomp(max, 0, max);
        rt::bits_tests::check_wide_decomp(max, max, max);
        rt::bits_tests::check_wide_decomp(max, max - 1, top - 1);
        rt::bits_tests::check_wide_decomp(top + 5, 0xdead_beef_cafe_babe, 1);
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u64_div_rem_wide_handles_knuth_trial_quotient_corrections_and_every_normalization_shift() {
    rt::testing::check(|| {
        // (hi, lo, d, want_q, want_r) covering q == 2^32, 0/1/2 decrements in both q1 and q0,
        // shift == 0/1/31, and the 32-bit divisor boundary (0xffff_ffff vs 0x1_0000_0000).
        // (hi, lo, d, want_q, want_r) covering q == 2^32, 0/1/2 decrements in both q1 and q0,
        // shift == 0/1/31, and the 32-bit divisor boundary (0xffff_ffff vs 0x1_0000_0000).
        let cases: [(u64, u64, u64, u64, u64); 10] = [
            (
                0x8000_0000_0000_0000,
                0,
                0x8000_0000_ffff_ffff,
                0xffff_fffe_0000_0005,
                0x7fff_fff9_0000_0005,
            ),
            (
                0x7fff_ffff_8000_0000,
                0,
                0x8000_0000_ffff_ffff,
                0xffff_fffd_0000_0007,
                0x7fff_fff6_0000_0007,
            ),
            (
                0x8000_0000_0000_0000,
                0xffff_ffff_0000_0000,
                0x8000_0000_0000_0001,
                0xffff_ffff_ffff_ffff,
                0x7fff_ffff_0000_0001,
            ),
            (
                0x4000_0000_0000_0000,
                0,
                0x4000_0000_7fff_ffff,
                0xffff_fffe_0000_0007,
                0x3fff_fffa_8000_0007,
            ),
            (
                0x1_0000_0000,
                0x8000_0000_0000_0001,
                0x1_0000_0001,
                0xffff_ffff_8000_0000,
                0x8000_0001,
            ),
            (
                0x1_0000_0001,
                0,
                0x1_0000_0003,
                0xffff_fffe_0000_0005,
                0xffff_fff1,
            ),
            (
                0x8000_0000,
                0,
                0x8000_0000_ffff_ffff,
                0xffff_fffe,
                0x2_ffff_fffe,
            ),
            (
                0x7fff_ffff,
                0x8000_0000_0000_0000,
                0x8000_0000_ffff_ffff,
                0xffff_fffd,
                0x3_ffff_fffd,
            ),
            (
                0xffff_fffe,
                0xffff_ffff_ffff_ffff,
                0xffff_ffff,
                0xffff_ffff_ffff_ffff,
                0xffff_fffe,
            ),
            (
                0xffff_ffff,
                0xffff_ffff_ffff_ffff,
                0x1_0000_0000,
                0xffff_ffff_ffff_ffff,
                0xffff_ffff,
            ),
        ];
        for &c in cases.iter() {
            assert!(rt::bits_tests::expect_div_rem_wide_eq(
                std::hint::black_box::<u64>(c.0),
                std::hint::black_box::<u64>(c.1),
                std::hint::black_box::<u64>(c.2),
                c.3,
                c.4
            ));
        }
        // Exercise every normalization shift s in 0..=31 with nonzero low bits in lo and d.
        // Exercise every normalization shift s in 0..=31 with nonzero low bits in lo and d.
        let quots: [u64; 3] = [0x1_0000_0001, 0xffff_fffe_0000_0003, u64::MAX];
        for s in 0u64..32 {
            let d = std::hint::black_box::<u64>((0x8000_0000_ffff_ffffu64 >> s) | 1);
            assert_eq!(d.leading_zeros() as u64, s);
            let rems: [u64; 3] = [0, 1, d - 1];
            for &q in quots.iter() {
                let p = rt::u64_::mul_wide(d, q);
                for &r in rems.iter() {
                    let (lo, carry) = rt::u64_::add_carry(p.lo, r, 0);
                    assert!(rt::bits_tests::expect_div_rem_wide_eq(
                        std::hint::black_box::<u64>(p.hi + carry),
                        std::hint::black_box::<u64>(lo),
                        d,
                        q,
                        r
                    ));
                }
            }
        }
        Ok(())
    });
}

// std/bits_tests.blood
#[test]
#[cfg(test)]
fn u8_carrying_add_and_borrowing_sub_match_exact_16_bit_arithmetic_exhaustively() {
    rt::testing::check(|| {
        for a in 0u16..256 {
            for b in 0u16..256 {
                for &cin in [false, true].iter() {
                    let c: u16 = if cin { 1 } else { 0 };
                    let (sum, cout) = rt::carrying_add_in::<u8>(a as u8, b as u8, cin);
                    let exact: u16 = a + b + c;
                    assert_eq!(sum, (exact & 0xff) as u8);
                    assert!(cout == (exact >= 256));
                    let (back, bout) = rt::borrowing_sub_in::<u8>(sum, b as u8, cin);
                    assert!(back == a as u8 && bout == cout);
                }
            }
        }
        Ok(())
    });
}
