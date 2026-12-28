//! Translated from `std.tests.math`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/math_tests.blood
// Deterministic and boundary tests
#[test]
#[cfg(test)]
fn f64_sin_and_cos_and_f32_cos_preserve_accuracy_on_large_cody_waite_and_cancellation_angles() {
    rt::testing::check(|| {
        assert_eq!(rt::math::sin(0.0f64).to_bits(), 0);
        assert_eq!(rt::math::sin((-0.0f64)).to_bits(), (1u64 << 63));
        assert!(rt::math::cos(0.0f64) == 1.0);
        assert!(rt::math::cos((-0.0f64)) == 1.0);
        let pi: f64 = 3.141_592_653_589_793;
        rt::math_tests::assert_near64(rt::math::sin(pi), 1.224_646_799_147_353_2e-16, 1e-14);
        rt::math_tests::assert_near64(rt::math::cos(pi), -1.0, 1e-14);
        let max_f64 = f64::from_bits(0x7fef_ffff_ffff_ffff);
        let large_rows: [(f64, f64, f64); 7] = [
            (
                67_108_864.0,
                0.420_759_897_758_481_05,
                -0.907_172_039_052_280_6,
            ),
            (1.0e8, 0.931_639_027_109_726, -0.363_385_089_355_690_6),
            (1.0e9, 0.545_843_449_448_699_6, 0.837_887_181_363_902_3),
            (1.0e12, -0.611_238_702_376_889_5, 0.791_446_301_852_890_3),
            (1.0e100, -0.380_637_731_005_028_7, 0.924_724_238_751_933_8),
            (1.0e308, 0.453_396_490_501_649_1, -0.891_308_937_687_033_5),
            (max_f64, 0.004_961_954_789_184_062, -0.999_987_689_426_559_9),
        ];
        for &(x, want_s, want_c) in large_rows.iter() {
            let s = rt::math::sin(x);
            let c = rt::math::cos(x);
            rt::math_tests::assert_near64(s, want_s, 1e-14);
            rt::math_tests::assert_near64(c, want_c, 1e-14);
            assert!(rt::math::sin((-x)) == -s);
            assert!(rt::math::cos((-x)) == c);
            rt::math_tests::assert_near64(s * s + c * c, 1.0, 1e-14);
        }
        // Ng's worst-case f64 near a multiple of pi/2 (61 bits of cancellation).
        // Ng's worst-case f64 near a multiple of pi/2 (61 bits of cancellation).
        let ng = f64::from_bits(0x7506_ac5b_262c_a1ff);
        rt::math_tests::assert_near64(rt::math::sin(ng), 1.0, 1e-14);
        assert!((rt::math::cos(ng) - (-4.687_165_924_254_627_7e-19)).abs() <= 1.0e-32);
        let inf = f64::from_bits(rt::f64_::INF);
        for &bad in [0.0f64 / 0.0, inf, -inf].iter() {
            assert!(rt::math::sin(bad).is_nan());
            assert!(rt::math::cos(bad).is_nan());
        }
        // High-cancellation Cody-Waite angles below 2^26 (full-precision HALF_PI_4).
        // High-cancellation Cody-Waite angles below 2^26 (full-precision HALF_PI_4).
        for &(which, xbits, want_bits) in rt::math_tests::CODY_WAITE64_VECS.iter() {
            let x = f64::from_bits(xbits);
            match which {
                TrigFn::Sin => {
                    assert_eq!(rt::math::sin(x).to_bits(), want_bits);
                }
                TrigFn::Cos => {
                    assert_eq!(rt::math::cos(x).to_bits(), want_bits);
                }
            }
        }
        assert_eq!(
            rt::math::sin((-f64::from_bits(0x418b_951f_1572_eba5))).to_bits(),
            0x3c5f_54f5_227a_4e84
        );
        assert_eq!(
            rt::math::cos((-f64::from_bits(0x416b_951f_1572_eba5))).to_bits(),
            0xbc3f_54f5_227a_4e84
        );
        // Power-of-two boundary band (former 3-ULP cos/sin regressions), primary/pi/4 cutoff,
        // +/-2^-15 cancellation fallback, and runtime signed-zero parity.
        // Power-of-two boundary band (former 3-ULP cos/sin regressions), primary/pi/4 cutoff,
        // +/-2^-15 cancellation fallback, and runtime signed-zero parity.
        for &z in [0.0f64, -0.0].iter() {
            let bz = std::hint::black_box::<f64>(z);
            assert_eq!(rt::math::sin(bz).to_bits(), z.to_bits());
            assert_eq!(rt::math::cos(bz).to_bits(), 1.0f64.to_bits());
        }
        for &(xbits, ref_s, ref_c) in rt::math_tests::TRIG64_ULP_VECS.iter() {
            let x = std::hint::black_box::<f64>(f64::from_bits(xbits));
            let nx = std::hint::black_box::<f64>(f64::from_bits(xbits ^ (1u64 << 63)));
            let s = rt::math::sin(x);
            let c = rt::math::cos(x);
            rt::math_tests::assert_ulp64(s, f64::from_bits(ref_s), 1);
            rt::math_tests::assert_ulp64(c, f64::from_bits(ref_c), 1);
            assert_eq!(rt::math::sin(nx).to_bits(), (s.to_bits() ^ (1u64 << 63)));
            assert_eq!(rt::math::cos(nx).to_bits(), c.to_bits());
            rt::math_tests::check_sin_cos_bits(x);
            rt::math_tests::check_sin_cos_bits(nx);
        }
        rt::math_tests::assert_ulp32(
            rt::math::single::cos(f32::from_bits(0x6f79_be45)),
            f32::from_bits(0xb0dd_eea9),
            1,
        );
        for &(which, xbits, want_bits) in rt::math_tests::TRIG64_EXACT_VECS.iter() {
            let x = std::hint::black_box::<f64>(f64::from_bits(xbits));
            let nx = std::hint::black_box::<f64>(f64::from_bits(xbits ^ (1u64 << 63)));
            match which {
                TrigFn::Sin => {
                    assert_eq!(rt::math::sin(x).to_bits(), want_bits);
                    assert_eq!(rt::math::sin(nx).to_bits(), (want_bits ^ (1u64 << 63)));
                }
                TrigFn::Cos => {
                    assert_eq!(rt::math::cos(x).to_bits(), want_bits);
                    assert_eq!(rt::math::cos(nx).to_bits(), want_bits);
                }
            }
            rt::math_tests::check_sin_cos_bits(x);
            rt::math_tests::check_sin_cos_bits(nx);
        }
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f32_and_f64_is_finite_is_infinite_and_is_nan_classify_every_ieee_754_class() {
    rt::testing::check(|| {
        for &(bits, cls) in rt::math_tests::F32_CLASS_BITS.iter() {
            rt::math_tests::assert_class32(f32::from_bits(bits), cls);
        }
        let z32: f32 = 0.0;
        let one32: f32 = 1.0;
        let neg32: f32 = -1.0;
        let pinf32 = f32::from_bits(rt::f32_::INF);
        for &v in [z32, -0.0, one32, neg32, 3.141_592_7, -1.0e20, 1.0e-20].iter() {
            rt::math_tests::assert_class32(v, FloatClass::Finite);
        }
        rt::math_tests::assert_class32(
            std::hint::black_box::<f32>(one32) / std::hint::black_box::<f32>(z32),
            FloatClass::Infinite,
        );
        rt::math_tests::assert_class32(
            std::hint::black_box::<f32>(neg32) / std::hint::black_box::<f32>(z32),
            FloatClass::Infinite,
        );
        rt::math_tests::assert_class32(
            std::hint::black_box::<f32>(z32) / std::hint::black_box::<f32>(z32),
            FloatClass::Nan,
        );
        rt::math_tests::assert_class32(
            std::hint::black_box::<f32>(pinf32) - std::hint::black_box::<f32>(pinf32),
            FloatClass::Nan,
        );
        rt::math_tests::assert_class32(std::hint::black_box::<f32>(neg32).sqrt(), FloatClass::Nan);
        for &(bits, cls) in rt::math_tests::F64_CLASS_BITS.iter() {
            rt::math_tests::assert_class64(f64::from_bits(bits), cls);
        }
        let z64: f64 = 0.0;
        let one64: f64 = 1.0;
        let neg64: f64 = -1.0;
        let pinf64 = f64::from_bits(rt::f64_::INF);
        for &v in [z64, -0.0, one64, neg64, 1.0e100, -1.0e-100].iter() {
            rt::math_tests::assert_class64(v, FloatClass::Finite);
        }
        rt::math_tests::assert_class64(
            std::hint::black_box::<f64>(one64) / std::hint::black_box::<f64>(z64),
            FloatClass::Infinite,
        );
        rt::math_tests::assert_class64(
            std::hint::black_box::<f64>(neg64) / std::hint::black_box::<f64>(z64),
            FloatClass::Infinite,
        );
        rt::math_tests::assert_class64(
            std::hint::black_box::<f64>(z64) / std::hint::black_box::<f64>(z64),
            FloatClass::Nan,
        );
        rt::math_tests::assert_class64(
            std::hint::black_box::<f64>(pinf64) - std::hint::black_box::<f64>(pinf64),
            FloatClass::Nan,
        );
        rt::math_tests::assert_class64(std::hint::black_box::<f64>(neg64).sqrt(), FloatClass::Nan);
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f64_log2_and_log10_are_exact_on_powers_of_2_and_10_and_handle_ieee_754_specials() {
    rt::testing::check(|| {
        assert_eq!(rt::math::log2(1.0f64).to_bits(), 0);
        assert!(rt::math::log2(1024.0f64) == 10.0);
        for &(x, want) in [
            (2.0f64, 1.0f64),
            (8.0, 3.0),
            (1024.0, 10.0),
            (0.5, -1.0),
            (0.125, -3.0),
        ]
        .iter()
        {
            assert!(rt::math::log2(x) == want);
        }
        for shift in 0u64..52 {
            assert!(rt::math::log2(f64::from_bits(1u64 << shift)) == (shift as i64 - 1074) as f64);
        }
        for be in 1u64..2047 {
            assert!(rt::math::log2(f64::from_bits(be << 52)) == (be as i64 - 1023) as f64);
        }
        let log2_rows: [(f64, f64); 8] = [
            (3.0, 1.584_962_500_721_156),
            (10.0, 3.321_928_094_887_362),
            (1.5, 0.584_962_500_721_156_2),
            (0.75, -0.415_037_499_278_843_8),
            (1.414_213_562_373_095_1, 0.5),
            (0.707_106_781_186_547_6, -0.5),
            (
                f64::from_bits(0x3ff0_0000_0000_0001),
                3.203_426_503_814_917e-16,
            ),
            (
                f64::from_bits(0x3fef_ffff_ffff_ffff),
                -1.601_713_251_907_458_8e-16,
            ),
        ];
        for &(x, want) in log2_rows.iter() {
            rt::math_tests::assert_near64(rt::math::log2(x), want, 1e-15);
        }
        assert!(rt::math::log2(f64::from_bits(0x000f_ffff_ffff_ffff)) == -1022.0);
        assert!(rt::math::log2(f64::from_bits(0x7fef_ffff_ffff_ffff)) == 1024.0);
        rt::math_tests::check_log_specials64(LogOp::Log2);
        assert_eq!(rt::math::log10(1.0f64).to_bits(), 0);
        let mut p10: f64 = 1.0;
        for n in 0u64..23 {
            assert!(rt::math::log10(p10) == n as f64);
            p10 = p10 * 10.0;
        }
        let pow10_rows: [(f64, f64); 9] = [
            (0.1, -1.0),
            (0.01, -2.0),
            (0.001, -3.0),
            (1.0e-10, -10.0),
            (1.0e-100, -100.0),
            (1.0e-308, -308.0),
            (1.0e50, 50.0),
            (1.0e100, 100.0),
            (1.0e308, 308.0),
        ];
        for &(x, want) in pow10_rows.iter() {
            assert!(rt::math::log10(x) == want);
        }
        rt::math_tests::assert_near64(
            20.0 * rt::math::log10(0.5f64),
            -6.020_599_913_279_624,
            1e-14,
        );
        let log10_rows: [(f64, f64); 9] = [
            (2.0, 0.301_029_995_663_981_2),
            (0.5, -0.301_029_995_663_981_2),
            (3.0, 0.477_121_254_719_662_44),
            (5.0, 0.698_970_004_336_018_9),
            (f64::from_bits(1), -323.306_215_343_115_8),
            (
                f64::from_bits(0x000f_ffff_ffff_ffff),
                -307.652_655_568_588_8,
            ),
            (
                f64::from_bits(0x7fef_ffff_ffff_ffff),
                308.254_715_559_916_75,
            ),
            (
                f64::from_bits(0x3ff0_0000_0000_0001),
                9.643_274_665_532_87e-17,
            ),
            (
                f64::from_bits(0x3fef_ffff_ffff_ffff),
                -4.821_637_332_766_436e-17,
            ),
        ];
        for &(x, want) in log10_rows.iter() {
            rt::math_tests::assert_near64(rt::math::log10(x), want, 1e-15);
        }
        rt::math_tests::check_log_specials64(LogOp::Log10);
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f32_log2_and_log10_are_exact_on_powers_of_2_and_10_and_logs_satisfy_ln_identities() {
    rt::testing::check(|| {
        assert_eq!(rt::math::single::log2(1.0f32).to_bits(), 0);
        assert_eq!(rt::math::single::log10(1.0f32).to_bits(), 0);
        assert!(rt::math::single::log2(1024.0f32) == 10.0);
        for &(x, want) in [(2.0f32, 1.0f32), (8.0, 3.0), (1024.0, 10.0)].iter() {
            assert!(rt::math::single::log2(x) == want);
        }
        for shift in 0u32..23 {
            assert!(
                rt::math::single::log2(f32::from_bits(1u32 << shift))
                    == (shift as i32 - 149) as f32
            );
        }
        for be in 1u32..255 {
            assert!(rt::math::single::log2(f32::from_bits(be << 23)) == (be as i32 - 127) as f32);
        }
        let mut p10: f32 = 1.0;
        for n in 0u32..11 {
            assert!(rt::math::single::log10(p10) == n as f32);
            p10 *= 10.0;
        }
        let min_sub = f32::from_bits(1);
        let max_sub = f32::from_bits(0x007f_ffff);
        let max_val = f32::from_bits(0x7f7f_ffff);
        assert!(rt::math::single::log2(min_sub) == -149.0);
        rt::math_tests::assert_near32(rt::math::single::log2(3.0f32), 1.584_962_5, 1e-6);
        rt::math_tests::assert_near32(rt::math::single::log2(max_sub), -126.0, 1e-6);
        rt::math_tests::assert_near32(rt::math::single::log2(max_val), 128.0, 1e-6);
        rt::math_tests::assert_near32(20.0 * rt::math::single::log10(0.5f32), -6.020_6, 1e-5);
        let log10_rows: [(f32, f32); 8] = [
            (0.1, -1.0),
            (0.01, -2.0),
            (0.001, -3.0),
            (1.0e-38, -38.0),
            (1.0e38, 38.0),
            (2.0, 0.301_03),
            (min_sub, -44.853_47),
            (max_val, 38.531_84),
        ];
        for &(x, want) in log10_rows.iter() {
            rt::math_tests::assert_near32(rt::math::single::log10(x), want, 1e-6);
        }
        rt::math_tests::check_log_specials32(LogOp::Log2);
        rt::math_tests::check_log_specials32(LogOp::Log10);
        let ln2 = rt::math::ln(2.0f64);
        let ln10 = rt::math::ln(10.0f64);
        for i in 1u32..80 {
            let x = i as f64 * 0.37;
            rt::math_tests::assert_near64(rt::math::log2(x), rt::math::ln(x) / ln2, 1e-14);
            rt::math_tests::assert_near64(rt::math::log10(x), rt::math::ln(x) / ln10, 1e-14);
            rt::math_tests::assert_near64(rt::math::pow(2.0f64, rt::math::log2(x)), x, 1e-13);
            let xf = x as f32;
            rt::math_tests::assert_near32(
                rt::math::single::log2(xf),
                rt::math::log2(x) as f32,
                1e-6,
            );
            rt::math_tests::assert_near32(
                rt::math::single::log10(xf),
                rt::math::log10(x) as f32,
                1e-6,
            );
        }
        let res = rt::math_tests::exercise_all_heap_free(
            std::hint::black_box::<f32>(16.0),
            std::hint::black_box::<f64>(100.0),
        );
        rt::math_tests::assert_near64(
            res,
            4.0 + 1.204_119_982_655_924_8 + 6.643_856_189_774_724 + 2.0,
            1e-6,
        );
        let ln_res = rt::math_tests::exercise_ln_heap_free(
            std::hint::black_box::<f32>(3.5),
            std::hint::black_box::<f64>(12.25),
        );
        rt::math_tests::assert_near64(ln_res, 3.758_288_905_486_104, 1e-6);
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f64_atan2_keeps_low_part_of_pi_for_negative_x() {
    rt::testing::check(|| {
        // Exact nearest-f64 bits, including >1-ulp regressions for dropped or double-added pi_lo.
        // Exact nearest-f64 bits, including >1-ulp regressions for dropped or double-added pi_lo.
        let oy = f64::from_bits(0x3ff4_7cd5_2f79_32f4);
        let ox = f64::from_bits(0xbfe2_34e1_c0a5_8bf9);
        let vy = f64::from_bits(0x3ff7_9c00_3407_6c23);
        let vx = f64::from_bits(0xbfe5_44de_7e0c_1c0f);
        let sub = f64::from_bits(1);
        let rows: [(f64, f64, u64); 20] = [
            (0.0, -1.0, 0x4009_21fb_5444_2d18),
            (1.0e-300, -1.0e300, 0x4009_21fb_5444_2d18),
            (2.5e-16, -1.0, 0x4009_21fb_5444_2d18),
            (3.0e-16, -1.0, 0x4009_21fb_5444_2d18),
            (
                f64::from_bits(0x3cb8_0000_0000_0000),
                -1.0,
                0x4009_21fb_5444_2d18,
            ),
            (3.5e-16, -1.0, 0x4009_21fb_5444_2d17),
            (0.4375, -1.0, 0x4005_d55d_7bca_a899),
            (1.0, -1.0, 0x4002_d97c_7f33_21d2),
            (sub, -sub, 0x4002_d97c_7f33_21d2),
            (1.1875, -1.0, 0x4002_2a5f_18f3_451f),
            (2.875, -1.0, 0x3ffe_7d10_57d4_d9e9),
            (oy, ox, 0x3fff_d2a3_d7a1_9ad1),
            (vy, vx, 0x3fff_e779_cb3c_5f20),
            (1.0e15, -1.0, 0x3ff9_21fb_5444_2d1d),
            (1.0e16, -1.0, 0x3ff9_21fb_5444_2d19),
            (
                1.0,
                f64::from_bits(0xbca0_0000_0000_0000),
                0x3ff9_21fb_5444_2d19,
            ),
            (1.0e17, -1.0, 0x3ff9_21fb_5444_2d18),
            (1.0e30, -1.0, 0x3ff9_21fb_5444_2d18),
            (1.0e300, -1.0e-300, 0x3ff9_21fb_5444_2d18),
            (f64::MAX, -sub, 0x3ff9_21fb_5444_2d18),
        ];
        for &(y, x, wb) in rows.iter() {
            let bx = std::hint::black_box::<f64>(x);
            let ny = f64::from_bits(y.to_bits() ^ (1u64 << 63));
            assert_eq!(
                rt::math::atan2(std::hint::black_box::<f64>(y), bx).to_bits(),
                wb
            );
            assert_eq!(
                rt::math::atan2(std::hint::black_box::<f64>(ny), bx).to_bits(),
                (wb | (1u64 << 63))
            );
        }
        assert_eq!(
            (*rt::math_tests::CONST_ATAN2_NEG_TINY),
            0x4009_21fb_5444_2d18
        );
        assert_eq!(
            (*rt::math_tests::CONST_ATAN2_NEG_LARGE),
            0x3ff9_21fb_5444_2d19
        );
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f64_and_f32_tan_match_1_ulp_reference_vectors_f64_covers_below_2_25_regression_parity_and_ratio_to_max()
 {
    rt::testing::check(|| {
        assert_eq!(rt::math::tan(0.0f64).to_bits(), 0);
        assert_eq!(rt::math::tan((-0.0f64)).to_bits(), (1u64 << 63));
        let sub64 = f64::from_bits(1);
        assert!(rt::math::tan(sub64) == sub64);
        assert!(rt::math::tan((-sub64)) == -sub64);
        for &(v32, v64) in [(1.25f32, 1.25f64), (1.0e10, 1.0e10)].iter() {
            let got = rt::math_tests::exercise_tan_heap_free(
                std::hint::black_box::<f32>(v32),
                std::hint::black_box::<f64>(v64),
            );
            assert!(got.is_finite());
            assert!(got == rt::math::single::tan(v32) as f64 + rt::math::tan(v64));
        }
        let tan_rows: [(f64, f64); 6] = [
            (1.0, f64::from_bits(0x3ff8_eb24_5cbe_e3a6)),
            (-13.332, f64::from_bits(0xbfee_c258_b9b7_6fed)),
            (91_553.863_907_240_55, 4_423_916_291_747_406.5),
            (std::f64::consts::PI * 0.5, 16_331_239_353_195_370.0),
            (1.0e100, f64::from_bits(0xbfda_5807_d6f7_6f7d)),
            (
                f64::from_bits(0x7506_ac5b_262c_a1ff),
                f64::from_bits(0xc3bd_9ba9_a797_5636),
            ),
        ];
        for &(x, w) in tan_rows.iter() {
            rt::math_tests::assert_ulp64(rt::math::tan(x), w, 1);
        }
        for &x in [
            0.25f64,
            0.78,
            1.5,
            67_108_864.0,
            1.0e8,
            1.0e12,
            1.0e100,
            1.0e308,
            f64::from_bits(0x7fef_ffff_ffff_ffff),
        ]
        .iter()
        {
            let tv = rt::math::tan(x);
            assert!(rt::math::tan((-x)) == -tv);
            rt::math_tests::assert_near64(tv, rt::math::sin(x) / rt::math::cos(x), 1e-14);
        }
        for &bad in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN].iter() {
            assert!(rt::math::tan(bad).is_nan());
        }
        assert_eq!(rt::math::single::tan(0.0f32).to_bits(), 0);
        assert_eq!(rt::math::single::tan((-0.0f32)).to_bits(), rt::f32_::SIGN);
        rt::math_tests::assert_ulp32(
            rt::math::single::tan(1.0f32),
            rt::math::tan(1.0f64) as f32,
            1,
        );
        rt::math_tests::assert_ulp32(
            rt::math::single::tan(1.0e30f32),
            rt::math::tan(1.0e30f32 as f64) as f32,
            1,
        );
        for &bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN].iter() {
            assert!(rt::math::single::tan(bad).is_nan());
        }
        assert_eq!(
            rt::math::tan(std::hint::black_box::<f64>(f64::from_bits(
                0x3e5f_ffff_ffff_ff9c
            )))
            .to_bits(),
            0x3e5f_ffff_ffff_ff9f
        );
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f64_and_f32_hypot_avoid_overflow_and_subnormal_underflow_and_rank_infinity_above_nan() {
    rt::testing::check(|| {
        assert!(rt::math::hypot(3.0f64, 4.0) == 5.0);
        assert!(rt::math::hypot((-5.0f64), -12.0) == 13.0);
        assert_eq!(rt::math::hypot(0.0f64, 0.0).to_bits(), 0);
        assert_eq!(rt::math::hypot((-0.0f64), -0.0).to_bits(), 0);
        assert!(rt::math::hypot((-7.5f64), -0.0) == 7.5);
        assert!(rt::math::hypot((-0.0f64), -7.5) == 7.5);
        assert!(rt::math::hypot(3.0e150f64, 4.0e150) == 5.0e150);
        let max_f64 = f64::from_bits(0x7fef_ffff_ffff_ffff);
        let half_max = max_f64 * 0.5;
        for &(x, want) in [
            (1.0e154f64, 1.414_213_562_373_095_1e154f64),
            (9.5e153, 9.5e153 * 2.0f64.sqrt()),
            (1.0e308, 1.414_213_562_373_095_1e308),
            (half_max, half_max * 2.0f64.sqrt()),
        ]
        .iter()
        {
            let h = rt::math::hypot(x, x);
            assert!(h.is_finite());
            rt::math_tests::assert_near64(h, want, 1e-15);
        }
        let h_tiny = rt::math::hypot(1.0e-308f64, 1.0e-308);
        assert!(h_tiny.is_finite());
        rt::math_tests::assert_ulp64(h_tiny, 1.414_213_562_373_095_2e-308, 1);
        assert!(rt::math::hypot(max_f64, max_f64) == f64::INFINITY);
        let s500 = f64::from_bits((523u64 << 52) | 0x000f_ffff_ffff_ffff);
        let s400 = f64::from_bits((623u64 << 52) | 0x000f_ffff_ffff_ffff);
        assert_eq!(
            (rt::math::hypot(s500, s500) * f64::from_bits(1123u64 << 52)).to_bits(),
            rt::math::hypot(s400, s400).to_bits()
        );
        let hi_mid = f64::from_bits(650u64 << 52);
        assert_eq!(rt::math::hypot(hi_mid, s500).to_bits(), hi_mid.to_bits());
        assert_eq!(
            rt::math::hypot(f64::from_bits(3), f64::from_bits(4)).to_bits(),
            5
        );
        assert!(rt::math::hypot(1.0e100f64, 1.0) == 1.0e100);
        assert!(rt::math::hypot(1.0f64, 1.0e-200) == 1.0);
        // Blood's explicit hypot rule: infinity wins over both quiet and signaling NaN (std/math/atan.blood:144-146, 242-245).
        // Blood's explicit hypot rule: infinity wins over both quiet and signaling NaN (std/math/atan.blood:144-146, 242-245).
        let snan64 = f64::from_bits(0x7ff0_0000_0000_0001);
        for &(a, b) in [
            (f64::INFINITY, f64::NAN),
            (f64::NEG_INFINITY, f64::NAN),
            (f64::NAN, f64::INFINITY),
            (f64::NAN, f64::NEG_INFINITY),
            (snan64, f64::NEG_INFINITY),
            (f64::INFINITY, snan64),
        ]
        .iter()
        {
            assert!(rt::math::hypot(a, b) == f64::INFINITY);
        }
        for &(a, b) in [(1.0f64, f64::NAN), (f64::NAN, 1.0), (f64::NAN, f64::NAN)].iter() {
            assert!(rt::math::hypot(a, b).is_nan());
        }
        assert!(rt::math::single::hypot(3.0f32, 4.0) == 5.0);
        assert_eq!(rt::math::single::hypot((-0.0f32), -0.0).to_bits(), 0);
        let h32_big = rt::math::single::hypot(1.0e38f32, 1.0e38);
        assert!(h32_big.is_finite());
        rt::math_tests::assert_near32(h32_big, 1.414_213_5e38, 1e-6);
        let max_f32 = f32::from_bits(0x7f7f_ffff);
        assert!(rt::math::single::hypot(max_f32, max_f32) == f32::INFINITY);
        assert_eq!(
            rt::math::single::hypot(f32::from_bits(3), f32::from_bits(4)).to_bits(),
            5
        );
        let snan32 = f32::from_bits(0x7f80_0001);
        for &(a, b) in [
            (f32::NEG_INFINITY, f32::NAN),
            (f32::NAN, f32::INFINITY),
            (snan32, f32::NEG_INFINITY),
        ]
        .iter()
        {
            assert!(rt::math::single::hypot(a, b) == f32::INFINITY);
        }
        assert!(rt::math::single::hypot(1.0f32, f32::NAN).is_nan());
        assert!(rt::math::single::hypot(f32::NAN, 1.0).is_nan());
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f64_and_f32_pow_follow_c99_and_ieee_754_special_cases() {
    rt::testing::check(|| {
        let inf = f64::from_bits(rt::f64_::INF);
        let rows64: [(f64, f64, f64); 25] = [
            (-1.0, inf, 1.0),
            (-1.0, -inf, 1.0),
            (-1.0, 4_398_046_511_104.0, 1.0),
            (-1.0, 4_398_046_511_105.0, -1.0),
            (-1.0, 4_503_599_627_370_497.0, -1.0),
            (-1.0, 4_503_599_627_370_498.0, 1.0),
            (-1.0, 1.0e20, 1.0),
            (-2.0, 1.0e20, inf),
            (-2.0, -1.0e20, 0.0),
            (-0.5, 1.0e20, 0.0),
            (-0.5, -1.0e20, inf),
            (-2.0, inf, inf),
            (-2.0, -inf, 0.0),
            (-0.5, inf, 0.0),
            (-0.5, -inf, inf),
            (-inf, 0.5, inf),
            (-inf, -0.5, 0.0),
            (-inf, 3.0, -inf),
            (-inf, 2.0, inf),
            (-inf, inf, inf),
            (-inf, -inf, 0.0),
            (-0.0, -3.0, -inf),
            (-0.0, -2.0, inf),
            (-0.0, -0.5, inf),
            (-0.0, -inf, inf),
        ];
        for &(x, y, want) in rows64.iter() {
            assert!(rt::math::pow(x, y) == want);
        }
        for &(x, y, wb) in [
            (-inf, -3.0f64, (1u64 << 63)),
            (-inf, -2.0, 0),
            (-0.0, 3.0, (1u64 << 63)),
            (-0.0, 2.0, 0),
            (-0.0, 0.5, 0),
            (-0.0, inf, 0),
        ]
        .iter()
        {
            assert_eq!(rt::math::pow(x, y).to_bits(), wb);
        }
        let pinf32 = f32::from_bits(rt::f32_::INF);
        let ninf32 = f32::from_bits(0xff80_0000);
        let qnan32 = f32::from_bits(0x7fc0_0000);
        let rows32: [(f32, f32, f32); 22] = [
            (0.0, 0.0, 1.0),
            (qnan32, 0.0, 1.0),
            (1.0, qnan32, 1.0),
            (-1.0, pinf32, 1.0),
            (-1.0, ninf32, 1.0),
            (3.0, 0.0, 1.0),
            (3.0, 1.0, 3.0),
            (-2.0, 2.0, 4.0),
            (-2.0, 3.0, -8.0),
            (-2.0, -3.0, -0.125),
            (-2.0, -2.0, 0.25),
            (ninf32, 3.0, ninf32),
            (ninf32, 2.0, pinf32),
            (ninf32, pinf32, pinf32),
            (ninf32, ninf32, 0.0),
            (-0.0, -3.0, ninf32),
            (-0.0, -2.0, pinf32),
            (0.0, -0.5, pinf32),
            (0.0, 0.5, 0.0),
            (3.0, 100.0, pinf32),
            (3.0, -100.0, 0.0),
            (2.0, 128.0, pinf32),
        ];
        for &(x, y, want) in rows32.iter() {
            assert!(rt::math::single::pow(x, y) == want);
        }
        for &(x, y) in [
            (std::hint::black_box::<f32>(qnan32), 2.0f32),
            (2.0, std::hint::black_box::<f32>(qnan32)),
            (-2.0, 0.5),
            (-2.0, -0.5),
        ]
        .iter()
        {
            assert!(rt::math::single::pow(x, y).is_nan());
        }
        for &(x, y, wb) in [
            (ninf32, -3.0f32, rt::f32_::SIGN),
            (ninf32, -2.0, 0),
            (-0.0, 3.0, rt::f32_::SIGN),
            (-0.0, 2.0, 0),
            (-0.0, 0.5, 0),
            (2.0, 127.0, 0x7f00_0000),
            (2.0, -149.0, 1),
            (2.0, -150.0, 0),
        ]
        .iter()
        {
            assert_eq!(rt::math::single::pow(x, y).to_bits(), wb);
        }
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f64_pow_matches_exact_vectors_powers_signed_zero_sqrt_and_all_table_bins() {
    rt::testing::check(|| {
        let edge_bits: [(f64, f64, u64); 13] = [
            (2.0, 1024.0, f64::INFINITY.to_bits()),
            (2.0, 52.0, 4503599627370496.0f64.to_bits()),
            (2.0, 1023.0, 0x7fe0_0000_0000_0000),
            (2.0, -1074.0, 1),
            (2.0, -1075.0, 0),
            (-2.0, -1075.0, (1u64 << 63)),
            (f64::from_bits(1), -0.5, 0x6180_0000_0000_0000),
            (f64::from_bits(1), 0.5, 0x1e60_0000_0000_0000),
            (10.0, 2.0, 100.0f64.to_bits()),
            (10.0, 3.0, 1000.0f64.to_bits()),
            (10.0, 22.0, 1.0e22f64.to_bits()),
            (-1.0, 1.0e308, 1.0f64.to_bits()),
            (-1.0, -1.0e308, 1.0f64.to_bits()),
        ];
        for &(x, y, wb) in edge_bits.iter() {
            assert_eq!(
                rt::math::pow(std::hint::black_box::<f64>(x), y).to_bits(),
                wb
            );
        }
        rt::math_tests::assert_ulp64(
            rt::math::pow(std::hint::black_box::<f64>(1.0 + f64::EPSILON), 3.196577e18),
            f64::from_bits(0x7fef_ffb4_e3ce_870f),
            1,
        );
        assert_eq!(
            std::hint::black_box::<f64>(-0.0).sqrt().to_bits(),
            (1u64 << 63)
        );
        for &(xb, yb, wb) in rt::math_tests::POW64_EXACT_VECS.iter() {
            assert_eq!(
                rt::math::pow(
                    std::hint::black_box::<f64>(f64::from_bits(xb)),
                    std::hint::black_box::<f64>(f64::from_bits(yb))
                )
                .to_bits(),
                wb
            );
        }
        for k in -1074i64..1024 {
            assert_eq!(
                rt::math::pow(
                    std::hint::black_box::<f64>(2.0),
                    std::hint::black_box::<f64>(k as f64)
                )
                .to_bits(),
                rt::math_tests::pow2_bits64(k)
            );
        }
        let mut p10: f64 = 1.0;
        for e in 0i64..23 {
            assert_eq!(
                rt::math::pow(
                    std::hint::black_box::<f64>(10.0),
                    std::hint::black_box::<f64>(e as f64)
                )
                .to_bits(),
                p10.to_bits()
            );
            p10 *= 10.0;
        }
        for bi in 0u64..128 {
            let base_bits = 0x3ff0_0000_0000_0000 | (bi << 45);
            for &pt in [
                std::hint::black_box::<f64>(f64::from_bits(base_bits)),
                std::hint::black_box::<f64>(f64::from_bits(base_bits | 0x0000_1000_0000_0000)),
            ]
            .iter()
            {
                rt::math_tests::assert_ulp64(rt::math::pow(pt, 0.5), pt.sqrt(), 1);
                rt::math_tests::assert_ulp64(rt::math::pow(pt, 2.0), pt * pt, 1);
                rt::math_tests::assert_ulp64(rt::math::pow(pt, -1.0), 1.0 / pt, 1);
            }
        }
        for j in 0u64..64 {
            let y = std::hint::black_box::<f64>(j as f64 * 0.015625);
            rt::math_tests::assert_ulp64(
                rt::math::pow(std::hint::black_box::<f64>(2.0), y),
                rt::math::exp2(y),
                1,
            );
        }
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f32_pow_matches_f32_exp2_small_powers_and_sqrt_and_stays_within_1_ulp_of_f64_pow_on_a_finite_grid()
 {
    rt::testing::check(|| {
        for k in -140i32..120 {
            assert!(rt::math::single::pow(2.0f32, k as f32) == rt::math::single::exp2(k as f32));
        }
        for i in 1i32..200 {
            let x = std::hint::black_box::<f32>(i as f32 * 0.37);
            let sq = std::hint::black_box::<f32>(x * x);
            rt::math_tests::assert_ulp32(rt::math::single::pow(x, 2.0), sq, 1);
            rt::math_tests::assert_ulp32(
                rt::math::single::pow(x, 3.0),
                std::hint::black_box::<f32>(sq * x),
                1,
            );
            rt::math_tests::assert_ulp32(rt::math::single::pow(x, -1.0), 1.0 / x, 1);
            rt::math_tests::assert_ulp32(rt::math::single::pow(x, 0.5), x.sqrt(), 1);
        }
        let inf32 = f32::from_bits(rt::f32_::INF);
        for i in -300i32..301 {
            let x = std::hint::black_box::<f32>(rt::math::single::pow(2.0f32, i as f32 * 0.0125));
            for j in -40i32..41 {
                let y = j as f32 * 0.7;
                let want = rt::math::pow(x as f64, y as f64) as f32;
                if !want.is_nan() && want.abs() != inf32 && want != 0.0 {
                    rt::math_tests::assert_ulp32(rt::math::single::pow(x, y), want, 1);
                }
            }
        }
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f64_and_f32_min_and_max_follow_minimumnumber_and_maximumnumber_with_signed_zeros() {
    rt::testing::check(|| {
        let nan64: f64 = f64::NAN;
        let pinf64 = f64::from_bits(rt::f64_::INF);
        let ninf64 = f64::from_bits(0xfff0_0000_0000_0000);
        let mm64: [(f64, f64, f64, f64); 10] = [
            (2.0, 3.0, 2.0, 3.0),
            (-2.5, -3.5, -3.5, -2.5),
            (pinf64, 7.0, 7.0, pinf64),
            (ninf64, 7.0, ninf64, 7.0),
            (ninf64, pinf64, ninf64, pinf64),
            (4.0, 4.0, 4.0, 4.0),
            (std::hint::black_box::<f64>(nan64), 5.0, 5.0, 5.0),
            (5.0, std::hint::black_box::<f64>(nan64), 5.0, 5.0),
            (std::hint::black_box::<f64>(nan64), -5.0, -5.0, -5.0),
            (
                std::hint::black_box::<f64>(9.0),
                std::hint::black_box::<f64>(-9.0),
                -9.0,
                9.0,
            ),
        ];
        for &(a, b, wmin, wmax) in mm64.iter() {
            assert!(rt::f64_min(a, b) == wmin);
            assert!(rt::f64_max(a, b) == wmax);
        }
        assert!(rt::f64_max((-5.0f64), std::hint::black_box::<f64>(nan64)) == -5.0);
        assert!(
            rt::f64_min(
                std::hint::black_box::<f64>(nan64),
                std::hint::black_box::<f64>(nan64)
            )
            .is_nan()
        );
        assert!(
            rt::f64_max(
                std::hint::black_box::<f64>(nan64),
                std::hint::black_box::<f64>(nan64)
            )
            .is_nan()
        );
        for &(a, b, wmin, wmax) in [
            (0.0f64, -0.0f64, (1u64 << 63), 0u64),
            (-0.0, 0.0, (1u64 << 63), 0),
            (-0.0, -0.0, (1u64 << 63), (1u64 << 63)),
            (0.0, 0.0, 0, 0),
        ]
        .iter()
        {
            assert_eq!(rt::f64_min(a, b).to_bits(), wmin);
            assert_eq!(rt::f64_max(a, b).to_bits(), wmax);
        }
        let nan32: f32 = f32::NAN;
        let pinf32 = f32::from_bits(rt::f32_::INF);
        let ninf32 = f32::from_bits(0xff80_0000);
        for &(a, b, wmin, wmax) in [
            (2.0f32, 3.0f32, 2.0f32, 3.0f32),
            (pinf32, -1.0, -1.0, pinf32),
            (ninf32, -1.0, ninf32, -1.0),
            (std::hint::black_box::<f32>(nan32), 1.5, 1.5, 1.5),
            (1.5, std::hint::black_box::<f32>(nan32), 1.5, 1.5),
        ]
        .iter()
        {
            assert!(rt::f32_min(a, b) == wmin);
            assert!(rt::f32_max(a, b) == wmax);
        }
        assert!(
            rt::f32_min(
                std::hint::black_box::<f32>(nan32),
                std::hint::black_box::<f32>(nan32)
            )
            .is_nan()
        );
        assert!(
            rt::f32_max(
                std::hint::black_box::<f32>(nan32),
                std::hint::black_box::<f32>(nan32)
            )
            .is_nan()
        );
        for &(a, b) in [(0.0f32, -0.0f32), (-0.0, 0.0)].iter() {
            assert_eq!(rt::f32_min(a, b).to_bits(), rt::f32_::SIGN);
            assert_eq!(rt::f32_max(a, b).to_bits(), 0);
        }
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn f32_exp_keeps_ieee_754_subnormals_down_to_2_149() {
    rt::testing::check(|| {
        // Sorted by decreasing input (increasing negative f32 bits); verified to 100 decimal digits.
        // Sorted by decreasing input (increasing negative f32 bits); verified to 100 decimal digits.
        let rows: [(u32, u32); 20] = [
            (0xc2ae_ac4e, 0x0080_0066),
            (0xc2ae_ac4f, 0x0080_0026),
            (0xc2ae_ac50, 0x007f_ffe6),
            (0xc2ae_ac51, 0x007f_ffa6),
            (0xc2ae_c0d6, 0x007a_f861),
            (0xc2ae_eb17, 0x0071_3ab5),
            (0xc2ae_eb71, 0x0071_26cf),
            (0xc2af_0ee6, 0x0069_94af),
            (0xc2af_3548, 0x0061_f487),
            (0xc2b2_e798, 0x000f_6dce),
            (0xc2b4_0000, 0x0008_ec28),
            (0xc2be_0000, 0x0000_0f64),
            (0xc2c8_0000, 0x0000_001b),
            (0xc2cd_bf36, 0x0000_0002),
            (0xc2cd_bf37, 0x0000_0001),
            (0xc2ce_8ed0, 0x0000_0001),
            (0xc2cf_f1b4, 0x0000_0001),
            (0xc2cf_f1b5, 0x0000_0000),
            (0xff7f_ffff, 0x0000_0000),
            (0xff80_0000, 0x0000_0000),
        ];
        let mut prev: u32 = rt::f32_::INF;
        for &(xb, wb) in rows.iter() {
            let got =
                rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(xb))).to_bits();
            assert_eq!(got, wb);
            assert!(got <= prev);
            prev = got;
        }
        assert_eq!(
            rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(0x42b1_7217)))
                .to_bits(),
            0x7f7f_ff84
        );
        assert_eq!(
            rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(0x42b1_7218)))
                .to_bits(),
            rt::f32_::INF
        );
        assert!(
            rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(0xffc0_0001)))
                .is_nan()
        );
        Ok(())
    });
}

// std/math_tests.blood
#[test]
#[cfg(test)]
fn math_fast_and_cold_cutoff_boundaries_preserve_special_value_parity() {
    rt::testing::check(|| {
        assert!(rt::math::exp(std::hint::black_box::<f64>(-708.396_418_532_264_1)) > 0.0);
        assert!(rt::math::exp(std::hint::black_box::<f64>(-709.782_712_893_384)) > 0.0);
        for &x in [
            -708.396_418_532_264_1f64,
            708.396_418_532_264_1,
            f64::from_bits(0x4086_2dff_ffff_ffff),
            f64::from_bits(0x4086_2e00_0000_0000),
            709.782_712_893_384,
        ]
        .iter()
        {
            assert!(rt::math::exp(std::hint::black_box::<f64>(x)).is_finite());
        }
        for &x in [f64::from_bits(0x4086_2e42_fefa_39f0), 745.133_219_101_941_2].iter() {
            assert!(rt::math::exp(std::hint::black_box::<f64>(x)) == f64::INFINITY);
        }
        assert_eq!(
            rt::math::exp(std::hint::black_box::<f64>(f64::from_bits(1))).to_bits(),
            1.0f64.to_bits()
        );
        assert!(rt::math::exp2(std::hint::black_box::<f64>(1024.0)) == f64::INFINITY);
        assert_eq!(
            rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(1))).to_bits(),
            1.0f32.to_bits()
        );
        assert_eq!(
            rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(0x807f_ffff)))
                .to_bits(),
            1.0f32.to_bits()
        );
        assert!(rt::math::single::exp(std::hint::black_box::<f32>(86.0)).is_finite());
        assert!(rt::math::single::exp(std::hint::black_box::<f32>(88.72283)).is_finite());
        assert!(rt::math::single::exp(std::hint::black_box::<f32>(88.72285)) == f32::INFINITY);
        assert_eq!(
            rt::math::single::exp(std::hint::black_box::<f32>(-87.336_545)).to_bits(),
            0x007f_ffe6
        );
        assert_eq!(
            rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(0xc2cf_f1b4)))
                .to_bits(),
            1
        );
        assert_eq!(
            rt::math::single::exp(std::hint::black_box::<f32>(f32::from_bits(0xc2cf_f1b5)))
                .to_bits(),
            0
        );
        assert!(rt::math::single::exp(std::hint::black_box::<f32>(f32::NAN)).is_nan());
        for &(x, wb) in [
            (f32::from_bits(1), 1.0f32.to_bits()),
            (127.0, 0x7f00_0000),
            (-149.0, 1),
            (-150.0, 0),
        ]
        .iter()
        {
            assert_eq!(
                rt::math::single::exp2(std::hint::black_box::<f32>(x)).to_bits(),
                wb
            );
        }
        assert!(rt::math::single::exp2(std::hint::black_box::<f32>(128.0)) == f32::INFINITY);
        assert_eq!(
            rt::math::expm1(std::hint::black_box::<f64>(-37.5)).to_bits(),
            (-1.0f64).to_bits()
        );
        assert!(rt::math::expm1(std::hint::black_box::<f64>(709.782_712_893_384)).is_finite());
        assert!(rt::math::expm1(std::hint::black_box::<f64>(710.0)) == f64::INFINITY);
        assert_eq!(
            rt::math::tanh(std::hint::black_box::<f64>(20.0)).to_bits(),
            1.0f64.to_bits()
        );
        assert_eq!(
            rt::math::tanh(std::hint::black_box::<f64>(-20.0)).to_bits(),
            (-1.0f64).to_bits()
        );
        assert!(rt::math::ln(std::hint::black_box::<f64>(f64::from_bits(1))).is_finite());
        assert!(rt::math::ln(std::hint::black_box::<f64>(-0.0)) == f64::NEG_INFINITY);
        assert!(rt::math::ln(std::hint::black_box::<f64>(f64::INFINITY)) == f64::INFINITY);
        assert!(
            rt::math::log2(std::hint::black_box::<f64>(f64::from_bits(
                0x3ff6_a09e_667f_3bcd
            ))) <= 0.500000000000001
        );
        assert!(
            rt::math::log2(std::hint::black_box::<f64>(f64::from_bits(
                0x3ff6_a09e_667f_3bce
            ))) >= 0.499999999999999
        );
        assert_eq!(
            rt::math::log10(std::hint::black_box::<f64>(1000.0)).to_bits(),
            3.0f64.to_bits()
        );
        assert_eq!(
            rt::math::cbrt(std::hint::black_box::<f64>(-8.0)).to_bits(),
            (-2.0f64).to_bits()
        );
        assert_eq!(
            rt::math::cbrt(std::hint::black_box::<f64>(-0.0)).to_bits(),
            (1u64 << 63)
        );
        assert_eq!(
            rt::math::single::sin(std::hint::black_box::<f32>(f32::from_bits(0x8000_0001)))
                .to_bits(),
            0x8000_0001
        );
        assert_eq!(
            rt::math::single::cos(std::hint::black_box::<f32>(f32::from_bits(0x807f_ffff)))
                .to_bits(),
            1.0f32.to_bits()
        );
        assert!(rt::math::single::sin(std::hint::black_box::<f32>(9999.999)).abs() <= 1.0);
        assert!(rt::math::single::sin(std::hint::black_box::<f32>(10_000.0)).abs() <= 1.0);
        assert!(rt::math::single::cos(std::hint::black_box::<f32>(1.0e20)).abs() <= 1.0);
        let (sl, cl) = rt::f64_::sin_cos(std::hint::black_box::<f64>(67_108_864.0));
        assert_eq!(
            sl.to_bits(),
            rt::math::sin(std::hint::black_box::<f64>(67_108_864.0)).to_bits()
        );
        assert_eq!(
            cl.to_bits(),
            rt::math::cos(std::hint::black_box::<f64>(67_108_864.0)).to_bits()
        );
        rt::math_tests::assert_ulp64(
            rt::math::tan(std::hint::black_box::<f64>(f64::from_bits(
                0x3fe9_21fb_5444_2d18,
            ))),
            1.0,
            2,
        );
        assert!(
            rt::math::tan(std::hint::black_box::<f64>(f64::from_bits(
                0x3fe9_21fb_5444_2d19
            ))) > 1.0
        );
        assert_eq!(
            rt::math::tan(std::hint::black_box::<f64>(-0.0)).to_bits(),
            (1u64 << 63)
        );
        assert_eq!(
            rt::math::atan(std::hint::black_box::<f64>(-0.0)).to_bits(),
            (1u64 << 63)
        );
        assert!(rt::math::atan(std::hint::black_box::<f64>(f64::INFINITY)) > 1.57);
        assert_eq!(
            rt::math::asin(std::hint::black_box::<f64>(-1.0)).to_bits(),
            (rt::math::asin(std::hint::black_box::<f64>(1.0)).to_bits() | (1u64 << 63))
        );
        assert_eq!(
            rt::math::acos(std::hint::black_box::<f64>(1.0)).to_bits(),
            0
        );
        assert!(rt::math::acos(std::hint::black_box::<f64>(-1.0)) > 3.14);
        // Boxed runtime companions to the unboxed hypot infinity-over-NaN checks above.
        // Boxed runtime companions to the unboxed hypot infinity-over-NaN checks above.
        assert!(
            rt::math::hypot(
                std::hint::black_box::<f64>(f64::NEG_INFINITY),
                std::hint::black_box::<f64>(f64::NAN)
            ) == f64::INFINITY
        );
        assert!(
            rt::math::hypot(
                std::hint::black_box::<f64>(f64::NAN),
                std::hint::black_box::<f64>(f64::INFINITY)
            ) == f64::INFINITY
        );
        let h_big = f64::from_bits(0x4340_0000_0000_0000);
        assert_eq!(
            rt::math::hypot(
                std::hint::black_box::<f64>(h_big),
                std::hint::black_box::<f64>(1.0)
            )
            .to_bits(),
            h_big.to_bits()
        );
        assert!(
            rt::math::hypot(
                std::hint::black_box::<f64>(f64::from_bits(0x5f30_0000_0000_0001)),
                std::hint::black_box::<f64>(1.0)
            )
            .is_finite()
        );
        assert_eq!(
            rt::math::hypot(
                std::hint::black_box::<f64>(f64::from_bits(1)),
                std::hint::black_box::<f64>(f64::from_bits(1))
            )
            .to_bits(),
            1
        );
        for &(oy, ox) in [
            (0.5f64, 2.0f64),
            (2.0, 0.5),
            (2.0, -0.5),
            (0.5, -2.0),
            (-0.5, -2.0),
            (-2.0, -0.5),
            (-2.0, 0.5),
            (-0.5, 2.0),
        ]
        .iter()
        {
            let a = rt::math::atan2(
                std::hint::black_box::<f64>(oy),
                std::hint::black_box::<f64>(ox),
            );
            assert!(a > -std::f64::consts::PI);
            assert!(a <= std::f64::consts::PI);
            assert_eq!((a.to_bits() >> 63), (oy.to_bits() >> 63));
        }
        assert_eq!(
            rt::math::atan2(
                std::hint::black_box::<f64>(-0.0),
                std::hint::black_box::<f64>(-0.0)
            )
            .to_bits(),
            (-std::f64::consts::PI).to_bits()
        );
        assert_eq!(
            rt::math::atan2(
                std::hint::black_box::<f64>(0.0),
                std::hint::black_box::<f64>(-0.0)
            )
            .to_bits(),
            std::f64::consts::PI.to_bits()
        );
        assert_eq!(
            rt::math::atan2(
                std::hint::black_box::<f64>(-0.0),
                std::hint::black_box::<f64>(0.0)
            )
            .to_bits(),
            (1u64 << 63)
        );
        assert!(
            rt::math::atan2(
                std::hint::black_box::<f64>(1.0),
                std::hint::black_box::<f64>(0.0)
            ) > 1.57
        );
        assert!(
            rt::math::atan2(
                std::hint::black_box::<f64>(-1.0),
                std::hint::black_box::<f64>(0.0)
            ) < -1.57
        );
        for &(x, y, wb) in [
            (2.0f64, 1024.0f64, f64::INFINITY.to_bits()),
            (2.0, -1074.0, 1),
            (-1.0, f64::INFINITY, 1.0f64.to_bits()),
            (-0.0, 3.0, (1u64 << 63)),
            (-0.0, -3.0, f64::NEG_INFINITY.to_bits()),
            (f64::NAN, 0.0, 1.0f64.to_bits()),
            (1.0, f64::NAN, 1.0f64.to_bits()),
            (f64::from_bits(1), 1.0, 1),
        ]
        .iter()
        {
            assert_eq!(
                rt::math::pow(
                    std::hint::black_box::<f64>(x),
                    std::hint::black_box::<f64>(y)
                )
                .to_bits(),
                wb
            );
        }
        Ok(())
    });
}
