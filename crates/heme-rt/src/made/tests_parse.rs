//! Translated from `std.tests.parse`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_reads_one_through_nineteen_nines_and_overflows_at_twenty() {
    rt::testing::check(|| {
        let nines: Str = Str::lit("99999999999999999999");
        let mut want: u64 = 0;
        for w in 0u64..19 {
            want = want * 10 + 9;
            assert_eq!(
                rt::num::parse_u64(&nines[..(w + 1) as usize]).unwrap_or(0),
                want
            );
        }
        assert_eq!(rt::parse_tests::at_of(&nines), -2);
        assert_eq!(rt::parse_tests::at_of("+99999999999999999999"), -2);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_reads_u64_max_and_overflows_one_past_it() {
    rt::testing::check(|| {
        assert_eq!(
            rt::num::parse_u64("18446744073709551615").unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(
            rt::num::parse_u64("+18446744073709551615").unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(
            rt::num::parse_u64("018446744073709551615").unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(rt::parse_tests::at_of("18446744073709551616"), -2);
        assert_eq!(rt::parse_tests::at_of("+18446744073709551616"), -2);
        assert_eq!(rt::parse_tests::at_of("184467440737095516150"), -2);
        assert_eq!(rt::parse_tests::at_of("1111111111111111111a"), 19);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_names_the_first_byte_that_is_not_a_digit_for_every_ascii_byte_and_width() {
    rt::testing::check(|| {
        let mut checked: u64 = 0;
        for len in 1u64..21 {
            for at in 0..len {
                for b in 0u64..128 {
                    if (b < 48 || b > 57) && !(b == 43 && at == 0) {
                        assert_eq!(
                            rt::parse_tests::at_of(&rt::parse_tests::one_byte_off(
                                b as u8, at, len
                            )),
                            at as i64
                        );
                        checked = checked + 1;
                    }
                }
            }
        }
        assert_eq!(checked, 24760);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_takes_one_leading_plus_and_nothing_else_around_the_digits() {
    rt::testing::check(|| {
        assert_eq!(rt::num::parse_u64("+0").unwrap_or(99), 0);
        assert_eq!(
            rt::num::parse_u64("+18446744073709551615").unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(rt::parse_tests::at_of(""), 0);
        assert_eq!(rt::parse_tests::at_of("+"), 1);
        assert_eq!(rt::parse_tests::at_of("++1"), 1);
        assert_eq!(rt::parse_tests::at_of("-0"), 0);
        assert_eq!(rt::parse_tests::at_of(" 1"), 0);
        assert_eq!(rt::parse_tests::at_of("1 "), 1);
        assert_eq!(rt::parse_tests::at_of("+ 1"), 1);
        assert_eq!(rt::parse_tests::at_of("+1234567a"), 8);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_stops_at_the_first_byte_of_a_character_past_ascii() {
    rt::testing::check(|| {
        assert_eq!(rt::parse_tests::at_of("é"), 0);
        assert_eq!(rt::parse_tests::at_of("1234é5678"), 4);
        assert_eq!(rt::parse_tests::at_of("12345678é"), 8);
        assert_eq!(rt::parse_tests::at_of("+é1"), 1);
        assert_eq!(rt::parse_tests::at_of("1234567→"), 7);
        Ok(())
    });
}

// std/parse_tests.blood
/// A digit is checked for being one before it can overflow, so a bad byte where the value would
/// overflow is named, not overflown: 20 digits of u64::MAX then `a` is the `a` at 20.
#[test]
#[cfg(test)]
fn parse_u64_checks_a_byte_before_it_overflows_on_it() {
    rt::testing::check(|| {
        assert_eq!(rt::parse_tests::at_of("99999999999999999999a"), -2);
        assert_eq!(rt::parse_tests::at_of("18446744073709551615a"), 20);
        assert_eq!(rt::num::parse_u64("0000000000000000000001").unwrap_or(0), 1);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_reads_back_every_value_push_u64_writes() {
    rt::testing::check(|| {
        for i in 0u64..2048 {
            let v: u64 = rt::parse_tests::spread(i);
            let mut s: Str = Str::new();
            rt::text::push_u64(&mut s, v);
            assert_eq!(rt::num::parse_u64(&s).unwrap_or(0), v);
            assert_eq!(rt::num::parse_u64(&rt::str_concat("0", &s)).unwrap_or(0), v);
            let plus: Str = rt::str_concat("+", &s);
            assert_eq!(rt::num::parse_u64(&plus).unwrap_or(0), v);
        }
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_i64_reads_signed_edges_boundaries_and_error_positions() {
    rt::testing::check(|| {
        assert_eq!(rt::num::parse_i64("0").unwrap_or(1), 0);
        assert_eq!(rt::num::parse_i64("-0").unwrap_or(1), 0);
        assert_eq!(rt::num::parse_i64("+42").unwrap_or(0), 42);
        assert_eq!(rt::num::parse_i64("-1234567").unwrap_or(0), -1234567);
        assert_eq!(rt::num::parse_i64("-12345678").unwrap_or(0), -12345678);
        assert_eq!(rt::num::parse_i64("-1234567890").unwrap_or(0), -1234567890);
        assert_eq!(
            rt::num::parse_i64("9223372036854775807").unwrap_or(0),
            9223372036854775807
        );
        assert_eq!(
            rt::num::parse_i64("-9223372036854775808").unwrap_or(0),
            -9223372036854775807 - 1
        );
        let ov_pos: bool = match 'try_1: {
            let _: i64 = match rt::num::parse_i64("9223372036854775808") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { at: _ })) => false,
        };
        let ov_neg: bool = match 'try_2: {
            let _: i64 = match rt::num::parse_i64("-9223372036854775809") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { at: _ })) => false,
        };
        assert!(ov_pos && ov_neg);
        let bad_at: u64 = match 'try_3: {
            let _: i64 = match rt::num::parse_i64("-12345678x9") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        assert_eq!(bad_at, 9);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_radix_hex_covers_1_16_digits_mixed_case_leading_zeros_and_bad_byte_offsets() {
    rt::testing::check(|| {
        assert_eq!(rt::num::parse_u64_radix("0", 16).unwrap_or(1), 0);
        assert_eq!(rt::num::parse_u64_radix("fF", 16).unwrap_or(0), 255);
        assert_eq!(
            rt::num::parse_u64_radix("+deadBEEF", 16).unwrap_or(0),
            0xdeadbeef
        );
        assert_eq!(rt::num::parse_u64_radix("12345", 16).unwrap_or(0), 0x12345);
        assert_eq!(
            rt::num::parse_u64_radix("0123456789abcdef", 16).unwrap_or(0),
            0x0123456789abcdef
        );
        assert_eq!(
            rt::num::parse_u64_radix("FFFFFFFFFFFFFFFF", 16).unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(
            rt::num::parse_u64_radix("0000000000000000f", 16).unwrap_or(0),
            15
        );
        let ov: bool = match 'try_1: {
            let _: u64 = match rt::num::parse_u64_radix("10000000000000000", 16) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { at: _ })) => false,
        };
        assert!(ov);
        let bad1: u64 = match 'try_2: {
            let _: u64 = match rt::num::parse_u64_radix("1234g678", 16) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        let bad2: u64 = match 'try_3: {
            let _: u64 = match rt::num::parse_u64_radix("0123456789abzdef", 16) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        let bad3: u64 = match 'try_4: {
            let _: u64 = match rt::num::parse_u64_radix("12@4", 16) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        assert!(bad1 == 4 && bad2 == 12 && bad3 == 2);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_swar_fast_path_matches_ieee_754_bits_across_signs_exponents_and_specials() {
    rt::testing::check(|| {
        assert!(rt::num::parse_f64("1234.5678").unwrap_or(0.0) == 1234.5678);
        assert!(rt::num::parse_f64("-1234.5678").unwrap_or(0.0) == -1234.5678);
        assert!(rt::num::parse_f64("123.456e-7").unwrap_or(0.0) == 123.456e-7);
        assert!(rt::num::parse_f64("1.234e+10").unwrap_or(0.0) == 1.234e10);
        assert_eq!(
            rt::num::parse_f64("-0.0000000").unwrap_or(1.0).to_bits(),
            (-0.0f64).to_bits()
        );
        assert!(rt::num::parse_f64("+.123456").unwrap_or(0.0) == 0.123456);
        assert!(rt::num::parse_f64("1234567.").unwrap_or(0.0) == 1234567.0);
        assert!(rt::num::parse_f64("9999999.99999999").unwrap_or(0.0) == 9999999.99999999);
        assert!(rt::num::parse_f64("0.125").unwrap_or(0.0) == 0.125);
        assert!(rt::num::parse_f64(".5").unwrap_or(0.0) == 0.5);
        assert!(rt::num::parse_f64("12345678").unwrap_or(0.0) == 12345678.0);
        assert!(rt::num::parse_f64("inf").unwrap_or(0.0) == 1.0 / 0.0);
        assert!(rt::num::parse_f64("-INFINITY").unwrap_or(0.0) == -1.0 / 0.0);
        let nan_v: f64 = rt::num::parse_f64("NaN").unwrap_or(0.0);
        assert!(nan_v.is_nan());
        let bad_dot: u64 = match 'try_1: {
            let _ = match rt::num::parse_f64(".") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        let bad_exp: u64 = match 'try_2: {
            let _ = match rt::num::parse_f64("1234.56e") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        let bad_tail: u64 = match 'try_3: {
            let _ = match rt::num::parse_f64("1234.5678x") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert!(bad_dot == 1 && bad_exp == 8 && bad_tail == 9);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_eisel_lemire_handles_zero_subnormals_overflows_ties_and_nigel_tao_hard_cases() {
    rt::testing::check(|| {
        // Signed zeros & trailing/leading zeros
        // Signed zeros & trailing/leading zeros
        assert_eq!(rt::parse_tests::f64_bits("0"), 0x0000_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits("+0.0"), 0x0000_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits("-0"), 0x8000_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits("-0.0"), 0x8000_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits("-.0"), 0x8000_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits("-0."), 0x8000_0000_0000_0000);
        assert_eq!(
            rt::parse_tests::f64_bits("-0e9999999"),
            0x8000_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-0.00000000000000000000"),
            0x8000_0000_0000_0000
        );
        // Subnormals, underflow, MIN_POSITIVE, MAX, overflow
        // Subnormals, underflow, MIN_POSITIVE, MAX, overflow
        assert_eq!(rt::parse_tests::f64_bits("5e-324"), 0x0000_0000_0000_0001);
        assert_eq!(rt::parse_tests::f64_bits("-5e-324"), 0x8000_0000_0000_0001);
        assert_eq!(
            rt::parse_tests::f64_bits("2.4703282292062327e-324"),
            0x0000_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.4703282292062328e-324"),
            0x0000_0000_0000_0001
        );
        assert_eq!(rt::parse_tests::f64_bits("1e-325"), 0x0000_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits("-1e-325"), 0x8000_0000_0000_0000);
        assert_eq!(
            rt::parse_tests::f64_bits("9999999999999999999e-343"),
            0x0000_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072009e-308"),
            0x000f_ffff_ffff_ffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072011e-308"),
            0x000f_ffff_ffff_ffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072012e-308"),
            0x0010_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072014e-308"),
            0x0010_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-2.2250738585072014e-308"),
            0x8010_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.7976931348623157e308"),
            0x7fef_ffff_ffff_ffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.7976931348623158e308"),
            0x7fef_ffff_ffff_ffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.7976931348623159e308"),
            0x7ff0_0000_0000_0000
        );
        assert_eq!(rt::parse_tests::f64_bits("1e309"), 0x7ff0_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits("-1e309"), 0xfff0_0000_0000_0000);
        // Halfway ties (round-to-nearest-even) & Clinger/Lemire boundaries
        // Halfway ties (round-to-nearest-even) & Clinger/Lemire boundaries
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740992.0"),
            0x4340_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740993.0"),
            0x4340_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740994.0"),
            0x4340_0000_0000_0001
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740995.0"),
            0x4340_0000_0000_0002
        );
        assert_eq!(
            rt::parse_tests::f64_bits("18014398509481986.0"),
            0x4350_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("18014398509481990.0"),
            0x4350_0000_0000_0002
        );
        assert_eq!(
            rt::parse_tests::f64_bits("45035996273704965e-1"),
            0x4330_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("45035996273704975e-1"),
            0x4330_0000_0000_0002
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740992e22"),
            0x47d0_f0cf_064d_d592
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740992e23"),
            0x4805_2d02_c7e1_4af6
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740992e-22"),
            0x3eae_3920_1017_5ee6
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740992e-23"),
            0x3e78_2db3_4012_b251
        );
        // Nigel Tao Eisel-Lemire hard decimal strings
        // Nigel Tao Eisel-Lemire hard decimal strings
        assert_eq!(
            rt::parse_tests::f64_bits("36028797018963968e-55"),
            0x37f3_9dae_6f76_d883
        );
        assert_eq!(
            rt::parse_tests::f64_bits("72057594037927936e-56"),
            0x37cf_62b0_b257_c0d2
        );
        assert_eq!(
            rt::parse_tests::f64_bits("3689348814741910323e10"),
            0x45dd_cd65_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("8920569205968592385e-320"),
            0x016e_964b_c0a9_0877
        );
        assert_eq!(
            rt::parse_tests::f64_bits("762939453125e-16"),
            0x3f14_0000_0000_0000
        );
        // Leading zeros and 19..29 digit strings
        // Leading zeros and 19..29 digit strings
        assert_eq!(
            rt::parse_tests::f64_bits("000000000000000000001.5"),
            1.5f64.to_bits()
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.00000000000000000000123"),
            0x3b97_3bea_3f91_f75a
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1234567890123456789.0"),
            0x43b1_2210_f47d_e981
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1234567890123456789.5"),
            0x43b1_2210_f47d_e981
        );
        assert_eq!(
            rt::parse_tests::f64_bits("12345678901234567890"),
            0x43e5_6a95_319d_63e1
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9999999999999999999"),
            0x43e1_58e4_6091_3d00
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.12345678901234567890123456789"),
            0x3fbf_9add_3746_f65f
        );
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_reports_exact_malformed_byte_offsets_across_swar_exponent_and_fallback_paths() {
    rt::testing::check(|| {
        assert_eq!(rt::parse_tests::f64_bad_at(""), 0);
        assert_eq!(rt::parse_tests::f64_bad_at("+"), 1);
        assert_eq!(rt::parse_tests::f64_bad_at("-"), 1);
        assert_eq!(rt::parse_tests::f64_bad_at("."), 1);
        assert_eq!(rt::parse_tests::f64_bad_at("+."), 2);
        assert_eq!(rt::parse_tests::f64_bad_at("-."), 2);
        assert_eq!(rt::parse_tests::f64_bad_at(".e"), 1);
        assert_eq!(rt::parse_tests::f64_bad_at("1.e"), 3);
        assert_eq!(rt::parse_tests::f64_bad_at("1.E"), 3);
        assert_eq!(rt::parse_tests::f64_bad_at(".e5"), 1);
        assert_eq!(rt::parse_tests::f64_bad_at("1..2"), 2);
        assert_eq!(rt::parse_tests::f64_bad_at("1.e+"), 4);
        assert_eq!(rt::parse_tests::f64_bad_at("1.e-"), 4);
        assert_eq!(rt::parse_tests::f64_bad_at("1.e+x"), 4);
        assert_eq!(rt::parse_tests::f64_bad_at("1.2e3x"), 5);
        assert_eq!(rt::parse_tests::f64_bad_at("1.2e34x"), 6);
        assert_eq!(rt::parse_tests::f64_bad_at("1.2e345x"), 7);
        assert_eq!(rt::parse_tests::f64_bad_at("1.2e3456x"), 8);
        assert_eq!(rt::parse_tests::f64_bad_at(" 1.0"), 0);
        assert_eq!(rt::parse_tests::f64_bad_at("1.0 "), 3);
        assert_eq!(rt::parse_tests::f64_bad_at("1_000"), 1);
        assert_eq!(rt::parse_tests::f64_bad_at("12345678x"), 8);
        assert_eq!(rt::parse_tests::f64_bad_at("123456.x"), 7);
        assert_eq!(rt::parse_tests::f64_bad_at("123456.e"), 8);
        assert_eq!(rt::parse_tests::f64_bad_at("1.2345678901234567x"), 18);
        assert_eq!(rt::parse_tests::f64_bad_at("1.2345678901234567e12x"), 21);
        assert_eq!(rt::parse_tests::f64_bad_at("0e99999999x"), 10);
        assert_eq!(rt::parse_tests::f64_bad_at("infinity "), 0);
        assert_eq!(rt::parse_tests::f64_bad_at("é"), 0);
        assert_eq!(rt::parse_tests::f64_bad_at("1.2345678901234567é"), 18);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_round_trips_all_2047_exponent_boundaries_and_4096_deterministic_floats_bit_for_bit() {
    rt::testing::check(|| {
        let mut buf: Str = Str::with_capacity(32);
        let mut checked: u64 = 0;
        let mut bad: u64 = 0;
        for ex in 0..2047u64 {
            let base_b: u64 = ex << 52u64;
            for d in 0..3u64 {
                let b: u64 = if d == 0 {
                    if base_b > 0 { base_b - 1 } else { 0 }
                } else if d == 1 {
                    base_b
                } else {
                    base_b + 1
                };
                let want: u64 = b | (if (ex & 1) != 0 { 1u64 << 63u64 } else { 0 });
                buf.clear();
                rt::text::push_f64_shortest(&mut buf, f64::from_bits(want));
                if rt::parse_tests::f64_bits(&buf) != want {
                    bad = bad + 1;
                }
                checked = checked + 1;
            }
        }
        for i in 0..4096u64 {
            let want: u64 = rt::parse_tests::spread(i + 1);
            if (want & 0x7ff0_0000_0000_0000) != 0x7ff0_0000_0000_0000 {
                buf.clear();
                rt::text::push_f64_shortest(&mut buf, f64::from_bits(want));
                if rt::parse_tests::f64_bits(&buf) != want {
                    bad = bad + 1;
                }
                checked = checked + 1;
            }
        }
        assert!(checked > 10000 && bad == 0);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_and_parse_i64_inline_swar_cover_leading_plus_16_byte_signed_and_20_digit_edges() {
    rt::testing::check(|| {
        assert_eq!(rt::num::parse_u64("+1234567").unwrap_or(0), 1234567);
        assert_eq!(rt::num::parse_u64("+999").unwrap_or(0), 999);
        let plus_swar4_bad: u64 = match 'try_1: {
            let _: u64 = match rt::num::parse_u64("+9x9") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        assert_eq!(plus_swar4_bad, 2);
        assert_eq!(rt::num::parse_u64("+12345678").unwrap_or(0), 12345678);
        assert_eq!(rt::num::parse_u64("+123456789").unwrap_or(0), 123456789);
        assert_eq!(
            rt::num::parse_u64("+123456789012345").unwrap_or(0),
            123456789012345
        );
        assert_eq!(
            rt::num::parse_u64("+123456789012345678").unwrap_or(0),
            123456789012345678
        );
        assert_eq!(
            rt::num::parse_u64("+1234567890123456789").unwrap_or(0),
            1234567890123456789
        );
        assert_eq!(
            rt::num::parse_u64("+18446744073709551615").unwrap_or(0),
            18446744073709551615
        );
        assert_eq!(rt::num::parse_u64("00000000000000000042").unwrap_or(0), 42);
        assert_eq!(rt::parse_tests::at_of("+18446744073709551616"), -2);
        assert_eq!(rt::parse_tests::at_of("++123456"), 1);
        assert_eq!(rt::parse_tests::at_of("+123456x"), 7);
        assert_eq!(rt::parse_tests::at_of("+1234567x"), 8);
        assert_eq!(rt::parse_tests::at_of("+1234567x9"), 8);
        assert_eq!(rt::parse_tests::at_of("+123456789012345x78"), 16);
        assert_eq!(rt::parse_tests::at_of("1844674407370955161x"), 19);
        assert_eq!(rt::parse_tests::at_of("9999999999999999999x"), 19);
        // Signed widths 1..=20 including 16-byte exact boundary (tail == 8) and i64 MIN/MAX.
        // Signed widths 1..=20 including 16-byte exact boundary (tail == 8) and i64 MIN/MAX.
        assert_eq!(rt::num::parse_i64("-0").unwrap_or(1), 0);
        assert_eq!(rt::num::parse_i64("+0").unwrap_or(1), 0);
        assert_eq!(rt::num::parse_i64("-123").unwrap_or(0), -123);
        assert_eq!(rt::num::parse_i64("-1234").unwrap_or(0), -1234);
        assert_eq!(rt::num::parse_i64("-123456").unwrap_or(0), -123456);
        assert_eq!(rt::num::parse_i64("+123456").unwrap_or(0), 123456);
        assert_eq!(
            rt::num::parse_i64("1234567890123456").unwrap_or(0),
            1234567890123456
        );
        assert_eq!(
            rt::num::parse_i64("-123456789012345").unwrap_or(0),
            -123456789012345
        );
        assert_eq!(
            rt::num::parse_i64("+123456789012345").unwrap_or(0),
            123456789012345
        );
        assert_eq!(
            rt::num::parse_i64("12345678901234567").unwrap_or(0),
            12345678901234567
        );
        assert_eq!(
            rt::num::parse_i64("-123456789012345678").unwrap_or(0),
            -123456789012345678
        );
        assert_eq!(
            rt::num::parse_i64("+9223372036854775807").unwrap_or(0),
            9223372036854775807
        );
        assert_eq!(
            rt::num::parse_i64("-9223372036854775808").unwrap_or(0),
            -9223372036854775807 - 1
        );
        let ov_pos: bool = match 'try_2: {
            let _: i64 = match rt::num::parse_i64("+9223372036854775808") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { at: _ })) => false,
        };
        let ov_neg: bool = match 'try_3: {
            let _: i64 = match rt::num::parse_i64("-9223372036854775809") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { at: _ })) => false,
        };
        let ov_20: bool = match 'try_4: {
            let _: i64 = match rt::num::parse_i64("99999999999999999999") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(Overflow {})) => true,
            Err(rt::OneOf2::A(Malformed { at: _ })) => false,
        };
        let bad_neg20: u64 = match 'try_5: {
            let _: i64 = match rt::num::parse_i64("-999999999999999999x") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        let bad_u20: u64 = match 'try_6: {
            let _: i64 = match rt::num::parse_i64("9999999999999999999x") {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        let bad_m4: u64 = match 'try_7: {
            let _: i64 = match rt::num::parse_i64("--23") {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(rt::OneOf2::A(Malformed { at })) => at,
            Err(rt::OneOf2::B(Overflow {})) => 98,
        };
        assert!(ov_pos && ov_neg && ov_20 && bad_neg20 == 19 && bad_u20 == 19 && bad_m4 == 1);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_8_9_byte_dot_splice_large_0_integers_and_subnormal_eisel_lemire_match_ieee_754_bits() {
    rt::testing::check(|| {
        assert_eq!(rt::parse_tests::f64_bits("123456.0"), 0x40fe240000000000);
        assert_eq!(rt::parse_tests::f64_bits("-123456.0"), 0xc0fe240000000000);
        assert_eq!(rt::parse_tests::f64_bits("000000.0"), 0x0000000000000000);
        assert_eq!(rt::parse_tests::f64_bits("-000000.0"), 0x8000000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1234567."), 0x4132d68700000000);
        assert_eq!(rt::parse_tests::f64_bits("123456.7"), 0x40fe240b33333333);
        assert_eq!(rt::parse_tests::f64_bits("12345.67"), 0x40c81cd5c28f5c29);
        assert_eq!(rt::parse_tests::f64_bits("1234.567"), 0x40934a449ba5e354);
        assert_eq!(rt::parse_tests::f64_bits("123.4567"), 0x405edd3a92a30553);
        assert_eq!(rt::parse_tests::f64_bits("12.34567"), 0x4028b0fba8826aa9);
        assert_eq!(rt::parse_tests::f64_bits("1234567.8"), 0x4132d687cccccccd);
        assert_eq!(rt::parse_tests::f64_bits("123456.78"), 0x40fe240c7ae147ae);
        assert_eq!(rt::parse_tests::f64_bits("12345.678"), 0x40c81cd6c8b43958);
        assert_eq!(rt::parse_tests::f64_bits("1234.5678"), 0x40934a456d5cfaad);
        assert_eq!(rt::parse_tests::f64_bits("123.45678"), 0x405edd3be22e5de1);
        assert_eq!(rt::parse_tests::f64_bits("12.345678"), 0x4028b0fcb4f1e4b4);
        assert_eq!(rt::parse_tests::f64_bits("12345678"), 0x41678c29c0000000);
        assert_eq!(rt::parse_tests::f64_bits("-12345678"), 0xc1678c29c0000000);
        assert_eq!(rt::parse_tests::f64_bits("123456789"), 0x419d6f3454000000);
        assert_eq!(rt::parse_tests::f64_bits("-123456789"), 0xc19d6f3454000000);
        assert_eq!(
            rt::parse_tests::f64_bits("12345.6e2"),
            1234560.0f64.to_bits()
        );
        assert_eq!(rt::parse_tests::f64_bad_at("123456.0x"), 8);
        assert_eq!(rt::parse_tests::f64_bad_at("12345.67x"), 8);
        assert_eq!(rt::parse_tests::f64_bad_at("123456.7e"), 9);
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740992.0"),
            0x4340000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740993.0"),
            0x4340000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9223372036854775807.0"),
            0x43e0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9500000000000000000.0"),
            0x43e07ad8f556c6c0
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-9500000000000000000.0"),
            0xc3e07ad8f556c6c0
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9999999999999999999.0"),
            0x43e158e460913d00
        );
        assert_eq!(rt::parse_tests::f64_bits("5e-324"), 0x0000000000000001);
        assert_eq!(rt::parse_tests::f64_bits("-5e-324"), 0x8000000000000001);
        assert_eq!(rt::parse_tests::f64_bits("2.5e-324"), 0x0000000000000001);
        assert_eq!(
            rt::parse_tests::f64_bits("2.4703282292062327e-324"),
            0x0000000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.4703282292062328e-324"),
            0x0000000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits("7.410984687618698e-324"),
            0x0000000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits("7.410984687618699e-324"),
            0x0000000000000002
        );
        assert_eq!(rt::parse_tests::f64_bits("1e-323"), 0x0000000000000002);
        assert_eq!(rt::parse_tests::f64_bits("1e-310"), 0x000012688b70e62b);
        assert_eq!(rt::parse_tests::f64_bits("-1e-310"), 0x800012688b70e62b);
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072009e-308"),
            0x000fffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072011e-308"),
            0x000fffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072014e-308"),
            0x0010000000000000
        );
        // Exhaustive round-trip across all 52 subnormal bit boundaries + 2048 pseudo-random subnormals.
        // Exhaustive round-trip across all 52 subnormal bit boundaries + 2048 pseudo-random subnormals.
        let mut buf: Str = Str::with_capacity(32);
        let mut bad: u64 = 0;
        for b in 0..52u64 {
            let p: u64 = 1u64 << b;
            for d in 0..3u64 {
                let m: u64 = if d == 0 {
                    p - 1
                } else if d == 1 {
                    p
                } else {
                    p + 1
                };
                let want: u64 = m | (if (b & 1) != 0 { 1u64 << 63u64 } else { 0 });
                buf.clear();
                rt::text::push_f64_shortest(&mut buf, f64::from_bits(want));
                if rt::parse_tests::f64_bits(&buf) != want {
                    bad = bad + 1;
                }
            }
        }
        for i in 0..2048u64 {
            let h: u64 = rt::parse_tests::spread(i + 0x12345);
            let want: u64 = (h & 0x8000_0000_0000_0000) | (h & 0x000f_ffff_ffff_ffff);
            buf.clear();
            rt::text::push_f64_shortest(&mut buf, f64::from_bits(want));
            if rt::parse_tests::f64_bits(&buf) != want {
                bad = bad + 1;
            }
        }
        assert_eq!(bad, 0);
        Ok(())
    });
}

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
fn parse_f64_exact_752_and_768_digit_binary64_midpoints_sticky_bit_inf_nan_and_malformed_edges() {
    rt::testing::check(|| {
        let m0: Str = Str::lit(
            "24703282292062327208828439643411068618252990130716238221279284125033775363510437593264991818081799618989828234772285886546332835517796989819938739800539093906315035659515570226392290858392449105184435931802849936536152500319370457678249219365623669863658480757001585769269903706311928279558551332927834338409351978015531246597263579574622766465272827220056374006485499977096599470454020828166226237857393450736339007967761930577506740176324673600968951340535537458516661134223766678604162159680461914467291840300530057530849048765391711386591646239524912623653881879636239373280423891018672348497668235089863388587925628302755995657524455507255189313690836254779186948667994968324049705821028513185451396213837722826145437693412532098591327667236328125e-1075",
        );
        let m0_up: Str = Str::lit(
            "2470328229206232720882843964341106861825299013071623822127928412503377536351043759326499181808179961898982823477228588654633283551779698981993873980053909390631503565951557022639229085839244910518443593180284993653615250031937045767824921936562366986365848075700158576926990370631192827955855133292783433840935197801553124659726357957462276646527282722005637400648549997709659947045402082816622623785739345073633900796776193057750674017632467360096895134053553745851666113422376667860416215968046191446729184030053005753084904876539171138659164623952491262365388187963623937328042389101867234849766823508986338858792562830275599565752445550725518931369083625477918694866799496832404970582102851318545139621383772282614543769341253209859132766723632812500001e-1080",
        );
        assert_eq!(rt::parse_tests::f64_bits(&m0), 0x0000_0000_0000_0000);
        assert_eq!(rt::parse_tests::f64_bits(&m0_up), 0x0000_0000_0000_0001);
        let m_sub: Str = Str::lit(
            "222507385850720113605740979670913197593481954635164564802342610972482222202107694551652952390813508791414915891303962110687008643869459464552765720740782062174337998814106326732925355228688137214901298112245145188984905722230728525513315575501591439747639798341180199932396254828901710708185069063066665599493827577257201576306269066333264756530000924588831643303777979186961204949739037782970490505108060994073026293712895895000358379996720725430436028407889577179615094551674824347103070260914462157228988025818254518032570701886087211312807951223342628836862232150377566662250398253433597456888442390026549819838548794829220689472168983109969836584681402285424333066033985088644580400103493397042756718644338377048603786162277173854562306587467901408672332763671875e-1075",
        );
        assert_eq!(rt::parse_tests::f64_bits(&m_sub), 0x0010_0000_0000_0000);
        // 768-digit even midpoint: exact + trailing zeros stay even; sticky '1' past digit 768 rounds up.
        // 768-digit even midpoint: exact + trailing zeros stay even; sticky '1' past digit 768 rounds up.
        let m_even: Str = Str::lit(
            "445014771701440202508199667279499186358524265859260511351695091228726223124931264069530541271189424317838013700808305231545782515453032382772695923684574304409936197089118747150815050941806048037511737832041185193533879641611520514874130831632725201246060231058690536206311752656217652146466431814205051640436322226680064743260560117135282915796422274554896821334728738317548403413978098469341510556195293821919814730032341053661708792231510873354131880491105553390278848567812190177545006298062245710295816371174594568773301103242116891776567137054973871082078224775842509670618916870627821633352993761380751142008862499795052791018709663463944015644907297315659352441231715398102212132212018470035807616260163568645811358486831521563686919762403704226016998291015625e-1075",
        );
        let m_even_z: Str = Str::lit(
            "4450147717014402025081996672794991863585242658592605113516950912287262231249312640695305412711894243178380137008083052315457825154530323827726959236845743044099361970891187471508150509418060480375117378320411851935338796416115205148741308316327252012460602310586905362063117526562176521464664318142050516404363222266800647432605601171352829157964222745548968213347287383175484034139780984693415105561952938219198147300323410536617087922315108733541318804911055533902788485678121901775450062980622457102958163711745945687733011032421168917765671370549738710820782247758425096706189168706278216333529937613807511420088624997950527910187096634639440156449072973156593524412317153981022121322120184700358076162601635686458113584868315215636869197624037042260169982910156250000e-1079",
        );
        let m_even_up: Str = Str::lit(
            "4450147717014402025081996672794991863585242658592605113516950912287262231249312640695305412711894243178380137008083052315457825154530323827726959236845743044099361970891187471508150509418060480375117378320411851935338796416115205148741308316327252012460602310586905362063117526562176521464664318142050516404363222266800647432605601171352829157964222745548968213347287383175484034139780984693415105561952938219198147300323410536617087922315108733541318804911055533902788485678121901775450062980622457102958163711745945687733011032421168917765671370549738710820782247758425096706189168706278216333529937613807511420088624997950527910187096634639440156449072973156593524412317153981022121322120184700358076162601635686458113584868315215636869197624037042260169982910156250001e-1079",
        );
        assert_eq!(rt::parse_tests::f64_bits(&m_even), 0x001f_ffff_ffff_fffe);
        assert_eq!(rt::parse_tests::f64_bits(&m_even_z), 0x001f_ffff_ffff_fffe);
        assert_eq!(rt::parse_tests::f64_bits(&m_even_up), 0x001f_ffff_ffff_ffff);
        let m_odd: Str = Str::lit(
            "445014771701440251914764251404153604015403552681397747857675352661202665683499514137081268292064610847821649864407543211202252060024805475438366959278553944287415798167306559780886369972946500822093454616939395562405743247311393587179131470373640557744498962306030263523273266659389190686273844438061610757538988082348741561964516148197776110323581423800429751880383178430296416384978052662540451464236950154372290444819242526339724727755372028367612233140452755328181529638887107210867274745595602918620135732098423503356981704302231953474664667838396644265370703825667756978382676143106568194200775798725448137345332679521829966869966268975935330693818311826037979822904224956476109468201955118135219258317189939548603786162277173854562306587467901408672332763671875e-1075",
        );
        assert_eq!(rt::parse_tests::f64_bits(&m_odd), 0x0020_0000_0000_0000);
        // Special float literals & malformed inputs.
        // Special float literals & malformed inputs.
        assert_eq!(rt::parse_tests::f64_bits("inf"), 0x7ff0_0000_0000_0000);
        assert_eq!(
            rt::parse_tests::f64_bits("+INFINITY"),
            0x7ff0_0000_0000_0000
        );
        assert_eq!(rt::parse_tests::f64_bits("-InF"), 0xfff0_0000_0000_0000);
        let n1: f64 = rt::num::parse_f64("NaN").unwrap_or(0.0);
        let n2: f64 = rt::num::parse_f64("-nan").unwrap_or(0.0);
        assert!(n1.is_nan() && n2.is_nan());
        assert!(
            rt::parse_tests::parse_f64_bad("") == 0
                && rt::parse_tests::parse_f64_bad(".") == 1
                && rt::parse_tests::parse_f64_bad("+.") == 2
                && rt::parse_tests::parse_f64_bad("-.") == 2
        );
        assert!(
            rt::parse_tests::parse_f64_bad("1e") == 2
                && rt::parse_tests::parse_f64_bad("1e+") == 3
                && rt::parse_tests::parse_f64_bad("1e-") == 3
        );
        assert!(
            rt::parse_tests::parse_f64_bad("1.2.3") == 3
                && rt::parse_tests::parse_f64_bad("1_0") == 1
                && rt::parse_tests::parse_f64_bad(" 1") == 0
                && rt::parse_tests::parse_f64_bad("1 ") == 1
        );
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_bytes_parses_exact_floats_with_zero_heap_allocations() {
    rt::testing::check(|| {
        assert!(rt::parse_tests::parse_f64_bytes_zero_alloc_check());
        let bad: bool = match 'try_1: {
            let _ = match rt::num::parse_f64_bytes(b"12.34x") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at == 5,
        };
        assert!(bad);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_i64_radix_hex_keeps_sign_offsets_across_word_boundaries() {
    rt::testing::check(|| {
        rt::parse_tests::check_parse_hex_radix_zero_alloc();
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_i64_radix_requires_a_radix_from_2_through_36() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::parse_tests::parse_i64_radix_status("", 1);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = rt::parse_tests::parse_i64_radix_status("-1", 37);
        });
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_bool_narrow_integer_parsers_and_parse_i64_radix_cover_bounds_and_errors_with_zero_allocs()
{
    rt::testing::check(|| {
        rt::parse_tests::check_parse_bounds_zero_alloc();
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f32_performs_single_ieee_754_rounding_across_double_rounding_midpoint_subnormal_and_overflow_edges()
 {
    rt::testing::check(|| {
        // Classic double-rounding witnesses (where parse_f64(s).to_f32() is off by 1 ULP).
        // Classic double-rounding witnesses (where parse_f64(s).to_f32() is off by 1 ULP).
        assert_eq!(rt::parse_tests::f32_bits("7.038531e-26"), 0x15ae_43fd);
        assert_eq!(rt::parse_tests::f32_bits("-7.038531e-26"), 0x95ae_43fd);
        assert_eq!(rt::parse_tests::f32_bits("+7.038531E-0026"), 0x15ae_43fd);
        assert_eq!(rt::parse_tests::f32_bits("1.0000001788139343"), 0x3f80_0001);
        assert_eq!(
            rt::parse_tests::f32_bits("-1.0000001788139343"),
            0xbf80_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.0000001788139343261718749999"),
            0x3f80_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.000000178813934326171875"),
            0x3f80_0002
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.0000001788139343261718750001"),
            0x3f80_0002
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.0000000596046447753906249999"),
            0x3f80_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.000000059604644775390625"),
            0x3f80_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.0000000596046447753906250001"),
            0x3f80_0001
        );
        assert_eq!(rt::parse_tests::f32_bits("0.9999999701976776"), 0x3f7f_ffff);
        assert_eq!(
            rt::parse_tests::f32_bits("9999999701976776123046875e-25"),
            0x3f80_0000
        );
        assert_eq!(rt::parse_tests::f32_bits("8.589973e9"), 0x5000_0026);
        // Integer ties-to-even at 2^24.
        // Integer ties-to-even at 2^24.
        assert_eq!(rt::parse_tests::f32_bits("16777216.0"), 0x4b80_0000);
        assert_eq!(rt::parse_tests::f32_bits("16777217.0"), 0x4b80_0000);
        assert_eq!(rt::parse_tests::f32_bits("16777218.0"), 0x4b80_0001);
        assert_eq!(rt::parse_tests::f32_bits("16777219.0"), 0x4b80_0002);
        // Zero, signed zero, and subnormal boundaries (including exact 2^-150, 3*2^-150, 5*2^-150).
        // Zero, signed zero, and subnormal boundaries (including exact 2^-150, 3*2^-150, 5*2^-150).
        assert_eq!(rt::parse_tests::f32_bits("0"), 0x0000_0000);
        assert_eq!(rt::parse_tests::f32_bits("+0.0"), 0x0000_0000);
        assert_eq!(rt::parse_tests::f32_bits("-0"), 0x8000_0000);
        assert_eq!(rt::parse_tests::f32_bits("-0.0"), 0x8000_0000);
        assert_eq!(rt::parse_tests::f32_bits("-.0"), 0x8000_0000);
        assert_eq!(rt::parse_tests::f32_bits("-0."), 0x8000_0000);
        assert_eq!(rt::parse_tests::f32_bits("1e-50"), 0x0000_0000);
        assert_eq!(rt::parse_tests::f32_bits("-1e-50"), 0x8000_0000);
        assert_eq!(rt::parse_tests::f32_bits("1e-400"), 0x0000_0000);
        assert_eq!(rt::parse_tests::f32_bits("-1e-400"), 0x8000_0000);
        assert_eq!(
            rt::parse_tests::f32_bits("1.401298464324817e-45"),
            0x0000_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits("7.006492321624085e-46"),
            0x0000_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits("7.006492321624086e-46"),
            0x0000_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits("-7.006492321624086e-46"),
            0x8000_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits("2.1019476964872256e-45"),
            0x0000_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "700649232162408535461864791644958065640130970938257885878534141944895541342930300743319094181060791015625e-150"
            ),
            0x0000_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "-700649232162408535461864791644958065640130970938257885878534141944895541342930300743319094181060791015625e-150"
            ),
            0x8000_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "70064923216240853546186479164495806564013097093825788587853414194489554134293030074331909418106079101562500000000000000000001e-170"
            ),
            0x0000_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "2101947696487225606385594374934874196920392912814773657635602425834686624028790902229957282543182373046875e-150"
            ),
            0x0000_0002
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "3503246160812042677309323958224790328200654854691289429392670709724477706714651503716595470905303955078125e-150"
            ),
            0x0000_0002
        );
        // Subnormal-to-normal boundary (f32.MIN_POSITIVE = 0x0080_0000).
        // Subnormal-to-normal boundary (f32.MIN_POSITIVE = 0x0080_0000).
        assert_eq!(
            rt::parse_tests::f32_bits("1.1754942106924411e-38"),
            0x007f_ffff
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.17549428075736429e-38"),
            0x007f_ffff
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.1754942807573643e-38"),
            0x0080_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.1754943508222875e-38"),
            0x0080_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "11754942807573642917278829910357665133228589927589904276829631184250030649651730385585324256680905818939208984375e-150"
            ),
            0x0080_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "1175494280757364291727882991035766513322858992758990427682963118425003064965173038558532425668090581893920898437499999999999999999999e-170"
            ),
            0x007f_ffff
        );
        // Max finite (f32.MAX = 0x7f7f_ffff) and overflow boundary (exact midpoint (2^25 - 1) * 2^103).
        // Max finite (f32.MAX = 0x7f7f_ffff) and overflow boundary (exact midpoint (2^25 - 1) * 2^103).
        assert_eq!(
            rt::parse_tests::f32_bits("3.4028234663852886e38"),
            0x7f7f_ffff
        );
        assert_eq!(
            rt::parse_tests::f32_bits("3.4028235677973365e38"),
            0x7f7f_ffff
        );
        assert_eq!(
            rt::parse_tests::f32_bits("3.4028235677973366e38"),
            0x7f7f_ffff
        );
        assert_eq!(
            rt::parse_tests::f32_bits("-3.4028235677973366e38"),
            0xff7f_ffff
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "340282356779733661637539395458142568447.99999999999999999999"
            ),
            0x7f7f_ffff
        );
        assert_eq!(
            rt::parse_tests::f32_bits("340282356779733661637539395458142568448"),
            0x7f80_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits("-340282356779733661637539395458142568448"),
            0xff80_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits("3.4028235677973367e38"),
            0x7f80_0000
        );
        assert_eq!(rt::parse_tests::f32_bits("3.5e38"), 0x7f80_0000);
        assert_eq!(rt::parse_tests::f32_bits("-3.5e38"), 0xff80_0000);
        assert_eq!(rt::parse_tests::f32_bits("1e309"), 0x7f80_0000);
        assert_eq!(rt::parse_tests::f32_bits("-1e309"), 0xff80_0000);
        // Ordinary values, specials, and malformed byte offsets (matching parse_f64).
        // Ordinary values, specials, and malformed byte offsets (matching parse_f64).
        assert!(
            rt::parse_tests::f32_bits("0.1") == 0x3dcc_cccd
                && rt::parse_tests::f32_bits("0.5") == 0x3f00_0000
        );
        assert!(
            rt::parse_tests::f32_bits("1.5") == 0x3fc0_0000
                && rt::parse_tests::f32_bits("-2.25") == 0xc010_0000
        );
        assert!(
            rt::parse_tests::f32_bits("inf") == 0x7f80_0000
                && rt::parse_tests::f32_bits("+INFINITY") == 0x7f80_0000
        );
        assert_eq!(rt::parse_tests::f32_bits("-InF"), 0xff80_0000);
        assert!(rt::num::parse_f32("NaN").unwrap_or(0.0f32).is_nan());
        assert!(rt::num::parse_f32("-nan").unwrap_or(0.0f32).is_nan());
        assert!(
            rt::parse_tests::f32_bad_at("") == 0
                && rt::parse_tests::f32_bad_at("+") == 1
                && rt::parse_tests::f32_bad_at("-") == 1
        );
        assert!(
            rt::parse_tests::f32_bad_at(".") == 1
                && rt::parse_tests::f32_bad_at("+.") == 2
                && rt::parse_tests::f32_bad_at("-.") == 2
        );
        assert!(
            rt::parse_tests::f32_bad_at("1e") == 2
                && rt::parse_tests::f32_bad_at("1e+") == 3
                && rt::parse_tests::f32_bad_at("1e-") == 3
        );
        assert!(
            rt::parse_tests::f32_bad_at("1.2.3") == 3
                && rt::parse_tests::f32_bad_at("1_0") == 1
                && rt::parse_tests::f32_bad_at(" 1") == 0
                && rt::parse_tests::f32_bad_at("1 ") == 1
        );
        assert_eq!(rt::parse_tests::f32_bad_at("7.038531e-26x"), 12);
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
fn parse_u64_const_eval_agrees_with_swar_widths_plus_overflow_and_malformed_offsets() {
    rt::testing::check(|| {
        assert!((*rt::parse_tests::PARSE_U64_CONST_OK));
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_swar_tail_avoids_overlap_corruption_at_every_width_and_zero_split() {
    rt::testing::check(|| {
        let digits: Str = Str::lit("12345678901234567890");
        let mut want: u64 = 0;
        for w in 1..21u64 {
            want = want * 10 + (digits.as_bytes()[(w - 1) as usize] - 48) as u64;
            if w >= 4 {
                assert_eq!(rt::num::parse_u64(&digits[..w as usize]).unwrap_or(0), want);
                let plus: Str = rt::str_concat("+", &digits[..w as usize]);
                assert_eq!(rt::num::parse_u64(&plus).unwrap_or(0), want);
            }
        }
        let zeros: Str = Str::lit("00000000000000000000");
        for w in 8..21u64 {
            assert_eq!(rt::num::parse_u64(&zeros[..w as usize]).unwrap_or(1), 0);
            let plus_zero: Str = rt::str_concat("+", &zeros[..w as usize]);
            assert_eq!(rt::num::parse_u64(&plus_zero).unwrap_or(1), 0);
        }
        assert_eq!(
            rt::num::parse_u64("000000000000000000123").unwrap_or(0),
            123
        );
        assert_eq!(
            rt::num::parse_u64("12300000000000000000").unwrap_or(0),
            12300000000000000000
        );
        assert_eq!(rt::parse_tests::at_of("000000000000000000001x"), 21);
        assert_eq!(rt::parse_tests::at_of("000000000000000000000x"), 21);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_names_utf_8_non_digits_across_every_swar_chunk_lane() {
    rt::testing::check(|| {
        let mut checked: u64 = 0;
        for len in 8..21u64 {
            for at in 0..(len - 1) {
                assert_eq!(
                    rt::parse_tests::at_of(&rt::parse_tests::utf8_off(at, len)),
                    at as i64
                );
                checked = checked + 1;
            }
        }
        assert!(checked > 100);
        assert_eq!(rt::parse_tests::at_of("+1234567é"), 8);
        assert_eq!(rt::parse_tests::at_of("+1234567890123456x"), 17);
        assert_eq!(rt::parse_tests::at_of("+123456789012345x"), 16);
        assert_eq!(rt::parse_tests::at_of("+12345678x"), 9);
        assert_eq!(
            rt::num::parse_u64("+0000000000000000000000000001").unwrap_or(0),
            1
        );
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

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_u64_radix_binary_octal_hex_and_base_36_cover_swar_simd_boundaries_and_precedence() {
    rt::testing::check(|| {
        let z40: Str = Str::lit("0000000000000000000000000000000000000000");
        let z64: Str = rt::str_concat(&z40, "000000000000000000000000");
        let o64: Str = Str::lit("1111111111111111111111111111111111111111111111111111111111111111");
        // Binary: 1..=64, 65+ overflow vs malformed, leading-zero skip, every bad lane
        // Binary: 1..=64, 65+ overflow vs malformed, leading-zero skip, every bad lane
        assert_eq!(rt::num::parse_u64_radix(&o64, 2).unwrap_or(0), u64::MAX);
        assert_eq!(
            rt::num::parse_u64_radix(&rt::str_concat(&z64, &z64), 2).unwrap_or(1),
            0
        );
        assert_eq!(
            rt::num::parse_u64_radix(&rt::str_concat(&z40, &o64), 2).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::num::parse_u64_radix("10110101001111001100001101011010", 2).unwrap_or(0),
            0xb53c_c35a
        );
        assert_eq!(rt::num::parse_u64_radix("10101100", 2).unwrap_or(0), 0xac);
        assert_eq!(
            rt::parse_tests::parse_radix_status(
                &rt::str_concat(&rt::str_concat("1", &z64[..63]), "x"),
                2
            ),
            64
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status(&rt::str_concat("1", &z64), 2),
            -2
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status(
                &rt::str_concat(&rt::str_concat("1", &z64), "x"),
                2
            ),
            -2
        );
        assert_eq!(rt::parse_tests::parse_radix_status("", 2), 0);
        assert_eq!(rt::parse_tests::parse_radix_status("+", 2), 1);
        assert_eq!(
            rt::num::parse_i64_radix(&rt::str_concat("-1", &z64[..63]), 2).unwrap_or(0),
            i64::MIN
        );
        for pos in 0..64u64 {
            assert_eq!(
                rt::parse_tests::parse_radix_status(&rt::parse_tests::one_byte_off(50, pos, 64), 2),
                pos as i64
            );
        }
        // Octal: 1..=22, overlapping 8B tail, overflow vs malformed precedence, every bad lane
        // Octal: 1..=22, overlapping 8B tail, overflow vs malformed precedence, every bad lane
        assert_eq!(
            rt::num::parse_u64_radix("1777777777777777777777", 8).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(
            rt::num::parse_u64_radix(&rt::str_concat(&z40, "1777777777777777777777"), 8)
                .unwrap_or(0),
            u64::MAX
        );
        assert_eq!(rt::num::parse_u64_radix(&z40, 8).unwrap_or(1), 0);
        assert_eq!(
            rt::num::parse_u64_radix("12345670123456701", 8).unwrap_or(0),
            0o12345670123456701
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("200000000000000000000x", 8),
            21
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("2000000000000000000000", 8),
            -2
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("2000000000000000000000x", 8),
            -2
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("1777777777777777777777x", 8),
            22
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("17777777777777777777770", 8),
            -2
        );
        assert_eq!(
            rt::num::parse_i64_radix("-1000000000000000000000", 8).unwrap_or(0),
            i64::MIN
        );
        for pos in 0..21u64 {
            assert_eq!(
                rt::parse_tests::parse_radix_status(&rt::parse_tests::one_byte_off(56, pos, 21), 8),
                pos as i64
            );
        }
        // Hex: SIMD16 lane boundaries, 8/9..=15 split, >16 zero skip & precedence
        // Hex: SIMD16 lane boundaries, 8/9..=15 split, >16 zero skip & precedence
        assert_eq!(
            rt::num::parse_u64_radix(&rt::str_concat(&z40, "0123456789abcdef"), 16).unwrap_or(0),
            0x0123_4567_89ab_cdef
        );
        assert_eq!(rt::num::parse_u64_radix(&z40, 16).unwrap_or(1), 0);
        assert_eq!(
            rt::parse_tests::parse_radix_status("ffffffffffffffffx", 16),
            16
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("10000000000000000x", 16),
            -2
        );
        let hbad: [u8; 6] = [47, 58, 64, 71, 96, 103];
        for pos in 0..16u64 {
            assert_eq!(
                rt::parse_tests::parse_radix_status(
                    &rt::parse_tests::one_byte_off(hbad[(pos % 6) as usize], pos, 16),
                    16
                ),
                pos as i64
            );
        }
        // Base-36 safe-digit boundary & precedence
        // Base-36 safe-digit boundary & precedence
        assert_eq!(
            rt::num::parse_u64_radix(&rt::str_concat(&z40, "3w5e11264sgsf"), 36).unwrap_or(0),
            u64::MAX
        );
        assert_eq!(rt::parse_tests::parse_radix_status("3w5e11264sgsg", 36), -2);
        assert_eq!(
            rt::parse_tests::parse_radix_status("3w5e11264sgsf!", 36),
            13
        );
        assert_eq!(
            rt::parse_tests::parse_radix_status("3w5e11264sgsg!", 36),
            -2
        );
        // Short '+' and 9-digit and 32+/128+ leading-zero decimal
        // Short '+' and 9-digit and 32+/128+ leading-zero decimal
        assert_eq!(rt::num::parse_u64("+0").unwrap_or(1), 0);
        assert_eq!(rt::num::parse_u64("+9").unwrap_or(0), 9);
        assert_eq!(rt::num::parse_u64("+99").unwrap_or(0), 99);
        assert!(
            rt::parse_tests::at_of("+") == 1
                && rt::parse_tests::at_of("+x") == 1
                && rt::parse_tests::at_of("+1x") == 2
                && rt::parse_tests::at_of("-1") == 0
        );
        assert!(
            rt::num::parse_u64("987654321").unwrap_or(0) == 987654321
                && rt::parse_tests::at_of("12345678x") == 8
        );
        assert_eq!(
            rt::num::parse_u64(&rt::str_concat(&rt::str_concat(&z64, &z64), "12345")).unwrap_or(0),
            12345
        );
        assert_eq!(rt::parse_tests::at_of(&rt::str_concat(&z40, "x")), 40);
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_and_parse_f32_truncated_eisel_lemire_and_trailing_zero_clinger_match_exact_bits() {
    rt::testing::check(|| {
        assert_eq!(
            rt::parse_tests::f64_bits("3.141592653589793238462643383279"),
            0x4009_21fb_5444_2d18
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.718281828459045235360287471352"),
            0x4005_bf0a_8b14_5769
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.000000000000000000000000000000"),
            0x3ff0_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-0.50000000000000000000000000000"),
            0xbfe0_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("3.141592653589793000000000000000"),
            0x4009_21fb_5444_2d18
        );
        assert_eq!(
            rt::parse_tests::f64_bits("10000000000000000000000000e-25"),
            0x3ff0_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.2345678901234567890e-1000"),
            0x0000_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-1.2345678901234567890e-1000"),
            0x8000_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.2345678901234567890e+1000"),
            0x7ff0_0000_0000_0000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1234567890123456789.5"),
            rt::num::parse_f64("1234567890123456789")
                .unwrap_or(0.0)
                .to_bits()
        );
        assert_eq!(rt::parse_tests::f64_bad_at("3.1415926535897932384x"), 21);
        assert_eq!(rt::parse_tests::f64_bad_at("3.1415926535897932384.5"), 21);
        assert_eq!(rt::parse_tests::f64_bad_at("12345678901234567890x"), 20);
        assert_eq!(
            rt::parse_tests::f32_bits("1.000000059604644775390625"),
            0x3f80_0000
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.0000000596046447753906250000000001"),
            0x3f80_0001
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.000000178813934326171875"),
            0x3f80_0002
        );
        assert_eq!(
            rt::parse_tests::f32_bits("1.0000001788139343261718749999999999"),
            0x3f80_0001
        );
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_unified_swar_covers_1_3_4_7_overlap_1_3_int_dot_16_frac_zero_skip_and_specials() {
    rt::testing::check(|| {
        assert!((*rt::parse_tests::PARSE_W2_CONST_OK));
        assert!(
            rt::parse_tests::f64_bits("0") == 0
                && rt::parse_tests::f64_bits("-0") == 0x8000_0000_0000_0000
                && rt::parse_tests::f64_bits("+5") == 5.0f64.to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("5.") == 5.0f64.to_bits()
                && rt::parse_tests::f64_bits("-5.") == (-5.0f64).to_bits()
                && rt::parse_tests::f64_bits("5.2") == 5.2f64.to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("12.") == 12.0f64.to_bits()
                && rt::parse_tests::f64_bits("1e5") == 100000.0f64.to_bits()
                && rt::parse_tests::f64_bits("0e9") == 0
        );
        assert!(
            rt::parse_tests::f64_bad_at("") == 0
                && rt::parse_tests::f64_bad_at("+") == 1
                && rt::parse_tests::f64_bad_at("-") == 1
                && rt::parse_tests::f64_bad_at("1e") == 2
        );
        assert!(
            rt::parse_tests::f64_bad_at("-1e") == 3
                && rt::parse_tests::f64_bad_at("1ex") == 2
                && rt::parse_tests::f64_bad_at("12e") == 3
                && rt::parse_tests::f64_bad_at("5.x") == 2
        );
        assert!(
            rt::parse_tests::f64_bits("1234") == 1234.0f64.to_bits()
                && rt::parse_tests::f64_bits("-123") == (-123.0f64).to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("12.34") == 12.34f64.to_bits()
                && rt::parse_tests::f64_bits("-12.345") == (-12.345f64).to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("12.3456") == 12.3456f64.to_bits()
                && rt::parse_tests::f64_bits(".123") == 0.123f64.to_bits()
                && rt::parse_tests::f64_bits("123.") == 123.0f64.to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("1e-5") == 1e-5f64.to_bits()
                && rt::parse_tests::f64_bits("1.5e-3") == 1.5e-3f64.to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("1.e-5") == 1e-5f64.to_bits()
                && rt::parse_tests::f64_bits(".2e-5") == 0.2e-5f64.to_bits()
                && rt::parse_tests::f64_bits("-1.e5") == (-1e5f64).to_bits()
        );
        assert!(
            rt::parse_tests::f64_bad_at("1.x2") == 2
                && rt::parse_tests::f64_bad_at("1..2") == 2
                && rt::parse_tests::f64_bad_at("..12") == 1
                && rt::parse_tests::f64_bad_at("-.e5") == 2
        );
        assert!(
            rt::parse_tests::f64_bad_at("123x") == 3
                && rt::parse_tests::f64_bad_at("--12") == 1
                && rt::parse_tests::f64_bad_at("++1234") == 1
        );
        assert!(
            rt::parse_tests::f64_bits("123456789") == 123456789.0f64.to_bits()
                && rt::parse_tests::f64_bits("-123456789012345")
                    == (-123456789012345.0f64).to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("12345678.9") == 12345678.9f64.to_bits()
                && rt::parse_tests::f64_bits("12345678.901234567")
                    == 12345678.901234567f64.to_bits()
        );
        assert!(
            rt::parse_tests::f64_bits("1e+00005") == 100000.0f64.to_bits()
                && rt::parse_tests::f64_bits("123E-045") == 123e-45f64.to_bits()
                && rt::parse_tests::f64_bad_at("1x234567") == 1
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.000000000000000123"),
            1.23e-16f64.to_bits()
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.000000000000000012345678901234567890"),
            0x3c6c779a3f7ffdfa
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.2345678901234567"),
            1.2345678901234567f64.to_bits()
        );
        assert_eq!(
            rt::parse_tests::f64_bits("123.4567890123456789"),
            123.4567890123456789f64.to_bits()
        );
        assert!(
            rt::parse_tests::f64_bad_at("1.2345678901234567.5") == 18
                && rt::parse_tests::f64_bad_at("1.23456789012345678.5") == 19
        );
        assert!(
            rt::parse_tests::f64_bits("-5e-324") == 0x8000_0000_0000_0001
                && rt::parse_tests::f64_bits("-1e-400") == 0x8000_0000_0000_0000
        );
        assert!(
            rt::parse_tests::f64_bits("+inf") == 0x7ff0_0000_0000_0000
                && rt::parse_tests::f64_bits("-INF") == 0xfff0_0000_0000_0000
        );
        assert!(
            rt::parse_tests::f64_bits("+Infinity") == 0x7ff0_0000_0000_0000
                && rt::num::parse_f64("-NaN").unwrap_or(0.0).is_nan()
        );
        assert!(
            rt::parse_tests::f64_bad_at("infx") == 0
                && rt::parse_tests::f64_bad_at("infinity1") == 0
                && rt::parse_tests::f64_bad_at("nan1") == 0
        );
        let w_short: &[u8] = b"9.e--12.349.e-";
        assert_eq!(
            rt::num::parse_f64_bytes(&w_short[4..10])
                .unwrap_or(0.0)
                .to_bits(),
            (-12.34f64).to_bits()
        );
        let w_mid: &[u8] = b"9.e-42.1234567890123459.e-";
        assert_eq!(
            rt::num::parse_f64_bytes(&w_mid[4..22])
                .unwrap_or(0.0)
                .to_bits(),
            42.123456789012345f64.to_bits()
        );
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_simd_16_digit_overlap_masks_carry_free_dot_splice_and_branchless_exp_edges() {
    rt::testing::check(|| {
        assert!((*rt::parse_tests::PARSE_W2_SIMD_CONST_OK));
        // `rem == 16` pure 16-digit integers (single `i64 -> f64` tie-to-even rounding) and handoff.
        // `rem == 16` pure 16-digit integers (single `i64 -> f64` tie-to-even rounding) and handoff.
        assert_eq!(
            rt::parse_tests::f64_bits("1000000000000000"),
            0x430c6bf526340000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9999999999999999"),
            0x4341c37937e08000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740992"),
            0x4340000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740993"),
            0x4340000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740995"),
            0x4340000000000002
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-9007199254740995"),
            0xc340000000000002
        );
        assert_eq!(
            rt::parse_tests::f64_bits("+9007199254740993"),
            0x4340000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("12345678901234e2"),
            0x43118b54f22aea20
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1234567890123.45"),
            0x4271f71fb04cb733
        );
        assert_eq!(
            rt::parse_tests::f64_bits("12345678901234567"),
            0x4345ee2a2eb5a5c4
        );
        assert_eq!(rt::parse_tests::f64_bad_at("123456789012345x"), 15);
        // `rem >= 16` with 1..=3 int digits and `rem_f` in `12..=15` (`SIMD_DEC_MASK`) plus handoff.
        // `rem >= 16` with 1..=3 int digits and `rem_f` in `12..=15` (`SIMD_DEC_MASK`) plus handoff.
        assert_eq!(
            rt::parse_tests::f64_bits("123.456789012345"),
            0x405edd3c07fb4c69
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-123.456789012345"),
            0xc05edd3c07fb4c69
        );
        assert_eq!(
            rt::parse_tests::f64_bits("12.3456789012345"),
            0x4028b0fcd32f7054
        );
        assert_eq!(
            rt::parse_tests::f64_bits("+12.3456789012345"),
            0x4028b0fcd32f7054
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.23456789012345"),
            0x3ff3c0ca428c59dd
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-1.23456789012345"),
            0xbff3c0ca428c59dd
        );
        assert_eq!(
            rt::parse_tests::f64_bits("999.999999999999999"),
            0x408f400000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-999.999999999999999"),
            0xc08f400000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("12.345678901234567"),
            0x4028b0fcd32f707a
        );
        assert_eq!(
            rt::parse_tests::f64_bits("123.4567890123e5"),
            0x41678c29dcd6e04c
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-12.34567890123e5"),
            0xc132d687e3df19d6
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.234567890123e5"),
            0x40fe240c9fcb5c8a
        );
        assert_eq!(rt::parse_tests::f64_bad_at("123.45678901234x"), 15);
        assert_eq!(rt::parse_tests::f64_bad_at("123.x45678901234"), 4);
        // `rem_f >= 16` all-digit chunk, inline 17th/18th digits (`w < 10^18`), truncation, and zero-skip.
        // `rem_f >= 16` all-digit chunk, inline 17th/18th digits (`w < 10^18`), truncation, and zero-skip.
        assert_eq!(
            rt::parse_tests::f64_bits("1.2345678901234567"),
            0x3ff3c0ca428c59fb
        );
        assert_eq!(
            rt::parse_tests::f64_bits("999.9999999999999999"),
            0x408f400000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-0.0000000000000000"),
            0x8000000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.1000000000000000"),
            0x3fb999999999999a
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.10000000000000001"),
            0x3fb999999999999a
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.10000000000000002"),
            0x3fb999999999999b
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.100000000000000006"),
            0x3fb999999999999a
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.100000000000000019"),
            0x3fb999999999999b
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.00000000000000011"),
            0x3ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.00000000000000012"),
            0x3ff0000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits("123.4567890123456789"),
            0x405edd3c07fb4c99
        );
        assert_eq!(
            rt::parse_tests::f64_bits("123.45678901234567895"),
            0x405edd3c07fb4c99
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.23456789012345678e-5"),
            0x3ee9e409302678ba
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.234567890123456789e+5"),
            0x40fe240c9fcb68cd
        );
        assert_eq!(
            rt::parse_tests::f64_bits("123.4567890123456789e+5"),
            0x41678c29dcd6e9e0
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.00000000000000000000000000125"),
            0x3a58c240c4aecb14
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-0.0000000000000000000000000e-999"),
            0x8000000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("0.00000000000000001234567890123456789"),
            0x3c6c779a3f7ffdfa
        );
        assert_eq!(rt::parse_tests::f64_bad_at("0.0000000000000000x"), 18);
        // `rem_f >= 16` with non-digit in chunk (`SIMD_DEC_SHUF` `kf` = 0, 1, 7, 14, 15).
        // `rem_f >= 16` with non-digit in chunk (`SIMD_DEC_SHUF` `kf` = 0, 1, 7, 14, 15).
        assert_eq!(
            rt::parse_tests::f64_bits("1.e+0000000000000005"),
            0x40f86a0000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.2e+00000000000005"),
            0x40fd4c0000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.2345678e+00000005"),
            0x40fe240c7ae147ae
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.23456789012345e-123"),
            0x266a1da47cb534b7
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.234567890123456e+42"),
            0x48ac58234d97f2b1
        );
        assert_eq!(rt::parse_tests::f64_bad_at("1.23456789012345x+42"), 16);
        assert_eq!(rt::parse_tests::f64_bad_at("1.x00000000000000000"), 2);
        assert_eq!(
            rt::parse_tests::f64_bits("123e+00000000000005"),
            0x416775dc00000000
        );
        assert_eq!(rt::parse_tests::f64_bad_at("123x00000000000000"), 3);
        assert_eq!(
            rt::parse_tests::f64_bits(".12345678901234567"),
            0x3fbf9add3746f65e
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-.12345678901234567"),
            0xbfbf9add3746f65e
        );
        assert_eq!(rt::parse_tests::f64_bad_at(".e000000000000000"), 1);
        // `rem` in `8..=15` (`bad0 & hi_mask` carry-free dot splice, exact `vcvtsi2sd / POW10_F64`).
        // `rem` in `8..=15` (`bad0 & hi_mask` carry-free dot splice, exact `vcvtsi2sd / POW10_F64`).
        assert_eq!(rt::parse_tests::f64_bits("1234567."), 0x4132d68700000000);
        assert_eq!(rt::parse_tests::f64_bits(".1234567"), 0x3fbf9adbb8f8da72);
        assert_eq!(
            rt::parse_tests::f64_bits(".12345678901234"),
            0x3fbf9add3746f4c6
        );
        assert_eq!(rt::parse_tests::f64_bits("12345678"), 0x41678c29c0000000);
        assert_eq!(
            rt::parse_tests::f64_bits("123456789012345"),
            0x42dc12218377de40
        );
        assert_eq!(rt::parse_tests::f64_bits("12345678.5"), 0x41678c29d0000000);
        assert_eq!(
            rt::parse_tests::f64_bits("-1234567890.25"),
            0xc1d26580b4900000
        );
        assert_eq!(rt::parse_tests::f64_bits("12345678e5"), 0x4271f71f9a4c0000);
        assert_eq!(rt::parse_tests::f64_bits("1.e12345"), 0x7ff0000000000000);
        assert_eq!(rt::parse_tests::f64_bad_at(".e123456"), 1);
        assert_eq!(rt::parse_tests::f64_bits("1.234567e5"), 0x40fe240b33333333);
        assert_eq!(
            rt::parse_tests::f64_bits("1.2345678901e5"),
            0x40fe240c9fc8f323
        );
        assert_eq!(rt::parse_tests::f64_bad_at("12.3456789012x"), 13);
        assert_eq!(rt::parse_tests::f64_bad_at("12345678901234x"), 14);
        // `rem` in `4..=7` overlapping `u32` loads and `bad & hi_mask` across all 4 lengths.
        // `rem` in `4..=7` overlapping `u32` loads and `bad & hi_mask` across all 4 lengths.
        assert_eq!(rt::parse_tests::f64_bits("1234"), 0x4093480000000000);
        assert_eq!(rt::parse_tests::f64_bits("-1234"), 0xc093480000000000);
        assert_eq!(rt::parse_tests::f64_bits("+1234567"), 0x4132d68700000000);
        assert_eq!(rt::parse_tests::f64_bits("1.23"), 0x3ff3ae147ae147ae);
        assert_eq!(rt::parse_tests::f64_bits("-1.234"), 0xbff3be76c8b43958);
        assert_eq!(rt::parse_tests::f64_bits("+1.23456"), 0x3ff3c0c1fc8f3238);
        assert_eq!(rt::parse_tests::f64_bits(".123456"), 0x3fbf9acffa7eb6bf);
        assert_eq!(rt::parse_tests::f64_bits("123456."), 0x40fe240000000000);
        assert_eq!(rt::parse_tests::f64_bits("1.e+5"), 0x40f86a0000000000);
        assert!(
            rt::parse_tests::f64_bad_at(".e+5") == 1 && rt::parse_tests::f64_bad_at("....") == 1
        );
        assert_eq!(rt::parse_tests::f64_bits("1e+2"), 0x4059000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e+234"), 0x708420eb449c8843);
        assert_eq!(rt::parse_tests::f64_bits("12e-34"), 0x3918ec4b5c78f26e);
        assert!(
            rt::parse_tests::f64_bad_at("1.2x") == 3
                && rt::parse_tests::f64_bad_at("1.234x6") == 5
                && rt::parse_tests::f64_bad_at("-1.2x45") == 4
        );
        // `f64_scan_exp` branchless 1..=4 digit `u32` load, 5+ digit tail, and exact error offsets.
        // `f64_scan_exp` branchless 1..=4 digit `u32` load, 5+ digit tail, and exact error offsets.
        assert_eq!(rt::parse_tests::f64_bits("1e0"), 0x3ff0000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e05"), 0x40f86a0000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e123"), 0x59783425a5f872f1);
        assert_eq!(rt::parse_tests::f64_bits("1e+0308"), 0x7fe1ccf385ebc8a0);
        assert_eq!(rt::parse_tests::f64_bits("1e-0324"), 0x0000000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e0000"), 0x3ff0000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e+9999"), 0x7ff0000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e-9999"), 0x0000000000000000);
        assert_eq!(rt::parse_tests::f64_bits("-1e-9999"), 0x8000000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e00005"), 0x40f86a0000000000);
        assert_eq!(
            rt::parse_tests::f64_bits("1e+00000000000003"),
            0x408f400000000000
        );
        assert!(
            rt::parse_tests::f64_bad_at("1e1x") == 3
                && rt::parse_tests::f64_bad_at("1e12x") == 4
                && rt::parse_tests::f64_bad_at("1e123x") == 5
        );
        assert!(
            rt::parse_tests::f64_bad_at("1e1234x") == 6
                && rt::parse_tests::f64_bad_at("1e+x") == 3
                && rt::parse_tests::f64_bad_at("1e-1x") == 4
        );
        assert!(
            rt::parse_tests::f64_bad_at("1e+12x") == 5
                && rt::parse_tests::f64_bad_at("1e-123x") == 6
                && rt::parse_tests::f64_bad_at("1.5e+12x4") == 7
        );
        // `f64_from_parts` / `f64_eisel_edge` (no-Clinger path and folded `be_m1` boundaries).
        // `f64_from_parts` / `f64_eisel_edge` (no-Clinger path and folded `be_m1` boundaries).
        assert_eq!(rt::parse_tests::f64_bits("5e-324"), 0x0000000000000001);
        assert_eq!(
            rt::parse_tests::f64_bits("4.9406564584124654e-324"),
            0x0000000000000001
        );
        assert_eq!(rt::parse_tests::f64_bits("-5e-324"), 0x8000000000000001);
        assert_eq!(
            rt::parse_tests::f64_bits("2.4703282292062327e-324"),
            0x0000000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.225073858507201e-308"),
            0x000fffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("2.2250738585072014e-308"),
            0x0010000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.7976931348623157e+308"),
            0x7fefffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.7976931348623159e+308"),
            0x7ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-1.7976931348623159e+308"),
            0xfff0000000000000
        );
        assert_eq!(rt::parse_tests::f64_bits("1e308"), 0x7fe1ccf385ebc8a0);
        assert_eq!(rt::parse_tests::f64_bits("1e-342"), 0x0000000000000000);
        assert_eq!(rt::parse_tests::f64_bits("1e-308"), 0x000730d67819e8d2);
        assert_eq!(rt::parse_tests::f64_bits("1e22"), 0x4480f0cf064dd592);
        assert_eq!(rt::parse_tests::f64_bits("1e-22"), 0x3b5e392010175ee6);
        assert_eq!(rt::parse_tests::f64_bits("1e23"), 0x44b52d02c7e14af6);
        assert_eq!(rt::parse_tests::f64_bits("1e-23"), 0x3b282db34012b251);
        // Non-zero slice offsets surrounded by digit/punctuation sentinels (`9.e-+123`).
        // Non-zero slice offsets surrounded by digit/punctuation sentinels (`9.e-+123`).
        assert_eq!(
            rt::parse_tests::f64_padded_bits(b"9.e-+123123.4567890123459.e-+123", 8, 24),
            0x405edd3c07fb4c69
        );
        assert_eq!(
            rt::parse_tests::f64_padded_bits(b"9.e-+1231.23456789012345e-1239.e-+123", 8, 29),
            0x266a1da47cb534b7
        );
        assert_eq!(
            rt::parse_tests::f64_padded_bits(b"9.e-+12390071992547409959.e-+123", 8, 24),
            0x4340000000000002
        );
        assert_eq!(
            rt::parse_tests::f64_padded_bits(b"9.e-+123-1.2349.e-+123", 8, 14),
            0xbff3be76c8b43958
        );
        assert_eq!(
            rt::parse_tests::f64_padded_bits(b"9.e-+1231e+03089.e-+123", 8, 15),
            0x7fe1ccf385ebc8a0
        );
        assert_eq!(
            rt::parse_tests::f64_padded_bad_at(b"9.e-+123123.45678901234x9.e-+123", 8, 24),
            15
        );
        assert_eq!(
            rt::parse_tests::f64_padded_bad_at(b"9.e-+1231.5e+12x49.e-+123", 8, 17),
            7
        );
        Ok(())
    });
}

// std/parse_tests.blood
#[test]
#[cfg(test)]
fn parse_f64_bytes_and_parse_f32_bytes_exact_u64_fallback_and_single_midpoint_tie_breaks() {
    rt::testing::check(|| {
        // Exact normal midpoint (even 1.0 stays even; odd 1.0+ulp rounds up) and +/- tail perturbations.
        // Exact normal midpoint (even 1.0 stays even; odd 1.0+ulp rounds up) and +/- tail perturbations.
        assert_eq!(
            rt::parse_tests::f64_bits("1.00000000000000011102230246251565404236316680908203125"),
            0x3ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1.0000000000000001110223024625156540423631668090820312500001"
            ),
            0x3ff0000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1.0000000000000001110223024625156540423631668090820312499999"
            ),
            0x3ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.00000000000000033306690738754696212708950042724609375"),
            0x3ff0000000000002
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1.000000000000000333066907387546962127089500427246093749999999"
            ),
            0x3ff0000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-1.00000000000000011102230246251565404236316680908203125"),
            0xbff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "-1.0000000000000001110223024625156540423631668090820312500001"
            ),
            0xbff0000000000001
        );
        // Decimal point past digit 19 and >16 leading zeros after decimal point in parse_f64_trunc.
        // Decimal point past digit 19 and >16 leading zeros after decimal point in parse_f64_trunc.
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1000000000000000111022302.46251565404236316680908203125e-24"
            ),
            0x3ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1000000000000000111022302.462515654042363166809082031251e-24"
            ),
            0x3ff0000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "0.00000000000000000000100000000000000011102230246251565404236316680908203125e+21"
            ),
            0x3ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "0.000000000000000000001000000000000000111022302462515654042363166809082031251e+21"
            ),
            0x3ff0000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits("-0.000000000000000000000000000000"),
            0x8000000000000000
        );
        // Exact whole-word shift (sw = 1, sr = 0) in big64_cmp_shl.
        // Exact whole-word shift (sw = 1, sr = 0) in big64_cmp_shl.
        assert_eq!(
            rt::parse_tests::f64_bits(
                "4.8828125000133850179204197949900390085531398653984069824218750000000000000000000000000000000000000000000000000000000000000000e-4"
            ),
            0x3f4000000000303a
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "4.8828125000133839337182473094856050011003389954566955566406250000000000000000000000000000000000000000000000000000000000000000e-4"
            ),
            0x3f40000000003038
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "4.8828125000133839337182473094856050011003389954566955566406250000000000000000000000000000000000000000000000000000000000000001e-4"
            ),
            0x3f40000000003039
        );
        // Positive post-append decimal exponent (e = +5 > 0) and DBL_MAX <-> INF exact midpoint (309 digits).
        // Positive post-append decimal exponent (e = +5 > 0) and DBL_MAX <-> INF exact midpoint (309 digits).
        assert_eq!(
            rt::parse_tests::f64_bits(
                "144740111546840214072373674550991391077251234090614723938557646264598528e+5"
            ),
            0x4fc00000000017b2
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1447401115468402140723736.74550991391077251234090614723938557646264598528e+52"
            ),
            0x4fc00000000017b2
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1447401115468402140723736745509913910772512340906147239385576462645985281e+4"
            ),
            0x4fc00000000017b3
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "179769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497792"
            ),
            0x7ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "1.79769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497792e+308"
            ),
            0x7ff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "-179769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497792"
            ),
            0xfff0000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "179769313486231580793728971405303415079934132710037826936173778980444968292764750946649017977587207096330286416692887910946555547851940402630657488671505820681908902000708383676273854845817711531764475730270069855571366959622842914819860834936475292719074168444365510704342711559699508093042880177904174497791"
            ),
            0x7fefffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.797693134862315807937289e+308"),
            0x7fefffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits("1.797693134862315807937290e+308"),
            0x7ff0000000000000
        );
        // Large integer tie-breakers with trailing zero fractions and exact 752-digit min-subnormal tie.
        // Large integer tie-breakers with trailing zero fractions and exact 752-digit min-subnormal tie.
        assert_eq!(
            rt::parse_tests::f64_bits("9007199254740993.000000000000000000000001"),
            0x4340000000000001
        );
        assert_eq!(
            rt::parse_tests::f64_bits("18014398509481986.00000000000000000000000"),
            0x4350000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "2.4703282292062327208828439643411068618252990130716238221279284125033775363510437593264991818081799618989828234772285886546332835517796989819938739800539093906315035659515570226392290858392449105184435931802849936536152500319370457678249219365623669863658480757001585769269903706311928279558551332927834338409351978015531246597263579574622766465272827220056374006485499977096599470454020828166226237857393450736339007967761930577506740176324673600968951340535537458516661134223766678604162159680461914467291840300530057530849048765391711386591646239524912623653881879636239373280423891018672348497668235089863388587925628302755995657524455507255189313690836254779186948667994968324049705821028513185451396213837722826145437693412532098591327667236328125e-324"
            ),
            0x0000000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "2.47032822920623272088284396434110686182529901307162382212792841250337753635104375932649918180817996189898282347722858865463328355177969898199387398005390939063150356595155702263922908583924491051844359318028499365361525003193704576782492193656236698636584807570015857692699037063119282795585513329278343384093519780155312465972635795746227664652728272200563740064854999770965994704540208281662262378573934507363390079677619305775067401763246736009689513405355374585166611342237666786041621596804619144672918403005300575308490487653917113865916462395249126236538818796362393732804238910186723484976682350898633885879256283027559956575244555072551893136908362547791869486679949683240497058210285131854513962138377228261454376934125320985913276672363281251e-324"
            ),
            0x0000000000000001
        );
        // Exact 768-digit subnormal/normal midpoints, sticky digit >16B past 768, and '.' inside sticky SIMD chunk.
        // Exact 768-digit subnormal/normal midpoints, sticky digit >16B past 768, and '.' inside sticky SIMD chunk.
        assert_eq!(
            rt::parse_tests::f64_bits(
                "2.22507385850720113605740979670913197593481954635164564802342610972482222202107694551652952390813508791414915891303962110687008643869459464552765720740782062174337998814106326732925355228688137214901298112245145188984905722230728525513315575501591439747639798341180199932396254828901710708185069063066665599493827577257201576306269066333264756530000924588831643303777979186961204949739037782970490505108060994073026293712895895000358379996720725430436028407889577179615094551674824347103070260914462157228988025818254518032570701886087211312807951223342628836862232150377566662250398253433597456888442390026549819838548794829220689472168983109969836584681402285424333066033985088644580400103493397042756718644338377048603786162277173854562306587467901408672332763671875e-308"
            ),
            0x0010000000000000
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "2.225073858507201136057409796709131975934819546351645648023426109724822222021076945516529523908135087914149158913039621106870086438694594645527657207407820621743379988141063267329253552286881372149012981122451451889849057222307285255133155755015914397476397983411801999323962548289017107081850690630666655994938275772572015763062690663332647565300009245888316433037779791869612049497390377829704905051080609940730262937128958950003583799967207254304360284078895771796150945516748243471030702609144621572289880258182545180325707018860872113128079512233426288368622321503775666622503982534335974568884423900265498198385487948292206894721689831099698365846814022854243330660339850886445804001034933970427567186443383770486037861622771738545623065874679014086723327636718749e-308"
            ),
            0x000fffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "2.22507385850720064199176395546258779936602667813027328296362349540005779643539444484102225369938322261431279727704724131030539099297686371887094685146802422296858397735918514102854036197547684430319581327346934820113042116530855453208314936760676083249201067093840472615434740825730172168377656439210106482391161721588524757602313035270771562002841775343298712758123539074213191978739083589771549597066404661620550578925994422322342444472859570416955675758542375241712413480599907313780801813381104948904668664894425583448890100825972149614710420439919855653569753100552319354486638980954850896040660352681852824502078615102443513620912377597978521535770387775045705684361475530270683064113556748943345076587312006145811358486831521563686919762403704226016998291015625e-308"
            ),
            0x000ffffffffffffe
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "2.2250738585072006419917639554625877993660266781302732829636234954000577964353944448410222536993832226143127972770472413103053909929768637188709468514680242229685839773591851410285403619754768443031958132734693482011304211653085545320831493676067608324920106709384047261543474082573017216837765643921010648239116172158852475760231303527077156200284177534329871275812353907421319197873908358977154959706640466162055057892599442232234244447285957041695567575854237524171241348059990731378080181338110494890466866489442558344889010082597214961471042043991985565356975310055231935448663898095485089604066035268185282450207861510244351362091237759797852153577038777504570568436147553027068306411355674894334507658731200614581135848683152156368691976240370422601699829101562500000000000000000001e-308"
            ),
            0x000fffffffffffff
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "222507385850720064199176395546258779936602667813027328296362349540005779643539444484102225369938322261431279727704724131030539099297686371887094685146802422296858397735918514102854036197547684430319581327346934820113042116530855453208314936760676083249201067093840472615434740825730172168377656439210106482391161721588524757602313035270771562002841775343298712758123539074213191978739083589771549597066404661620550578925994422322342444472859570416955675758542375241712413480599907313780801813381104948904668664894425583448890100825972149614710420439919855653569753100552319354486638980954850896040660352681852824502078615102443513620912377597978521535770387775045705684361475530270683064113556748943345076587312006145811358486831521563686919762403704226016998291015625.00000000000000000000e-1075"
            ),
            0x000ffffffffffffe
        );
        assert_eq!(
            rt::parse_tests::f64_bits(
                "222507385850720064199176395546258779936602667813027328296362349540005779643539444484102225369938322261431279727704724131030539099297686371887094685146802422296858397735918514102854036197547684430319581327346934820113042116530855453208314936760676083249201067093840472615434740825730172168377656439210106482391161721588524757602313035270771562002841775343298712758123539074213191978739083589771549597066404661620550578925994422322342444472859570416955675758542375241712413480599907313780801813381104948904668664894425583448890100825972149614710420439919855653569753100552319354486638980954850896040660352681852824502078615102443513620912377597978521535770387775045705684361475530270683064113556748943345076587312006145811358486831521563686919762403704226016998291015625.00000000000000000001e-1075"
            ),
            0x000fffffffffffff
        );
        // f32 double-rounding midpoints through f32_midpoint_cmp (odd/even normal and subnormal).
        // f32 double-rounding midpoints through f32_midpoint_cmp (odd/even normal and subnormal).
        assert_eq!(
            rt::parse_tests::f32_bits("5.000000894069671630859375e-1"),
            0x3f000002
        );
        assert_eq!(
            rt::parse_tests::f32_bits("5.00000089406967163085937499999999999999999999e-1"),
            0x3f000001
        );
        assert_eq!(
            rt::parse_tests::f32_bits("5.000001490116119384765625e-1"),
            0x3f000002
        );
        assert_eq!(
            rt::parse_tests::f32_bits("5.00000149011611938476562500000000000000000001e-1"),
            0x3f000003
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "2.101947696487225606385594374934874196920392912814773657635602425834686624028790902229957282543182373046875e-45"
            ),
            0x00000002
        );
        assert_eq!(
            rt::parse_tests::f32_bits(
                "2.1019476964872256063855943749348741969203929128147736576356024258346866240287909022299572825431823730468749e-45"
            ),
            0x00000001
        );
        // Malformed >19-digit literals still fail at exact byte offset (including non-zero slice offsets).
        // Malformed >19-digit literals still fail at exact byte offset (including non-zero slice offsets).
        assert_eq!(
            rt::parse_tests::f64_bad_at("1.000000000000000000001xyz"),
            23
        );
        assert_eq!(rt::parse_tests::f64_bad_at("1.000000000000000000001e"), 24);
        assert_eq!(rt::parse_tests::f64_bad_at("123456789012345678901..2"), 22);
        assert_eq!(
            rt::parse_tests::f64_padded_bits(
                b"9.e-+1231.000000000000000111022302462515654042363166809082031259.e-+123",
                8,
                63
            ),
            0x3ff0000000000000
        );
        Ok(())
    });
}
