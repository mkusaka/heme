//! Translated from `std.math_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const CODY_WAITE64_VECS: [(TrigFn, u64, u64); 6] = [
    (TrigFn::Sin, 0x418b_951f_1572_eba5, 0xbc5f_54f5_227a_4e84),
    (TrigFn::Sin, 0x417b_951f_1572_eba5, 0x3c4f_54f5_227a_4e84),
    (TrigFn::Cos, 0x416b_951f_1572_eba5, 0xbc3f_54f5_227a_4e84),
    (TrigFn::Cos, 0x415d_3ecc_e1f2_8274, 0xbcad_49a4_1d0b_3b67),
    (TrigFn::Cos, 0x4139_eb71_48f3_54d6, 0xbc8d_0afa_32c6_46ca),
    (TrigFn::Sin, 0x4143_9c6f_d678_05a7, 0xbcb9_88ef_e18f_f83f),
];

// std/math_tests.blood
#[cfg(test)]
// Exact roundTiesToEven references where the tightened kernels are correct and the former
// Taylor kernels were 1 ulp off: primary binades, Cody-Waite fast/cancel/near-cutoff, and
// Payne-Hanek.
#[cfg(test)]
pub const TRIG64_EXACT_VECS: [(TrigFn, u64, u64); 14] = [
    (TrigFn::Cos, 0x3fe2_2204_7bd5_f756, 0x3fea_ff9c_b742_f935),
    (TrigFn::Sin, 0x3fe9_21fb_5444_2d16, 0x3fe6_a09e_667f_3bcb),
    (TrigFn::Cos, 0x3fd0_102e_0157_5704, 0x3fee_ff53_420f_a479),
    (TrigFn::Cos, 0x3fb0_01e7_a207_6900, 0x3fef_effd_866e_78a1),
    (TrigFn::Sin, 0x4083_80f0_c812_0bb4, 0x3feb_e7ce_b6b0_c041),
    (TrigFn::Cos, 0x414c_f44d_64b5_0ce0, 0xbfbd_ca52_7ce0_ff2d),
    (TrigFn::Sin, 0x4185_6e6e_757d_9044, 0xbfba_b4de_545b_dbb4),
    (TrigFn::Sin, 0x4098_8b2f_6c5b_f200, 0xbeef_7510_4da2_7720),
    (TrigFn::Cos, 0x418f_ffff_f6e8_7b9a, 0xbeff_ff4a_6035_6d7b),
    (TrigFn::Cos, 0x425a_b445_cfcd_e370, 0x3faf_fd40_ab3b_6e88),
    (TrigFn::Cos, 0x683a_02f3_795b_929e, 0xbfcc_a320_27fb_cbcd),
    (TrigFn::Sin, 0x6f78_a7d4_7863_3074, 0x3feb_773a_cd01_0ea5),
    (TrigFn::Sin, 0x7717_9f24_8cb4_a0d7, 0x3fb3_6bc3_d0d6_5839),
    (TrigFn::Cos, 0x428c_6f8d_abe1_9f58, 0xbfe3_78a6_d575_c645),
];

// std/math_tests.blood
#[cfg(test)]
// MPFR roundTiesToEven references (x_bits, ref_sin_bits, ref_cos_bits) for former 3-ULP
// |r| in [2^-k, arcsin(2^-k)] witnesses (cos and sin), primary/pi/4 boundary angles,
// +/-2^-15 cancellation-fallback angles, and Payne-Hanek stress.
#[cfg(test)]
pub const TRIG64_ULP_VECS: [(u64, u64, u64); 22] = [
    (
        0x402d_463d_05f4_94ba,
        0x3fec_1516_8d02_7f13,
        0xbfde_af28_6cc5_4909,
    ),
    (
        0x4047_0703_09df_86e1,
        0x3fec_0e85_7fb0_1d64,
        0xbfde_c726_455d_e1c0,
    ),
    (
        0x4047_0789_5eba_49d2,
        0x3feb_fe4f_9da6_a358,
        0xbfdf_01f8_e215_c54a,
    ),
    (
        0x4083_80f0_c812_0bb4,
        0x3feb_e7ce_b6b0_c041,
        0xbfdf_52b2_a593_4521,
    ),
    (
        0x408e_fd73_666d_8a87,
        0xbfeb_f20e_30b2_45b8,
        0x3fdf_2e11_919f_8249,
    ),
    (
        0x4097_1a92_34e3_ac84,
        0x3feb_b725_2e34_f227,
        0xbfdf_fdb2_0bf7_ba04,
    ),
    (
        0x4160_3fb3_ee12_c467,
        0x3fec_05d8_8760_eaa4,
        0xbfde_e6b3_a063_2579,
    ),
    (
        0x4178_bcd6_95b1_21cf,
        0xbfeb_d1dc_fefb_c94a,
        0xbfdf_a066_ad5f_b781,
    ),
    (
        0x4184_9e41_6922_da89,
        0x3fef_ffef_fffc_1ee4,
        0xbf6f_ffff_e119_e9c2,
    ),
    (
        0x4173_9b4a_1946_9cca,
        0xbf5f_ffff_6e7b_e529,
        0x3fef_fffb_ffff_e461,
    ),
    (
        0x4183_3695_e527_c6a2,
        0xbf6f_fffb_d909_a413,
        0xbfef_fff0_0000_26f6,
    ),
    (
        0x4185_02df_de5a_bb46,
        0xbf6f_ffff_7255_8bc0,
        0x3fef_ffef_fffc_8da9,
    ),
    (
        0x3fe9_21fb_5444_2d16,
        0x3fe6_a09e_667f_3bcb,
        0x3fe6_a09e_667f_3bce,
    ),
    (
        0x3fe9_21fb_5444_2d17,
        0x3fe6_a09e_667f_3bcc,
        0x3fe6_a09e_667f_3bcd,
    ),
    (
        0x3fe9_21fb_5444_2d18,
        0x3fe6_a09e_667f_3bcc,
        0x3fe6_a09e_667f_3bcd,
    ),
    (
        0x3fe9_21fb_5444_2d19,
        0x3fe6_a09e_667f_3bcd,
        0x3fe6_a09e_667f_3bcc,
    ),
    (
        0x425a_b445_cfcd_e370,
        0xbfef_effe_be95_d7e5,
        0x3faf_fd40_ab3b_6e88,
    ),
    (
        0x4098_9177_f45d_d277,
        0x3fef_ffff_ffe4_8320,
        0xbef4_f8b5_880d_f418,
    ),
    (
        0x4098_8b2f_6c5b_f200,
        0xbeef_7510_4da2_7720,
        0x3fef_ffff_fff0_89c2,
    ),
    (
        0x4098_9177_f99b_ffd9,
        0x3fef_ffff_ff92_0c81,
        0xbf04_f8b5_87f1_f5bf,
    ),
    (
        0x418f_ffff_f6e8_7b9a,
        0x3fef_ffff_ffc0_02d6,
        0xbeff_ff4a_6035_6d7b,
    ),
    (
        0x418f_ffff_f6e8_7b9b,
        0x3fef_ffff_ffbf_fad6,
        0xbf00_00a5_301a_b4be,
    ),
];

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_near64(got: f64, want: f64, tol: f64) {
    let aw = want.abs();
    assert!((got - want).abs() <= (tol * (if aw < 1.0 { 1.0 } else { aw })));
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_ulp32(got: f32, want: f32, max_ulp: u32) {
    assert!(rt::math_tests::ulp32(got, want) <= max_ulp);
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_ulp64(got: f64, want: f64, max_ulp: u64) {
    assert!(rt::math_tests::ulp64(got, want) <= max_ulp);
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_sin_cos_bits(raw: f64) {
    let x = std::hint::black_box::<f64>(raw);
    let (s, c) = rt::f64_::sin_cos(x);
    let (ms, mc) = rt::f64_::sin_cos(x);
    let ws = rt::math::sin(x).to_bits();
    let wc = rt::math::cos(x).to_bits();
    assert_eq!(s.to_bits(), ws);
    assert_eq!(c.to_bits(), wc);
    assert_eq!(ms.to_bits(), ws);
    assert_eq!(mc.to_bits(), wc);
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const F32_CLASS_BITS: [(u32, FloatClass); 20] = [
    (0x0000_0001, FloatClass::Finite),
    (0x8000_0001, FloatClass::Finite),
    (0x0040_0000, FloatClass::Finite),
    (0x8040_0000, FloatClass::Finite),
    (0x007f_ffff, FloatClass::Finite),
    (0x807f_ffff, FloatClass::Finite),
    (0x0080_0000, FloatClass::Finite),
    (0x8080_0000, FloatClass::Finite),
    (0x7f7f_ffff, FloatClass::Finite),
    (0xff7f_ffff, FloatClass::Finite),
    (rt::f32_::INF, FloatClass::Infinite),
    (0xff80_0000, FloatClass::Infinite),
    (0x7fc0_0000, FloatClass::Nan),
    (0xffc0_0000, FloatClass::Nan),
    (0x7fff_ffff, FloatClass::Nan),
    (0xffff_ffff, FloatClass::Nan),
    (0x7f80_0001, FloatClass::Nan),
    (0x7fbf_ffff, FloatClass::Nan),
    (0xff80_0001, FloatClass::Nan),
    (0xffbf_ffff, FloatClass::Nan),
];

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const F64_CLASS_BITS: [(u64, FloatClass); 20] = [
    (0x0000_0000_0000_0001, FloatClass::Finite),
    (0x8000_0000_0000_0001, FloatClass::Finite),
    (0x0008_0000_0000_0000, FloatClass::Finite),
    (0x8008_0000_0000_0000, FloatClass::Finite),
    (0x000f_ffff_ffff_ffff, FloatClass::Finite),
    (0x800f_ffff_ffff_ffff, FloatClass::Finite),
    (0x0010_0000_0000_0000, FloatClass::Finite),
    (0x8010_0000_0000_0000, FloatClass::Finite),
    (0x7fef_ffff_ffff_ffff, FloatClass::Finite),
    (0xffef_ffff_ffff_ffff, FloatClass::Finite),
    (rt::f64_::INF, FloatClass::Infinite),
    (0xfff0_0000_0000_0000, FloatClass::Infinite),
    (0x7ff8_0000_0000_0000, FloatClass::Nan),
    (0xfff8_0000_0000_0000, FloatClass::Nan),
    (0x7fff_ffff_ffff_ffff, FloatClass::Nan),
    (0xffff_ffff_ffff_ffff, FloatClass::Nan),
    (0x7ff0_0000_0000_0001, FloatClass::Nan),
    (0x7ff7_ffff_ffff_ffff, FloatClass::Nan),
    (0xfff0_0000_0000_0001, FloatClass::Nan),
    (0xfff7_ffff_ffff_ffff, FloatClass::Nan),
];

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_class32(raw: f32, want: FloatClass) {
    let x = std::hint::black_box::<f32>(raw);
    let is_fin = x.is_finite();
    let is_inf = x.is_infinite();
    let is_n = x.is_nan();
    assert_eq!(
        (if is_fin { 1u32 } else { 0 }) + (if is_inf { 1 } else { 0 }) + (if is_n { 1 } else { 0 }),
        1
    );
    assert!(x.is_finite() == is_fin);
    assert!(x.is_infinite() == is_inf);
    assert!(x.is_nan() == is_n);
    match want {
        FloatClass::Finite => {
            assert!(is_fin);
        }
        FloatClass::Infinite => {
            assert!(is_inf);
        }
        FloatClass::Nan => {
            assert!(is_n);
        }
    }
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_class64(raw: f64, want: FloatClass) {
    let x = std::hint::black_box::<f64>(raw);
    let is_fin = x.is_finite();
    let is_inf = x.is_infinite();
    let is_n = x.is_nan();
    assert_eq!(
        (if is_fin { 1u32 } else { 0 }) + (if is_inf { 1 } else { 0 }) + (if is_n { 1 } else { 0 }),
        1
    );
    assert!(x.is_finite() == is_fin);
    assert!(x.is_infinite() == is_inf);
    assert!(x.is_nan() == is_n);
    match want {
        FloatClass::Finite => {
            assert!(is_fin);
        }
        FloatClass::Infinite => {
            assert!(is_inf);
        }
        FloatClass::Nan => {
            assert!(is_n);
        }
    }
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_log_specials64(op: LogOp) {
    let pinf = f64::from_bits(rt::f64_::INF);
    let ninf = -pinf;
    assert!(rt::math_tests::eval_log64(op, std::hint::black_box::<f64>(0.0)) == ninf);
    assert!(rt::math_tests::eval_log64(op, std::hint::black_box::<f64>(-0.0)) == ninf);
    assert!(rt::math_tests::eval_log64(op, std::hint::black_box::<f64>(pinf)) == pinf);
    assert!(rt::math_tests::eval_log64(op, std::hint::black_box::<f64>(ninf)).is_nan());
    assert!(rt::math_tests::eval_log64(op, std::hint::black_box::<f64>(-1.0)).is_nan());
    for &bits in rt::math_tests::LOG64_NAN_BITS.iter() {
        assert!(
            rt::math_tests::eval_log64(op, std::hint::black_box::<f64>(f64::from_bits(bits)))
                .is_nan()
        );
    }
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_near32(got: f32, want: f32, tol: f32) {
    let aw = want.abs();
    assert!((got - want).abs() <= (tol * (if aw < 1.0 { 1.0 } else { aw })));
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_log_specials32(op: LogOp) {
    let pinf = f32::from_bits(rt::f32_::INF);
    let ninf = -pinf;
    assert!(rt::math_tests::eval_log32(op, std::hint::black_box::<f32>(0.0)) == ninf);
    assert!(rt::math_tests::eval_log32(op, std::hint::black_box::<f32>(-0.0)) == ninf);
    assert!(rt::math_tests::eval_log32(op, std::hint::black_box::<f32>(pinf)) == pinf);
    assert!(rt::math_tests::eval_log32(op, std::hint::black_box::<f32>(ninf)).is_nan());
    assert!(rt::math_tests::eval_log32(op, std::hint::black_box::<f32>(-1.0)).is_nan());
    for &bits in rt::math_tests::LOG32_NAN_BITS.iter() {
        assert!(
            rt::math_tests::eval_log32(op, std::hint::black_box::<f32>(f32::from_bits(bits)))
                .is_nan()
        );
    }
}

// std/math_tests.blood
#[cfg(test)]
// Zero-heap budget wrappers
#[cfg(test)]
pub(crate) fn exercise_all_heap_free(a: f32, b: f64) -> f64 {
    let _budget = AllocBudget::new(0);
    let ok32 = a.is_finite() && !a.is_nan() && !a.is_infinite();
    let ok64 = b.is_finite() && !b.is_nan() && !b.is_infinite();
    if ok32 && ok64 {
        rt::math::single::log2(a) as f64
            + rt::math::single::log10(a) as f64
            + rt::math::log2(b)
            + rt::math::log10(b)
    } else {
        -1.0
    }
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn exercise_ln_heap_free(a: f32, b: f64) -> f64 {
    let _budget = AllocBudget::new(0);
    rt::math::single::ln(a) as f64 + rt::math::ln(b)
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_ATAN2_NEG_LARGE: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| rt::math::atan2(1.0e16f64, -1.0).to_bits());

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_ATAN2_NEG_TINY: std::sync::LazyLock<u64> =
    std::sync::LazyLock::new(|| rt::math::atan2(2.5e-16f64, -1.0).to_bits());

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn exercise_tan_heap_free(a: f32, b: f64) -> f64 {
    let _budget = AllocBudget::new(0);
    rt::math::single::tan(a) as f64 + rt::math::tan(b)
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const POW64_EXACT_VECS: [(u64, u64, u64); 41] = [
    (
        0x3f84_7ae1_47ae_147b,
        0x3fe3_3333_3333_3333,
        0x3fb0_270a_c3f8_a9fa,
    ),
    (
        0x3fd7_ae14_7ae1_47ae,
        0x3fe3_3333_3333_3333,
        0x3fe1_9f65_7344_9fc5,
    ),
    (
        0x3fef_ae14_7ae1_47ae,
        0x3fe3_3333_3333_3333,
        0x3fef_cebf_cdd4_a62c,
    ),
    (
        0x3f69_a5c3_7387_b719,
        0x3fda_aaaa_aaaa_aaab,
        0x3fb7_294b_4185_4f2a,
    ),
    (
        0x3fe0_0000_0000_0000,
        0x3fda_aaaa_aaaa_aaab,
        0x3fe7_f910_d768_cfb0,
    ),
    (
        0x3fec_0000_0000_0000,
        0x3fda_aaaa_aaaa_aaab,
        0x3fee_44a9_15ac_b9c9,
    ),
    (
        0x3fe0_0000_0000_0000,
        0x4003_3333_3333_3333,
        0x3fc8_4060_03b2_ae5d,
    ),
    (
        0x3ff0_0000_0000_0001,
        0x43c6_2e42_ec33_1788,
        0x7fef_ffb4_e3ce_870f,
    ),
    (
        0x3fef_ffff_ffff_ffff,
        0xc3d6_2e1f_e838_44a0,
        0x7fef_74d7_06d3_8e40,
    ),
    (
        0x3fef_ffff_ffff_ffff,
        0x43d6_2e1f_e838_44a0,
        0x0004_11b2_1351_dc2d,
    ),
    (
        0x3ff0_0fff_ffff_ffff,
        0x4105_f900_0000_0000,
        0x7f35_63cd_a289_e87d,
    ),
    (
        0x3ff0_1000_0000_0000,
        0x4105_f900_0000_0000,
        0x7f35_63cd_a28d_90d0,
    ),
    (
        0x3fef_f000_0000_0000,
        0xc115_f900_0000_0000,
        0x7f64_ebb6_1246_fde6,
    ),
    (
        0x3fef_efff_ffff_ffff,
        0xc115_f900_0000_0000,
        0x7f64_ebb6_124a_9711,
    ),
    (
        0x0000_0000_0000_0003,
        0x3fe0_0000_0000_0000,
        0x1e6b_b67a_e858_4caa,
    ),
    (
        0x0000_0000_0000_0003,
        0xbfe0_0000_0000_0000,
        0x6172_79a7_4590_331c,
    ),
    (
        0x000f_ffff_ffff_ffff,
        0xbfef_ae14_7ae1_47ae,
        0x7f2b_795e_38df_3c2f,
    ),
    (
        0x3fe0_0000_0000_0000,
        0x4090_6933_3333_3333,
        0x0000_0000_00cf_efc6,
    ),
    (
        0x3fe0_0000_0000_0000,
        0x4090_c6cc_cccc_cccd,
        0x0000_0000_0000_0001,
    ),
    (
        0x4000_0000_0000_0000,
        0xc090_c999_9999_999a,
        0x0000_0000_0000_0001,
    ),
    (
        0x4000_0000_0000_0000,
        0xc090_ca66_6666_6666,
        0x0000_0000_0000_0001,
    ),
    (
        0x4000_0000_0000_0000,
        0xc090_cc00_0000_0000,
        0x0000_0000_0000_0000,
    ),
    (
        0x7fef_ffff_ffff_fffe,
        0x3fef_ffff_ffff_ffff,
        0x7fef_ffff_ffff_fd38,
    ),
    (
        0x7fef_ffff_ffff_ffff,
        0x3fef_f7ce_d916_872b,
        0x7fdf_78d9_576f_b57d,
    ),
    (0x7fef_ffff_ffff_ffff, 0x3ff0_0418_9374_bc6a, rt::f64_::INF),
    (
        0x4008_0000_0000_0000,
        0x4019_3cb8_7e42_828d,
        0x4090_0000_0000_0002,
    ),
    (
        0x4008_0000_0000_0000,
        0x4019_32a0_3476_67f2,
        0x408f_a7c1_819e_90da,
    ),
    (
        0x4008_0000_0000_0000,
        0x4019_41c4_a328_8fda,
        0x4090_163d_a9fb_3336,
    ),
    (
        0x3ff0_1fff_ffff_ffff,
        0x4059_0000_0000_0000,
        0x4001_6bae_ebd3_4e20,
    ),
    (
        0x3ff8_0000_0000_0001,
        0xc08f_4000_0000_0000,
        0x1b60_6bdc_6f92_388f,
    ),
    (
        0x3fff_e000_0000_0000,
        0x407f_4000_0000_0000,
        0x5f02_15bf_e104_9731,
    ),
    (0x3ff0_0000_0000_0001, 0x43ff_ffff_ffff_ffff, rt::f64_::INF),
    (0x3ff0_0000_0000_0001, 0x4400_0000_0000_0000, rt::f64_::INF),
    (0x3fef_ffff_ffff_ffff, 0x43ff_ffff_ffff_ffff, 0),
    (0x3fef_ffff_ffff_ffff, 0xc400_0000_0000_0000, rt::f64_::INF),
    (
        0x3ff0_0000_0000_0000,
        0x4400_0000_0000_0000,
        0x3ff0_0000_0000_0000,
    ),
    (
        0xbff0_0000_0000_0000,
        0x4400_0000_0000_0000,
        0x3ff0_0000_0000_0000,
    ),
    (
        0x3fd5_5555_5555_5555,
        0x8000_0000_0000_0000,
        0x3ff0_0000_0000_0000,
    ),
    (
        0x3fd5_5555_5555_5555,
        0x3ff0_0000_0000_0000,
        0x3fd5_5555_5555_5555,
    ),
    (
        0x0000_0000_0000_0007,
        0x3ff0_0000_0000_0000,
        0x0000_0000_0000_0007,
    ),
    (
        0x7fef_ffff_ffff_ffff,
        0x3ff0_0000_0000_0000,
        0x7fef_ffff_ffff_ffff,
    ),
];

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pow2_bits64(k: i64) -> u64 {
    if k >= -1022 {
        ((k + 1023) as u64) << 52
    } else {
        1u64 << (k + 1074) as u64
    }
}

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_COSH32_MAX_FIN: std::sync::LazyLock<f32> =
    std::sync::LazyLock::new(|| rt::math::single::cosh(f32::from_bits(0x42b2_d4fc)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_COSH64_MAX_FIN: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::cosh(f64::from_bits(0x4086_33ce_8fb9_f87d)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_COSH64_ONE: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::cosh((-1.0f64)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_COSH64_ZERO: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::cosh((-0.0f64)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERF32_ONE: std::sync::LazyLock<f32> =
    std::sync::LazyLock::new(|| rt::math::single::erf(1.0f32));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERF64_NEG0: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::erf((-0.0f64)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERF64_ONE: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::erf(1.0f64));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERF64_SUB: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::erf(f64::from_bits(5)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERFC32_TAIL: std::sync::LazyLock<f32> =
    std::sync::LazyLock::new(|| rt::math::single::erfc(f32::from_bits(0x4120_ddfb)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERFC64_MID: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::erfc(f64::from_bits(0x3fea_a149_3c23_0bd3)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERFC64_NEG0: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::erfc((-0.0f64)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_ERFC64_TAIL: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::erfc(f64::from_bits(0x403b_3814_6134_f675)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_LOG1P32_SMALL: std::sync::LazyLock<f32> =
    std::sync::LazyLock::new(|| rt::math::single::log1p(1.0e-7f32));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_LOG1P64_MAX: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::log1p(f64::MAX));

// std/math/special_tests.blood
#[cfg(test)]
// Compile-time const-eval checks (compared bit-for-bit against runtime calls below).
#[cfg(test)]
pub static C_LOG1P64_NEG0: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::log1p((-0.0f64)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_LOG1P64_NEG_NEAR1: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::log1p(f64::from_bits(0xbfef_ffff_ffff_ffff)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_LOG1P64_SMALL: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::log1p(1.0e-12f64));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_SINH32_MAX_FIN: std::sync::LazyLock<f32> =
    std::sync::LazyLock::new(|| rt::math::single::sinh(f32::from_bits(0x42b2_d4fc)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_SINH64_MAX_FIN: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::sinh(f64::from_bits(0x4086_33ce_8fb9_f87d)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_SINH64_NEG0: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::sinh((-0.0f64)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_SINH64_ONE: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::sinh(1.0f64));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static C_SINH64_SMALL: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| rt::math::sinh((-1.0e-8f64)));

// std/math/special_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn exercise_heap_free(a: f32, b: f64) -> f64 {
    let _budget = AllocBudget::new(0);
    rt::math::single::log1p(a) as f64
        + rt::math::single::sinh(a) as f64
        + rt::math::single::cosh(a) as f64
        + rt::math::single::erf(a) as f64
        + rt::math::single::erfc(a) as f64
        + rt::math::log1p(b)
        + rt::math::sinh(b)
        + rt::math::cosh(b)
        + rt::math::erf(b)
        + rt::math::erfc(b)
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn step_up64(bits: u64) -> u64 {
    if (bits >> 63u64) != 0 {
        bits - 1
    } else {
        bits + 1
    }
}

// std/math_tests.blood
#[cfg(test)]
// Cross-file and comparison helpers
#[cfg(test)]
pub(crate) fn ulp64(a: f64, b: f64) -> u64 {
    let ba: u64 = a.to_bits();
    let bb: u64 = b.to_bits();
    if ba >= bb { ba - bb } else { bb - ba }
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ulp32(a: f32, b: f32) -> u32 {
    let ba = a.to_bits();
    let bb = b.to_bits();
    if ba >= bb { ba - bb } else { bb - ba }
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const LOG64_NAN_BITS: [u64; 6] = [
    0x8000_0000_0000_0001,
    0xffef_ffff_ffff_ffff,
    0x7ff8_0000_0000_0000,
    0xfff8_0000_0000_0000,
    0x7ff0_0000_0000_0001,
    0xfff0_0000_0000_0001,
];

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn eval_log64(op: LogOp, x: f64) -> f64 {
    match op {
        LogOp::Log2 => rt::math::log2(x),
        LogOp::Log10 => rt::math::log10(x),
    }
}

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const LOG32_NAN_BITS: [u32; 5] = [
    0x8000_0001,
    0x7fc0_0000,
    0xffc0_0000,
    0x7f80_0001,
    0xff80_0001,
];

// std/math_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn eval_log32(op: LogOp, x: f32) -> f32 {
    match op {
        LogOp::Log2 => rt::math::single::log2(x),
        LogOp::Log10 => rt::math::single::log10(x),
    }
}
