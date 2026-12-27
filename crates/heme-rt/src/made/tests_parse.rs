//! Translated from `std.tests.parse`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_preserves_exact_value_when_100k_zeros_cancel_exponent() {
    rt::testing::check(|| {
        let mut frac: Str = Str::with_capacity(100520);
        frac.push_str("0.");
        for _i in 0..100500u64 {
            rt::text::push_byte(&mut frac, b'0');
        }
        frac.push_str("1e100501");
        assert_eq!(rt::parse_tests::f64_bits(&frac), 0x3ff0_0000_0000_0000);
        let mut frac_edge: Str = Str::with_capacity(100020);
        frac_edge.push_str("0.");
        for _i in 0..100000u64 {
            rt::text::push_byte(&mut frac_edge, b'0');
        }
        frac_edge.push_str("1e100001");
        assert_eq!(rt::parse_tests::f64_bits(&frac_edge), 0x3ff0_0000_0000_0000);
        let mut big_int: Str = Str::with_capacity(100520);
        rt::text::push_byte(&mut big_int, b'1');
        for _i in 0..100500u64 {
            rt::text::push_byte(&mut big_int, b'0');
        }
        big_int.push_str("e-100500");
        assert_eq!(rt::parse_tests::f64_bits(&big_int), 0x3ff0_0000_0000_0000);
        assert_eq!(
            rt::parse_tests::f64_bits("1e99999999999999999999"),
            0x7ff0_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-1e-99999999999999999999"),
            0x8000_0000_0000_0000
        );
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_parse_i64_and_parse_u64_radix_edge_boundaries_and_radix_2_8_16_36() {
    rt::testing::check(|| {
        assert_eq!(rt::num::parse_u64("0").unwrap_or(9), 0);
        assert_eq!(rt::num::parse_u64("+0").unwrap_or(9), 0);
        assert_eq!(
            rt::num::parse_u64("+18446744073709551615").unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::num::parse_u64("0000000000000000000018446744073709551615").unwrap_or(0),
            u64::MAX
        );
        assert!(
            rt::parse_tests::at_of("") == 0
                && rt::parse_tests::at_of("+") == 1
                && rt::parse_tests::at_of("-") == 0
                && rt::parse_tests::at_of("+-1") == 1
                && rt::parse_tests::at_of(" 1") == 0
                && rt::parse_tests::at_of("1_0") == 1
        );
        assert!(
            rt::parse_tests::at_of("18446744073709551616") == -2
                && rt::parse_tests::at_of("+18446744073709551616") == -2
        );
        assert_eq!(rt::parse_tests::at_of("1844674407370955161x"), 19);
        assert!(
            rt::num::parse_i64("0").unwrap_or(1) == 0
                && rt::num::parse_i64("+0").unwrap_or(1) == 0
                && rt::num::parse_i64("-0").unwrap_or(1) == 0
        );
        assert_eq!(rt::num::parse_i64("-0000000000000000000").unwrap_or(1), 0);
        assert_eq!(rt::num::parse_i64("00000000000000000000").unwrap_or(1), 0);
        assert_eq!(
            rt::num::parse_i64("9223372036854775807").unwrap_or(0),
            i64::MAX
        );
        assert_eq!(
            rt::num::parse_i64("+9223372036854775807").unwrap_or(0),
            i64::MAX
        );
        assert_eq!(
            rt::num::parse_i64("-9223372036854775808").unwrap_or(0),
            i64::MIN
        );
        assert_eq!(
            rt::num::parse_i64("-000000000000000000009223372036854775808").unwrap_or(0),
            i64::MIN
        );
        assert!(
            rt::parse_tests::parse_i64_status("") == 0
                && rt::parse_tests::parse_i64_status("+") == 1
                && rt::parse_tests::parse_i64_status("-") == 1
        );
        assert!(
            rt::parse_tests::parse_i64_status("+-1") == 1
                && rt::parse_tests::parse_i64_status("--1") == 1
        );
        assert!(
            rt::parse_tests::parse_i64_status("9223372036854775808") == -2
                && rt::parse_tests::parse_i64_status("+9223372036854775808") == -2
        );
        assert!(
            rt::parse_tests::parse_i64_status("-9223372036854775809") == -2
                && rt::parse_tests::parse_i64_status("99999999999999999999") == -2
        );
        // Radix 2, 8, 16, 36 exact MAX, MAX + 1 overflow, and leading zeros.
        // Radix 2, 8, 16, 36 exact MAX, MAX + 1 overflow, and leading zeros.
        assert_eq!(
            rt::num::parse_u64_radix(
                "1111111111111111111111111111111111111111111111111111111111111111",
                2
            )
            .unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::num::parse_u64_radix(
                "00001111111111111111111111111111111111111111111111111111111111111111",
                2
            )
            .unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status(
                "10000000000000000000000000000000000000000000000000000000000000000",
                2
            ),
            -2
        );
        assert_eq!(rt::parse_tests::parse_radix_status("102", 2), 2);
        assert_eq!(
            rt::num::parse_u64_radix("1777777777777777777777", 8).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("2000000000000000000000", 8),
            -2
        );
        assert_eq!(rt::parse_tests::parse_radix_status("78", 8), 1);
        assert_eq!(
            rt::num::parse_u64_radix("+fFfFfFfFfFfFfFfF", 16).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::num::parse_u64_radix("0000000000000000ffffffffffffffff", 16).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("10000000000000000", 16),
            -2
        );
        assert_eq!(rt::parse_tests::parse_radix_status("0x10", 16), 1);
        assert_eq!(
            rt::num::parse_u64_radix("3w5e11264sgsf", 36).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::num::parse_u64_radix("3W5E11264SGSF", 36).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(rt::parse_tests::parse_radix_status("3w5e11264sgsg", 36), -2);
        assert!(
            rt::parse_tests::parse_radix_status("", 16) == 0
                && rt::parse_tests::parse_radix_status("+", 16) == 1
        );
        assert!(
            rt::num::digit_value(47) == 255
                && rt::num::digit_value(48) == 0
                && rt::num::digit_value(57) == 9
                && rt::num::digit_value(58) == 255
        );
        assert!(
            rt::num::digit_value(64) == 255
                && rt::num::digit_value(65) == 10
                && rt::num::digit_value(90) == 35
                && rt::num::digit_value(91) == 255
        );
        assert!(
            rt::num::digit_value(96) == 255
                && rt::num::digit_value(97) == 10
                && rt::num::digit_value(122) == 35
                && rt::num::digit_value(123) == 255
        );
        assert_eq!(rt::num::digit_value(255), 255);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f32_bytes_handles_subslices_768_digit_sticky_ties_and_zero_heap_allocations() {
    rt::testing::check(|| {
        assert!(rt::parse_tests::parse_f32_bytes_zero_alloc_check());
        let wrapped: &[u8] = b"xx7.038531e-26yy";
        assert_eq!(
            rt::num::parse_f32_bytes(&wrapped[2..14])
                .unwrap_or(0.0f32)
                .to_bits(),
            0x15ae_43fd
        );
        let bad: bool = match 'try_1: {
            let _ = match rt::num::parse_f32_bytes(&wrapped[2..15]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at == 12,
        };
        assert!(bad);
        // Exact midpoint 1 + 2^-24 padded past 768 digits stays even; a single trailing '1' rounds up.
        // Exact midpoint 1 + 2^-24 padded past 768 digits stays even; a single trailing '1' rounds up.
        let mut mid_even: Str = Str::with_capacity(800);
        mid_even.push_str("1.000000059604644775390625");
        for _i in 0u64..760 {
            rt::text::push_byte(&mut mid_even, b'0');
        }
        assert_eq!(rt::parse_tests::f32_bits(&mid_even), 0x3f80_0000);
        rt::text::push_byte(&mut mid_even, b'1');
        assert_eq!(rt::parse_tests::f32_bits(&mid_even), 0x3f80_0001);
        // >100k leading fractional zeros cancelling the exponent still avoid double rounding.
        // >100k leading fractional zeros cancelling the exponent still avoid double rounding.
        let mut long_zeros: Str = Str::with_capacity(100520);
        long_zeros.push_str("0.");
        for _i in 0u64..100500 {
            rt::text::push_byte(&mut long_zeros, b'0');
        }
        long_zeros.push_str("7038531e100475");
        assert_eq!(rt::parse_tests::f32_bits(&long_zeros), 0x15ae_43fd);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_parse_i64_and_parse_u64_radix_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut long_zeros: Str = Str::with_capacity(40);
        for _i in 0u64..30 {
            rt::text::push_byte(&mut long_zeros, b'0');
        }
        rt::text::push_byte(&mut long_zeros, b'7');
        assert!(rt::parse_tests::parse_int_zero_alloc_check(&long_zeros));
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_w1_const_eval_agrees_with_simd_swar_radix_skip_zeros_and_truncated_f64() {
    rt::testing::check(|| {
        assert!((*rt::parse_tests::PARSE_W1_CONST_OK));
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn digit_value_lut_matches_ascii_digits_and_letters_across_all_256_bytes() {
    rt::testing::check(|| {
        for b in 0..256u64 {
            let ch: u8 = b as u8;
            let want: u8 = if ch >= 48 && ch <= 57 {
                ch - 48
            } else if ch >= 65 && ch <= 90 {
                ch - 55
            } else if ch >= 97 && ch <= 122 {
                ch - 87
            } else {
                255
            };
            assert_eq!(rt::num::digit_value(ch), want);
        }
        Ok(())
    });
}
