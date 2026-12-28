//! Translated from `std.tests.math_special`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/math/special_tests.blood
#[test]
#[cfg(test)]
fn log1p_sinh_cosh_erf_erfc_match_const_eval_and_stay_heap_free() {
    rt::testing::check(|| {
        assert_eq!((*rt::math_tests::C_LOG1P64_NEG0).to_bits(), (1u64 << 63));
        assert_eq!(
            (*rt::math_tests::C_LOG1P64_SMALL).to_bits(),
            rt::math::log1p(std::hint::black_box::<f64>(1.0e-12)).to_bits()
        );
        assert_eq!(
            (*rt::math_tests::C_LOG1P64_NEG_NEAR1).to_bits(),
            rt::math::log1p(std::hint::black_box::<f64>(f64::from_bits(
                0xbfef_ffff_ffff_ffff
            )))
            .to_bits()
        );
        assert_eq!(
            (*rt::math_tests::C_LOG1P64_MAX).to_bits(),
            rt::math::log1p(std::hint::black_box::<f64>(f64::MAX)).to_bits()
        );
        assert_eq!(
            (*rt::math_tests::C_LOG1P32_SMALL).to_bits(),
            rt::math::single::log1p(std::hint::black_box::<f32>(1.0e-7f32)).to_bits()
        );
        assert_eq!((*rt::math_tests::C_SINH64_NEG0).to_bits(), (1u64 << 63));
        assert_eq!(
            (*rt::math_tests::C_SINH64_SMALL).to_bits(),
            rt::math::sinh(std::hint::black_box::<f64>(-1.0e-8)).to_bits()
        );
        assert_eq!(
            (*rt::math_tests::C_SINH64_ONE).to_bits(),
            rt::math::sinh(std::hint::black_box::<f64>(1.0)).to_bits()
        );
        assert_eq!(
            (*rt::math_tests::C_SINH64_MAX_FIN).to_bits(),
            0x7fef_ffff_ffff_fd3b
        );
        assert_eq!(
            (*rt::math_tests::C_SINH64_MAX_FIN).to_bits(),
            rt::math::sinh(std::hint::black_box::<f64>(f64::from_bits(
                0x4086_33ce_8fb9_f87d
            )))
            .to_bits()
        );
        assert_eq!((*rt::math_tests::C_SINH32_MAX_FIN).to_bits(), 0x7f7f_ffec);
        assert_eq!((*rt::math_tests::C_COSH64_ZERO).to_bits(), 1.0f64.to_bits());
        assert_eq!(
            (*rt::math_tests::C_COSH64_ONE).to_bits(),
            rt::math::cosh(std::hint::black_box::<f64>(-1.0)).to_bits()
        );
        assert_eq!(
            (*rt::math_tests::C_COSH64_MAX_FIN).to_bits(),
            0x7fef_ffff_ffff_fd3b
        );
        assert_eq!(
            (*rt::math_tests::C_COSH64_MAX_FIN).to_bits(),
            rt::math::cosh(std::hint::black_box::<f64>(f64::from_bits(
                0x4086_33ce_8fb9_f87d
            )))
            .to_bits()
        );
        assert_eq!((*rt::math_tests::C_COSH32_MAX_FIN).to_bits(), 0x7f7f_ffec);
        assert_eq!((*rt::math_tests::C_ERF64_NEG0).to_bits(), (1u64 << 63));
        assert_eq!((*rt::math_tests::C_ERF64_SUB).to_bits(), 6);
        assert_eq!(
            (*rt::math_tests::C_ERF64_ONE).to_bits(),
            rt::math::erf(std::hint::black_box::<f64>(1.0)).to_bits()
        );
        assert_eq!(
            (*rt::math_tests::C_ERF32_ONE).to_bits(),
            rt::math::single::erf(std::hint::black_box::<f32>(1.0f32)).to_bits()
        );
        assert_eq!((*rt::math_tests::C_ERFC64_NEG0).to_bits(), 1.0f64.to_bits());
        assert_eq!(
            (*rt::math_tests::C_ERFC64_MID).to_bits(),
            rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                0x3fea_a149_3c23_0bd3
            )))
            .to_bits()
        );
        assert_eq!((*rt::math_tests::C_ERFC64_TAIL).to_bits(), 1);
        assert_eq!(
            (*rt::math_tests::C_ERFC64_TAIL).to_bits(),
            rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                0x403b_3814_6134_f675
            )))
            .to_bits()
        );
        assert_eq!((*rt::math_tests::C_ERFC32_TAIL).to_bits(), 1);
        for &(a, b) in [
            (0.25f32, 0.25f64),
            (0.5, 0.5),
            (1.0, 1.0),
            (2.5, 2.5),
            (25.0, 25.0),
        ]
        .iter()
        {
            assert!(
                rt::math_tests::exercise_heap_free(
                    std::hint::black_box::<f32>(a),
                    std::hint::black_box::<f64>(b)
                )
                .is_finite()
            );
        }
        Ok(())
    });
}

// std/math/special_tests.blood
#[test]
#[cfg(test)]
fn f64_and_f32_log1p_preserve_specials_avoid_cancellation_and_match_mpfr() {
    rt::testing::check(|| {
        for &bad in [
            f64::NAN,
            -f64::NAN,
            f64::from_bits(0x7ff8_1234_5678_9abc),
            f64::from_bits(0xbff0_0000_0000_0001),
            -2.0,
            f64::NEG_INFINITY,
        ]
        .iter()
        {
            let x: f64 = std::hint::black_box::<f64>(bad);
            assert!(rt::math::log1p(x).is_nan() && rt::math::log1p(x).is_nan());
        }
        for &bad32 in [
            f32::NAN,
            -f32::NAN,
            f32::from_bits(0xbf80_0001),
            -2.0f32,
            f32::NEG_INFINITY,
        ]
        .iter()
        {
            let x: f32 = std::hint::black_box::<f32>(bad32);
            assert!(rt::math::single::log1p(x).is_nan() && rt::math::single::log1p(x).is_nan());
        }
        assert!(rt::math::log1p(std::hint::black_box::<f64>(-1.0)) == f64::NEG_INFINITY);
        assert!(rt::math::log1p(std::hint::black_box::<f64>(f64::INFINITY)) == f64::INFINITY);
        assert_eq!(
            rt::math::log1p(std::hint::black_box::<f64>(0.0)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::log1p(std::hint::black_box::<f64>(-0.0)).to_bits(),
            (1u64 << 63)
        );
        assert!(rt::math::single::log1p(std::hint::black_box::<f32>(-1.0f32)) == f32::NEG_INFINITY);
        assert!(
            rt::math::single::log1p(std::hint::black_box::<f32>(f32::INFINITY)) == f32::INFINITY
        );
        assert_eq!(
            rt::math::single::log1p(std::hint::black_box::<f32>(0.0f32)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::single::log1p(std::hint::black_box::<f32>(-0.0f32)).to_bits(),
            rt::f32_::SIGN
        );
        // Subnormals and tiny values return x identically.
        // Subnormals and tiny values return x identically.
        for &bits in [
            1u64,
            0x000f_ffff_ffff_ffffu64,
            0x0010_0000_0000_0000u64,
            0x3c8f_ffff_ffff_ffffu64,
        ]
        .iter()
        {
            let p: f64 = std::hint::black_box::<f64>(f64::from_bits(bits));
            let n: f64 = std::hint::black_box::<f64>(f64::from_bits(bits | (1u64 << 63)));
            assert_eq!(rt::math::log1p(p).to_bits(), bits);
            assert_eq!(rt::math::log1p(n).to_bits(), (bits | (1u64 << 63)));
        }
        for &bits32 in [1u32, 0x007f_ffffu32, 0x0080_0000u32, 0x337f_ffffu32].iter() {
            let p: f32 = std::hint::black_box::<f32>(f32::from_bits(bits32));
            let n: f32 = std::hint::black_box::<f32>(f32::from_bits(bits32 | rt::f32_::SIGN));
            assert_eq!(rt::math::single::log1p(p).to_bits(), bits32);
            assert_eq!(
                rt::math::single::log1p(n).to_bits(),
                (bits32 | rt::f32_::SIGN)
            );
        }
        let vecs64: [(u64, u64); 30] = [
            (0x3c9c_d2b2_97d8_89bc, 0x3c9c_d2b2_97d8_89bc),
            (0xbc9c_d2b2_97d8_89bc, 0xbc9c_d2b2_97d8_89bc),
            (0x3d71_9799_812d_ea11, 0x3d71_9799_812d_e065),
            (0xbd71_9799_812d_ea11, 0xbd71_9799_812d_f3bd),
            (0x3e45_798e_e230_8c3a, 0x3e45_798e_e063_6111),
            (0xbe45_798e_e230_8c3a, 0xbe45_798e_e3fd_b764),
            (0x3f1a_36e2_eb1c_432d, 0x3f1a_368d_0658_0001),
            (0xbf1a_36e2_eb1c_432d, 0xbf1a_3738_d2cf_1fef),
            (0x3f84_7ae1_47ae_147b, 0x3f84_60d6_ccca_3677),
            (0xbf84_7ae1_47ae_147b, 0xbf84_9545_3e6f_d4b7),
            (0x3fd0_0000_0000_0000, 0x3fcc_8ff7_c79a_9a22),
            (0xbfd0_0000_0000_0000, 0xbfd2_6962_1134_db92),
            (0xbfd2_bec3_3301_8866, 0xbfd6_2e42_fefa_39ee),
            (0xbfd2_bec3_3301_8867, 0xbfd6_2e42_fefa_39ef),
            (0x3fda_8279_99fc_ef32, 0x3fd6_2e42_fefa_39ef),
            (0x3fda_8279_99fc_ef33, 0x3fd6_2e42_fefa_39f0),
            (0x3fe0_0000_0000_0000, 0x3fd9_f323_ecbf_984c),
            (0xbfe0_0000_0000_0000, 0xbfe6_2e42_fefa_39ef),
            (0x3ff0_0000_0000_0000, 0x3fe6_2e42_fefa_39ef),
            (0x4000_0000_0000_0000, 0x3ff1_93ea_7aad_030b),
            (0x4024_0000_0000_0000, 0x4003_2ee3_b77f_374c),
            (0x4059_0000_0000_0000, 0x4012_75e2_271b_ba31),
            (0x4341_c379_37e0_8000, 0x4042_6bb1_bbb5_5516),
            (0x54b2_49ad_2594_c37d, 0x406c_c845_b54b_54f2),
            (0x7fef_ffff_ffff_ffff, 0x4086_2e42_fefa_39ef),
            (0xbfef_0000_0000_0000, 0xc00b_b9d3_beb8_c86b),
            (0xbfef_0000_0000_0001, 0xc00b_b9d3_beb8_c873),
            (0xbfef_ffff_ffff_ffff, 0xc042_5e4f_7b27_37fa),
            (0xbfef_0000_0000_0002, 0xc00b_b9d3_beb8_c87b),
            (0x3ffb_7e15_1628_aed2, 0x3ff0_0000_0000_0000),
        ];
        for &row in vecs64.iter() {
            let x: f64 = std::hint::black_box::<f64>(f64::from_bits(row.0));
            let got: f64 = rt::math::log1p(x);
            assert_eq!(got.to_bits(), rt::math::log1p(x).to_bits());
            assert!(rt::math_tests::ulp64(got, f64::from_bits(row.1)) <= 1);
        }
        // The double-rounding rows match `(float)round_f64(exact)`, 1 f32 ulp from 24-bit
        // round-to-nearest-even MPFR.
        // The double-rounding rows match `(float)round_f64(exact)`, 1 f32 ulp from 24-bit
        // round-to-nearest-even MPFR.
        let vecs32: [(u32, u32); 21] = [
            (0x33d6_bf95, 0x33d6_bf94),
            (0xb3d6_bf95, 0xb3d6_bf96),
            (0x38d1_b717, 0x38d1_b468),
            (0xb8d1_b717, 0xb8d1_b9c6),
            (0x3f00_0000, 0x3ecf_991f),
            (0xbf00_0000, 0xbf31_7218),
            (0x3f80_0000, 0x3f31_7218),
            (0x4000_0000, 0x3f8c_9f54),
            (0x4120_0000, 0x4019_771e),
            (0x42b2_0000, 0x408f_fe71),
            (0xbf7f_ffff, 0xc185_1592),
            (0x7f7f_ffff, 0x42b1_7218),
            (0x3540_0003, 0x353f_fffe),
            (0x3710_001b, 0x370f_fff2),
            (0x3efd_81ad, 0x3ecd_eee2),
            (0x4107_8feb, 0x400f_e5e8),
            (0x65d8_90d3, 0x4254_d1f8),
            (0x6f31_a8ec, 0x4284_5a88),
            (0xb53f_fffd, 0xb540_0002),
            (0xb70f_ffe5, 0xb710_000e),
            (0xbb0e_c8c4, 0xbb0e_f0a4),
        ];
        for &row in vecs32.iter() {
            let x: f32 = std::hint::black_box::<f32>(f32::from_bits(row.0));
            assert_eq!(rt::math::single::log1p(x).to_bits(), row.1);
        }
        for &base in [
            0xbc90_0000_0000_0000u64,
            0x3c90_0000_0000_0000u64,
            0xbfd2_bec3_3301_8866u64,
            0x3fda_8279_99fc_ef32u64,
        ]
        .iter()
        {
            let mut cur: u64 = if (base >> 63u64) != 0 {
                base + 64
            } else {
                base - 64
            };
            let mut prev: f64 = f64::NEG_INFINITY;
            for _ in 0i32..129 {
                let v: f64 = rt::math::log1p(std::hint::black_box::<f64>(f64::from_bits(cur)));
                assert!(v >= prev);
                prev = v;
                cur = rt::math_tests::step_up64(cur);
            }
        }
        Ok(())
    });
}

// std/math/special_tests.blood
#[test]
#[cfg(test)]
fn f64_and_f32_sinh_and_cosh_preserve_specials_symmetry_overflow_range_and_match_mpfr() {
    rt::testing::check(|| {
        assert!(rt::math::sinh(std::hint::black_box::<f64>(f64::NAN)).is_nan());
        assert!(rt::math::cosh(std::hint::black_box::<f64>(f64::NAN)).is_nan());
        assert!(rt::math::single::sinh(std::hint::black_box::<f32>(f32::NAN)).is_nan());
        assert!(rt::math::single::cosh(std::hint::black_box::<f32>(f32::NAN)).is_nan());
        assert!(
            rt::math::sinh(std::hint::black_box::<f64>(f64::from_bits(
                0xfff8_0000_0000_0000
            )))
            .is_nan()
        );
        assert!(
            rt::math::cosh(std::hint::black_box::<f64>(f64::from_bits(
                0xfff8_0000_0000_0000
            )))
            .is_nan()
        );
        assert!(
            rt::math::sinh(std::hint::black_box::<f64>(f64::from_bits(
                0x7ff8_0000_0000_1234
            )))
            .is_nan()
        );
        assert!(
            rt::math::cosh(std::hint::black_box::<f64>(f64::from_bits(
                0x7ff8_0000_0000_1234
            )))
            .is_nan()
        );
        assert!(
            rt::math::single::sinh(std::hint::black_box::<f32>(f32::from_bits(0xfff8_0000)))
                .is_nan()
        );
        assert!(
            rt::math::single::cosh(std::hint::black_box::<f32>(f32::from_bits(0xfff8_0000)))
                .is_nan()
        );
        assert!(
            rt::math::single::sinh(std::hint::black_box::<f32>(f32::from_bits(0x7ff8_1234)))
                .is_nan()
        );
        assert!(
            rt::math::single::cosh(std::hint::black_box::<f32>(f32::from_bits(0x7ff8_1234)))
                .is_nan()
        );
        assert_eq!(
            rt::math::sinh(std::hint::black_box::<f64>(0.0)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::sinh(std::hint::black_box::<f64>(-0.0)).to_bits(),
            (1u64 << 63)
        );
        assert_eq!(
            rt::math::cosh(std::hint::black_box::<f64>(0.0)).to_bits(),
            1.0f64.to_bits()
        );
        assert_eq!(
            rt::math::cosh(std::hint::black_box::<f64>(-0.0)).to_bits(),
            1.0f64.to_bits()
        );
        assert!(rt::math::sinh(std::hint::black_box::<f64>(f64::INFINITY)) == f64::INFINITY);
        assert!(
            rt::math::sinh(std::hint::black_box::<f64>(f64::NEG_INFINITY)) == f64::NEG_INFINITY
        );
        assert!(rt::math::cosh(std::hint::black_box::<f64>(f64::INFINITY)) == f64::INFINITY);
        assert!(rt::math::cosh(std::hint::black_box::<f64>(f64::NEG_INFINITY)) == f64::INFINITY);
        assert_eq!(
            rt::math::single::sinh(std::hint::black_box::<f32>(0.0f32)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::single::sinh(std::hint::black_box::<f32>(-0.0f32)).to_bits(),
            rt::f32_::SIGN
        );
        assert_eq!(
            rt::math::single::cosh(std::hint::black_box::<f32>(0.0f32)).to_bits(),
            1.0f32.to_bits()
        );
        assert_eq!(
            rt::math::single::cosh(std::hint::black_box::<f32>(-0.0f32)).to_bits(),
            1.0f32.to_bits()
        );
        assert!(
            rt::math::single::sinh(std::hint::black_box::<f32>(f32::INFINITY)) == f32::INFINITY
        );
        assert!(
            rt::math::single::sinh(std::hint::black_box::<f32>(f32::NEG_INFINITY))
                == f32::NEG_INFINITY
        );
        assert!(
            rt::math::single::cosh(std::hint::black_box::<f32>(f32::INFINITY)) == f32::INFINITY
        );
        assert!(
            rt::math::single::cosh(std::hint::black_box::<f32>(f32::NEG_INFINITY)) == f32::INFINITY
        );
        // Subnormals preserved for sinh, 1.0 for cosh.
        // Subnormals preserved for sinh, 1.0 for cosh.
        for &bits in [
            1u64,
            0x000f_ffff_ffff_ffffu64,
            0x0010_0000_0000_0000u64,
            0x3e2f_ffff_ffff_ffffu64,
            0x3e3f_ffff_ffff_ffffu64,
        ]
        .iter()
        {
            let p: f64 = std::hint::black_box::<f64>(f64::from_bits(bits));
            let n: f64 = std::hint::black_box::<f64>(f64::from_bits(bits | (1u64 << 63)));
            assert_eq!(rt::math::sinh(p).to_bits(), bits);
            assert_eq!(rt::math::sinh(n).to_bits(), (bits | (1u64 << 63)));
            assert_eq!(rt::math::cosh(p).to_bits(), 1.0f64.to_bits());
            assert_eq!(rt::math::cosh(n).to_bits(), 1.0f64.to_bits());
        }
        for &bits32 in [
            1u32,
            0x007f_ffffu32,
            0x0080_0000u32,
            0x397f_ffffu32,
            0x38ff_ffffu32,
        ]
        .iter()
        {
            let p: f32 = std::hint::black_box::<f32>(f32::from_bits(bits32));
            let n: f32 = std::hint::black_box::<f32>(f32::from_bits(bits32 | rt::f32_::SIGN));
            assert_eq!(rt::math::single::sinh(p).to_bits(), bits32);
            assert_eq!(
                rt::math::single::sinh(n).to_bits(),
                (bits32 | rt::f32_::SIGN)
            );
            assert_eq!(rt::math::single::cosh(p).to_bits(), 1.0f32.to_bits());
            assert_eq!(rt::math::single::cosh(n).to_bits(), 1.0f32.to_bits());
        }
        let sinh64_vecs: [(u64, u64); 19] = [
            (0x3ddb_7cdf_d9d7_bdbb, 0x3ddb_7cdf_d9d7_bdbb),
            (0x3e45_798e_e230_8c3a, 0x3e45_798e_e230_8c3a),
            (0x3f1a_36e2_eb1c_432d, 0x3f1a_36e2_ebd7_e992),
            (0x3f84_7ae1_47ae_147b, 0x3f84_7af7_a654_e9ef),
            (0x3fb9_9999_9999_999a, 0x3fb9_a487_337b_59b3),
            (0x3fe0_0000_0000_0000, 0x3fe0_acd0_0fe6_3b97),
            (0x3ff0_0000_0000_0000, 0x3ff2_cd9f_c44e_b982),
            (0x4000_0000_0000_0000, 0x400d_03cf_63b6_e19f),
            (0x4024_0000_0000_0000, 0x40c5_829d_ced6_9992),
            (0x4035_e666_6666_6666, 0x41d8_2afc_ca72_7c17),
            (0x4036_0000_0000_0000, 0x41da_b5ad_b9c4_3600),
            (0x4036_1999_9999_999a, 0x41dd_84cd_b5ac_2c90),
            (0x4059_0000_0000_0000, 0x48e3_494a_9b17_1bf5),
            (0x407f_4000_0000_0000, 0x6cf4_5ba2_a9f7_e439),
            (0x4086_2800_0000_0000, 0x7fcd_422d_2be5_dc9b),
            (0x4086_2e42_fefa_39ef, 0x7fdf_ffff_ffff_ff2a),
            (0x4086_3000_0000_0000, 0x7fe3_e21a_4645_07f9),
            (0x4086_33ce_8fb9_f87c, 0x7fef_ffff_ffff_f93b),
            (0x4086_33ce_8fb9_f87d, 0x7fef_ffff_ffff_fd3b),
        ];
        for &row in sinh64_vecs.iter() {
            let x: f64 = std::hint::black_box::<f64>(f64::from_bits(row.0));
            let g: f64 = rt::math::sinh(x);
            assert_eq!(g.to_bits(), rt::math::sinh(x).to_bits());
            assert!(rt::math_tests::ulp64(g, f64::from_bits(row.1)) <= 1);
            assert_eq!(rt::math::sinh((-x)).to_bits(), (g.to_bits() ^ (1u64 << 63)));
        }
        let cosh64_vecs: [(u64, u64); 19] = [
            (0x3ddb_7cdf_d9d7_bdbb, 0x3ff0_0000_0000_0000),
            (0x3e45_798e_e230_8c3a, 0x3ff0_0000_0000_0000),
            (0x3f1a_36e2_eb1c_432d, 0x3ff0_0000_0157_98ee),
            (0x3f84_7ae1_47ae_147b, 0x3ff0_0034_6de2_7853),
            (0x3fb9_9999_9999_999a, 0x3ff0_147f_4022_4b38),
            (0x3fe0_0000_0000_0000, 0x3ff2_0ac1_862a_e8d0),
            (0x3ff0_0000_0000_0000, 0x3ff8_b075_51d9_f550),
            (0x4000_0000_0000_0000, 0x400e_18fa_0df2_d9bc),
            (0x4024_0000_0000_0000, 0x40c5_829d_d053_712d),
            (0x4035_e666_6666_6666, 0x41d8_2afc_ca72_7c17),
            (0x4036_0000_0000_0000, 0x41da_b5ad_b9c4_3600),
            (0x4036_1999_9999_999a, 0x41dd_84cd_b5ac_2c90),
            (0x4059_0000_0000_0000, 0x48e3_494a_9b17_1bf5),
            (0x407f_4000_0000_0000, 0x6cf4_5ba2_a9f7_e439),
            (0x4086_2800_0000_0000, 0x7fcd_422d_2be5_dc9b),
            (0x4086_2e42_fefa_39ef, 0x7fdf_ffff_ffff_ff2a),
            (0x4086_3000_0000_0000, 0x7fe3_e21a_4645_07f9),
            (0x4086_33ce_8fb9_f87c, 0x7fef_ffff_ffff_f93b),
            (0x4086_33ce_8fb9_f87d, 0x7fef_ffff_ffff_fd3b),
        ];
        for &row in cosh64_vecs.iter() {
            let x: f64 = std::hint::black_box::<f64>(f64::from_bits(row.0));
            let g: f64 = rt::math::cosh(x);
            assert_eq!(g.to_bits(), rt::math::cosh(x).to_bits());
            assert!(rt::math_tests::ulp64(g, f64::from_bits(row.1)) <= 1);
            assert_eq!(rt::math::cosh((-x)).to_bits(), g.to_bits());
        }
        // Exact overflow boundaries (and identity cosh^2 - sinh^2 == 1).
        // Exact overflow boundaries (and identity cosh^2 - sinh^2 == 1).
        let ovf64: f64 = std::hint::black_box::<f64>(f64::from_bits(0x4086_33ce_8fb9_f87e));
        assert!(
            rt::math::sinh(ovf64) == f64::INFINITY && rt::math::sinh((-ovf64)) == f64::NEG_INFINITY
        );
        assert!(
            rt::math::cosh(ovf64) == f64::INFINITY && rt::math::cosh((-ovf64)) == f64::INFINITY
        );
        assert!(rt::math::sinh(std::hint::black_box::<f64>(710.0)).is_finite());
        assert!(rt::math::cosh(std::hint::black_box::<f64>(710.0)).is_finite());
        let ovf32: f32 = std::hint::black_box::<f32>(f32::from_bits(0x42b2_d4fd));
        assert!(
            rt::math::single::sinh(ovf32) == f32::INFINITY
                && rt::math::single::sinh((-ovf32)) == f32::NEG_INFINITY
        );
        assert!(
            rt::math::single::cosh(ovf32) == f32::INFINITY
                && rt::math::single::cosh((-ovf32)) == f32::INFINITY
        );
        let max_fin32: f32 = std::hint::black_box::<f32>(f32::from_bits(0x42b2_d4fc));
        assert_eq!(rt::math::single::sinh(max_fin32).to_bits(), 0x7f7f_ffec);
        assert_eq!(rt::math::single::cosh(max_fin32).to_bits(), 0x7f7f_ffec);
        let id_xs: [f64; 5] = [0.0, 0.25, 1.0, 3.0, 5.0];
        for &x in id_xs.iter() {
            let s: f64 = rt::math::sinh(std::hint::black_box::<f64>(x));
            let c: f64 = rt::math::cosh(std::hint::black_box::<f64>(x));
            assert!(((c - s) * (c + s) - 1.0).abs() <= 4.0 * f64::EPSILON * c * c);
        }
        // The last two rows match `(float)round_f64(exact)`, 1 f32 ulp from 24-bit MPFR.
        // The last two rows match `(float)round_f64(exact)`, 1 f32 ulp from 24-bit MPFR.
        let sinh32_vecs: [(u32, u32); 13] = [
            (0x33d6_bf95, 0x33d6_bf95),
            (0xb3d6_bf95, 0xb3d6_bf95),
            (0x38d1_b717, 0x38d1_b717),
            (0xb8d1_b717, 0xb8d1_b717),
            (0x3f00_0000, 0x3f05_6680),
            (0xbf00_0000, 0xbf05_6680),
            (0x3f80_0000, 0x3f96_6cfe),
            (0xbf80_0000, 0xbf96_6cfe),
            (0x4000_0000, 0x4068_1e7b),
            (0x4120_0000, 0x462c_14ee),
            (0x42b2_0000, 0x7f28_e166),
            (0x3a12_85ff, 0x3a12_8600),
            (0xba12_85ff, 0xba12_8600),
        ];
        for &row in sinh32_vecs.iter() {
            assert_eq!(
                rt::math::single::sinh(std::hint::black_box::<f32>(f32::from_bits(row.0)))
                    .to_bits(),
                row.1
            );
        }
        let cosh32_vecs: [(u32, u32); 11] = [
            (0x33d6_bf95, 0x3f80_0000),
            (0xb3d6_bf95, 0x3f80_0000),
            (0x38d1_b717, 0x3f80_0000),
            (0xb8d1_b717, 0x3f80_0000),
            (0x3f00_0000, 0x3f90_560c),
            (0xbf00_0000, 0x3f90_560c),
            (0x3f80_0000, 0x3fc5_83ab),
            (0xbf80_0000, 0x3fc5_83ab),
            (0x4000_0000, 0x4070_c7d0),
            (0x4120_0000, 0x462c_14ef),
            (0x42b2_0000, 0x7f28_e166),
        ];
        for &row in cosh32_vecs.iter() {
            assert_eq!(
                rt::math::single::cosh(std::hint::black_box::<f32>(f32::from_bits(row.0)))
                    .to_bits(),
                row.1
            );
        }
        for &base in [
            0x3e30_0000_0000_0000u64,
            0x3e40_0000_0000_0000u64,
            0x4036_0000_0000_0000u64,
            0x4086_33ce_8fb9_f87du64,
        ]
        .iter()
        {
            let mut cur: u64 = base - 64;
            let mut prev_s: f64 = 0.0;
            let mut prev_c: f64 = 1.0;
            for _ in 0i32..129 {
                let x: f64 = std::hint::black_box::<f64>(f64::from_bits(cur));
                let s: f64 = rt::math::sinh(x);
                let c: f64 = rt::math::cosh(x);
                assert!(s >= prev_s && c >= prev_c);
                prev_s = s;
                prev_c = c;
                cur = cur + 1;
            }
        }
        Ok(())
    });
}

// std/math/special_tests.blood
#[test]
#[cfg(test)]
fn f64_and_f32_erf_and_erfc_preserve_specials_symmetry_deep_tail_and_match_mpfr() {
    rt::testing::check(|| {
        assert!(rt::math::erf(std::hint::black_box::<f64>(f64::NAN)).is_nan());
        assert!(rt::math::erfc(std::hint::black_box::<f64>(f64::NAN)).is_nan());
        assert!(rt::math::single::erf(std::hint::black_box::<f32>(f32::NAN)).is_nan());
        assert!(rt::math::single::erfc(std::hint::black_box::<f32>(f32::NAN)).is_nan());
        assert!(
            rt::math::erf(std::hint::black_box::<f64>(f64::from_bits(
                0xfff8_0000_0000_0000
            )))
            .is_nan()
        );
        assert!(
            rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                0xfff8_0000_0000_0000
            )))
            .is_nan()
        );
        assert!(
            rt::math::erf(std::hint::black_box::<f64>(f64::from_bits(
                0x7ff8_0000_0000_1234
            )))
            .is_nan()
        );
        assert!(
            rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                0x7ff8_0000_0000_1234
            )))
            .is_nan()
        );
        assert!(
            rt::math::single::erf(std::hint::black_box::<f32>(f32::from_bits(0xfff8_0000)))
                .is_nan()
        );
        assert!(
            rt::math::single::erfc(std::hint::black_box::<f32>(f32::from_bits(0xfff8_0000)))
                .is_nan()
        );
        assert!(
            rt::math::single::erf(std::hint::black_box::<f32>(f32::from_bits(0x7ff8_1234)))
                .is_nan()
        );
        assert!(
            rt::math::single::erfc(std::hint::black_box::<f32>(f32::from_bits(0x7ff8_1234)))
                .is_nan()
        );
        assert_eq!(rt::math::erf(std::hint::black_box::<f64>(0.0)).to_bits(), 0);
        assert_eq!(
            rt::math::erf(std::hint::black_box::<f64>(-0.0)).to_bits(),
            (1u64 << 63)
        );
        assert_eq!(
            rt::math::erf(std::hint::black_box::<f64>(f64::INFINITY)).to_bits(),
            1.0f64.to_bits()
        );
        assert_eq!(
            rt::math::erf(std::hint::black_box::<f64>(f64::NEG_INFINITY)).to_bits(),
            (-1.0f64).to_bits()
        );
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(0.0)).to_bits(),
            1.0f64.to_bits()
        );
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(-0.0)).to_bits(),
            1.0f64.to_bits()
        );
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(f64::INFINITY)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(f64::NEG_INFINITY)).to_bits(),
            2.0f64.to_bits()
        );
        assert_eq!(
            rt::math::single::erf(std::hint::black_box::<f32>(0.0f32)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::single::erf(std::hint::black_box::<f32>(-0.0f32)).to_bits(),
            rt::f32_::SIGN
        );
        assert_eq!(
            rt::math::single::erf(std::hint::black_box::<f32>(f32::INFINITY)).to_bits(),
            1.0f32.to_bits()
        );
        assert_eq!(
            rt::math::single::erf(std::hint::black_box::<f32>(f32::NEG_INFINITY)).to_bits(),
            (-1.0f32).to_bits()
        );
        assert_eq!(
            rt::math::single::erfc(std::hint::black_box::<f32>(0.0f32)).to_bits(),
            1.0f32.to_bits()
        );
        assert_eq!(
            rt::math::single::erfc(std::hint::black_box::<f32>(-0.0f32)).to_bits(),
            1.0f32.to_bits()
        );
        assert_eq!(
            rt::math::single::erfc(std::hint::black_box::<f32>(f32::INFINITY)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::single::erfc(std::hint::black_box::<f32>(f32::NEG_INFINITY)).to_bits(),
            2.0f32.to_bits()
        );
        let erf64_vecs: [(u64, u64); 21] = [
            (0x0000_0000_0000_0001, 0x0000_0000_0000_0001),
            (0x0000_0000_0000_0005, 0x0000_0000_0000_0006),
            (0x2b2b_ff2e_e48e_0530, 0x2b2f_974c_d8b0_0f7e),
            (0x3d71_9799_812d_ea11, 0x3d73_d9c4_9b6a_903e),
            (0x3e45_798e_e230_8c3a, 0x3e48_3b54_7fb7_9514),
            (0x3f1a_36e2_eb1c_432d, 0x3f1d_946c_a440_1e6e),
            (0x3fb9_9999_9999_999a, 0x3fbc_ca5e_a24f_b334),
            (0x3fd0_0000_0000_0000, 0x3fd1_af54_e232_d609),
            (0x3fde_6687_f455_a7d2, 0x3fdf_e393_f654_a787),
            (0x3fe0_0000_0000_0000, 0x3fe0_a7ef_5c18_edd2),
            (0x3fe8_0000_0000_0000, 0x3fe6_c1c9_759d_0e5f),
            (0x3feb_0000_0000_0000, 0x3fe8_8d1c_d474_a2e0),
            (0x3ff0_0000_0000_0000, 0x3fea_f767_a741_088b),
            (0x3ff4_0000_0000_0000, 0x3fed_8865_d98a_be01),
            (0x3ff8_0000_0000_0000, 0x3fee_ea55_5713_7ae0),
            (0x4000_0000_0000_0000, 0x3fef_d9ae_1427_95e3),
            (0x4006_cccc_cccc_cccd, 0x3fef_ff8b_47c3_20c2),
            (0x4008_0000_0000_0000, 0x3fef_ffd1_ac41_35f9),
            (0x4014_0000_0000_0000, 0x3fef_ffff_ffff_c9e8),
            (0x4017_9999_9999_999a, 0x3fef_ffff_ffff_ffff),
            (0x4018_0000_0000_0000, 0x3ff0_0000_0000_0000),
        ];
        for &row in erf64_vecs.iter() {
            let x: f64 = std::hint::black_box::<f64>(f64::from_bits(row.0));
            let g: f64 = rt::math::erf(x);
            assert_eq!(g.to_bits(), rt::math::erf(x).to_bits());
            assert!(rt::math_tests::ulp64(g, f64::from_bits(row.1)) <= 1);
            assert_eq!(rt::math::erf((-x)).to_bits(), (g.to_bits() ^ (1u64 << 63)));
        }
        // Folding ERF_PP0_LO into the tail keeps small-argument erf exact on 2^-15 and 2^-4 cliffs.
        // Folding ERF_PP0_LO into the tail keeps small-argument erf exact on 2^-15 and 2^-4 cliffs.
        for &(xb, wb) in [
            (0x3efc_5bbc_64d0_c85du64, 0x3eff_ffbc_194f_8fcdu64),
            (0x3efc_5bbc_64d0_c4e5u64, 0x3eff_ffbc_194f_8be3u64),
            (0x3fac_634f_01d4_3a9au64, 0x3faf_ffe2_671b_9347u64),
            (0x3fac_6363_ca6b_c857u64, 0x3faf_fff9_c853_279fu64),
            (0x3f9c_5cba_21b1_1fe6u64, 0x3f9f_fec2_33da_a94bu64),
        ]
        .iter()
        {
            let xp: f64 = std::hint::black_box::<f64>(f64::from_bits(xb));
            let xn: f64 = std::hint::black_box::<f64>(f64::from_bits(xb ^ (1u64 << 63)));
            assert_eq!(rt::math::erf(xp).to_bits(), wb);
            assert_eq!(rt::math::erf(xn).to_bits(), (wb ^ (1u64 << 63)));
        }
        let erfc64_vecs: [(u64, u64); 33] = [
            (0x0000_0000_0000_0001, 0x3ff0_0000_0000_0000),
            (0x000f_ffff_ffff_ffff, 0x3ff0_0000_0000_0000),
            (0x8000_0000_0000_0001, 0x3ff0_0000_0000_0000),
            (0xc018_0000_0000_0000, 0x4000_0000_0000_0000),
            (0xc014_0000_0000_0000, 0x3fff_ffff_ffff_e4f4),
            (0xc000_0000_0000_0000, 0x3fff_ecd7_0a13_caf2),
            (0xbff0_0000_0000_0000, 0x3ffd_7bb3_d3a0_8445),
            (0xbfe0_0000_0000_0000, 0x3ff8_53f7_ae0c_76e9),
            (0xbe45_798e_e230_8c3a, 0x3ff0_0000_0307_6a90),
            (0xbca0_0000_0000_0000, 0x3ff0_0000_0000_0001),
            (0x3ca0_0000_0000_0000, 0x3fef_ffff_ffff_ffff),
            (0x3fb9_9999_9999_999a, 0x3fec_66b4_2bb6_0999),
            (0x3fd0_0000_0000_0000, 0x3fe7_2855_8ee6_94fc),
            (0x3fe0_0000_0000_0000, 0x3fde_b021_47ce_245c),
            (0x3fea_a149_3c23_0bd3, 0x3fce_9f5f_4ec3_36c2),
            (0x3feb_0000_0000_0000, 0x3fcd_cb8c_ae2d_747f),
            (0x3ff0_0000_0000_0000, 0x3fc4_2261_62fb_ddd5),
            (0x3ff3_3333_3333_3333, 0x3fb6_f5a9_c269_7cc6),
            (0x3ff4_0000_0000_0000, 0x3fb3_bcd1_33aa_0ffc),
            (0x3ff8_ac58_d698_6146, 0x3f9d_e5a1_5e52_4eea),
            (0x4000_0000_0000_0000, 0x3f73_28f5_ec35_0e67),
            (0x4006_cccc_cccc_cccd, 0x3f0d_2e0f_37cf_7dff),
            (0x4008_0000_0000_0000, 0x3ef7_29df_6503_422a),
            (0x4014_0000_0000_0000, 0x3d7b_0c1a_759f_7739),
            (0x4024_0000_0000_0000, 0x36a7_d8a7_f2a8_a2d0),
            (0x4034_0000_0000_0000, 0x1b8b_54f2_44df_93df),
            (0x403a_0000_0000_0000, 0x02a2_84bf_e1cd_ea24),
            (0x403a_8000_0000_0000, 0x0043_df67_25a6_0cf5),
            (0x403a_cccc_cccc_cccd, 0x0000_0001_2bc9_e6c8),
            (0x403b_0000_0000_0000, 0x0000_0000_0001_9e0f),
            (0x403b_3333_3333_3333, 0x0000_0000_0000_0002),
            (0x403b_3814_6134_f675, 0x0000_0000_0000_0001),
            (0x403b_4ccc_cccc_cccd, 0x0000_0000_0000_0000),
        ];
        for &row in erfc64_vecs.iter() {
            let x: f64 = std::hint::black_box::<f64>(f64::from_bits(row.0));
            let g: f64 = rt::math::erfc(x);
            assert_eq!(g.to_bits(), rt::math::erfc(x).to_bits());
            assert!(rt::math_tests::ulp64(g, f64::from_bits(row.1)) <= 1);
        }
        for &sub in [
            0x0000_0000_0000_0001u64,
            0x000f_ffff_ffff_ffffu64,
            0x8000_0000_0000_0001u64,
        ]
        .iter()
        {
            assert_eq!(
                rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(sub))).to_bits(),
                1.0f64.to_bits()
            );
        }
        // Pinned worst-case points: integer ulp64 distance to the nearest f64 and unrounded real ulp.
        // 2^-4 cliff peak: 2 integer ulp, +2.383 real ulp (...56a7 vs nearest ...56a5).
        // Pinned worst-case points: integer ulp64 distance to the nearest f64 and unrounded real ulp.
        // 2^-4 cliff peak: 2 integer ulp, +2.383 real ulp (...56a7 vs nearest ...56a5).
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                0x3ff5_133e_4a0e_7630
            )))
            .to_bits(),
            0x3faf_fec1_2127_56a7
        );
        assert_eq!(
            rt::math_tests::ulp64(
                rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                    0x3ff5_133e_4a0e_7630
                ))),
                f64::from_bits(0x3faf_fec1_2127_56a5)
            ),
            2
        );
        // [26.5, 27.3], worst of a billion points (still normal at 26.532): 1 integer ulp, -1.301 real ulp
        // (...5b21 vs nearest ...5b22).
        // [26.5, 27.3], worst of a billion points (still normal at 26.532): 1 integer ulp, -1.301 real ulp
        // (...5b21 vs nearest ...5b22).
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                0x403a_8847_d9f0_d635
            )))
            .to_bits(),
            0x001c_9083_da03_5b21
        );
        assert_eq!(
            rt::math_tests::ulp64(
                rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                    0x403a_8847_d9f0_d635
                ))),
                f64::from_bits(0x001c_9083_da03_5b22)
            ),
            1
        );
        // True subnormal (x = 26.5456): the nearest `f64`.
        // True subnormal (x = 26.5456): the nearest `f64`.
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(f64::from_bits(
                0x403a_8bad_ff45_8985
            )))
            .to_bits(),
            0x000e_1c53_5459_a47b
        );
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(28.0)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(100.0)).to_bits(),
            0
        );
        assert_eq!(
            rt::math::erfc(std::hint::black_box::<f64>(-100.0)).to_bits(),
            2.0f64.to_bits()
        );
        // f32 exact boundaries and pinned MPFR vectors.
        // f32 exact boundaries and pinned MPFR vectors.
        assert!(
            rt::math::single::erf(std::hint::black_box::<f32>(f32::from_bits(0x407a_d444)))
                < 1.0f32
        );
        assert_eq!(
            rt::math::single::erf(std::hint::black_box::<f32>(f32::from_bits(0x407a_d445)))
                .to_bits(),
            1.0f32.to_bits()
        );
        assert_eq!(
            rt::math::single::erfc(std::hint::black_box::<f32>(f32::from_bits(0x4120_ddfb)))
                .to_bits(),
            1
        );
        assert_eq!(
            rt::math::single::erfc(std::hint::black_box::<f32>(f32::from_bits(0x4120_ddfc)))
                .to_bits(),
            0
        );
        let erf32_vecs: [(u32, u32); 14] = [
            (0x0000_0001, 0x0000_0001),
            (0x007f_ffff, 0x0090_6eb9),
            (0x8000_0001, 0x8000_0001),
            (0x33d6_bf95, 0x33f2_514d),
            (0xb3d6_bf95, 0xb3f2_514d),
            (0x38d1_b717, 0x38ec_a365),
            (0xb8d1_b717, 0xb8ec_a365),
            (0x3f00_0000, 0x3f05_3f7b),
            (0xbf00_0000, 0xbf05_3f7b),
            (0x3f80_0000, 0x3f57_bb3d),
            (0xbf80_0000, 0xbf57_bb3d),
            (0x4000_0000, 0x3f7e_cd71),
            (0x4120_0000, 0x3f80_0000),
            (0x42b2_0000, 0x3f80_0000),
        ];
        for &row in erf32_vecs.iter() {
            assert_eq!(
                rt::math::single::erf(std::hint::black_box::<f32>(f32::from_bits(row.0))).to_bits(),
                row.1
            );
        }
        // Double-rounding midpoint: (float)round_f64(exact), 1 f32 ulp from 24-bit MPFR.
        // Negative saturation transition into 2.0f32.
        let erfc32_vecs: [(u32, u32); 17] = [
            (0x0000_0001, 0x3f80_0000),
            (0x007f_ffff, 0x3f80_0000),
            (0x8000_0001, 0x3f80_0000),
            (0x33d6_bf95, 0x3f7f_fffe),
            (0xb3d6_bf95, 0x3f80_0001),
            (0x38d1_b717, 0x3f7f_f89b),
            (0xb8d1_b717, 0x3f80_03b3),
            (0x3f00_0000, 0x3ef5_810a),
            (0xbf00_0000, 0x3fc2_9fbd),
            (0x3f80_0000, 0x3e21_130b),
            (0xbf80_0000, 0x3feb_dd9f),
            (0x4000_0000, 0x3b99_47af),
            (0x4120_0000, 0x0000_0001),
            (0x42b2_0000, 0x0000_0000),
            (0xb76c_9f62, 0x3f80_0086),
            (0xc075_47ca, 0x3fff_ffff),
            (0xc075_47cb, 0x4000_0000),
        ];
        for &row in erfc32_vecs.iter() {
            assert_eq!(
                rt::math::single::erfc(std::hint::black_box::<f32>(f32::from_bits(row.0)))
                    .to_bits(),
                row.1
            );
        }
        // Monotonicity across interval boundaries and erf + erfc == 1.
        // Monotonicity across interval boundaries and erf + erfc == 1.
        let sum_xs: [f64; 6] = [-1.5, -0.5, 0.0, 0.5, 1.0, 1.5];
        for &x in sum_xs.iter() {
            let bx: f64 = std::hint::black_box::<f64>(x);
            assert!((rt::math::erf(bx) + rt::math::erfc(bx) - 1.0).abs() <= 1.0e-15);
        }
        for &base in [
            0xbc70_0000_0000_0000u64,
            0xbe30_0000_0000_0000u64,
            0xbfd0_0000_0000_0000u64,
            0xbfeb_0000_0000_0000u64,
            0xbff4_0000_0000_0000u64,
            0xc006_db6d_0000_0000u64,
            0xc018_0000_0000_0000u64,
            0xc03c_0000_0000_0000u64,
            0x3c70_0000_0000_0000u64,
            0x3e30_0000_0000_0000u64,
            0x3fd0_0000_0000_0000u64,
            0x3feb_0000_0000_0000u64,
            0x3ff4_0000_0000_0000u64,
            0x4006_db6d_0000_0000u64,
            0x4018_0000_0000_0000u64,
            0x403b_3814_6134_f675u64,
            0x403c_0000_0000_0000u64,
        ]
        .iter()
        {
            // Start 64 ulps below `base` in numeric order and walk upward: negative IEEE-754 bit
            // patterns increase as values decrease, so `step_up64` subtracts one from negative bits.
            // Start 64 ulps below `base` in numeric order and walk upward: negative IEEE-754 bit
            // patterns increase as values decrease, so `step_up64` subtracts one from negative bits.
            let mut cur: u64 = if (base >> 63u64) != 0 {
                base + 64
            } else {
                base - 64
            };
            let mut prev_e: f64 = -1.0;
            let mut prev_c: f64 = 2.0;
            for _ in 0i32..129 {
                let x: f64 = std::hint::black_box::<f64>(f64::from_bits(cur));
                let e: f64 = rt::math::erf(x);
                let c: f64 = rt::math::erfc(x);
                assert!(e >= prev_e && c <= prev_c);
                prev_e = e;
                prev_c = c;
                cur = rt::math_tests::step_up64(cur);
            }
        }
        Ok(())
    });
}
