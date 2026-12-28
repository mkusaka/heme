//! Translated from `std.tests.text_f64`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_formats_specials_exact_integers_powers_of_two_and_dragonbox_boundaries() {
    rt::testing::check(|| {
        assert_eq!(&*rt::fmt_f64(0.0), "0.0");
        assert_eq!(&*rt::fmt_f64(-0.0), "-0.0");
        assert_eq!(&*rt::fmt_f64(1.0 / 0.0), "inf");
        assert_eq!(&*rt::fmt_f64(-1.0 / 0.0), "-inf");
        assert_eq!(&*rt::fmt_f64(f64::NAN), "NaN");
        assert_eq!(&*rt::fmt_f64(1.0), "1.0");
        assert_eq!(&*rt::fmt_f64(-42.0), "-42.0");
        assert_eq!(&*rt::fmt_f64(0.1), "0.1");
        assert_eq!(&*rt::fmt_f64(0.25), "0.25");
        assert_eq!(&*rt::fmt_f64(0.5), "0.5");
        assert_eq!(&*rt::fmt_f64(9007199254740992.0), "9007199254740992.0");
        assert_eq!(
            &*rt::fmt_f64(f64::from_bits(0x0000_0000_0000_0001)),
            "5e-324"
        );
        assert_eq!(
            &*rt::fmt_f64(f64::from_bits(0x8000_0000_0000_0001)),
            "-5e-324"
        );
        assert_eq!(
            &*rt::fmt_f64(f64::from_bits(0x0010_0000_0000_0000)),
            "2.2250738585072014e-308"
        );
        assert_eq!(
            &*rt::fmt_f64(f64::from_bits(0x7fef_ffff_ffff_ffff)),
            "1.7976931348623157e308"
        );
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn pow5_hi_and_pow5_lo_ceil_preserve_exact_stage_2_eisel_lemire_floor_adjustment_and_round_trips() {
    rt::testing::check(|| {
        let cases: Vec<(Str, u64)> = vec![
            (Str::lit("9007199254741283e-250"), 0x0f56_e93f_5da2_831c),
            (Str::lit("9007199254740995e-1"), 0x4309_9999_9999_999c),
            (Str::lit("9007199254741370e25"), 0x4870_8b2a_2c28_0354),
            (Str::lit("9007199254741233e55"), 0x4eaa_19e9_6a19_fd05),
            (Str::lit("9007199254741648e56"), 0x4ee0_5031_e250_3ef7),
            (Str::lit("9007199254741030e200"), 0x6cc4_e718_d7d7_6273),
        ];
        for c in cases.iter() {
            let parsed: f64 = rt::num::parse_f64(&c.0)?;
            assert_eq!(parsed.to_bits(), c.1);
            let shown: Str = rt::fmt_f64(parsed);
            assert_eq!(rt::num::parse_f64(&shown)?.to_bits(), c.1);
        }
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn push_f32_shortest_and_push_f64_handle_subnormals_extremes_and_specials() {
    rt::testing::check(|| {
        assert_eq!(&*rt::fmt_f32(0.0f32), "0.0");
        assert_eq!(&*rt::fmt_f32(-0.0f32), "-0.0");
        assert_eq!(&*rt::fmt_f32(1.0f32 / 0.0f32), "inf");
        assert_eq!(&*rt::fmt_f32(-1.0f32 / 0.0f32), "-inf");
        assert_eq!(&*rt::fmt_f32(0.0f32 / 0.0f32), "NaN");
        // Subnormal min (2^-149), subnormal max, normal min (2^-126), k=-160 boundary, k=63 boundary, f32 max.
        // Subnormal min (2^-149), subnormal max, normal min (2^-126), k=-160 boundary, k=63 boundary, f32 max.
        let f32_bits: [u32; 8] = [
            0x0000_0001,
            0x007f_ffff,
            0x0080_0000,
            0x0a00_0001,
            0x0a7f_ffff,
            0x73ff_ffff,
            0x7400_0000,
            0x7f7f_ffff,
        ];
        for &b in f32_bits.iter() {
            let x: f32 = f32::from_bits(b);
            let s: Str = rt::fmt_f32(x);
            assert_eq!((rt::num::parse_f64(&s)? as f32).to_bits(), b);
        }
        let mut big: Str = Str::new();
        rt::text::push_f64(&mut big, f64::from_bits(0x7fef_ffff_ffff_ffff), 18);
        assert_eq!(big.len() as u64, 309 + 1 + 18);
        let mut tiny: Str = Str::new();
        rt::text::push_f64_trimmed(&mut tiny, f64::from_bits(1), 18);
        assert_eq!(&*tiny, "0");
        let mut nz: Str = Str::new();
        rt::text::push_f64_trimmed(&mut nz, -0.0, 4);
        assert_eq!(&*nz, "-0");
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn push_f32_shortest_emits_minimal_8_digit_decimals_on_asymmetric_power_of_two_intervals() {
    rt::testing::check(|| {
        assert_eq!(&*rt::fmt_f32(f32::from_bits(0x0f80_0000)), "1.2621775e-29");
        assert_eq!(&*rt::fmt_f32(f32::from_bits(0x8f80_0000)), "-1.2621775e-29");
        assert_eq!(&*rt::fmt_f32(f32::from_bits(0x6b00_0000)), "1.5474251e26");
        assert_eq!(&*rt::fmt_f32(f32::from_bits(0x6c80_0000)), "1.2379401e27");
        assert_eq!(&*rt::fmt_f32(f32::from_bits(0x0000_0001)), "1e-45");
        assert_eq!(&*rt::fmt_f32(f32::from_bits(0x7f7f_ffff)), "3.4028235e38");
        for &b in [0x0f80_0000u32, 0x6b00_0000u32, 0x6c80_0000u32].iter() {
            let s: Str = rt::fmt_f32(f32::from_bits(b));
            assert_eq!((rt::num::parse_f64(&s)? as f32).to_bits(), b);
        }
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn dragonbox_24_byte_max_output_and_parse_f64_ties_subnormals_and_1000_digit_strings() {
    rt::testing::check(|| {
        assert_eq!(
            &*rt::fmt_f64(-1.2345678912345678e-101),
            "-1.2345678912345678e-101"
        );
        assert_eq!(
            rt::num::parse_f64("9007199254740992.5")?.to_bits(),
            9007199254740992.0f64.to_bits()
        );
        assert_eq!(
            rt::num::parse_f64("9007199254740993.5")?.to_bits(),
            9007199254740994.0f64.to_bits()
        );
        assert_eq!(
            rt::num::parse_f64("1e309")?.to_bits(),
            f64::INFINITY.to_bits()
        );
        assert_eq!(
            rt::num::parse_f64("-1e309")?.to_bits(),
            f64::NEG_INFINITY.to_bits()
        );
        assert_eq!(rt::num::parse_f64("1e-400")?.to_bits(), 0);
        assert_eq!(rt::num::parse_f64("-1e-400")?.to_bits(), (1u64 << 63));
        assert!(rt::num::parse_f64("NaN")?.is_nan());
        let mut digits_1000: Str = Str::lit("0.");
        for _i in 0..1000u64 {
            digits_1000.push_str("0");
        }
        digits_1000.push_str("5e677");
        assert_eq!(rt::num::parse_f64(&digits_1000)?.to_bits(), 1);
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn float_formatting_into_a_pre_reserved_string_performs_zero_heap_allocations() {
    rt::testing::check(|| {
        let mut s: Str = Str::with_capacity(512);
        assert!(rt::text_f64_zero_alloc_check(&mut s));
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_cold_tails_keep_exact_zero_subnormal_power_of_two_big_int_and_exp_spellings() {
    rt::testing::check(|| {
        let cases: Vec<(u64, Str, Str)> = vec![
            (0, Str::lit("0.0"), Str::lit("0")),
            (0x8000_0000_0000_0000, Str::lit("-0.0"), Str::lit("-0")),
            (1, Str::lit("5e-324"), Str::lit("5e-324")),
            (
                0x8000_0000_0000_0001,
                Str::lit("-5e-324"),
                Str::lit("-5e-324"),
            ),
            (
                0x000f_ffff_ffff_ffff,
                Str::lit("2.225073858507201e-308"),
                Str::lit("2.225073858507201e-308"),
            ),
            (
                0x0010_0000_0000_0000,
                Str::lit("2.2250738585072014e-308"),
                Str::lit("2.2250738585072014e-308"),
            ),
            (
                0x0020_0000_0000_0000,
                Str::lit("4.450147717014403e-308"),
                Str::lit("4.450147717014403e-308"),
            ),
            (0x3ff0_0000_0000_0000, Str::lit("1.0"), Str::lit("1")),
            (0xbff0_0000_0000_0000, Str::lit("-1.0"), Str::lit("-1")),
            (
                0x4197_d784_0000_0000,
                Str::lit("100000000.0"),
                Str::lit("100000000"),
            ),
            (
                0xc197_d784_0000_0000,
                Str::lit("-100000000.0"),
                Str::lit("-100000000"),
            ),
            (
                0x433f_ffff_ffff_ffff,
                Str::lit("9007199254740991.0"),
                Str::lit("9007199254740991"),
            ),
            (
                0x4340_0000_0000_0000,
                Str::lit("9007199254740992.0"),
                Str::lit("9007199254740992"),
            ),
            (
                0x7fef_ffff_ffff_ffff,
                Str::lit("1.7976931348623157e308"),
                Str::lit("1.7976931348623157e308"),
            ),
            (
                0xffef_ffff_ffff_ffff,
                Str::lit("-1.7976931348623157e308"),
                Str::lit("-1.7976931348623157e308"),
            ),
            (0x7ff0_0000_0000_0000, Str::lit("inf"), Str::lit("inf")),
            (0xfff0_0000_0000_0000, Str::lit("-inf"), Str::lit("-inf")),
            (0xfff8_0000_0000_0042, Str::lit("NaN"), Str::lit("NaN")),
        ];
        let mut acc: Str = Str::lit(">");
        for i in 0u64..cases.len() as u64 {
            let (bits, want, want_c) = (
                cases[i as usize].0,
                cases[i as usize].1.clone(),
                cases[i as usize].2.clone(),
            );
            let x: f64 = f64::from_bits(bits);
            let mut s: Str = Str::new();
            rt::text::push_f64_shortest(&mut s, x);
            assert_eq!(&*s, &*want);
            let mut sc: Str = Str::new();
            rt::text::push_f64_shortest_compact(&mut sc, x);
            assert_eq!(&*sc, &*want_c);
            let before: u64 = acc.len() as u64;
            rt::text::push_f64_shortest(&mut acc, x);
            assert!(*&acc[before as usize..acc.len()] == want);
            acc.push_str(",");
        }
        let mut f32s: Str = Str::new();
        rt::text::push_f32_shortest(&mut f32s, f32::from_bits(0x0080_0000));
        f32s.push_str("|");
        rt::text::push_f32_shortest(&mut f32s, f32::from_bits(0x7f7f_ffff));
        assert_eq!(&*f32s, "1.1754944e-38|3.4028235e38");
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn push_f64_shortest_and_json_put_f64_round_trip_every_power_of_two_and_neighbor() {
    rt::testing::check(|| {
        let mut buf: [u8; 32] = [0u8; 32];
        for ieee_exp in 1u64..2047 {
            let pos = ieee_exp << 52;
            let neg = pos | (1u64 << 63);
            for &bits in [pos, pos - 1, pos + 1, neg, neg - 1, neg + 1].iter() {
                rt::check_power_roundtrip(bits, &mut buf)?;
            }
        }
        for shift in 0u64..52 {
            let pos = 1u64 << shift;
            let neg = pos | (1u64 << 63);
            for &bits in [pos, pos - 1, pos + 1, neg, neg - 1, neg + 1].iter() {
                rt::check_power_roundtrip(bits, &mut buf)?;
            }
        }
        let pinned: &[(u64, Str, Str)] = &[
            (
                0x0010_0000_0000_0000,
                Str::lit("2.2250738585072014e-308"),
                Str::lit("2.2250738585072014e-308"),
            ),
            (
                0x0020_0000_0000_0000,
                Str::lit("4.450147717014403e-308"),
                Str::lit("4.450147717014403e-308"),
            ),
            (
                0x0030_0000_0000_0000,
                Str::lit("8.900295434028806e-308"),
                Str::lit("8.900295434028806e-308"),
            ),
            (
                0x37a0_0000_0000_0000,
                Str::lit("9.183549615799121e-41"),
                Str::lit("9.183549615799121e-41"),
            ),
            (
                0x37d0_0000_0000_0000,
                Str::lit("7.346839692639297e-40"),
                Str::lit("7.346839692639297e-40"),
            ),
            (
                0x4340_0000_0000_0000,
                Str::lit("9007199254740992.0"),
                Str::lit("9007199254740992"),
            ),
            (
                0x4370_0000_0000_0000,
                Str::lit("7.205759403792794e16"),
                Str::lit("7.205759403792794e16"),
            ),
            (
                0x7fe0_0000_0000_0000,
                Str::lit("8.98846567431158e307"),
                Str::lit("8.98846567431158e307"),
            ),
        ];
        for entry in pinned.iter() {
            let x = f64::from_bits(entry.0);
            assert_eq!(&*rt::fmt_f64(x), &*entry.1);
            let mut compact = Str::new();
            rt::text::push_f64_shortest_compact(&mut compact, x);
            assert_eq!(&*compact, &*entry.2);
        }
        let mut at_low: u64 = 0;
        rt::json::put_f64(&mut buf, &mut at_low, f64::from_bits(0x0020_0000_0000_0000));
        assert_eq!(
            &*rt::bytes::to_str_ascii(&buf[..at_low as usize])?,
            "4.450147717014403e-308"
        );
        let mut at_high: u64 = 0;
        rt::json::put_f64(
            &mut buf,
            &mut at_high,
            f64::from_bits(0x7fe0_0000_0000_0000),
        );
        assert_eq!(
            &*rt::bytes::to_str_ascii(&buf[..at_high as usize])?,
            "8.98846567431158e+307"
        );
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn dbx32_cache_matches_pow5_hi_and_pow5_lo_ceil_across_31_45() {
    rt::testing::check(|| {
        assert_eq!(rt::ZMIJ32_TBL.len() as u64, 512);
        assert_eq!(rt::ZMIJ32_TBL[1], 0);
        assert_eq!(rt::ZMIJ32_TBL[510], 0);
        assert_eq!(rt::ZMIJ32_TBL[511], 0);
        assert_eq!(149 - rt::dbx_floor_log2_pow10(45), 0);
        for idx in 0u64..77 {
            let k: i64 = idx as i64 - 31;
            let log2_pow10: i64 = rt::dbx_floor_log2_pow10(k);
            if k < 45 {
                assert!(149 - log2_pow10 >= 3 && 149 - log2_pow10 <= 252);
            }
            let pow_idx: u64 = (k + 342) as u64;
            assert_eq!(
                rt::dbx32_cache(k, log2_pow10),
                rt::POW5_HI[pow_idx as usize]
                    + (if rt::POW5_LO_CEIL[pow_idx as usize] != 0 {
                        1
                    } else {
                        0
                    })
            );
        }
        Ok(())
    });
}

// std/text/f64_tests.blood
#[test]
#[cfg(test)]
fn push_f32_shortest_and_json_put_f32_round_trip_every_power_of_two_and_neighbor() {
    rt::testing::check(|| {
        let mut buf: [u8; 32] = [0u8; 32];
        for idx in 0..277u32 {
            let pos: u32 = if idx < 23 {
                1u32 << idx
            } else {
                (idx - 22) << 23u32
            };
            let neg = pos | 0x8000_0000;
            for &bits in [pos, pos - 1, pos + 1, neg, neg - 1, neg + 1].iter() {
                rt::check_f32_power_roundtrip(bits, &mut buf)?;
            }
        }
        let pinned: &[(u32, Str)] = &[
            (0x0080_0000, Str::lit("1.1754944e-38")),
            (0x0100_0000, Str::lit("2.3509887e-38")),
            (0x0180_0000, Str::lit("4.7019774e-38")),
            (0x0200_0000, Str::lit("9.403955e-38")),
            (0x1e00_0000, Str::lit("6.7762636e-21")),
            (0x1e80_0000, Str::lit("1.3552527e-20")),
            (0x3980_0000, Str::lit("0.00024414062")),
            (0x4c00_0000, Str::lit("33554432.0")),
            (0x4c80_0000, Str::lit("67108864.0")),
            (0x4d00_0000, Str::lit("134217730.0")),
            (0x7f00_0000, Str::lit("1.7014118e38")),
        ];
        for entry in pinned.iter() {
            assert_eq!(&*rt::fmt_f32(f32::from_bits(entry.0)), &*entry.1);
        }
        let mut at_low: u64 = 0;
        rt::json::put_f32(&mut buf, &mut at_low, f32::from_bits(0x0100_0000));
        assert_eq!(
            &*rt::bytes::to_str_ascii(&buf[..at_low as usize])?,
            "2.3509887e-38"
        );
        let mut at_high: u64 = 0;
        rt::json::put_f32(&mut buf, &mut at_high, f32::from_bits(0x7f00_0000));
        assert_eq!(
            &*rt::bytes::to_str_ascii(&buf[..at_high as usize])?,
            "1.7014118e+38"
        );
        Ok(())
    });
}
