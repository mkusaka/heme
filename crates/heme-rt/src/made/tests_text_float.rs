//! Translated from `std.tests.text_float`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_fixed_writes_exact_fixed_point_digits_half_away_from_zero_for_both_signs() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_f64_fixed(0.0, 2), "0.00");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.0, 2), "-0.00");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.0, 0), "-0");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.0, 0), "0");
        assert_eq!(&*rt::text::fmt_f64_fixed(1.0, 0), "1");
        assert_eq!(&*rt::text::fmt_f64_fixed(-42.5, 1), "-42.5");
        assert_eq!(&*rt::text::fmt_f64_fixed(2.0 / 3.0, 2), "0.67");
        assert_eq!(&*rt::text::fmt_f64_fixed(2.0 / 3.0, 5), "0.66667");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.125, 2), "0.13");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.125, 2), "-0.13");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.5, 0), "1");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.5, 0), "-1");
        assert_eq!(&*rt::text::fmt_f64_fixed(2.5, 0), "3");
        assert_eq!(&*rt::text::fmt_f64_fixed(-2.5, 0), "-3");
        // The stored value decides: 0.005 is just above half, 1.005 just below it.
        // The stored value decides: 0.005 is just above half, 1.005 just below it.
        assert_eq!(&*rt::text::fmt_f64_fixed(0.005, 2), "0.01");
        assert_eq!(&*rt::text::fmt_f64_fixed(1.005, 2), "1.00");
        assert_eq!(
            &*rt::text::fmt_f64_fixed(9007199254740992.0, 2),
            "9007199254740992.00"
        );
        assert_eq!(&*rt::text::fmt_f64_fixed(f64::from_bits(1), 2), "0.00");
        let big: Str = rt::text::fmt_f64_fixed(1.0e300, 2);
        assert!(big.len() == 304 && big.ends_with(".00") && big.starts_with("1000000000000000052"));
        assert_eq!(&*rt::text::fmt_f64_fixed(1.0 / 0.0, 3), "inf");
        assert_eq!(&*rt::text::fmt_f64_fixed(-1.0 / 0.0, 3), "-inf");
        assert_eq!(&*rt::text::fmt_f64_fixed(f64::NAN, 3), "NaN");
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_fixed_clamps_decimals_to_the_18_push_f64_rounds_exactly() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_f64_fixed(1.0, 18), "1.000000000000000000");
        assert_eq!(&*rt::text::fmt_f64_fixed(1.0, 19), "1.000000000000000000");
        assert_eq!(&*rt::text::fmt_f64_fixed(1.0, 40), "1.000000000000000000");
        assert_eq!(
            &*rt::text::fmt_f64_fixed(-2.0, u64::MAX),
            "-2.000000000000000000"
        );
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f32_fixed_widens_the_f32_exactly_and_shares_the_f64_digits() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_f32_fixed(0.0f32, 2), "0.00");
        assert_eq!(&*rt::text::fmt_f32_fixed(-0.0f32, 1), "-0.0");
        assert_eq!(&*rt::text::fmt_f32_fixed(0.1f32, 3), "0.100");
        assert_eq!(&*rt::text::fmt_f32_fixed(1.0f32, 0), "1");
        assert_eq!(&*rt::text::fmt_f32_fixed(-2.5f32, 0), "-3");
        assert_eq!(&*rt::text::fmt_f32_fixed(1.0f32 / 3.0f32, 4), "0.3333");
        assert_eq!(&*rt::text::fmt_f32_fixed(16777216.0f32, 1), "16777216.0");
        assert_eq!(&*rt::text::fmt_f32_fixed(0.5f32, 0), "1");
        assert_eq!(&*rt::text::fmt_f32_fixed(1.0f32 / 0.0f32, 2), "inf");
        assert_eq!(&*rt::text::fmt_f32_fixed(-1.0f32 / 0.0f32, 2), "-inf");
        assert_eq!(&*rt::text::fmt_f32_fixed(0.0f32 / 0.0f32, 2), "NaN");
        assert_eq!(
            &*rt::text::fmt_f32_fixed(1.0f32, 25),
            "1.000000000000000000"
        );
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn push_f32_appends_the_same_digits_and_keeps_the_existing_string() {
    rt::testing::check(|| {
        let mut s: Str = Str::lit("x=");
        rt::text::push_f32(&mut s, 1.5f32, 2);
        assert_eq!(&*s, "x=1.50");
        let mut t: Str = Str::new();
        rt::text::push_f32(&mut t, -0.25f32, 3);
        assert_eq!(&*t, "-0.250");
        let mut u: Str = Str::new();
        rt::text::push_f64(&mut u, 0.1, 2);
        assert_eq!(&*u, "0.10");
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_compact_drops_only_the_integral_0_and_keeps_shortest_spellings() {
    rt::testing::check(|| {
        let cases: [(f64, Str); 41] = [
            (0.0, Str::lit("0")),
            (-0.0, Str::lit("-0")),
            (1.0, Str::lit("1")),
            (-1.0, Str::lit("-1")),
            (42.0, Str::lit("42")),
            (-42.0, Str::lit("-42")),
            (100.0, Str::lit("100")),
            (99999999.0, Str::lit("99999999")),
            (100000000.0, Str::lit("100000000")),
            (4503599627370496.0, Str::lit("4503599627370496")),
            (9007199254740992.0, Str::lit("9007199254740992")),
            (
                f64::from_bits(0x4340_0000_0000_0001),
                Str::lit("9007199254740994"),
            ),
            (1e15, Str::lit("1000000000000000")),
            (1e16, Str::lit("1e16")),
            (-1e16, Str::lit("-1e16")),
            (1e20, Str::lit("1e20")),
            (1e23, Str::lit("1e23")),
            (1e-300, Str::lit("1e-300")),
            (1e300, Str::lit("1e300")),
            (-1e300, Str::lit("-1e300")),
            (0.1, Str::lit("0.1")),
            (-0.25, Str::lit("-0.25")),
            (1.5, Str::lit("1.5")),
            (2.5, Str::lit("2.5")),
            (3.141592653589793, Str::lit("3.141592653589793")),
            (0.30000000000000004, Str::lit("0.30000000000000004")),
            (1.5e-7, Str::lit("1.5e-7")),
            (0.0001, Str::lit("0.0001")),
            (1e-5, Str::lit("1e-5")),
            (0.000123, Str::lit("0.000123")),
            (123.5, Str::lit("123.5")),
            (f64::from_bits(0x0000_0000_0000_0001), Str::lit("5e-324")),
            (f64::from_bits(0x8000_0000_0000_0001), Str::lit("-5e-324")),
            (f64::from_bits(0x0000_0000_0000_0002), Str::lit("1e-323")),
            (
                f64::from_bits(0x0010_0000_0000_0000),
                Str::lit("2.2250738585072014e-308"),
            ),
            (
                f64::from_bits(0x7fef_ffff_ffff_ffff),
                Str::lit("1.7976931348623157e308"),
            ),
            (
                f64::from_bits(0xffef_ffff_ffff_ffff),
                Str::lit("-1.7976931348623157e308"),
            ),
            (f64::NAN, Str::lit("NaN")),
            (1.0 / 0.0, Str::lit("inf")),
            (-1.0 / 0.0, Str::lit("-inf")),
            (f64::from_bits(0xfff8_0000_0000_0001), Str::lit("NaN")),
        ];
        for c in cases.iter() {
            assert_eq!(&*rt::text_float_tests::shortest_compact_f64(c.0), &*c.1);
        }
        // Existing shortest output keeps its trailing .0.
        // Existing shortest output keeps its trailing .0.
        assert_eq!(&*rt::text_float_tests::shortest_f64(42.0), "42.0");
        assert_eq!(&*rt::text_float_tests::shortest_f64(-0.0), "-0.0");
        assert_eq!(
            &*rt::text_float_tests::shortest_f64(1e15),
            "1000000000000000.0"
        );
        assert_eq!(&*rt::text_float_tests::shortest_f64(1e16), "1e16");
        // A non-empty prefix stays intact and only the appended integral values lose .0.
        // A non-empty prefix stays intact and only the appended integral values lose .0.
        let mut prefixed: Str = Str::lit("v=");
        rt::text::push_f64_shortest_compact(&mut prefixed, 42.0);
        prefixed.push_str(",");
        rt::text::push_f64_shortest_compact(&mut prefixed, -0.0);
        prefixed.push_str("|");
        rt::text::push_f64_shortest_compact(&mut prefixed, 1.5);
        prefixed.push_str("|");
        rt::text::push_f64_shortest_compact(&mut prefixed, 1e16);
        prefixed.push_str("|");
        rt::text::push_f64_shortest_compact(&mut prefixed, -42.0);
        prefixed.push_str("|");
        rt::text::push_f64_shortest_compact(&mut prefixed, 1.0 / 0.0);
        assert_eq!(&*prefixed, "v=42,-0|1.5|1e16|-42|inf");
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_compact_round_trips_a_corpus_and_matches_shortest_minus_0() {
    rt::testing::check(|| {
        let edge_bits: [u64; 24] = [
            0x0000_0000_0000_0000,
            0x8000_0000_0000_0000,
            0x0000_0000_0000_0001,
            0x8000_0000_0000_0001,
            0x0000_0000_0000_0002,
            0x000f_ffff_ffff_ffff,
            0x0010_0000_0000_0000,
            0x8010_0000_0000_0000,
            0x3fef_ffff_ffff_ffff,
            0x3ff0_0000_0000_0000,
            0xbff0_0000_0000_0000,
            0x433f_ffff_ffff_ffff,
            0x4340_0000_0000_0000,
            0x4340_0000_0000_0001,
            0x7fef_ffff_ffff_ffff,
            0xffef_ffff_ffff_ffff,
            0x7ff0_0000_0000_0000,
            0xfff0_0000_0000_0000,
            0x7ff8_0000_0000_0000,
            0xfff8_0000_0000_0001,
            0x4480_f0cf_064d_d592,
            0x44b5_2d02_c7e1_4af6,
            0x3f1a_36e2_eb1c_432d,
            0x3ee4_f8b5_88e3_68f1,
        ];
        for &b in edge_bits.iter() {
            rt::text_float_tests::check_shortest_compact(f64::from_bits(b))?;
        }
        let mut seed: u64 = 20261214;
        for _i in 0..2000u64 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            rt::text_float_tests::check_shortest_compact(f64::from_bits(seed))?;
        }
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_compact_appends_in_place_with_zero_heap_allocations() {
    rt::testing::check(|| {
        let vals: [f64; 12] = [
            0.0,
            -0.0,
            42.0,
            -42.0,
            1.5,
            1e15,
            1e16,
            1e-10,
            1e308,
            -1e-308,
            1.0 / 0.0,
            f64::NAN,
        ];
        let mut buf: Str = Str::with_capacity(64);
        let cap_before: u64 = rt::str_cap(&buf);
        rt::text::push_f64_shortest_compact(&mut buf, 1.5);
        let allocs_before: u64 = heap_allocs();
        for i in 0..vals.len() as u64 {
            buf.clear();
            buf.push_str("v=");
            rt::text::push_f64_shortest_compact(&mut buf, vals[i as usize]);
        }
        let allocs_after: u64 = heap_allocs();
        assert_eq!(allocs_after, allocs_before);
        assert_eq!(rt::str_cap(&buf), cap_before);
        assert_eq!(&*buf, "v=NaN");
        buf.clear();
        buf.push_str("v=");
        rt::text::push_f64_shortest_compact(&mut buf, -0.0);
        assert_eq!(&*buf, "v=-0");
        assert!(heap_allocs() == allocs_after && rt::str_cap(&buf) == cap_before);
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn push_f64_and_push_f64_trimmed_wide_u64_fast_path_d_0_18_u64_max_boundaries_and_cold_stack_fallback()
 {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_f64_fixed(0.0, 0), "0");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.0, 0), "-0");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.0, 18), "-0.000000000000000000");
        assert_eq!(&*rt::text::fmt_f64_fixed(f64::NAN, 6), "NaN");
        assert_eq!(&*rt::text::fmt_f64_fixed(1.0 / 0.0, 6), "inf");
        assert_eq!(&*rt::text::fmt_f64_fixed(-1.0 / 0.0, 6), "-inf");
        assert_eq!(&*rt::text::fmt_f64_fixed(1.0, 18), "1.000000000000000000");
        assert_eq!(&*rt::text::fmt_f64_fixed(-1.25, 6), "-1.250000");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.5, 0), "1");
        assert_eq!(&*rt::text::fmt_f64_fixed(2.5, 0), "3");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.5, 0), "-1");
        assert_eq!(&*rt::text::fmt_f64_fixed(-2.5, 0), "-3");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.25, 1), "0.3");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.125, 2), "0.13");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.0009765625, 10), "0.0009765625");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.0009765625, 9), "0.000976563");
        // Exact 2^64 - 2048 (largest f64 < 2^64, fast path) vs 2^64 (cold stack fallback).
        // Exact 2^64 - 2048 (largest f64 < 2^64, fast path) vs 2^64 (cold stack fallback).
        let below64: f64 = 18446744073709549568.0;
        let at64: f64 = 18446744073709551616.0;
        assert_eq!(
            &*rt::text::fmt_f64_fixed(below64, 0),
            "18446744073709549568"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed(-below64, 0),
            "-18446744073709549568"
        );
        assert_eq!(&*rt::text::fmt_f64_fixed(at64, 0), "18446744073709551616");
        assert_eq!(
            &*rt::text::fmt_f64_fixed(-at64, 2),
            "-18446744073709551616.00"
        );
        // 22-byte fast-path boundary at d = 18 vs fallback just past 2^64 / 10^18 (exact binary64 expansions).
        // 22-byte fast-path boundary at d = 18 vs fallback just past 2^64 / 10^18 (exact binary64 expansions).
        let near18_lo: f64 = 18.446744073709548;
        let near18_hi: f64 = 18.446744073709555;
        assert_eq!(
            &*rt::text::fmt_f64_fixed(near18_lo, 18),
            "18.446744073709549383"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed(-near18_lo, 18),
            "-18.446744073709549383"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed(near18_hi, 18),
            "18.446744073709556488"
        );
        // Tiny values covering r = 95 (5e-19, 4.9e-19), r = 96 (2^-62 at d = 18), and r > 96 (min subnormal).
        // Tiny values covering r = 95 (5e-19, 4.9e-19), r = 96 (2^-62 at d = 18), and r > 96 (min subnormal).
        assert_eq!(
            &*rt::text::fmt_f64_fixed(5.0e-19, 18),
            "0.000000000000000001"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed(4.9e-19, 18),
            "0.000000000000000000"
        );
        let p62: f64 = f64::from_bits((1023 - 62) << 52u64);
        assert_eq!(&*rt::text::fmt_f64_fixed(p62, 18), "0.000000000000000000");
        assert_eq!(
            &*rt::text::fmt_f64_fixed(f64::from_bits(1), 18),
            "0.000000000000000000"
        );
        // Shift boundaries at d = 12: r = 41 (0.5), r = 64 (2^-24), r = 65 (2^-25), and r = 116 (2^-76).
        // Shift boundaries at d = 12: r = 41 (0.5), r = 64 (2^-24), r = 65 (2^-25), and r = 116 (2^-76).
        let p24: f64 = f64::from_bits((1023 - 24) << 52u64);
        let p25: f64 = f64::from_bits((1023 - 25) << 52u64);
        let p76: f64 = f64::from_bits((1023 - 76) << 52u64);
        assert_eq!(&*rt::text::fmt_f64_fixed(0.5, 12), "0.500000000000");
        assert_eq!(&*rt::text::fmt_f64_fixed(p24, 12), "0.000000059605");
        assert_eq!(&*rt::text::fmt_f64_fixed(p25, 12), "0.000000029802");
        assert_eq!(&*rt::text::fmt_f64_fixed(p76, 12), "0.000000000000");
        // push_f64_trimmed across d = 5..=18 and fallback, plus append onto non-empty prefix.
        // push_f64_trimmed across d = 5..=18 and fallback, plus append onto non-empty prefix.
        let mut s: Str = Str::lit("x=");
        rt::text::push_f64_trimmed(&mut s, 1.25, 12);
        s.push_str(",");
        rt::text::push_f64_trimmed(&mut s, 3.0, 18);
        s.push_str(",");
        rt::text::push_f64_trimmed(&mut s, -0.0, 18);
        s.push_str(",");
        rt::text::push_f64_trimmed(&mut s, 0.0009765625, 16);
        s.push_str(",");
        rt::text::push_f64_trimmed(&mut s, at64, 6);
        assert_eq!(&*s, "x=1.25,3,-0,0.0009765625,18446744073709551616");
        // Zero heap allocations on fast path (all outputs <= 22 bytes stay inline in SSO);
        // verify ownership by checking f1..f4 after an intervening heap-allocated format.
        // Zero heap allocations on fast path (all outputs <= 22 bytes stay inline in SSO);
        // verify ownership by checking f1..f4 after an intervening heap-allocated format.
        let (f1, f2, f3, f4) = rt::text_float_tests::fmt_f64_inline_fast_zero_alloc(below64);
        let _clobber: Str = rt::text::fmt_f64_fixed(1.0e30, 6);
        assert!(
            f1 == "-12345.678901"
                && f2 == "18.000000000000000000"
                && f3 == "-18446744073709549568"
                && f4 == "-0.0009765625"
        );
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn push_f64_register_bcd_dot_insertion_trim_tiers_and_zero_alloc_big_natural_paths() {
    rt::testing::check(|| {
        // q == 0 across d = 0..=18 and both signs.
        // q == 0 across d = 0..=18 and both signs.
        assert_eq!(&*rt::text::fmt_f64_fixed(0.0, 0), "0");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.0, 0), "-0");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.0, 18), "-0.000000000000000000");
        assert_eq!(
            &*rt::text::fmt_f64_fixed(1.0e-300, 18),
            "0.000000000000000000"
        );
        // pfx_bytes >= 16 (d=18, klen=1..3), 8..15, and 2..7.
        // pfx_bytes >= 16 (d=18, klen=1..3), 8..15, and 2..7.
        let tiny: f64 = f64::from_bits((1023 - 59) << 52u64); // 2^-59 ~= 1.7347e-18 -> rounds to 2e-18
        assert_eq!(&*rt::text::fmt_f64_fixed(tiny, 18), "0.000000000000000002");
        assert_eq!(
            &*rt::text::fmt_f64_fixed(0.0 - tiny, 18),
            "-0.000000000000000002"
        );
        let mid_tiny: f64 = f64::from_bits((1023 - 20) << 52u64); // 2^-20 = 0.00000095367431640625
        assert_eq!(&*rt::text::fmt_f64_fixed(mid_tiny, 10), "0.0000009537");
        assert_eq!(
            &*rt::text::fmt_f64_fixed(mid_tiny, 18),
            "0.000000953674316406"
        );
        // q >= 10^16 (push_fixed_u64_hi) and dot positions at >= 16, 8..15, < 8.
        // q >= 10^16 (push_fixed_u64_hi) and dot positions at >= 16, 8..15, < 8.
        assert_eq!(
            &*rt::text::fmt_f64_fixed(1000000000000000.0, 2),
            "1000000000000000.00"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed(-9007199254740991.0, 2),
            "-9007199254740991.00"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed(1000000000000000.0, 4),
            "1000000000000000.0000"
        );
        assert_eq!(&*rt::text::fmt_f64_fixed(18.0, 18), "18.000000000000000000");
        assert_eq!(&*rt::text::fmt_f64_fixed(18.5, 18), "18.500000000000000000");
        // Trimmed across q < 10^8, 10^8..10^16, and >= 10^16 (including lo8 == 0 and mid8 == 0).
        // Trimmed across q < 10^8, 10^8..10^16, and >= 10^16 (including lo8 == 0 and mid8 == 0).
        let mut tr: Str = Str::new();
        rt::text::push_f64_trimmed(&mut tr, 12.5, 6);
        tr.push_str(",");
        rt::text::push_f64_trimmed(&mut tr, 10000.0, 8);
        tr.push_str(",");
        rt::text::push_f64_trimmed(&mut tr, 100.0, 16);
        tr.push_str(",");
        rt::text::push_f64_trimmed(&mut tr, 18.0, 18);
        tr.push_str(",");
        rt::text::push_f64_trimmed(&mut tr, 18.25, 18);
        assert_eq!(&*tr, "12.5,10000,100,18,18.25");
        // push_f64_big k < 0 overflow (round >= 2^64) and k >= 0 (including 2^64 and 2^100).
        // push_f64_big k < 0 overflow (round >= 2^64) and k >= 0 (including 2^64 and 2^100).
        let mut big_negk: Str = Str::new();
        rt::text::push_f64(&mut big_negk, -4503599627370495.5, 18);
        big_negk.push_str("|");
        rt::text::push_f64_trimmed(&mut big_negk, 4503599627370495.5, 18);
        big_negk.push_str("|");
        rt::text::push_f64_trimmed(&mut big_negk, 4503599627370495.0, 18);
        big_negk.push_str("|");
        rt::text::push_f64(&mut big_negk, f64::from_bits((1023 + 64) << 52u64), 3);
        big_negk.push_str("|");
        rt::text::push_f64_trimmed(
            &mut big_negk,
            0.0 - f64::from_bits((1023 + 64) << 52u64),
            18,
        );
        big_negk.push_str("|");
        rt::text::push_f64(&mut big_negk, f64::from_bits((1023 + 100) << 52u64), 2);
        assert_eq!(
            &*big_negk,
            "-4503599627370495.500000000000000000|4503599627370495.5|4503599627370495|18446744073709551616.000|-18446744073709551616|1267650600228229401496703205376.00"
        );
        let fmax: Str = rt::text::fmt_f64_fixed(f64::from_bits(0x7fef_ffff_ffff_ffff), 18);
        assert!(
            fmax.len() == 328
                && fmax.starts_with("17976931348623157")
                && fmax.ends_with(".000000000000000000")
        );
        assert_eq!(&*rt::text::fmt_f32_fixed(0.25f32, 4), "0.2500");
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_sci_writes_exact_scientific_notation_half_away_from_zero_with_carry_and_specials() {
    rt::testing::check(|| {
        // Signed zero and non-finite specials.
        // Signed zero and non-finite specials.
        assert_eq!(&*rt::text::fmt_f64_sci(0.0, 0), "0e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(-0.0, 0), "-0e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(0.0, 2), "0.00e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(-0.0, 2), "-0.00e+00");
        assert_eq!(
            &*rt::text::fmt_f64_sci(-0.0, 18),
            "-0.000000000000000000e+00"
        );
        assert_eq!(&*rt::text::fmt_f64_sci(f64::NAN, 2), "NaN");
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(0xfff8_0000_0000_0001), 2),
            "NaN"
        );
        assert_eq!(&*rt::text::fmt_f64_sci(1.0 / 0.0, 2), "inf");
        assert_eq!(&*rt::text::fmt_f64_sci(-1.0 / 0.0, 2), "-inf");
        // Basic values and precision sweep (0, 1, 2, 6, 15, 17, 18).
        // Basic values and precision sweep (0, 1, 2, 6, 15, 17, 18).
        assert_eq!(&*rt::text::fmt_f64_sci(1.0, 0), "1e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(-1.0, 1), "-1.0e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(1234.5, 2), "1.23e+03");
        assert_eq!(&*rt::text::fmt_f64_sci(12345.0, 2), "1.23e+04");
        assert_eq!(&*rt::text::fmt_f64_sci(0.000123, 2), "1.23e-04");
        assert_eq!(&*rt::text::fmt_f64_sci(2.0 / 3.0, 2), "6.67e-01");
        assert_eq!(&*rt::text::fmt_f64_sci(2.0 / 3.0, 6), "6.666667e-01");
        assert_eq!(&*rt::text::fmt_f64_sci(1.0, 15), "1.000000000000000e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(1.0, 17), "1.00000000000000000e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(1.0, 18), "1.000000000000000000e+00");
        // Exact ties round half away from zero (matching fmt_f64_fixed, including s < 0 big-nat fallback).
        // Exact ties round half away from zero (matching fmt_f64_fixed, including s < 0 big-nat fallback).
        assert_eq!(&*rt::text::fmt_f64_sci(0.5, 0), "5e-01");
        assert_eq!(&*rt::text::fmt_f64_sci(1.5, 0), "2e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(2.5, 0), "3e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(-2.5, 0), "-3e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(0.125, 1), "1.3e-01");
        assert_eq!(&*rt::text::fmt_f64_sci(-0.125, 1), "-1.3e-01");
        assert_eq!(&*rt::text::fmt_f64_sci(125.0, 1), "1.3e+02");
        assert_eq!(&*rt::text::fmt_f64_sci(-125.0, 1), "-1.3e+02");
        assert_eq!(&*rt::text::fmt_f64_sci(250.0, 1), "2.5e+02");
        assert_eq!(&*rt::text::fmt_f64_sci(2.5e15, 0), "3e+15");
        assert_eq!(&*rt::text::fmt_f64_sci(1.5e22, 0), "2e+22");
        assert_eq!(&*rt::text::fmt_f64_sci(9.5e20, 0), "1e+21");
        // Stored binary64 value decides (9.995 and 1.005 sit just below their decimal spellings).
        // Stored binary64 value decides (9.995 and 1.005 sit just below their decimal spellings).
        assert_eq!(&*rt::text::fmt_f64_sci(1.005, 2), "1.00e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(9.995, 2), "9.99e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(9.995000000000001, 2), "1.00e+01");
        // Carry across all-9s increments the exponent (including decimals == 0 and negative exponents).
        // Carry across all-9s increments the exponent (including decimals == 0 and negative exponents).
        assert_eq!(&*rt::text::fmt_f64_sci(9.5, 0), "1e+01");
        assert_eq!(&*rt::text::fmt_f64_sci(-9.5, 0), "-1e+01");
        assert_eq!(&*rt::text::fmt_f64_sci(99.5, 1), "1.0e+02");
        assert_eq!(&*rt::text::fmt_f64_sci(999.5, 2), "1.00e+03");
        assert_eq!(&*rt::text::fmt_f64_sci(9.999, 2), "1.00e+01");
        assert_eq!(&*rt::text::fmt_f64_sci(0.999, 0), "1e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(0.0999, 2), "9.99e-02");
        assert_eq!(&*rt::text::fmt_f64_sci(9.999999999999999e-5, 2), "1.00e-04");
        assert_eq!(
            &*rt::text::fmt_f64_sci(9.999999999999999e-5, 15),
            "9.999999999999999e-05"
        );
        assert_eq!(
            &*rt::text::fmt_f64_sci(9.999999999999999e-100, 2),
            "1.00e-99"
        );
        assert_eq!(
            &*rt::text::fmt_f64_sci(999999999999995.0, 13),
            "1.0000000000000e+15"
        );
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_sci_handles_subnormals_max_exact_power_of_10_edges_shift_tiers_and_clamping() {
    rt::testing::check(|| {
        // Subnormals (min_sub at d=18 exercises s=342 > POW5_HI cap 326) and min normal.
        // Subnormals (min_sub at d=18 exercises s=342 > POW5_HI cap 326) and min normal.
        let min_sub: f64 = f64::from_bits(1);
        assert_eq!(&*rt::text::fmt_f64_sci(min_sub, 0), "5e-324");
        assert_eq!(&*rt::text::fmt_f64_sci(min_sub, 1), "4.9e-324");
        assert_eq!(&*rt::text::fmt_f64_sci(min_sub, 2), "4.94e-324");
        assert_eq!(
            &*rt::text::fmt_f64_sci(min_sub, 18),
            "4.940656458412465442e-324"
        );
        assert_eq!(&*rt::text::fmt_f64_sci(f64::from_bits(2), 0), "1e-323");
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(2), 18),
            "9.881312916824930884e-324"
        );
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(0x8000_0000_0000_0001), 18),
            "-4.940656458412465442e-324"
        );
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(0x000f_ffff_ffff_ffff), 16),
            "2.2250738585072009e-308"
        );
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(0x0010_0000_0000_0000), 16),
            "2.2250738585072014e-308"
        );
        // f64.MAX (including the 26-byte longest output for -MAX at d=18).
        // f64.MAX (including the 26-byte longest output for -MAX at d=18).
        let fmax: f64 = f64::from_bits(0x7fef_ffff_ffff_ffff);
        assert_eq!(&*rt::text::fmt_f64_sci(fmax, 0), "2e+308");
        assert_eq!(&*rt::text::fmt_f64_sci(fmax, 2), "1.80e+308");
        assert_eq!(&*rt::text::fmt_f64_sci(fmax, 16), "1.7976931348623157e+308");
        assert_eq!(
            &*rt::text::fmt_f64_sci(fmax, 18),
            "1.797693134862315708e+308"
        );
        let nfmax: Str = rt::text::fmt_f64_sci(0.0 - fmax, 18);
        assert!(nfmax.len() == 26 && nfmax == "-1.797693134862315708e+308");
        // Exact power-of-10 boundaries and ±1 ULP neighbors (exercises exponent-refinement fallback).
        // Exact power-of-10 boundaries and ±1 ULP neighbors (exercises exponent-refinement fallback).
        let b10: u64 = 0x4202_a05f_2000_0000; // 1e10
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(b10 - 1), 16),
            "9.9999999999999981e+09"
        );
        assert_eq!(&*rt::text::fmt_f64_sci(f64::from_bits(b10), 0), "1e+10");
        let b22: u64 = 0x4480_f0cf_064d_d592; // 1e22 (largest exact power of 10 in f64)
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(b22 - 1), 16),
            "9.9999999999999979e+21"
        );
        assert_eq!(&*rt::text::fmt_f64_sci(f64::from_bits(b22), 0), "1e+22");
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(b22), 18),
            "1.000000000000000000e+22"
        );
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(b22 + 1), 16),
            "1.0000000000000002e+22"
        );
        assert_eq!(
            &*rt::text::fmt_f64_sci(1e23, 18),
            "9.999999999999999161e+22"
        );
        assert_eq!(&*rt::text::fmt_f64_sci(1e308, 2), "1.00e+308");
        assert_eq!(&*rt::text::fmt_f64_sci(1e-308, 2), "1.00e-308");
        // Shift tiers r=63 (2^-30 at d=18), r=64 (8.0 at d=18), and r=127 (0.1 at d=0).
        // Shift tiers r=63 (2^-30 at d=18), r=64 (8.0 at d=18), and r=127 (0.1 at d=0).
        assert_eq!(
            &*rt::text::fmt_f64_sci(f64::from_bits(0x3e10_0000_0000_0000), 18),
            "9.313225746154785156e-10"
        );
        assert_eq!(&*rt::text::fmt_f64_sci(8.0, 18), "8.000000000000000000e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(0.1, 0), "1e-01");
        // Clamping decimals > 18 to 18.
        // Clamping decimals > 18 to 18.
        assert_eq!(&*rt::text::fmt_f64_sci(1.0, 19), "1.000000000000000000e+00");
        assert_eq!(&*rt::text::fmt_f64_sci(1.0, 99), "1.000000000000000000e+00");
        assert_eq!(
            &*rt::text::fmt_f64_sci(-2.0, u64::MAX),
            "-2.000000000000000000e+00"
        );
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f32_sci_widens_f32_exactly_and_push_f_64_32_sci_append_to_existing_strings() {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_f32_sci(0.0f32, 2), "0.00e+00");
        assert_eq!(&*rt::text::fmt_f32_sci(-0.0f32, 0), "-0e+00");
        assert_eq!(&*rt::text::fmt_f32_sci(0.1f32, 2), "1.00e-01");
        assert_eq!(&*rt::text::fmt_f32_sci(0.1f32, 10), "1.0000000149e-01");
        assert_eq!(&*rt::text::fmt_f32_sci(-2.5f32, 0), "-3e+00");
        assert_eq!(&*rt::text::fmt_f32_sci(1.0f32 / 3.0f32, 6), "3.333333e-01");
        assert_eq!(
            &*rt::text::fmt_f32_sci(f32::from_bits(1), 15),
            "1.401298464324817e-45"
        );
        assert_eq!(
            &*rt::text::fmt_f32_sci(f32::from_bits(0x0080_0000), 10),
            "1.1754943508e-38"
        );
        assert_eq!(
            &*rt::text::fmt_f32_sci(f32::from_bits(0x7f7f_ffff), 10),
            "3.4028234664e+38"
        );
        assert_eq!(&*rt::text::fmt_f32_sci(1.0f32 / 0.0f32, 2), "inf");
        assert_eq!(&*rt::text::fmt_f32_sci(-1.0f32 / 0.0f32, 2), "-inf");
        assert_eq!(&*rt::text::fmt_f32_sci(0.0f32 / 0.0f32, 2), "NaN");
        assert_eq!(
            &*rt::text::fmt_f32_sci(1.0f32, 99),
            "1.000000000000000000e+00"
        );
        // Appending to a non-empty string preserves existing bytes across push_f64_sci and push_f32_sci.
        // Appending to a non-empty string preserves existing bytes across push_f64_sci and push_f32_sci.
        let mut s: Str = Str::lit("x=");
        rt::text::push_f64_sci(&mut s, 42.5, 2);
        s.push_str(",y=");
        rt::text::push_f32_sci(&mut s, -0.25f32, 1);
        assert_eq!(&*s, "x=4.25e+01,y=-2.5e-01");
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_sci_and_push_f64_sci_perform_zero_temporary_heap_allocations() {
    rt::testing::check(|| {
        // Pre-reserved buffer and <= 23-byte owned SSO outputs perform zero temporary heap allocations.
        // Pre-reserved buffer and <= 23-byte owned SSO outputs perform zero temporary heap allocations.
        let (a, b, c, d) = rt::text_float_tests::fmt_f64_sci_inline_zero_alloc();
        assert!(
            a == "-1.234568e+04"
                && b == "0.00e+00"
                && c == "4.940656458412465e-324"
                && d == "1.80e+308"
        );
        let mut buf: Str = Str::with_capacity(128);
        let allocs_before: u64 = heap_allocs();
        let cap_before: u64 = rt::str_cap(&buf);
        buf.push_str("v=");
        rt::text::push_f64_sci(&mut buf, f64::from_bits(0xffef_ffff_ffff_ffff), 18);
        assert_eq!(&*buf, "v=-1.797693134862315708e+308");
        assert!(heap_allocs() == allocs_before && rt::str_cap(&buf) == cap_before);
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_fixed_ties_even_matches_exact_binary64_ties_to_even_and_keeps_fmt_f64_fixed_half_away() {
    rt::testing::check(|| {
        // Signed zero and non-finite specials.
        // Signed zero and non-finite specials.
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.0, 2), "0.00");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-0.0, 2), "-0.00");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-0.0, 0), "-0");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(f64::NAN, 2), "NaN");
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0xfff8_0000_0000_0001), 2),
            "NaN"
        );
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(1.0 / 0.0, 2), "inf");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-1.0 / 0.0, 2), "-inf");
        // Exact half-way ties go to the even last digit (and -0.5 keeps leading '-').
        // Exact half-way ties go to the even last digit (and -0.5 keeps leading '-').
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.5, 0), "0");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-0.5, 0), "-0");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(1.5, 0), "2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-1.5, 0), "-2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(2.5, 0), "2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-2.5, 0), "-2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(3.5, 0), "4");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-3.5, 0), "-4");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(4.5, 0), "4");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(9.5, 0), "10");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(99.5, 0), "100");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.25, 1), "0.2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-0.25, 1), "-0.2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.75, 1), "0.8");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(1.25, 1), "1.2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-1.25, 1), "-1.2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(1.75, 1), "1.8");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-1.75, 1), "-1.8");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(12.25, 1), "12.2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-12.25, 1), "-12.2");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(12.75, 1), "12.8");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-12.75, 1), "-12.8");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.125, 2), "0.12");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-0.125, 2), "-0.12");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.375, 2), "0.38");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-0.375, 2), "-0.38");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.625, 2), "0.62");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.875, 2), "0.88");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.0625, 3), "0.062");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.1875, 3), "0.188");
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(0.0009765625, 9),
            "0.000976562"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(3.0 * 0.0009765625, 9),
            "0.002929688"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3ec0_0000_0000_0000), 18),
            "0.000001907348632812"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3ed8_0000_0000_0000), 18),
            "0.000005722045898438"
        );
        // Existing fmt_f64_fixed stays half-away-from-zero on the same exact ties.
        // Existing fmt_f64_fixed stays half-away-from-zero on the same exact ties.
        assert_eq!(&*rt::text::fmt_f64_fixed(12.25, 1), "12.3");
        assert_eq!(&*rt::text::fmt_f64_fixed(0.125, 2), "0.13");
        assert_eq!(&*rt::text::fmt_f64_fixed(-0.5, 0), "-1");
        // Stored binary64 value decides (non-ties close to half).
        // Stored binary64 value decides (non-ties close to half).
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(12.35, 1), "12.3");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(-12.35, 1), "-12.3");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(2.675, 2), "2.67");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(0.005, 2), "0.01");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(1.005, 2), "1.00");
        assert_eq!(&*rt::text::fmt_f64_fixed_ties_even(9.995, 2), "9.99");
        // +-1 ULP around exact ties (verifies sticky bits).
        // +-1 ULP around exact ties (verifies sticky bits).
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3fe0_0000_0000_0001), 0),
            "1"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3fdf_ffff_ffff_ffff), 0),
            "0"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0xbfe0_0000_0000_0001), 0),
            "-1"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x4028_8000_0000_0001), 1),
            "12.3"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x4028_7fff_ffff_ffff), 1),
            "12.2"
        );
        // Large half-integers (2^52 - 0.5 odd->even, 2^52 - 1.5 even->even).
        // Large half-integers (2^52 - 0.5 odd->even, 2^52 - 1.5 even->even).
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(4503599627370495.5, 0),
            "4503599627370496"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(4503599627370494.5, 0),
            "4503599627370494"
        );
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_fixed_ties_even_covers_shift_tiers_big_natural_ties_subnormals_max_and_clamping() {
    rt::testing::check(|| {
        // r = 51/52 exact ties and r = 64/65/72 half-with-sticky tiers (all with even q0).
        // r = 51/52 exact ties and r = 64/65/72 half-with-sticky tiers (all with even q0).
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3ee4_0000_0000_0000), 18),
            "0.000009536743164062"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3eec_0000_0000_0000), 18),
            "0.000013351440429688"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3e10_0000_0000_0000), 18),
            "0.000000000931322575"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3e00_0000_00b0_0001), 18),
            "0.000000000465661289"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x3d90_0000_0000_0001), 18),
            "0.000000000003637979"
        );
        // Big-natural fallback (q >= 2^64, k < 0): exact even/odd ties and sticky bits across u32 words.
        // Big-natural fallback (q >= 2^64, k < 0): exact even/odd ties and sticky bits across u32 words.
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x4240_0000_0000_0010), 10),
            "137438953472.0004882812"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed(f64::from_bits(0x4240_0000_0000_0010), 10),
            "137438953472.0004882813"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x4240_0000_0000_0030), 10),
            "137438953472.0014648438"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0xc240_0000_0000_0010), 10),
            "-137438953472.0004882812"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0xc240_0000_0000_0030), 10),
            "-137438953472.0014648438"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x4320_0000_0000_0001), 18),
            "2251799813685248.500000000000000000"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x41f0_0000_0000_0002), 18),
            "4294967296.000001907348632812"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x41f0_0000_0000_0006), 18),
            "4294967296.000005722045898438"
        );
        // shift = 38 (half_bit = 37): exact tie vs sticky in word 0 vs sticky in word 1 only.
        // shift = 38 (half_bit = 37): exact tie vs sticky in word 0 vs sticky in word 1 only.
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x40d0_0000_0008_0000), 18),
            "16384.000001907348632812"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x40d0_0000_0015_2000), 18),
            "16384.000005036592483521"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x40d0_0000_0002_4000), 18),
            "16384.000000536441802979"
        );
        // shift = 33 (half_bit = 32, exact word boundary): exact tie vs sticky in word 0.
        // shift = 33 (half_bit = 32, exact word boundary): exact tie vs sticky in word 0.
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x4120_0000_0000_4000), 18),
            "524288.000001907348632812"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x4120_0000_0000_4669), 18),
            "524288.000002098386175931"
        );
        // Subnormals, f64.MAX, and decimals > 18 clamping.
        // Subnormals, f64.MAX, and decimals > 18 clamping.
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(1), 18),
            "0.000000000000000000"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x8000_0000_0000_0001), 18),
            "-0.000000000000000000"
        );
        let fmax0: Str =
            rt::text::fmt_f64_fixed_ties_even(f64::from_bits(0x7fef_ffff_ffff_ffff), 0);
        assert!(
            fmax0.len() == 309
                && fmax0.starts_with("179769313486")
                && fmax0.ends_with("184124858368")
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(1.0, 19),
            "1.000000000000000000"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(1.0, 99),
            "1.000000000000000000"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(-2.0, u64::MAX),
            "-2.000000000000000000"
        );
        assert_eq!(
            &*rt::text::fmt_f64_fixed_ties_even(2.0 / 3.0, 6),
            "0.666667"
        );
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f32_fixed_ties_even_widens_f32_exactly_and_push_f_64_32_ties_even_append_to_existing_strings()
 {
    rt::testing::check(|| {
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(0.0f32, 2), "0.00");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(-0.0f32, 0), "-0");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(12.25f32, 1), "12.2");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(-12.25f32, 1), "-12.2");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(12.75f32, 1), "12.8");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(2.5f32, 0), "2");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(3.5f32, 0), "4");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(0.5f32, 0), "0");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(-0.5f32, 0), "-0");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(0.125f32, 2), "0.12");
        assert_eq!(&*rt::text::fmt_f32_fixed_ties_even(0.375f32, 2), "0.38");
        assert_eq!(
            &*rt::text::fmt_f32_fixed_ties_even(0.1f32, 10),
            "0.1000000015"
        );
        assert_eq!(
            &*rt::text::fmt_f32_fixed_ties_even(1.0f32 / 0.0f32, 2),
            "inf"
        );
        assert_eq!(
            &*rt::text::fmt_f32_fixed_ties_even(-1.0f32 / 0.0f32, 2),
            "-inf"
        );
        assert_eq!(
            &*rt::text::fmt_f32_fixed_ties_even(0.0f32 / 0.0f32, 2),
            "NaN"
        );
        assert_eq!(
            &*rt::text::fmt_f32_fixed_ties_even(1.0f32, 99),
            "1.000000000000000000"
        );
        let mut s: Str = Str::lit("a=");
        rt::text::push_f64_ties_even(&mut s, 12.25, 1);
        s.push_str(",b=");
        rt::text::push_f32_ties_even(&mut s, 0.125f32, 2);
        assert_eq!(&*s, "a=12.2,b=0.12");
        Ok(())
    });
}

// std/text/float_tests.blood
#[test]
#[cfg(test)]
fn fmt_f64_fixed_ties_even_and_push_f64_ties_even_perform_zero_temporary_heap_allocations() {
    rt::testing::check(|| {
        let (a, b, c, d) = rt::text_float_tests::fmt_f64_ties_even_inline_zero_alloc();
        assert!(
            a == "12.2" && b == "-0" && c == "0.000001907348632812" && d == "0.000000000931322575"
        );
        let mut buf: Str = Str::with_capacity(64);
        let allocs_before: u64 = heap_allocs();
        let cap_before: u64 = rt::str_cap(&buf);
        rt::text::push_f64_ties_even(&mut buf, f64::from_bits(0x4120_0000_0000_4000), 18);
        assert_eq!(&*buf, "524288.000001907348632812");
        assert!(heap_allocs() == allocs_before && rt::str_cap(&buf) == cap_before);
        Ok(())
    });
}
