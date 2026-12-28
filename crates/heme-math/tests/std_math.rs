//! Port of Blood's `std/math_tests.blood` and `std/math/special_tests.blood`, for the functions this
//! crate has. A `b_` method is the crate's function, where `x.ln()` would be the system's.
#![allow(
    clippy::approx_constant,
    clippy::excessive_precision,
    clippy::eq_op,
    clippy::zero_divided_by_zero,
    clippy::type_complexity,
    clippy::nonminimal_bool,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::unnecessary_cast,
    clippy::float_equality_without_abs,
    clippy::manual_range_contains,
    clippy::assertions_on_constants,
    clippy::assign_op_pattern,
    clippy::manual_abs_diff,
    unused_mut,
    unused_parens
)]

#[path = "common/mod.rs"]
mod common;
use common::*;

// Cross-file and comparison helpers
fn ulp64(a: f64, b: f64) -> u64 {
    let mut ba: u64 = a.to_bits();
    let mut bb: u64 = b.to_bits();
    if ba >= bb { ba - bb } else { bb - ba }
}

fn step_up64(bits: u64) -> u64 {
    if (bits >> 63u64) != 0u64 {
        bits - 1u64
    } else {
        bits + 1u64
    }
}

fn ulp32(a: f32, b: f32) -> u32 {
    let mut ba = a.to_bits();
    let mut bb = b.to_bits();
    if ba >= bb { ba - bb } else { bb - ba }
}

fn step_up32(bits: u32) -> u32 {
    if (bits >> 31) != 0 {
        bits - 1
    } else {
        bits + 1
    }
}

fn assert_near64(got: f64, want: f64, tol: f64) {
    let mut aw = want.abs();
    assert!((got - want).abs() <= tol * (if aw < 1.0 { 1.0 } else { aw }));
}

fn assert_near32(got: f32, want: f32, tol: f32) {
    let mut aw = want.abs();
    assert!((got - want).abs() <= tol * (if aw < 1.0 { 1.0 } else { aw }));
}

fn assert_ulp64(got: f64, want: f64, max_ulp: u64) {
    assert!(ulp64(got, want) <= max_ulp);
}

fn assert_ulp32(got: f32, want: f32, max_ulp: u32) {
    assert!(ulp32(got, want) <= max_ulp);
}

fn pow2_bits64(k: i64) -> u64 {
    if k >= -1022 {
        ((k + 1023) as u64) << 52
    } else {
        1 << ((k + 1074) as u64)
    }
}

fn pow2_bits32(k: i32) -> u32 {
    if k >= -126 {
        ((k + 127) as u32) << 23
    } else {
        1 << ((k + 149) as u32)
    }
}

fn ordered_u64(x: f64) -> u64 {
    let mut raw = x.to_bits();
    if (raw >> 63) != 0 {
        raw ^ u64::MAX
    } else {
        raw | SIGN64
    }
}

#[derive(Clone, Copy)]
enum LogOp {
    Log2,
    Log10,
}

fn eval_log64(op: LogOp, x: f64) -> f64 {
    match op {
        LogOp::Log2 => x.b_log2(),
        LogOp::Log10 => x.b_log10(),
    }
}

fn eval_log32(op: LogOp, x: f32) -> f32 {
    match op {
        LogOp::Log2 => x.b_log2(),
        LogOp::Log10 => x.b_log10(),
    }
}

fn check_log_specials64(op: LogOp) {
    let mut pinf = f64::from_bits(INF64);
    let mut ninf = -pinf;
    assert!(eval_log64(op, bb64(0.0)) == ninf);
    assert!(eval_log64(op, bb64(-0.0)) == ninf);
    assert!(eval_log64(op, bb64(pinf)) == pinf);
    assert!(eval_log64(op, bb64(ninf)).is_nan());
    assert!(eval_log64(op, bb64(-1.0)).is_nan());
    for bits in LOG64_NAN_BITS {
        assert!(eval_log64(op, bb64(f64::from_bits(bits))).is_nan());
    }
}

fn check_log_specials32(op: LogOp) {
    let mut pinf = f32::from_bits(INF32);
    let mut ninf = -pinf;
    assert!(eval_log32(op, bb32(0.0)) == ninf);
    assert!(eval_log32(op, bb32(-0.0)) == ninf);
    assert!(eval_log32(op, bb32(pinf)) == pinf);
    assert!(eval_log32(op, bb32(ninf)).is_nan());
    assert!(eval_log32(op, bb32(-1.0)).is_nan());
    for bits in LOG32_NAN_BITS {
        assert!(eval_log32(op, bb32(f32::from_bits(bits))).is_nan());
    }
}

fn check_sin_cos_bits(raw: f64) {
    let mut x = bb64(raw);
    let (s, c) = heme_math::sin_cos(x);
    let (ms, mc) = x.b_sin_cos();
    let mut ws = heme_math::sin(x).to_bits();
    let mut wc = heme_math::cos(x).to_bits();
    assert!(s.to_bits() == ws);
    assert!(c.to_bits() == wc);
    assert!(ms.to_bits() == ws);
    assert!(mc.to_bits() == wc);
}

fn check_sin_cos_neighbors(center: f64) {
    check_sin_cos_bits(center);
    let mut bits = center.to_bits();
    let mut mag = bits & 0x7fff_ffff_ffff_ffff;
    if mag >= 4 && mag <= 0x7fef_ffff_ffff_fffb {
        for d in 1..5 {
            check_sin_cos_bits(f64::from_bits(bits + d));
            check_sin_cos_bits(f64::from_bits(bits - d));
        }
    }
}

fn check_sin_cos32_bits(raw: f32) {
    let mut x = bb32(raw);
    let (s, c) = heme_math::single::sin_cos(x);
    let (ms, mc) = x.b_sin_cos();
    let mut ws = heme_math::single::sin(x).to_bits();
    let mut wc = heme_math::single::cos(x).to_bits();
    assert!(s.to_bits() == ws);
    assert!(c.to_bits() == wc);
    assert!(ms.to_bits() == ws);
    assert!(mc.to_bits() == wc);
}

fn check_sin_cos32_neighbors(center: f32) {
    check_sin_cos32_bits(center);
    let mut bits = center.to_bits();
    let mut mag = bits & 0x7fff_ffff;
    if mag >= 8 && mag <= 0x7f7f_fff7 {
        for d in 1u32..9 {
            check_sin_cos32_bits(f32::from_bits(bits + d));
            check_sin_cos32_bits(f32::from_bits(bits - d));
        }
    }
}

fn check_sin_cos32_band(center: u32, radius: u32) {
    for d in 0..radius {
        for b in [center - d, center + d] {
            check_sin_cos32_bits(f32::from_bits(b));
            check_sin_cos32_bits(f32::from_bits(b | SIGN32));
        }
    }
}

#[derive(Clone, Copy)]
enum MonoOp {
    Expm1,
    Tanh,
}

fn eval_mono64(op: MonoOp, x: f64) -> f64 {
    match op {
        MonoOp::Expm1 => heme_math::expm1(x),
        MonoOp::Tanh => heme_math::tanh(x),
    }
}

fn eval_mono32(op: MonoOp, x: f32) -> f32 {
    match op {
        MonoOp::Expm1 => heme_math::single::expm1(x),
        MonoOp::Tanh => heme_math::single::tanh(x),
    }
}

fn assert_tiny_id64(op: MonoOp, bits: u64) {
    assert!(eval_mono64(op, bb64(f64::from_bits(bits))).to_bits() == bits);
    assert!(eval_mono64(op, bb64(f64::from_bits(bits | SIGN64))).to_bits() == (bits | SIGN64));
}

fn assert_tiny_id32(op: MonoOp, bits: u32) {
    assert!(eval_mono32(op, bb32(f32::from_bits(bits))).to_bits() == bits);
    assert!(eval_mono32(op, bb32(f32::from_bits(bits | SIGN32))).to_bits() == (bits | SIGN32));
}

fn assert_mono_nan64(op: MonoOp) {
    for bad in [
        f64::NAN,
        -f64::NAN,
        f64::from_bits(0x7ff8_1234_5678_9abc),
        f64::from_bits(0xfff8_0000_0000_0001),
    ] {
        let mut x = bb64(bad);
        assert!(eval_mono64(op, x).is_nan());
        match op {
            MonoOp::Expm1 => {
                assert!(x.b_expm1().is_nan());
            }
            MonoOp::Tanh => {
                assert!(x.b_tanh().is_nan());
            }
        }
    }
}

fn assert_mono_nan32(op: MonoOp) {
    for bad in [
        f32::NAN,
        -f32::NAN,
        f32::from_bits(0x7fc0_1234),
        f32::from_bits(0xffc0_0001),
    ] {
        let mut x = bb32(bad);
        assert!(eval_mono32(op, x).is_nan());
        match op {
            MonoOp::Expm1 => {
                assert!(x.b_expm1().is_nan());
            }
            MonoOp::Tanh => {
                assert!(x.b_tanh().is_nan());
            }
        }
    }
}

// Zero-heap budget wrappers
fn exercise_all_heap_free(a: f32, b: f64) -> f64 {
    let mut ok32 = a.is_finite() && !a.is_nan() && !a.is_infinite();
    let mut ok64 = b.is_finite() && !b.is_nan() && !b.is_infinite();
    if ok32 && ok64 {
        (a.b_log2() as f64) + (a.b_log10() as f64) + b.b_log2() + b.b_log10()
    } else {
        -1.0
    }
}

fn exercise_new_math_heap_free(a: f32, b: f64) -> f64 {
    let mut x32 = a.b_atan()
        + a.b_tan()
        + a.b_asin()
        + a.b_acos()
        + a.trunc()
        + a.fract()
        + a.b_hypot(1.0)
        + a.copysign(-1.0);
    let mut x64 = b.b_atan()
        + b.b_tan()
        + b.b_asin()
        + b.b_acos()
        + b.trunc()
        + b.fract()
        + b.b_hypot(1.0)
        + b.copysign(-1.0);
    (x32 as f64) + x64
}

fn exercise_sin_cos32_heap_free(x: f32) -> (f32, f32) {
    heme_math::single::sin_cos(x)
}

fn exercise_expm1_tanh_heap_free(a: f32, b: f64) -> f64 {
    (a.b_expm1() as f64) + (a.b_tanh() as f64) + b.b_expm1() + b.b_tanh()
}

fn exercise_ln_heap_free(a: f32, b: f64) -> f64 {
    (a.b_ln() as f64) + b.b_ln()
}

fn exercise_tan_heap_free(a: f32, b: f64) -> f64 {
    (a.b_tan() as f64) + b.b_tan()
}

const CONST_BOOLS: [(&str, bool); 6] = [
    ("f32.is_finite(1)", f32::is_finite(1.0)),
    (
        "f32.is_infinite(inf)",
        f32::is_infinite(f32::from_bits(INF32)),
    ),
    ("f32.is_nan(qnan)", f32::is_nan(f32::from_bits(0x7fc0_0000))),
    ("f64.is_finite(1)", f64::is_finite(1.0)),
    (
        "f64.is_infinite(inf)",
        f64::is_infinite(f64::from_bits(INF64)),
    ),
    (
        "f64.is_nan(qnan)",
        f64::is_nan(f64::from_bits(0x7ff8_0000_0000_0000)),
    ),
];

fn const_bits64() -> [(&'static str, u64, u64); 40] {
    [
        (
            "f64.log2(1024)",
            heme_math::log2(1024.0).to_bits(),
            10.0f64.to_bits(),
        ),
        (
            "f64.log10(1000)",
            heme_math::log10(1000.0).to_bits(),
            3.0f64.to_bits(),
        ),
        (
            "f64.PI",
            std::f64::consts::PI.to_bits(),
            0x4009_21fb_5444_2d18,
        ),
        (
            "f64.TAU",
            std::f64::consts::TAU.to_bits(),
            0x4019_21fb_5444_2d18,
        ),
        (
            "f64.E",
            std::f64::consts::E.to_bits(),
            0x4005_bf0a_8b14_5769,
        ),
        ("f64.EPSILON", f64::EPSILON.to_bits(), 0x3cb0_0000_0000_0000),
        ("f64.exp2(adj)", const_exp2_64_adj(), 0x3fe6_a09e_667f_3bcd),
        (
            "f64.MAX",
            f64::from_bits(f64::MAX.to_bits()).to_bits(),
            0x7fef_ffff_ffff_ffff,
        ),
        (
            "f64.MIN",
            f64::from_bits(f64::MIN.to_bits()).to_bits(),
            0xffef_ffff_ffff_ffff,
        ),
        (
            "f64.MIN_POSITIVE",
            f64::from_bits(f64::MIN_POSITIVE.to_bits()).to_bits(),
            0x0010_0000_0000_0000,
        ),
        (
            "f64.HALF_PI",
            std::f64::consts::FRAC_PI_2.to_bits(),
            0x3ff9_21fb_5444_2d18,
        ),
        (
            "f64.INV_PI",
            std::f64::consts::FRAC_1_PI.to_bits(),
            0x3fd4_5f30_6dc9_c883,
        ),
        ("f64.tan(0)", heme_math::tan(0.0).to_bits(), 0),
        ("f64.acos(1)", heme_math::acos(1.0).to_bits(), 0),
        (
            "f64.trunc(-2.75)",
            f64::trunc(-2.75).to_bits(),
            (-2.0f64).to_bits(),
        ),
        (
            "f64.fract(-2.75)",
            f64::fract(-2.75).to_bits(),
            (-0.75f64).to_bits(),
        ),
        (
            "f64.hypot(3,4)",
            heme_math::hypot(3.0, 4.0).to_bits(),
            5.0f64.to_bits(),
        ),
        (
            "f64.copysign",
            f64::copysign(2.5, -1.0).to_bits(),
            (-2.5f64).to_bits(),
        ),
        (
            "f64.pow(2,1024)",
            heme_math::pow(2.0, 1024.0).to_bits(),
            f64::INFINITY.to_bits(),
        ),
        (
            "f64.pow(2,52)",
            heme_math::pow(2.0, 52.0).to_bits(),
            4503599627370496.0f64.to_bits(),
        ),
        (
            "f64.pow(10,22)",
            heme_math::pow(10.0, 22.0).to_bits(),
            1.0e22f64.to_bits(),
        ),
        (
            "f64.tan(small)",
            heme_math::tan(f64::from_bits(0x3e5f_ffff_ffff_ff9c)).to_bits(),
            0x3e5f_ffff_ffff_ff9f,
        ),
        (
            "f64.min",
            f64::min(2.0, -3.0).to_bits(),
            (-3.0f64).to_bits(),
        ),
        ("f64.max", f64::max(2.0, -3.0).to_bits(), 2.0f64.to_bits()),
        (
            "f64.pow(sky)",
            heme_math::pow(0.37, 0.6).to_bits(),
            0x3fe1_9f65_7344_9fc5,
        ),
        (
            "f64.pow(srgb)",
            heme_math::pow(0.5, 1.0 / 2.4).to_bits(),
            0x3fe7_f910_d768_cfb0,
        ),
        (
            "f64.pow(near1)",
            heme_math::pow(1.0 + f64::EPSILON, 3.196577e18).to_bits(),
            0x7fef_ffb4_e3ce_870f,
        ),
        (
            "f64.clamp",
            f64::clamp(9.0, 1.0, 5.0).to_bits(),
            5.0f64.to_bits(),
        ),
        (
            "f64.signum(-0)",
            f64::signum(-0.0).to_bits(),
            (-1.0f64).to_bits(),
        ),
        (
            "f64.rem_euclid",
            f64::rem_euclid(-7.0, 4.0).to_bits(),
            1.0f64.to_bits(),
        ),
        (
            "f64.rte(-0.5)",
            f64::round_ties_even(-0.5).to_bits(),
            SIGN64,
        ),
        (
            "f64.rte(<0.5)",
            f64::round_ties_even(f64::from_bits(0x3fdf_ffff_ffff_ffff)).to_bits(),
            0,
        ),
        (
            "f64.rte(1.5)",
            f64::round_ties_even(1.5).to_bits(),
            2.0f64.to_bits(),
        ),
        (
            "f64.rte(2.5)",
            f64::round_ties_even(2.5).to_bits(),
            2.0f64.to_bits(),
        ),
        (
            "f64.rte(-2.5)",
            f64::round_ties_even(-2.5).to_bits(),
            (-2.0f64).to_bits(),
        ),
        (
            "f64.rte(last)",
            f64::round_ties_even(4_503_599_627_370_495.5).to_bits(),
            4_503_599_627_370_496.0f64.to_bits(),
        ),
        ("f64.expm1(+0)", heme_math::expm1(0.0).to_bits(), 0),
        ("f64.expm1(-0)", heme_math::expm1(-0.0).to_bits(), SIGN64),
        ("f64.tanh(+0)", heme_math::tanh(0.0).to_bits(), 0),
        ("f64.tanh(-0)", heme_math::tanh(-0.0).to_bits(), SIGN64),
    ]
}

fn const_bits32() -> [(&'static str, u32, u32); 28] {
    [
        (
            "f32.log2(8)",
            heme_math::single::log2(8.0).to_bits(),
            3.0f32.to_bits(),
        ),
        (
            "f32.log10(1000)",
            heme_math::single::log10(1000.0).to_bits(),
            3.0f32.to_bits(),
        ),
        (
            "f32.MAX",
            f32::from_bits(f32::MAX.to_bits()).to_bits(),
            0x7f7f_ffff,
        ),
        (
            "f32.MIN",
            f32::from_bits(f32::MIN.to_bits()).to_bits(),
            0xff7f_ffff,
        ),
        (
            "f32.MIN_POSITIVE",
            f32::from_bits(f32::MIN_POSITIVE.to_bits()).to_bits(),
            0x0080_0000,
        ),
        (
            "f32.HALF_PI",
            std::f32::consts::FRAC_PI_2.to_bits(),
            0x3fc9_0fdb,
        ),
        (
            "f32.INV_PI",
            std::f32::consts::FRAC_1_PI.to_bits(),
            0x3ea2_f983,
        ),
        ("f32.tan(0)", heme_math::single::tan(0.0).to_bits(), 0),
        ("f32.acos(1)", heme_math::single::acos(1.0).to_bits(), 0),
        (
            "f32.trunc(-2.75)",
            f32::trunc(-2.75).to_bits(),
            (-2.0f32).to_bits(),
        ),
        (
            "f32.fract(-2.75)",
            f32::fract(-2.75).to_bits(),
            (-0.75f32).to_bits(),
        ),
        (
            "f32.hypot(3,4)",
            heme_math::single::hypot(3.0, 4.0).to_bits(),
            5.0f32.to_bits(),
        ),
        (
            "f32.copysign",
            f32::copysign(2.5, -1.0).to_bits(),
            (-2.5f32).to_bits(),
        ),
        (
            "f32.min",
            f32::min(2.0, -3.0).to_bits(),
            (-3.0f32).to_bits(),
        ),
        ("f32.max", f32::max(2.0, -3.0).to_bits(), 2.0f32.to_bits()),
        (
            "f32.rte(-0.5)",
            f32::round_ties_even(-0.5).to_bits(),
            SIGN32,
        ),
        (
            "f32.rte(<0.5)",
            f32::round_ties_even(f32::from_bits(0x3eff_ffff)).to_bits(),
            0,
        ),
        (
            "f32.rte(1.5)",
            f32::round_ties_even(1.5).to_bits(),
            2.0f32.to_bits(),
        ),
        (
            "f32.rte(2.5)",
            f32::round_ties_even(2.5).to_bits(),
            2.0f32.to_bits(),
        ),
        (
            "f32.rte(-2.5)",
            f32::round_ties_even(-2.5).to_bits(),
            (-2.0f32).to_bits(),
        ),
        (
            "f32.rte(last)",
            f32::round_ties_even(f32::from_bits(0x4aff_ffff)).to_bits(),
            8_388_608.0f32.to_bits(),
        ),
        (
            "f32.expm1(-0)",
            heme_math::single::expm1(-0.0).to_bits(),
            SIGN32,
        ),
        (
            "f32.expm1(tiny)",
            heme_math::single::expm1(f32::from_bits(0x337f_ffff)).to_bits(),
            0x337f_ffff,
        ),
        (
            "f32.expm1(sat)",
            heme_math::single::expm1(f32::from_bits(0xc18a_a123)).to_bits(),
            (-1.0f32).to_bits(),
        ),
        (
            "f32.expm1(max)",
            heme_math::single::expm1(f32::from_bits(0x42b1_7217)).to_bits(),
            0x7f7f_ff84,
        ),
        (
            "f32.tanh(-0)",
            heme_math::single::tanh(-0.0).to_bits(),
            SIGN32,
        ),
        (
            "f32.tanh(tiny)",
            heme_math::single::tanh(f32::from_bits(0x397f_ffff)).to_bits(),
            0x397f_ffff,
        ),
        (
            "f32.tanh(sat)",
            heme_math::single::tanh(f32::from_bits(0xc110_2cb4)).to_bits(),
            (-1.0f32).to_bits(),
        ),
    ]
}

fn const_ulp64() -> [(&'static str, f64, f64, u64); 2] {
    [
        (
            "f64.atan(1)",
            heme_math::atan(1.0),
            std::f64::consts::PI * 0.25,
            1,
        ),
        (
            "f64.asin(0.5)",
            heme_math::asin(0.5),
            std::f64::consts::PI / 6.0,
            1,
        ),
    ]
}

fn const_ulp32() -> [(&'static str, f32, f32, u32); 2] {
    [
        (
            "f32.atan(1)",
            heme_math::single::atan(1.0),
            std::f32::consts::PI * 0.25,
            1,
        ),
        (
            "f32.asin(0.5)",
            heme_math::single::asin(0.5),
            std::f32::consts::PI / 6.0,
            1,
        ),
    ]
}

fn const_exp2_64_adj() -> u64 {
    heme_math::exp2(f64::from_bits(0xbfdf_ffff_ffff_ffff)).to_bits()
}

fn const_exp64_neg15() -> u64 {
    heme_math::exp(-1.5).to_bits()
}

fn const_rt64() -> [(&'static str, MonoOp, f64, u64); 6] {
    [
        (
            "rt f64.expm1(-1.5)",
            MonoOp::Expm1,
            -1.5,
            heme_math::expm1(-1.5).to_bits(),
        ),
        (
            "rt f64.expm1(1e-12)",
            MonoOp::Expm1,
            1.0e-12,
            heme_math::expm1(1.0e-12).to_bits(),
        ),
        (
            "rt f64.expm1(1)",
            MonoOp::Expm1,
            1.0,
            heme_math::expm1(1.0).to_bits(),
        ),
        (
            "rt f64.expm1(max)",
            MonoOp::Expm1,
            f64::from_bits(0x4086_2e42_fefa_39ef),
            heme_math::expm1(f64::from_bits(0x4086_2e42_fefa_39ef)).to_bits(),
        ),
        (
            "rt f64.tanh(1)",
            MonoOp::Tanh,
            1.0,
            heme_math::tanh(1.0).to_bits(),
        ),
        (
            "rt f64.tanh(-1e-4)",
            MonoOp::Tanh,
            -1.0e-4,
            heme_math::tanh(-1.0e-4).to_bits(),
        ),
    ]
}

fn const_rt32() -> [(&'static str, MonoOp, f32, u32); 5] {
    [
        (
            "rt f32.expm1(1e-7)",
            MonoOp::Expm1,
            1.0e-7,
            heme_math::single::expm1(1.0e-7).to_bits(),
        ),
        (
            "rt f32.expm1(hi)",
            MonoOp::Expm1,
            f32::from_bits(0x3380_0000),
            heme_math::single::expm1(f32::from_bits(0x3380_0000)).to_bits(),
        ),
        (
            "rt f32.expm1(1)",
            MonoOp::Expm1,
            1.0,
            heme_math::single::expm1(1.0).to_bits(),
        ),
        (
            "rt f32.tanh(1)",
            MonoOp::Tanh,
            1.0,
            heme_math::single::tanh(1.0).to_bits(),
        ),
        (
            "rt f32.tanh(hi)",
            MonoOp::Tanh,
            f32::from_bits(0x3980_0000),
            heme_math::single::tanh(f32::from_bits(0x3980_0000)).to_bits(),
        ),
    ]
}

fn const_sin_cos64() -> [(f64, f64); 7] {
    [
        heme_math::sin_cos(1.25),
        heme_math::sin_cos(-0.0),
        heme_math::sin_cos(-1.0e12),
        heme_math::sin_cos(f64::from_bits(0x402d_463d_05f4_94ba)),
        heme_math::sin_cos(f64::from_bits(0x4173_9b4a_1946_9cca)),
        heme_math::sin_cos(f64::from_bits(0x3fe9_21fb_5444_2d16)),
        heme_math::sin_cos(f64::from_bits(0x418f_ffff_f6e8_7b9a)),
    ]
}

fn const_sin_cos32() -> [(f32, f32); 4] {
    [
        heme_math::single::sin_cos(1.25),
        heme_math::single::sin_cos(-0.0),
        heme_math::single::sin_cos(f32::from_bits(0x8000_0001)),
        heme_math::single::sin_cos(-1.0e10),
    ]
}

#[derive(Clone, Copy)]
enum TrigFn {
    Sin,
    Cos,
}

const CODY_WAITE64_VECS: [(TrigFn, u64, u64); 6] = [
    (TrigFn::Sin, 0x418b_951f_1572_eba5, 0xbc5f_54f5_227a_4e84),
    (TrigFn::Sin, 0x417b_951f_1572_eba5, 0x3c4f_54f5_227a_4e84),
    (TrigFn::Cos, 0x416b_951f_1572_eba5, 0xbc3f_54f5_227a_4e84),
    (TrigFn::Cos, 0x415d_3ecc_e1f2_8274, 0xbcad_49a4_1d0b_3b67),
    (TrigFn::Cos, 0x4139_eb71_48f3_54d6, 0xbc8d_0afa_32c6_46ca),
    (TrigFn::Sin, 0x4143_9c6f_d678_05a7, 0xbcb9_88ef_e18f_f83f),
];

const TRIG64_ULP_VECS: [(u64, u64, u64); 22] = [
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
    // Adjacent f64s straddling |h1| = 2^-15 at q = 42_722_829 (largest |q| with |x| < 2^26 near 2^-15).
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

const LOG64_NAN_BITS: [u64; 6] = [
    0x8000_0000_0000_0001,
    0xffef_ffff_ffff_ffff,
    0x7ff8_0000_0000_0000,
    0xfff8_0000_0000_0000,
    0x7ff0_0000_0000_0001,
    0xfff0_0000_0000_0001,
];

const LOG32_NAN_BITS: [u32; 5] = [
    0x8000_0001,
    0x7fc0_0000,
    0xffc0_0000,
    0x7f80_0001,
    0xff80_0001,
];

const EXP2_64_ULP_VECS: [(u64, u64); 18] = [
    // Adding 1.0 + r before the tail once produced 0x3fed7c910c466fed (2 ulp).
    (0xbfbe_3619_9780_baa6, 0x3fed_7c91_0c46_6feb),
    (0x3fdf_fffb_ce42_1742, 0x3ff6_a09d_5f5c_6e02),
    (0x3fdf_fffb_ce42_1806, 0x3ff6_a09d_5f5c_6e32),
    (0xbfdb_1d00_7bf4_c594, 0x3fe7_db73_ab44_0ea1),
    (0xbfdf_ffff_ffff_ffff, 0x3fe6_a09e_667f_3bcd),
    (0xbfe0_0000_0000_0000, 0x3fe6_a09e_667f_3bcd),
    (0xbfe0_0000_0000_0001, 0x3fe6_a09e_667f_3bcc),
    (0x3fdf_ffff_ffff_ffff, 0x3ff6_a09e_667f_3bcc),
    (0x3fe0_0000_0000_0000, 0x3ff6_a09e_667f_3bcd),
    (0x3fe0_0000_0000_0001, 0x3ff6_a09e_667f_3bcd),
    (0xc08f_f0f1_b0cc_bc06, 0x000e_be48_8623_37bf),
    (0xc08f_f400_0000_0000, 0x000b_504f_333f_9de6),
    (0xc08f_f000_0000_0001, 0x000f_ffff_ffff_fe9d),
    (0xc090_c999_9999_999a, 0x0000_0000_0000_0001),
    (0xc090_ca00_0000_0000, 0x0000_0000_0000_0001),
    (0xc090_cbff_ffff_ffff, 0x0000_0000_0000_0001),
    (0x408f_ffff_ffff_ffff, 0x7fef_ffff_ffff_fd3a),
    (0x408f_ff33_3333_3333, 0x7fed_db68_0117_aa8e),
];

const EXP64_ULP_VECS: [(u64, u64); 10] = [
    (0xc069_1342_6d6e_8584, 0x2dd8_2102_b4e9_6810),
    (0xc084_8c0e_34d5_ef4e, 0x04a5_6092_2d82_a138),
    (0xc082_556e_8f56_b42d, 0x0b08_4546_f72b_4f5c),
    (0x4075_8cb9_8cbd_05ac, 0x5f05_9f64_595d_853f),
    (0xbfd6_2e42_fefa_39ef, 0x3fe6_a09e_667f_3bcd),
    (0x3fd6_2e42_fefa_39ef, 0x3ff6_a09e_667f_3bcc),
    (0xc086_2400_0000_0000, 0x000e_6cf6_d088_97ac),
    (0xc087_4400_0000_0000, 0x0000_0000_0000_0001),
    (0x4086_2e42_fefa_39ef, 0x7fef_ffff_ffff_ff2a),
    (0x4086_2e42_fefa_39ee, 0x7fef_ffff_ffff_fb2a),
];

const POW64_EXACT_VECS: [(u64, u64, u64); 41] = [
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
    (0x7fef_ffff_ffff_ffff, 0x3ff0_0418_9374_bc6a, INF64),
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
    (0x3ff0_0000_0000_0001, 0x43ff_ffff_ffff_ffff, INF64),
    (0x3ff0_0000_0000_0001, 0x4400_0000_0000_0000, INF64),
    (0x3fef_ffff_ffff_ffff, 0x43ff_ffff_ffff_ffff, 0),
    (0x3fef_ffff_ffff_ffff, 0xc400_0000_0000_0000, INF64),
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

const EXPM1_64_VECS: [(u64, u64); 36] = [
    (0x3c9c_d2b2_97d8_89bc, 0x3c9c_d2b2_97d8_89bc),
    (0xbc9c_d2b2_97d8_89bc, 0xbc9c_d2b2_97d8_89bc),
    (0x3d71_9799_812d_ea11, 0x3d71_9799_812d_f3bd),
    (0xbd71_9799_812d_ea11, 0xbd71_9799_812d_e065),
    (0x3e45_798e_e230_8c3a, 0x3e45_798e_e3fd_b764),
    (0xbe45_798e_e230_8c3a, 0xbe45_798e_e063_6111),
    (0x3f1a_36e2_eb1c_432d, 0x3f1a_3738_d213_7388),
    (0xbf1a_36e2_eb1c_432d, 0xbf1a_368d_059c_5f9d),
    (0x3f84_7ae1_47ae_147b, 0x3f84_952e_9791_133f),
    (0xbf84_7ae1_47ae_147b, 0xbf84_60c0_b518_c09f),
    (0x3fb9_9999_9999_999a, 0x3fba_ec7b_35a0_0d3a),
    (0xbfb9_9999_9999_999a, 0xbfb8_5c93_3156_a62c),
    (0x3fd6_2e42_fefa_39ef, 0x3fda_8279_99fc_ef32),
    (0xbfd6_2e42_fefa_39ef, 0xbfd2_bec3_3301_8867),
    (0x3fe0_0000_0000_0000, 0x3fe4_c253_1c3c_0d38),
    (0xbfe0_0000_0000_0000, 0xbfd9_2e9a_0720_d3ec),
    (0x3fe6_2e42_fefa_39ef, 0x3ff0_0000_0000_0000),
    (0xbfe6_2e42_fefa_39ef, 0xbfe0_0000_0000_0000),
    (0x3ff0_0000_0000_0000, 0x3ffb_7e15_1628_aed3),
    (0xbff0_0000_0000_0000, 0xbfe4_3a54_e4e9_8864),
    (0x3ff0_a2b2_3f3b_ab73, 0x3ffd_413c_ccfe_7798),
    (0xbff0_a2b2_3f3b_ab73, 0xbfe4_afb0_ccc0_6219),
    (0x4000_0000_0000_0000, 0x4019_8e64_b8d4_ddae),
    (0xc000_0000_0000_0000, 0xbfeb_ab55_5710_1f8d),
    (0x4024_0000_0000_0000, 0x40d5_825d_cf95_0560),
    (0xc024_0000_0000_0000, 0xbfef_ffa0_ca19_2a6e),
    (0x403e_0000_0000_0000, 0x42a3_7047_0aec_26ed),
    (0xc03e_0000_0000_0000, 0xbfef_ffff_ffff_fcb5),
    (0xc042_b708_8723_20e1, 0xbfef_ffff_ffff_ffff),
    (0xc042_b708_8723_20e2, 0xbff0_0000_0000_0000),
    (0x4044_0000_0000_0000, 0x438a_220d_3979_72eb),
    (0x4059_0000_0000_0000, 0x48f3_494a_9b17_1bf5),
    (0x407f_4000_0000_0000, 0x6d04_5ba2_a9f7_e439),
    (0x4086_2800_0000_0000, 0x7fdd_422d_2be5_dc9b),
    (0x4086_2e42_fefa_39ee, 0x7fef_ffff_ffff_fb2a),
    (0x4086_2e42_fefa_39ef, 0x7fef_ffff_ffff_ff2a),
];

const EXPM1_32_VECS: [(u32, u32); 18] = [
    (0x33d6_bf95, 0x33d6_bf96),
    (0xb3d6_bf95, 0xb3d6_bf94),
    (0x38d1_b717, 0x38d1_b9c6),
    (0xb8d1_b717, 0xb8d1_b468),
    (0x3c23_d70a, 0x3c24_a974),
    (0xbc23_d70a, 0xbc23_0605),
    (0x3f00_0000, 0x3f26_1299),
    (0xbf00_0000, 0xbec9_74d0),
    (0x3f80_0000, 0x3fdb_f0a9),
    (0xbf80_0000, 0xbf21_d2a7),
    (0x4000_0000, 0x40cc_7326),
    (0xc000_0000, 0xbf5d_5aab),
    (0x4170_0000, 0x4a47_8661),
    (0xc170_0000, 0xbf7f_fffb),
    (0xc18a_a122, 0xbf7f_ffff),
    (0xc18a_a123, 0xbf80_0000),
    (0x42b0_0000, 0x7ef8_82b7),
    (0x42b1_7217, 0x7f7f_ff84),
];

const EXPM1_64_BASES: [u64; 10] = [
    0x3c90_0000_0000_0000,
    0xbc90_0000_0000_0000,
    0x3fd6_2e42_fefa_39ef,
    0xbfd6_2e42_fefa_39ef,
    0x3ff0_a2b2_3f3b_ab73,
    0xbff0_a2b2_3f3b_ab73,
    0xc042_b708_8723_20e2,
    0xc043_687a_9f1a_f2b1,
    0x4043_687a_9f1a_f2b1,
    0x4086_2e42_fefa_39ef,
];

const EXPM1_32_BASES: [u32; 9] = [
    0x3380_0000,
    0xb380_0000,
    0x33b5_04f4,
    0xb3b5_04f4,
    0x3eb1_7218,
    0xbeb1_7218,
    0x418a_a123,
    0xc18a_a123,
    0x42b1_7217,
];

const TANH_64_VECS: [(u64, u64); 19] = [
    (0x3e45_798e_e230_8c3a, 0x3e45_798e_e230_8c3a),
    (0x3f1a_36e2_eb1c_432d, 0x3f1a_36e2_e9a4_f662),
    (0x3f84_7ae1_47ae_147b, 0x3f84_7ab4_8ae4_595e),
    (0x3fb9_9999_9999_999a, 0x3fb9_83d7_795f_413a),
    (0x3fc6_2e42_fefa_39ef, 0x3fc5_f619_980c_4337),
    (0x3fd0_0000_0000_0000, 0x3fcf_597e_a69a_1c86),
    (0x3fd6_2e42_fefa_39ef, 0x3fd5_5555_5555_5555),
    (0x3fe0_0000_0000_0000, 0x3fdd_9353_d756_8af3),
    (0x3fe1_93ea_7aad_030a, 0x3fdf_ffff_ffff_ffff),
    (0x3fe6_2e42_fefa_39ef, 0x3fe3_3333_3333_3333),
    (0x3ff0_0000_0000_0000, 0x3fe8_5efa_b514_f394),
    (0x3ff0_a2b2_3f3b_ab73, 0x3fe8_e38e_38e3_8e39),
    (0x4000_0000_0000_0000, 0x3fee_d950_5e1b_c3d4),
    (0x4024_0000_0000_0000, 0x3fef_ffff_fdc9_6f35),
    (0x402e_0000_0000_0000, 0x3fef_ffff_ffff_f96a),
    (0x4033_0000_0000_0000, 0x3fef_ffff_ffff_ffff),
    (0x4033_0fc1_931f_09c9, 0x3fef_ffff_ffff_ffff),
    (0x4033_0fc1_931f_09ca, 0x3ff0_0000_0000_0000),
    (0x4034_0000_0000_0000, 0x3ff0_0000_0000_0000),
];

const TANH_32_VECS: [(u32, u32); 9] = [
    (0x3c23_d70a, 0x3c23_d5a4),
    (0x3e80_0000, 0x3e7a_cbf5),
    (0x3f00_0000, 0x3eec_9a9f),
    (0x3f80_0000, 0x3f42_f7d6),
    (0x4000_0000, 0x3f76_ca83),
    (0x40a0_0000, 0x3f7f_fa0d),
    (0x4110_0000, 0x3f7f_ffff),
    (0x4110_2cb3, 0x3f7f_ffff),
    (0x4110_2cb4, 0x3f80_0000),
];

const TANH_64_BASES: [u64; 7] = [
    0x3e30_0000_0000_0000,
    0x3fc6_2e42_fefa_39ef,
    0x3fd6_2e42_fefa_39ef,
    0x3fe0_a2b2_3f3b_ab73,
    0x3fe1_93ea_7aad_030a,
    0x4033_0fc1_931f_09ca,
    0x4034_0000_0000_0000,
];

const TANH_32_BASES: [u32; 5] = [
    0x3980_0000,
    0x39b8_9ba3,
    0x3e31_7218,
    0x3eb1_7218,
    0x4110_2cb4,
];

// Deterministic and boundary tests
#[test]
fn f64_sin_and_cos_and_f32_cos_preserve_accuracy_on_large_cody_waite_and_cancellation_angles() {
    assert!(heme_math::sin(0.0).to_bits() == 0);
    assert!(heme_math::sin(-0.0).to_bits() == SIGN64);
    assert!(heme_math::cos(0.0) == 1.0);
    assert!(heme_math::cos(-0.0) == 1.0);
    let mut pi: f64 = 3.141_592_653_589_793;
    assert_near64(heme_math::sin(pi), 1.224_646_799_147_353_2e-16, 1e-14);
    assert_near64(heme_math::cos(pi), -1.0, 1e-14);
    let mut max_f64 = f64::from_bits(0x7fef_ffff_ffff_ffff);
    let mut large_rows: [(f64, f64, f64); 7] = [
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
    for (x, want_s, want_c) in large_rows {
        let mut s = heme_math::sin(x);
        let mut c = heme_math::cos(x);
        assert_near64(s, want_s, 1e-14);
        assert_near64(c, want_c, 1e-14);
        assert!(heme_math::sin(-x) == -s);
        assert!(heme_math::cos(-x) == c);
        assert_near64(s * s + c * c, 1.0, 1e-14);
    }
    // Ng's worst-case f64 near a multiple of pi/2 (61 bits of cancellation).
    let mut ng = f64::from_bits(0x7506_ac5b_262c_a1ff);
    assert_near64(heme_math::sin(ng), 1.0, 1e-14);
    assert!((heme_math::cos(ng) - (-4.687_165_924_254_627_7e-19)).abs() <= 1.0e-32);
    let mut inf = f64::from_bits(INF64);
    for bad in [0.0f64 / 0.0, inf, -inf] {
        assert!(heme_math::sin(bad).is_nan());
        assert!(heme_math::cos(bad).is_nan());
    }
    // High-cancellation Cody-Waite angles below 2^26 (full-precision HALF_PI_4).
    for (which, xbits, want_bits) in CODY_WAITE64_VECS {
        let mut x = f64::from_bits(xbits);
        match which {
            TrigFn::Sin => {
                assert!(heme_math::sin(x).to_bits() == want_bits);
            }
            TrigFn::Cos => {
                assert!(heme_math::cos(x).to_bits() == want_bits);
            }
        }
    }
    assert!(
        heme_math::sin(-f64::from_bits(0x418b_951f_1572_eba5)).to_bits() == 0x3c5f_54f5_227a_4e84
    );
    assert!(
        heme_math::cos(-f64::from_bits(0x416b_951f_1572_eba5)).to_bits() == 0xbc3f_54f5_227a_4e84
    );
    // Power-of-two boundary band (former 3-ULP cos/sin regressions), primary/pi/4 cutoff,
    // +/-2^-15 cancellation fallback, and runtime signed-zero parity.
    for z in [0.0f64, -0.0] {
        let mut bz = bb64(z);
        assert!(heme_math::sin(bz).to_bits() == z.to_bits());
        assert!(heme_math::cos(bz).to_bits() == (1.0f64).to_bits());
    }
    for (xbits, ref_s, ref_c) in TRIG64_ULP_VECS {
        let mut x = bb64(f64::from_bits(xbits));
        let mut nx = bb64(f64::from_bits(xbits ^ SIGN64));
        let mut s = heme_math::sin(x);
        let mut c = heme_math::cos(x);
        assert_ulp64(s, f64::from_bits(ref_s), 1);
        assert_ulp64(c, f64::from_bits(ref_c), 1);
        assert!(heme_math::sin(nx).to_bits() == (s.to_bits() ^ SIGN64));
        assert!(heme_math::cos(nx).to_bits() == c.to_bits());
        check_sin_cos_bits(x);
        check_sin_cos_bits(nx);
    }
    assert_ulp32(
        heme_math::single::cos(f32::from_bits(0x6f79_be45)),
        f32::from_bits(0xb0dd_eea9),
        1,
    );
}

#[test]
fn f64_log2_and_log10_are_exact_on_powers_of_2_and_10_and_handle_ieee_754_specials() {
    assert!((1.0f64).b_log2().to_bits() == 0);
    assert!(heme_math::log2(1024.0) == 10.0);
    for (x, want) in [
        (2.0f64, 1.0f64),
        (8.0, 3.0),
        (1024.0, 10.0),
        (0.5, -1.0),
        (0.125, -3.0),
    ] {
        assert!(x.b_log2() == want);
    }
    for shift in 0..52 {
        assert!(f64::from_bits(1 << shift).b_log2() == (((shift as i64) - 1074) as f64));
    }
    for be in 1..2047 {
        assert!(f64::from_bits(be << 52).b_log2() == (((be as i64) - 1023) as f64));
    }
    let mut log2_rows: [(f64, f64); 8] = [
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
    for (x, want) in log2_rows {
        assert_near64(x.b_log2(), want, 1e-15);
    }
    assert!(f64::from_bits(0x000f_ffff_ffff_ffff).b_log2() == -1022.0);
    assert!(f64::from_bits(0x7fef_ffff_ffff_ffff).b_log2() == 1024.0);
    check_log_specials64(LogOp::Log2);

    assert!((1.0f64).b_log10().to_bits() == 0);
    let mut p10: f64 = 1.0;
    for n in 0..23 {
        assert!(p10.b_log10() == (n as f64));
        p10 = p10 * 10.0;
    }
    let mut pow10_rows: [(f64, f64); 9] = [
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
    for (x, want) in pow10_rows {
        assert!(heme_math::log10(x) == want);
    }
    assert_near64(20.0 * (0.5f64).b_log10(), -6.020_599_913_279_624, 1e-14);
    let mut log10_rows: [(f64, f64); 9] = [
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
    for (x, want) in log10_rows {
        assert_near64(x.b_log10(), want, 1e-15);
    }
    check_log_specials64(LogOp::Log10);
}

#[test]
fn f32_log2_and_log10_are_exact_on_powers_of_2_and_10_and_logs_satisfy_ln_identities() {
    assert!((1.0f32).b_log2().to_bits() == 0);
    assert!((1.0f32).b_log10().to_bits() == 0);
    assert!(heme_math::single::log2(1024.0) == 10.0);
    for (x, want) in [(2.0f32, 1.0f32), (8.0, 3.0), (1024.0, 10.0)] {
        assert!(x.b_log2() == want);
    }
    for shift in 0u32..23 {
        assert!(f32::from_bits(1 << shift).b_log2() == (((shift as i32) - 149) as f32));
    }
    for be in 1u32..255 {
        assert!(f32::from_bits(be << 23).b_log2() == (((be as i32) - 127) as f32));
    }
    let mut p10: f32 = 1.0;
    for n in 0u32..11 {
        assert!(p10.b_log10() == (n as f32));
        p10 *= 10.0;
    }
    let mut min_sub = f32::from_bits(1);
    let mut max_sub = f32::from_bits(0x007f_ffff);
    let mut max_val = f32::from_bits(0x7f7f_ffff);
    assert!(min_sub.b_log2() == -149.0);
    assert_near32((3.0f32).b_log2(), 1.584_962_5, 1e-6);
    assert_near32(max_sub.b_log2(), -126.0, 1e-6);
    assert_near32(max_val.b_log2(), 128.0, 1e-6);
    assert_near32(20.0 * (0.5f32).b_log10(), -6.020_6, 1e-5);
    let mut log10_rows: [(f32, f32); 8] = [
        (0.1, -1.0),
        (0.01, -2.0),
        (0.001, -3.0),
        (1.0e-38, -38.0),
        (1.0e38, 38.0),
        (2.0, 0.301_03),
        (min_sub, -44.853_47),
        (max_val, 38.531_84),
    ];
    for (x, want) in log10_rows {
        assert_near32(x.b_log10(), want, 1e-6);
    }
    check_log_specials32(LogOp::Log2);
    check_log_specials32(LogOp::Log10);

    let mut ln2 = heme_math::ln(2.0);
    let mut ln10 = heme_math::ln(10.0);
    for i in 1u32..80 {
        let mut x = (i as f64) * 0.37;
        assert_near64(x.b_log2(), x.b_ln() / ln2, 1e-14);
        assert_near64(x.b_log10(), x.b_ln() / ln10, 1e-14);
        assert_near64((2.0f64).b_pow(x.b_log2()), x, 1e-13);
        let mut xf = (x as f32);
        assert_near32(xf.b_log2(), (x.b_log2() as f32), 1e-6);
        assert_near32(xf.b_log10(), (x.b_log10() as f32), 1e-6);
    }
    let mut res = exercise_all_heap_free(bb32(16.0), bb64(100.0));
    assert_near64(
        res,
        4.0 + 1.204_119_982_655_924_8 + 6.643_856_189_774_724 + 2.0,
        1e-6,
    );
    let mut ln_res = exercise_ln_heap_free(bb32(3.5), bb64(12.25));
    assert_near64(ln_res, 3.758_288_905_486_104, 1e-6);
}

#[test]
fn f64_and_f32_constants_finite_limits_pi_fractions_and_const_eval_match_exact_bits() {
    for (label, ok) in CONST_BOOLS {
        assert_msg(ok, label);
    }
    for (label, got, want) in const_bits64() {
        assert_msg(got == want, label);
    }
    for (label, got, want) in const_bits32() {
        assert_msg(got == want, label);
    }
    for (label, got, want, max_ulp) in const_ulp64() {
        assert_msg(ulp64(got, want) <= max_ulp, label);
    }
    for (label, got, want, max_ulp) in const_ulp32() {
        assert_msg(ulp32(got, want) <= max_ulp, label);
    }
    assert_msg(
        heme_math::exp2(bb64(f64::from_bits(0xbfdf_ffff_ffff_ffff))).to_bits()
            == const_exp2_64_adj(),
        "rt f64.exp2(adj)",
    );
    assert_msg(
        heme_math::exp(bb64(-1.5)).to_bits() == const_exp64_neg15(),
        "rt f64.exp(-1.5)",
    );
    for (label, op, arg, want) in const_rt64() {
        assert_msg(eval_mono64(op, bb64(arg)).to_bits() == want, label);
    }
    for (label, op, arg, want) in const_rt32() {
        assert_msg(eval_mono32(op, bb32(arg)).to_bits() == want, label);
    }

    assert!(f64::NAN.is_nan());
    assert!(f64::NAN.to_bits() == 0x7ff8_0000_0000_0000);
    assert!(f64::INFINITY.is_infinite());
    assert!(f64::INFINITY > 0.0);
    assert!(f64::NEG_INFINITY.is_infinite());
    assert!(f64::NEG_INFINITY < 0.0);
    assert!(1.0 + f64::EPSILON > 1.0);
    assert!(1.0 + f64::EPSILON * 0.5 == 1.0);
    assert!(bb64(std::f64::consts::FRAC_PI_2) * 2.0 == std::f64::consts::PI);
    assert_near64(
        bb64(std::f64::consts::FRAC_1_PI) * std::f64::consts::PI,
        1.0,
        1e-15,
    );
    let mut c32_bits: [(f32, u32); 5] = [
        (std::f32::consts::PI, 0x4049_0fdb),
        (std::f32::consts::TAU, 0x40c9_0fdb),
        (std::f32::consts::E, 0x402d_f854),
        (f32::EPSILON, 0x3400_0000),
        (f32::NAN, 0x7fc0_0000),
    ];
    for (v, wb) in c32_bits {
        assert!(v.to_bits() == wb);
    }
    assert!(f32::NAN.is_nan());
    assert!(f32::INFINITY.is_infinite());
    assert!(f32::INFINITY > 0.0);
    assert!(f32::NEG_INFINITY.is_infinite());
    assert!(f32::NEG_INFINITY < 0.0);
    assert!(1.0 + f32::EPSILON > 1.0);
    assert!(1.0 + f32::EPSILON * 0.5 == 1.0);
    assert!(bb32(std::f32::consts::FRAC_PI_2) * 2.0 == std::f32::consts::PI);
    assert!((bb32(std::f32::consts::FRAC_1_PI) * std::f32::consts::PI - 1.0).abs() <= 1e-6);

    let mut max64 = bb64(f64::MAX);
    let mut min64 = bb64(f64::MIN);
    let mut mp64 = bb64(f64::MIN_POSITIVE);
    for v in [max64, min64, mp64, mp64 / 2.0] {
        assert!(v.is_finite());
    }
    for (v, wb) in [
        (max64, 0x7fef_ffff_ffff_ffffu64),
        (min64, 0xffef_ffff_ffff_ffff),
        (mp64, 0x0010_0000_0000_0000),
        (mp64 / 2.0, 0x0008_0000_0000_0000),
    ] {
        assert!(v.to_bits() == wb);
    }
    assert!(min64 == -max64);
    assert!(min64 < 0.0);
    assert!(max64 > 0.0);
    assert!(max64.to_bits() + 1 == f64::INFINITY.to_bits());
    assert!(min64.to_bits() + 1 == f64::NEG_INFINITY.to_bits());
    assert!(mp64 / 2.0 > 0.0);
    assert!(mp64 / 2.0 < mp64);
    assert!(((mp64.to_bits() - 1) & 0x7ff0_0000_0000_0000) == 0);

    let mut max32 = bb32(f32::MAX);
    let mut min32 = bb32(f32::MIN);
    let mut mp32 = bb32(f32::MIN_POSITIVE);
    for v in [max32, min32, mp32, mp32 / 2.0] {
        assert!(v.is_finite());
    }
    for (v, wb) in [
        (max32, 0x7f7f_ffffu32),
        (min32, 0xff7f_ffff),
        (mp32, 0x0080_0000),
        (mp32 / 2.0, 0x0040_0000),
    ] {
        assert!(v.to_bits() == wb);
    }
    assert!(min32 == -max32);
    assert!(min32 < 0.0);
    assert!(max32 > 0.0);
    assert!(max32.to_bits() + 1 == f32::INFINITY.to_bits());
    assert!(min32.to_bits() + 1 == f32::NEG_INFINITY.to_bits());
    assert!(mp32 / 2.0 > 0.0);
    assert!(mp32 / 2.0 < mp32);
    assert!(((mp32.to_bits() - 1) & 0x7f80_0000) == 0);
    assert!(exercise_new_math_heap_free(bb32(0.5), bb64(0.5)).is_finite());
}

#[test]
fn f64_and_f32_inverse_trig_and_atan2_cover_boundaries_and_1_ulp_vectors() {
    let mut inf = f64::from_bits(INF64);
    let mut a2_bits: [(f64, f64, u64); 6] = [
        (-0.0, 1.0, SIGN64),
        (0.0, 1.0, 0),
        (-0.0, inf, SIGN64),
        (-1.0, inf, SIGN64),
        (1.0, inf, 0),
        (-1.0e-320, 1.0e300, SIGN64),
    ];
    for (y, x, wb) in a2_bits {
        assert!(heme_math::atan2(y, x).to_bits() == wb);
    }
    assert_ulp64(heme_math::atan2(-0.0, -1.0), -std::f64::consts::PI, 1);
    assert_ulp64(heme_math::atan2(0.0, -1.0), std::f64::consts::PI, 1);
    assert!(heme_math::single::atan2(-0.0, 1.0).to_bits() == SIGN32);

    let mut sub64 = f64::from_bits(1);
    for (g, wb) in [
        ((0.0f64).b_atan(), 0u64),
        ((-0.0f64).b_atan(), SIGN64),
        ((0.0f64).b_asin(), 0),
        ((-0.0f64).b_asin(), SIGN64),
        ((1.0f64).b_acos(), 0),
    ] {
        assert!(g.to_bits() == wb);
    }
    assert!(sub64.b_atan() == sub64);
    assert!((-sub64).b_atan() == -sub64);
    assert!(sub64.b_asin() == sub64);
    assert!((-sub64).b_asin() == -sub64);
    let mut ulp_rows64: [(f64, f64); 17] = [
        (
            (0.414_332f64).b_atan(),
            f64::from_bits(0x3fd9_23a3_5354_3fa0),
        ),
        ((0.4375f64).b_atan(), f64::from_bits(0x3fda_64ee_c3cc_23fd)),
        ((1.0f64).b_atan(), f64::from_bits(0x3fe9_21fb_5444_2d18)),
        (
            (3.0f64).sqrt().b_atan(),
            f64::from_bits(0x3ff0_c152_382d_7365),
        ),
        (f64::INFINITY.b_atan(), std::f64::consts::PI * 0.5),
        (f64::NEG_INFINITY.b_atan(), -std::f64::consts::PI * 0.5),
        ((0.5f64).b_asin(), f64::from_bits(0x3fe0_c152_382d_7366)),
        ((-0.5f64).b_asin(), -f64::from_bits(0x3fe0_c152_382d_7366)),
        (
            (0.999_999_999_999f64).b_asin(),
            f64::from_bits(0x3ff9_21f9_d8a5_3c2f),
        ),
        ((1.0f64).b_asin(), std::f64::consts::PI * 0.5),
        ((-1.0f64).b_asin(), -std::f64::consts::PI * 0.5),
        ((-1.0f64).b_acos(), std::f64::consts::PI),
        ((0.0f64).b_acos(), std::f64::consts::PI * 0.5),
        ((-0.0f64).b_acos(), std::f64::consts::PI * 0.5),
        ((0.5f64).b_acos(), f64::from_bits(0x3ff0_c152_382d_7366)),
        (
            (0.999_999_999_999f64).b_acos(),
            f64::from_bits(0x3eb7_b9ef_0e8f_28a8),
        ),
        (
            (-0.999_999_999_999f64).b_acos(),
            f64::from_bits(0x4009_21fa_9674_b4a4),
        ),
    ];
    for (g, w) in ulp_rows64 {
        assert_ulp64(g, w, 1);
    }
    assert!(f64::NAN.b_atan().is_nan());
    assert!(f64::from_bits(0x7ff0_0000_0000_0001).b_atan().is_nan());
    for bad in [
        1.0 + f64::EPSILON,
        -1.0 - f64::EPSILON,
        2.0,
        -2.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        assert!(bb64(bad).b_asin().is_nan());
        assert!(bb64(bad).b_acos().is_nan());
    }
    for (g, wb) in [
        ((0.0f32).b_atan(), 0u32),
        ((-0.0f32).b_atan(), SIGN32),
        ((0.0f32).b_asin(), 0),
        ((-0.0f32).b_asin(), SIGN32),
        ((1.0f32).b_acos(), 0),
    ] {
        assert!(g.to_bits() == wb);
    }
    assert_ulp32((1.0f32).b_atan(), std::f32::consts::PI * 0.25, 1);
    assert_ulp32(f32::INFINITY.b_atan(), std::f32::consts::PI * 0.5, 1);
    assert_ulp32(f32::NEG_INFINITY.b_atan(), -std::f32::consts::PI * 0.5, 1);
    assert_ulp32((-1.0f32).b_acos(), std::f32::consts::PI, 1);
    for v in [
        f32::NAN.b_atan(),
        (1.5f32).b_asin(),
        (-1.5f32).b_acos(),
        f32::INFINITY.b_asin(),
        f32::NEG_INFINITY.b_acos(),
        f32::NAN.b_asin(),
    ] {
        assert!(v.is_nan());
    }

    for i in 0..99 {
        let mut x = -0.98 + (i as f64) * 0.02;
        let mut s = x.b_asin();
        let mut c = x.b_acos();
        assert!((-x).b_asin() == -s);
        assert_near64(s + c, std::f64::consts::PI * 0.5, 1e-15);
        assert_near64(s.b_sin(), x, 1e-15);
        assert_near64(c.b_cos(), x, 1e-15);
        let mut tv = x * 5.0;
        let mut av = tv.b_atan();
        assert!((-tv).b_atan() == -av);
        assert_near64(av.b_tan(), tv, 1e-14);
    }
    assert!(
        bb64(f64::from_bits(0x3e5f_ffff_ffff_ffff))
            .b_asin()
            .to_bits()
            == 0x3e60_0000_0000_0000
    );
}

#[test]
fn f64_and_f32_tan_match_1_ulp_reference_vectors() {
    assert!((0.0f64).b_tan().to_bits() == 0);
    assert!((-0.0f64).b_tan().to_bits() == SIGN64);
    let mut sub64 = f64::from_bits(1);
    assert!(sub64.b_tan() == sub64);
    assert!((-sub64).b_tan() == -sub64);
    for (v32, v64) in [(1.25f32, 1.25f64), (1.0e10, 1.0e10)] {
        let mut got = exercise_tan_heap_free(bb32(v32), bb64(v64));
        assert!(got.is_finite());
        assert!(got == (v32.b_tan() as f64) + v64.b_tan());
    }
    let mut tan_rows: [(f64, f64); 6] = [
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
    for (x, w) in tan_rows {
        assert_ulp64(x.b_tan(), w, 1);
    }
    for x in [
        0.25f64,
        0.78,
        1.5,
        67_108_864.0,
        1.0e8,
        1.0e12,
        1.0e100,
        1.0e308,
        f64::from_bits(0x7fef_ffff_ffff_ffff),
    ] {
        let mut tv = x.b_tan();
        assert!((-x).b_tan() == -tv);
        assert_near64(tv, x.b_sin() / x.b_cos(), 1e-14);
    }
    for bad in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        assert!(bad.b_tan().is_nan());
    }
    assert!((0.0f32).b_tan().to_bits() == 0);
    assert!((-0.0f32).b_tan().to_bits() == SIGN32);
    assert_ulp32((1.0f32).b_tan(), ((1.0f64).b_tan() as f32), 1);
    assert_ulp32(
        (1.0e30f32).b_tan(),
        (((1.0e30f32) as f64).b_tan() as f32),
        1,
    );
    for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        assert!(bad.b_tan().is_nan());
    }
    assert!(
        bb64(f64::from_bits(0x3e5f_ffff_ffff_ff9c))
            .b_tan()
            .to_bits()
            == 0x3e5f_ffff_ffff_ff9f
    );
}

#[test]
fn f64_sin_cos_is_bit_identical_to_sin_cos_across_the_full_domain() {
    assert!(const_sin_cos64()[0].0.to_bits() == heme_math::sin(1.25).to_bits());
    assert!(const_sin_cos64()[0].1.to_bits() == heme_math::cos(1.25).to_bits());
    assert!(const_sin_cos64()[1].0.to_bits() == SIGN64);
    assert!(const_sin_cos64()[1].1.to_bits() == (1.0f64).to_bits());
    assert!(const_sin_cos64()[2].0.to_bits() == heme_math::sin(-1.0e12).to_bits());
    assert!(const_sin_cos64()[2].1.to_bits() == heme_math::cos(-1.0e12).to_bits());
    for (idx, xbits) in [
        (3u64, 0x402d_463d_05f4_94bau64),
        (4, 0x4173_9b4a_1946_9cca),
        (5, 0x3fe9_21fb_5444_2d16),
        (6, 0x418f_ffff_f6e8_7b9a),
    ] {
        let mut x = bb64(f64::from_bits(xbits));
        assert!(const_sin_cos64()[idx as usize].0.to_bits() == heme_math::sin(x).to_bits());
        assert!(const_sin_cos64()[idx as usize].1.to_bits() == heme_math::cos(x).to_bits());
    }
    check_sin_cos_bits(0.0);
    check_sin_cos_bits(-0.0);
    let (z0s, z0c) = heme_math::sin_cos(bb64(0.0));
    let (zns, znc) = heme_math::sin_cos(bb64(-0.0));
    assert!(z0s.to_bits() == 0);
    assert!(z0c.to_bits() == (1.0f64).to_bits());
    assert!(zns.to_bits() == SIGN64);
    assert!(znc.to_bits() == (1.0f64).to_bits());
    for bad in [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        -f64::NAN,
        f64::from_bits(0x7ff8_1234_5678_9abc),
        f64::from_bits(0xfff8_0000_0000_0001),
    ] {
        let (s, c) = heme_math::sin_cos(bb64(bad));
        assert!(s.is_nan());
        assert!(c.is_nan());
    }
    for bits in [
        1u64,
        2,
        0x0000_0000_0000_ffff,
        0x0008_0000_0000_0000,
        0x000f_ffff_ffff_ffff,
        0x0010_0000_0000_0000,
    ] {
        check_sin_cos_bits(f64::from_bits(bits));
        check_sin_cos_bits(-f64::from_bits(bits));
    }
    for v in [
        1.0e-300f64,
        1.0e-100,
        1.0e-30,
        1.0e-16,
        f64::EPSILON,
        1.0e-12,
        1.0e-8,
        1.0e-4,
        0.001,
        0.1,
        0.5,
        1.0,
    ] {
        check_sin_cos_bits(v);
        check_sin_cos_bits(-v);
    }
    for i in -20_000i64..20_001 {
        check_sin_cos_bits((i as f64) * 0.05);
    }
    for k in -16i64..17 {
        let mut base = (k as f64) * std::f64::consts::FRAC_PI_2;
        check_sin_cos_neighbors(base);
        for eps in [1.0e-16f64, 1.0e-12, 1.0e-8, 1.0e-4] {
            check_sin_cos_bits(base + eps);
            check_sin_cos_bits(base - eps);
        }
        check_sin_cos_neighbors(((k as f64) + 0.5) * std::f64::consts::FRAC_PI_2);
    }
    for k in [
        100i64, -100, 1_000, -1_000, 10_000, -10_000, 1_000_000, -1_000_000,
    ] {
        let mut base = (k as f64) * std::f64::consts::FRAC_PI_2;
        check_sin_cos_neighbors(base);
        for eps in [1.0e-12f64, 1.0e-8, 1.0e-4] {
            check_sin_cos_bits(base + eps);
            check_sin_cos_bits(base - eps);
        }
    }
    check_sin_cos_neighbors(67_108_864.0);
    check_sin_cos_neighbors(-67_108_864.0);
    for (_, xbits, _) in CODY_WAITE64_VECS {
        check_sin_cos_bits(f64::from_bits(xbits));
        check_sin_cos_bits(-f64::from_bits(xbits));
    }
    for v in [
        1.0e6f64,
        1.0e7,
        67_108_864.0,
        1.0e8,
        1.0e9,
        1.0e12,
        1.0e16,
        1.0e20,
        1.0e50,
        1.0e100,
        1.0e200,
        1.0e300,
        1.0e308,
        f64::from_bits(0x7fef_ffff_ffff_fffe),
        f64::from_bits(0x7fef_ffff_ffff_ffff),
        f64::from_bits(0x7506_ac5b_262c_a1ff),
    ] {
        check_sin_cos_bits(v);
        check_sin_cos_bits(-v);
    }
}

#[test]
fn f32_sin_cos_is_bit_identical_to_sin_cos() {
    assert!(const_sin_cos32()[0].0.to_bits() == heme_math::single::sin(1.25).to_bits());
    assert!(const_sin_cos32()[0].1.to_bits() == heme_math::single::cos(1.25).to_bits());
    assert!(const_sin_cos32()[1].0.to_bits() == SIGN32);
    assert!(const_sin_cos32()[1].1.to_bits() == (1.0f32).to_bits());
    assert!(const_sin_cos32()[2].0.to_bits() == 0x8000_0001);
    assert!(const_sin_cos32()[2].1.to_bits() == (1.0f32).to_bits());
    assert!(const_sin_cos32()[3].0.to_bits() == heme_math::single::sin(-1.0e10).to_bits());
    assert!(const_sin_cos32()[3].1.to_bits() == heme_math::single::cos(-1.0e10).to_bits());
    for v in [
        0.0f32,
        -0.0,
        f32::from_bits(1),
        0.000_122_070_312_5,
        1.25,
        10_000.0,
        1.0e10,
        f32::MAX,
        f32::INFINITY,
        f32::NAN,
    ] {
        let (s, c) = exercise_sin_cos32_heap_free(bb32(v));
        if v.is_finite() {
            assert!(s.to_bits() == heme_math::single::sin(v).to_bits());
            assert!(c.to_bits() == heme_math::single::cos(v).to_bits());
        } else {
            assert!(s.is_nan());
            assert!(c.is_nan());
        }
    }
    check_sin_cos32_bits(0.0);
    check_sin_cos32_bits(-0.0);
    let (z0s, z0c) = heme_math::single::sin_cos(bb32(0.0));
    let (zns, znc) = heme_math::single::sin_cos(bb32(-0.0));
    assert!(z0s.to_bits() == 0);
    assert!(z0c.to_bits() == (1.0f32).to_bits());
    assert!(zns.to_bits() == SIGN32);
    assert!(znc.to_bits() == (1.0f32).to_bits());
    for bad in [
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        -f32::NAN,
        f32::from_bits(0x7fc1_2345),
        f32::from_bits(0xffc0_0001),
    ] {
        let (s, c) = heme_math::single::sin_cos(bb32(bad));
        assert!(s.is_nan());
        assert!(c.is_nan());
    }
    for bits in [
        1u32,
        2,
        0x0000_ffff,
        0x0040_0000,
        0x007f_ffff,
        0x0080_0000,
        0x0080_0001,
    ] {
        let mut v = f32::from_bits(bits);
        check_sin_cos32_bits(v);
        check_sin_cos32_bits(-v);
        if bits < 0x3980_0000 {
            let (ps, pc) = heme_math::single::sin_cos(bb32(v));
            let (ns, nc) = heme_math::single::sin_cos(bb32(-v));
            assert!(ps.to_bits() == bits);
            assert!(pc.to_bits() == (1.0f32).to_bits());
            assert!(ns.to_bits() == bits | SIGN32);
            assert!(heme_math::single::sin(bb32(v)).to_bits() == bits);
            assert!(heme_math::single::cos(bb32(v)).to_bits() == (1.0f32).to_bits());
            assert!(nc.to_bits() == (1.0f32).to_bits());
        }
    }
    check_sin_cos32_neighbors(f32::from_bits(0x3900_0000));
    check_sin_cos32_neighbors(f32::from_bits(0xb900_0000));
    check_sin_cos32_band(0x3980_0000, 512);
    check_sin_cos32_band(0x461c_4000, 256);
    for exp in 1u32..116 {
        let mut b0 = exp << 23;
        for b in [b0, b0 | 0x0055_5555, b0 | 0x007f_ffff] {
            check_sin_cos32_bits(f32::from_bits(b));
            check_sin_cos32_bits(f32::from_bits(b | SIGN32));
        }
    }
    for i in -20_000i32..20_001 {
        check_sin_cos32_bits((i as f32) * 0.05);
    }
    for k in -16i32..17 {
        let mut base = (k as f32) * std::f32::consts::FRAC_PI_2;
        check_sin_cos32_neighbors(base);
        for eps in [1.0e-7f32, 1.0e-5, 1.0e-3] {
            check_sin_cos32_bits(base + eps);
            check_sin_cos32_bits(base - eps);
        }
        check_sin_cos32_neighbors(((k as f32) + 0.5) * std::f32::consts::FRAC_PI_2);
    }
    for k in [100i32, -100, 1_000, -1_000, 6_366, -6_366, 10_000, -10_000] {
        check_sin_cos32_neighbors((k as f32) * std::f32::consts::FRAC_PI_2);
    }
    for v in [
        10_000.0f32,
        10_000.5,
        1.0e5,
        1.0e6,
        1.0e8,
        1.0e10,
        1.0e15,
        1.0e20,
        1.0e30,
        1.0e38,
        f32::from_bits(0x7f7f_fffe),
        f32::MAX,
    ] {
        check_sin_cos32_neighbors(v);
        check_sin_cos32_neighbors(-v);
    }
    let mut bits: u32 = 0x0080_0000;
    while bits < INF32 {
        check_sin_cos32_bits(f32::from_bits(bits));
        check_sin_cos32_bits(f32::from_bits(bits | SIGN32));
        if bits > INF32 - 1_048_573 {
            break;
        }
        bits += 1_048_573;
    }
}

#[test]
fn f64_and_f32_hypot_avoid_overflow_and_subnormal_underflow_and_rank_infinity_above_nan() {
    assert!((3.0f64).b_hypot(4.0) == 5.0);
    assert!((-5.0f64).b_hypot(-12.0) == 13.0);
    assert!((0.0f64).b_hypot(0.0).to_bits() == 0);
    assert!((-0.0f64).b_hypot(-0.0).to_bits() == 0);
    assert!((-7.5f64).b_hypot(-0.0) == 7.5);
    assert!((-0.0f64).b_hypot(-7.5) == 7.5);
    assert!((3.0e150f64).b_hypot(4.0e150) == 5.0e150);
    let mut max_f64 = f64::from_bits(0x7fef_ffff_ffff_ffff);
    let mut half_max = max_f64 * 0.5;
    for (x, want) in [
        (1.0e154f64, 1.414_213_562_373_095_1e154f64),
        (9.5e153, 9.5e153 * (2.0f64).sqrt()),
        (1.0e308, 1.414_213_562_373_095_1e308),
        (half_max, half_max * (2.0f64).sqrt()),
    ] {
        let mut h = x.b_hypot(x);
        assert!(h.is_finite());
        assert_near64(h, want, 1e-15);
    }
    let mut h_tiny = (1.0e-308f64).b_hypot(1.0e-308);
    assert!(h_tiny.is_finite());
    assert_ulp64(h_tiny, 1.414_213_562_373_095_2e-308, 1);
    assert!(max_f64.b_hypot(max_f64) == f64::INFINITY);
    let mut s500 = f64::from_bits((523 << 52) | 0x000f_ffff_ffff_ffff);
    let mut s400 = f64::from_bits((623 << 52) | 0x000f_ffff_ffff_ffff);
    assert!(
        (s500.b_hypot(s500) * f64::from_bits(1123 << 52)).to_bits() == s400.b_hypot(s400).to_bits()
    );
    let mut hi_mid = f64::from_bits(650 << 52);
    assert!(hi_mid.b_hypot(s500).to_bits() == hi_mid.to_bits());
    assert!(f64::from_bits(3).b_hypot(f64::from_bits(4)).to_bits() == 5);
    assert!((1.0e100f64).b_hypot(1.0) == 1.0e100);
    assert!((1.0f64).b_hypot(1.0e-200) == 1.0);

    // Blood's explicit hypot rule: infinity wins over both quiet and signaling NaN (std/math/atan.blood:144-146, 242-245).
    let mut snan64 = f64::from_bits(0x7ff0_0000_0000_0001);
    for (a, b) in [
        (f64::INFINITY, f64::NAN),
        (f64::NEG_INFINITY, f64::NAN),
        (f64::NAN, f64::INFINITY),
        (f64::NAN, f64::NEG_INFINITY),
        (snan64, f64::NEG_INFINITY),
        (f64::INFINITY, snan64),
    ] {
        assert!(a.b_hypot(b) == f64::INFINITY);
    }
    for (a, b) in [(1.0f64, f64::NAN), (f64::NAN, 1.0), (f64::NAN, f64::NAN)] {
        assert!(a.b_hypot(b).is_nan());
    }

    assert!((3.0f32).b_hypot(4.0) == 5.0);
    assert!((-0.0f32).b_hypot(-0.0).to_bits() == 0);
    let mut h32_big = (1.0e38f32).b_hypot(1.0e38);
    assert!(h32_big.is_finite());
    assert_near32(h32_big, 1.414_213_5e38, 1e-6);
    let mut max_f32 = f32::from_bits(0x7f7f_ffff);
    assert!(max_f32.b_hypot(max_f32) == f32::INFINITY);
    assert!(f32::from_bits(3).b_hypot(f32::from_bits(4)).to_bits() == 5);
    let mut snan32 = f32::from_bits(0x7f80_0001);
    for (a, b) in [
        (f32::NEG_INFINITY, f32::NAN),
        (f32::NAN, f32::INFINITY),
        (snan32, f32::NEG_INFINITY),
    ] {
        assert!(a.b_hypot(b) == f32::INFINITY);
    }
    assert!((1.0f32).b_hypot(f32::NAN).is_nan());
    assert!(f32::NAN.b_hypot(1.0).is_nan());
}

#[test]
fn f32_exp2_and_f64_exp2_exp_sinh_and_cosh_match_exact_powers_and_120_digit_vectors() {
    for k in -1074i64..1024 {
        assert!(heme_math::exp2(k as f64).to_bits() == pow2_bits64(k));
    }
    for k in -149i32..128 {
        assert!(heme_math::single::exp2(k as f32).to_bits() == pow2_bits32(k));
    }
    let mut pinf = f64::from_bits(INF64);
    let mut ninf = f64::from_bits(SIGN64 | INF64);
    assert!(heme_math::exp2(pinf) == pinf);
    assert!(heme_math::exp2(1024.0) == pinf);
    assert!(heme_math::exp2(bb64(f64::INFINITY)) == f64::INFINITY);
    assert!(heme_math::exp2(bb64(f64::NAN)).is_nan());
    let mut e2_bits64: [(f64, u64); 11] = [
        (ninf, 0),
        (1023.0, 0x7fe0_0000_0000_0000),
        (-1075.0, 0),
        (-1074.0, 1),
        (-1022.0, 0x0010_0000_0000_0000),
        (f64::from_bits(1), 0x3ff0_0000_0000_0000),
        (f64::from_bits(0x8000_0000_0000_0001), 0x3ff0_0000_0000_0000),
        (0.0, 0x3ff0_0000_0000_0000),
        (-0.0, 0x3ff0_0000_0000_0000),
        (53.0, 0x4340_0000_0000_0000),
        (-0.5, 0x3fe6_a09e_667f_3bcd),
    ];
    for (x, wb) in e2_bits64 {
        assert!(heme_math::exp2(bb64(x)).to_bits() == wb);
    }
    // Unboxed compile-time-folded companions to the black_box rows above.
    assert!(heme_math::exp2(1023.0).to_bits() == 0x7fe0_0000_0000_0000);
    assert!(heme_math::exp2(-1075.0).to_bits() == 0);

    let mut pinf32 = f32::from_bits(INF32);
    let mut ninf32 = f32::from_bits(0xff80_0000);
    assert!(heme_math::single::exp2(pinf32) == pinf32);
    assert!(heme_math::single::exp2(128.0) == pinf32);
    assert!(heme_math::single::exp2(bb32(f32::from_bits(0x7fc0_0000))).is_nan());
    for (x, wb) in [
        (ninf32, 0u32),
        (127.0, 0x7f00_0000),
        (-150.0, 0),
        (-149.0, 1),
        (-126.0, 0x0080_0000),
    ] {
        assert!(heme_math::single::exp2(x).to_bits() == wb);
    }

    // Unboxed companion to EXP2_64_ULP_VECS[0] below.
    assert_ulp64(
        heme_math::exp2(f64::from_bits(0xbfbe_3619_9780_baa6)),
        f64::from_bits(0x3fed_7c91_0c46_6feb),
        1,
    );
    for (xb, wb) in EXP2_64_ULP_VECS {
        assert_ulp64(
            heme_math::exp2(bb64(f64::from_bits(xb))),
            f64::from_bits(wb),
            1,
        );
    }
    for (xb, wb) in EXP64_ULP_VECS {
        assert_ulp64(
            heme_math::exp(bb64(f64::from_bits(xb))),
            f64::from_bits(wb),
            1,
        );
    }
    assert_ulp64(
        heme_math::exp(bb64(-1.0)),
        f64::from_bits(0x3fd7_8b56_362c_ef38),
        1,
    );
    let mut e_bits64: [(f64, u64); 5] = [
        (f64::from_bits(0xc087_4910_d52d_3052), 0),
        (f64::from_bits(0xc087_4910_d52d_3051), 1),
        (0.0, 0x3ff0_0000_0000_0000),
        (-0.0, 0x3ff0_0000_0000_0000),
        (f64::NEG_INFINITY, 0),
    ];
    for (x, wb) in e_bits64 {
        assert!(heme_math::exp(bb64(x)).to_bits() == wb);
    }
    assert!(heme_math::exp(bb64(f64::INFINITY)) == f64::INFINITY);
    assert!(heme_math::exp(bb64(f64::NAN)).is_nan());
    let mut e_max = heme_math::exp(f64::from_bits(0x4086_2e42_fefa_39ef));
    assert!(e_max.is_finite());
    assert_near64(e_max, 1.797_693_134_862_273_2e308, 1e-14);
    assert!(heme_math::exp(f64::from_bits(0x4086_2e42_fefa_39f0)).is_infinite());

    assert!(heme_math::exp(bb64(1.0)) == std::f64::consts::E);
    let mut exp_rows: [(f64, u64); 6] = [
        (53.0, 0x44b6_0d4f_6fda_c731),
        (505.0, 0x6d77_9ac6_8ca5_12b5),
        (-132.0, 0x3407_a870_f597_fdbd),
        (5.1, 0x4064_80b3_76f0_13e3),
        (0.9, 0x4003_ad44_655c_78bc),
        (-0.3, 0x3fe7_b4c8_69c3_7c05),
    ];
    for (x, want) in exp_rows {
        assert!(heme_math::exp(bb64(x)).to_bits() == want);
        if x >= 22.0 {
            let mut half = want - 0x0010_0000_0000_0000;
            assert!(heme_math::sinh(bb64(x)).to_bits() == half);
            assert!(heme_math::cosh(bb64(x)).to_bits() == half);
        }
    }
    let mut exp2_rows: [(f64, u64); 4] = [
        (0.75, 0x3ffa_e89f_995a_d3ad),
        (-0.45019080136108647, 0x3fe7_6c1a_1999_ac13),
        (403.5694779095784, 0x5927_be68_90ca_4d2d),
        (-295.4207219762942, 0x2d77_e7d6_d3ca_3003),
    ];
    for (x, want) in exp2_rows {
        assert!(heme_math::exp2(bb64(x)).to_bits() == want);
    }
}

#[test]
fn f64_and_f32_expm1_handle_specials_avoid_cancellation_and_stay_within_1_ulp() {
    assert!(exercise_expm1_tanh_heap_free(bb32(0.5), bb64(0.5)).is_finite());
    assert_mono_nan64(MonoOp::Expm1);
    assert_mono_nan32(MonoOp::Expm1);
    for (x, wb) in [
        (f64::NEG_INFINITY, (-1.0f64).to_bits()),
        (0.0, 0),
        (-0.0, SIGN64),
        (-50.0, (-1.0f64).to_bits()),
        (-f64::MAX, (-1.0f64).to_bits()),
    ] {
        assert!(heme_math::expm1(bb64(x)).to_bits() == wb);
    }
    assert!(bb64(-0.0).b_expm1().to_bits() == SIGN64);
    for x in [
        f64::INFINITY,
        f64::from_bits(0x4086_2e42_fefa_39f0),
        f64::MAX,
    ] {
        assert!(heme_math::expm1(bb64(x)) == f64::INFINITY);
    }
    for (x, wb) in [
        (f32::NEG_INFINITY, (-1.0f32).to_bits()),
        (0.0, 0),
        (-0.0, SIGN32),
        (-18.0, (-1.0f32).to_bits()),
        (-f32::MAX, (-1.0f32).to_bits()),
    ] {
        assert!(heme_math::single::expm1(bb32(x)).to_bits() == wb);
    }
    assert!(bb32(-0.0).b_expm1().to_bits() == SIGN32);
    assert!(heme_math::single::expm1(bb32(88.722_83)).is_finite());
    for x in [f32::INFINITY, f32::from_bits(0x42b1_7218), f32::MAX] {
        assert!(heme_math::single::expm1(bb32(x)) == f32::INFINITY);
    }
    for bits in [
        1u64,
        2,
        0x000f_ffff_ffff_ffff,
        0x0010_0000_0000_0000,
        0x01a5_6e1f_c2f8_f359,
        0x3c8f_ffff_ffff_ffff,
        0x3c90_0000_0000_0000,
    ] {
        assert_tiny_id64(MonoOp::Expm1, bits);
    }
    for bits32 in [1u32, 0x007f_ffff, 0x0080_0000, 0x006c_e3ee, 0x1e3c_e508] {
        assert_tiny_id32(MonoOp::Expm1, bits32);
    }
    for (xb, wb) in EXPM1_64_VECS {
        let mut x = bb64(f64::from_bits(xb));
        let mut got = heme_math::expm1(x);
        assert!(got.to_bits() == x.b_expm1().to_bits());
        assert_ulp64(got, f64::from_bits(wb), 1);
        assert!(got >= -1.0);
    }
    for (xb, wb) in EXPM1_32_VECS {
        let mut x = bb32(f32::from_bits(xb));
        let mut got = heme_math::single::expm1(x);
        assert!(got.to_bits() == x.b_expm1().to_bits());
        assert_ulp32(got, f32::from_bits(wb), 1);
        assert!(got >= -1.0);
    }
    for base in EXPM1_64_BASES {
        let mut cur = if (base >> 63) != 0 {
            base + 128
        } else {
            base - 128
        };
        let mut prev = f64::NEG_INFINITY;
        for _ in 0..257 {
            let mut v = heme_math::expm1(bb64(f64::from_bits(cur)));
            assert!(v >= -1.0);
            assert!(v >= prev);
            prev = v;
            cur = step_up64(cur);
        }
    }
    for base32 in EXPM1_32_BASES {
        let mut cur = if (base32 >> 31) != 0 {
            base32 + 64
        } else {
            base32 - 64
        };
        let mut prev = f32::NEG_INFINITY;
        for _ in 0..129 {
            let mut x = bb32(f32::from_bits(cur));
            let mut v = heme_math::single::expm1(x);
            assert!(v.to_bits() == (heme_math::expm1(x as f64) as f32).to_bits());
            assert!(v >= -1.0);
            assert!(v >= prev);
            prev = v;
            cur = step_up32(cur);
        }
    }
    let mut prev_sweep: f64 = -1.0;
    for i in -1000i32..2001 {
        let mut v = heme_math::expm1(bb64((i as f64) * 0.05));
        assert!(v >= -1.0);
        assert!(v >= prev_sweep);
        prev_sweep = v;
    }
}

#[test]
fn f64_and_f32_tanh_handle_specials_odd_symmetry_monotonicity_and_stay_within_1_ulp() {
    assert_mono_nan64(MonoOp::Tanh);
    assert_mono_nan32(MonoOp::Tanh);
    let mut p1_64 = (1.0f64).to_bits();
    let mut n1_64 = (-1.0f64).to_bits();
    for (x, wb) in [
        (f64::INFINITY, p1_64),
        (f64::NEG_INFINITY, n1_64),
        (0.0, 0),
        (-0.0, SIGN64),
        (22.0, p1_64),
        (-22.0, n1_64),
        (f64::MAX, p1_64),
        (-f64::MAX, n1_64),
    ] {
        assert!(heme_math::tanh(bb64(x)).to_bits() == wb);
    }
    assert!(bb64(-0.0).b_tanh().to_bits() == SIGN64);
    let mut p1_32 = (1.0f32).to_bits();
    let mut n1_32 = (-1.0f32).to_bits();
    for (x, wb) in [
        (f32::INFINITY, p1_32),
        (f32::NEG_INFINITY, n1_32),
        (0.0, 0),
        (-0.0, SIGN32),
        (9.02, p1_32),
        (-9.02, n1_32),
        (f32::MAX, p1_32),
        (-f32::MAX, n1_32),
    ] {
        assert!(heme_math::single::tanh(bb32(x)).to_bits() == wb);
    }
    assert!(bb32(-0.0).b_tanh().to_bits() == SIGN32);
    for bits in [
        1u64,
        0x000f_ffff_ffff_ffff,
        0x0010_0000_0000_0000,
        0x01a5_6e1f_c2f8_f359,
        0x3c9c_d2b2_97d8_89bc,
        0x3d71_9799_812d_ea11,
        0x3e2f_ffff_ffff_ffff,
        0x3e30_0000_0000_0000,
    ] {
        assert_tiny_id64(MonoOp::Tanh, bits);
    }
    for bits32 in [
        1u32,
        0x007f_ffff,
        0x0080_0000,
        0x006c_e3ee,
        0x1e3c_e508,
        0x33d6_bf95,
        0x38d1_b717,
    ] {
        assert_tiny_id32(MonoOp::Tanh, bits32);
    }
    for (xb, wb) in TANH_64_VECS {
        let mut p = bb64(f64::from_bits(xb));
        let mut n = bb64(f64::from_bits(xb | SIGN64));
        let mut gp = heme_math::tanh(p);
        let mut gn = heme_math::tanh(n);
        assert!(gp.to_bits() == p.b_tanh().to_bits());
        assert!(gn.to_bits() == n.b_tanh().to_bits());
        assert!(gn.to_bits() == (gp.to_bits() ^ SIGN64));
        assert_ulp64(gp, f64::from_bits(wb), 1);
        assert!(gp <= 1.0);
        assert!(gn >= -1.0);
    }
    for (xb, wb) in TANH_32_VECS {
        let mut p = bb32(f32::from_bits(xb));
        let mut n = bb32(f32::from_bits(xb | SIGN32));
        let mut gp = heme_math::single::tanh(p);
        let mut gn = heme_math::single::tanh(n);
        assert!(gp.to_bits() == p.b_tanh().to_bits());
        assert!(gn.to_bits() == n.b_tanh().to_bits());
        assert!(gn.to_bits() == (gp.to_bits() ^ SIGN32));
        assert_ulp32(gp, f32::from_bits(wb), 1);
        assert!(gp <= 1.0);
        assert!(gn >= -1.0);
    }
    for base in TANH_64_BASES {
        let mut cur = base - 128;
        let mut prev: f64 = -1.0;
        for _ in 0..257 {
            let mut v = heme_math::tanh(bb64(f64::from_bits(cur)));
            assert!(v >= 0.0);
            assert!(v <= 1.0);
            assert!(v >= prev);
            assert!(
                heme_math::tanh(bb64(f64::from_bits(cur | SIGN64))).to_bits()
                    == (v.to_bits() ^ SIGN64)
            );
            prev = v;
            cur = cur + 1;
        }
    }
    for base32 in TANH_32_BASES {
        let mut cur = base32 - 64;
        let mut prev: f32 = -1.0;
        for _ in 0..129 {
            let mut p = bb32(f32::from_bits(cur));
            let mut v = heme_math::single::tanh(p);
            assert!(v.to_bits() == (heme_math::tanh(p as f64) as f32).to_bits());
            assert!(
                heme_math::single::tanh(bb32(f32::from_bits(cur | SIGN32))).to_bits()
                    == (v.to_bits() ^ SIGN32)
            );
            assert!(v >= 0.0);
            assert!(v <= 1.0);
            assert!(v >= prev);
            prev = v;
            cur = cur + 1;
        }
    }
    let mut prev_t: f64 = -1.0;
    for i in -1000i32..1001 {
        let mut v = heme_math::tanh(bb64((i as f64) * 0.025));
        assert!(v >= -1.0);
        assert!(v <= 1.0);
        assert!(v >= prev_t);
        prev_t = v;
    }
}

#[test]
fn f64_and_f32_pow_follow_c99_and_ieee_754_special_cases() {
    let mut inf = f64::from_bits(INF64);
    let mut rows64: [(f64, f64, f64); 25] = [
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
    for (x, y, want) in rows64 {
        assert!(heme_math::pow(x, y) == want);
    }
    for (x, y, wb) in [
        (-inf, -3.0f64, SIGN64),
        (-inf, -2.0, 0),
        (-0.0, 3.0, SIGN64),
        (-0.0, 2.0, 0),
        (-0.0, 0.5, 0),
        (-0.0, inf, 0),
    ] {
        assert!(heme_math::pow(x, y).to_bits() == wb);
    }
    let mut pinf32 = f32::from_bits(INF32);
    let mut ninf32 = f32::from_bits(0xff80_0000);
    let mut qnan32 = f32::from_bits(0x7fc0_0000);
    let mut rows32: [(f32, f32, f32); 22] = [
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
    for (x, y, want) in rows32 {
        assert!(heme_math::single::pow(x, y) == want);
    }
    for (x, y) in [
        (bb32(qnan32), 2.0f32),
        (2.0, bb32(qnan32)),
        (-2.0, 0.5),
        (-2.0, -0.5),
    ] {
        assert!(heme_math::single::pow(x, y).is_nan());
    }
    for (x, y, wb) in [
        (ninf32, -3.0f32, SIGN32),
        (ninf32, -2.0, 0),
        (-0.0, 3.0, SIGN32),
        (-0.0, 2.0, 0),
        (-0.0, 0.5, 0),
        (2.0, 127.0, 0x7f00_0000),
        (2.0, -149.0, 1),
        (2.0, -150.0, 0),
    ] {
        assert!(heme_math::single::pow(x, y).to_bits() == wb);
    }
}

#[test]
fn f64_pow_matches_exact_vectors_powers_signed_zero_sqrt_and_all_table_bins() {
    let mut edge_bits: [(f64, f64, u64); 13] = [
        (2.0, 1024.0, f64::INFINITY.to_bits()),
        (2.0, 52.0, 4503599627370496.0f64.to_bits()),
        (2.0, 1023.0, 0x7fe0_0000_0000_0000),
        (2.0, -1074.0, 1),
        (2.0, -1075.0, 0),
        (-2.0, -1075.0, SIGN64),
        (f64::from_bits(1), -0.5, 0x6180_0000_0000_0000),
        (f64::from_bits(1), 0.5, 0x1e60_0000_0000_0000),
        (10.0, 2.0, (100.0f64).to_bits()),
        (10.0, 3.0, (1000.0f64).to_bits()),
        (10.0, 22.0, 1.0e22f64.to_bits()),
        (-1.0, 1.0e308, (1.0f64).to_bits()),
        (-1.0, -1.0e308, (1.0f64).to_bits()),
    ];
    for (x, y, wb) in edge_bits {
        assert!(bb64(x).b_pow(y).to_bits() == wb);
    }
    assert_ulp64(
        bb64(1.0 + f64::EPSILON).b_pow(3.196577e18),
        f64::from_bits(0x7fef_ffb4_e3ce_870f),
        1,
    );
    assert!(bb64(-0.0).sqrt().to_bits() == SIGN64);
    for (xb, yb, wb) in POW64_EXACT_VECS {
        assert!(heme_math::pow(bb64(f64::from_bits(xb)), bb64(f64::from_bits(yb))).to_bits() == wb);
    }
    for k in -1074i64..1024 {
        assert!(heme_math::pow(bb64(2.0), bb64(k as f64)).to_bits() == pow2_bits64(k));
    }
    let mut p10: f64 = 1.0;
    for e in 0i64..23 {
        assert!(heme_math::pow(bb64(10.0), bb64(e as f64)).to_bits() == p10.to_bits());
        p10 *= 10.0;
    }
    for bi in 0..128 {
        let mut base_bits = 0x3ff0_0000_0000_0000 | (bi << 45);
        for pt in [
            bb64(f64::from_bits(base_bits)),
            bb64(f64::from_bits(base_bits | 0x0000_1000_0000_0000)),
        ] {
            assert_ulp64(heme_math::pow(pt, 0.5), pt.sqrt(), 1);
            assert_ulp64(heme_math::pow(pt, 2.0), pt * pt, 1);
            assert_ulp64(heme_math::pow(pt, -1.0), 1.0 / pt, 1);
        }
    }
    for j in 0..64 {
        let mut y = bb64((j as f64) * 0.015625);
        assert_ulp64(heme_math::pow(bb64(2.0), y), heme_math::exp2(y), 1);
    }
}

#[test]
fn f32_pow_matches_f32_exp2_small_powers_and_sqrt_and_stays_within_1_ulp_of_f64_pow_on_a_finite_grid()
 {
    for k in -140i32..120 {
        assert!(heme_math::single::pow(2.0, (k as f32)) == heme_math::single::exp2(k as f32));
    }
    for i in 1i32..200 {
        let mut x = bb32((i as f32) * 0.37);
        let mut sq = bb32(x * x);
        assert_ulp32(heme_math::single::pow(x, 2.0), sq, 1);
        assert_ulp32(heme_math::single::pow(x, 3.0), bb32(sq * x), 1);
        assert_ulp32(heme_math::single::pow(x, -1.0), 1.0 / x, 1);
        assert_ulp32(heme_math::single::pow(x, 0.5), f32::sqrt(x), 1);
    }
    let mut inf32 = f32::from_bits(INF32);
    for i in -300i32..301 {
        let mut x = bb32(heme_math::single::pow(2.0, (i as f32) * 0.0125));
        for j in -40i32..41 {
            let mut y = (j as f32) * 0.7;
            let mut want = (heme_math::pow((x as f64), (y as f64)) as f32);
            if !want.is_nan() && want.abs() != inf32 && want != 0.0 {
                assert_ulp32(heme_math::single::pow(x, y), want, 1);
            }
        }
    }
}

#[test]
fn math_fast_and_cold_cutoff_boundaries_preserve_special_value_parity() {
    assert!(heme_math::exp(bb64(-708.396_418_532_264_1)) > 0.0);
    assert!(heme_math::exp(bb64(-709.782_712_893_384)) > 0.0);
    for x in [
        -708.396_418_532_264_1f64,
        708.396_418_532_264_1,
        f64::from_bits(0x4086_2dff_ffff_ffff),
        f64::from_bits(0x4086_2e00_0000_0000),
        709.782_712_893_384,
    ] {
        assert!(heme_math::exp(bb64(x)).is_finite());
    }
    for x in [f64::from_bits(0x4086_2e42_fefa_39f0), 745.133_219_101_941_2] {
        assert!(heme_math::exp(bb64(x)) == f64::INFINITY);
    }
    assert!(heme_math::exp(bb64(f64::from_bits(1))).to_bits() == (1.0f64).to_bits());
    assert!(heme_math::exp2(bb64(1024.0)) == f64::INFINITY);

    assert!(heme_math::single::exp(bb32(f32::from_bits(1))).to_bits() == (1.0f32).to_bits());
    assert!(
        heme_math::single::exp(bb32(f32::from_bits(0x807f_ffff))).to_bits() == (1.0f32).to_bits()
    );
    assert!(heme_math::single::exp(bb32(86.0)).is_finite());
    assert!(heme_math::single::exp(bb32(88.72283)).is_finite());
    assert!(heme_math::single::exp(bb32(88.72285)) == f32::INFINITY);
    assert!(heme_math::single::exp(bb32(-87.336_545)).to_bits() == 0x007f_ffe6);
    assert!(heme_math::single::exp(bb32(f32::from_bits(0xc2cf_f1b4))).to_bits() == 1);
    assert!(heme_math::single::exp(bb32(f32::from_bits(0xc2cf_f1b5))).to_bits() == 0);
    assert!(heme_math::single::exp(bb32(f32::NAN)).is_nan());
    for (x, wb) in [
        (f32::from_bits(1), (1.0f32).to_bits()),
        (127.0, 0x7f00_0000),
        (-149.0, 1),
        (-150.0, 0),
    ] {
        assert!(heme_math::single::exp2(bb32(x)).to_bits() == wb);
    }
    assert!(heme_math::single::exp2(bb32(128.0)) == f32::INFINITY);

    assert!(heme_math::expm1(bb64(-37.5)).to_bits() == (-1.0f64).to_bits());
    assert!(heme_math::expm1(bb64(709.782_712_893_384)).is_finite());
    assert!(heme_math::expm1(bb64(710.0)) == f64::INFINITY);
    assert!(heme_math::tanh(bb64(20.0)).to_bits() == (1.0f64).to_bits());
    assert!(heme_math::tanh(bb64(-20.0)).to_bits() == (-1.0f64).to_bits());
    assert!(heme_math::ln(bb64(f64::from_bits(1))).is_finite());
    assert!(heme_math::ln(bb64(-0.0)) == f64::NEG_INFINITY);
    assert!(heme_math::ln(bb64(f64::INFINITY)) == f64::INFINITY);
    assert!(heme_math::log2(bb64(f64::from_bits(0x3ff6_a09e_667f_3bcd))) <= 0.500000000000001);
    assert!(heme_math::log2(bb64(f64::from_bits(0x3ff6_a09e_667f_3bce))) >= 0.499999999999999);
    assert!(heme_math::log10(bb64(1000.0)).to_bits() == (3.0f64).to_bits());
    assert!(heme_math::cbrt(bb64(-8.0)).to_bits() == (-2.0f64).to_bits());
    assert!(heme_math::cbrt(bb64(-0.0)).to_bits() == SIGN64);

    assert!(heme_math::single::sin(bb32(f32::from_bits(0x8000_0001))).to_bits() == 0x8000_0001);
    assert!(
        heme_math::single::cos(bb32(f32::from_bits(0x807f_ffff))).to_bits() == (1.0f32).to_bits()
    );
    assert!(heme_math::single::sin(bb32(9999.999)).abs() <= 1.0);
    assert!(heme_math::single::sin(bb32(10_000.0)).abs() <= 1.0);
    assert!(heme_math::single::cos(bb32(1.0e20)).abs() <= 1.0);
    let (sl, cl) = heme_math::sin_cos(bb64(67_108_864.0));
    assert!(sl.to_bits() == heme_math::sin(bb64(67_108_864.0)).to_bits());
    assert!(cl.to_bits() == heme_math::cos(bb64(67_108_864.0)).to_bits());
    assert_ulp64(
        heme_math::tan(bb64(f64::from_bits(0x3fe9_21fb_5444_2d18))),
        1.0,
        2,
    );
    assert!(heme_math::tan(bb64(f64::from_bits(0x3fe9_21fb_5444_2d19))) > 1.0);
    assert!(heme_math::tan(bb64(-0.0)).to_bits() == SIGN64);

    assert!(heme_math::atan(bb64(-0.0)).to_bits() == SIGN64);
    assert!(heme_math::atan(bb64(f64::INFINITY)) > 1.57);
    assert!(
        heme_math::asin(bb64(-1.0)).to_bits() == (heme_math::asin(bb64(1.0)).to_bits() | SIGN64)
    );
    assert!(heme_math::acos(bb64(1.0)).to_bits() == 0);
    assert!(heme_math::acos(bb64(-1.0)) > 3.14);
    // Boxed runtime companions to the unboxed hypot infinity-over-NaN checks above.
    assert!(heme_math::hypot(bb64(f64::NEG_INFINITY), bb64(f64::NAN)) == f64::INFINITY);
    assert!(heme_math::hypot(bb64(f64::NAN), bb64(f64::INFINITY)) == f64::INFINITY);
    let mut h_big = f64::from_bits(0x4340_0000_0000_0000);
    assert!(heme_math::hypot(bb64(h_big), bb64(1.0)).to_bits() == h_big.to_bits());
    assert!(heme_math::hypot(bb64(f64::from_bits(0x5f30_0000_0000_0001)), bb64(1.0)).is_finite());
    assert!(heme_math::hypot(bb64(f64::from_bits(1)), bb64(f64::from_bits(1))).to_bits() == 1);
    for (oy, ox) in [
        (0.5f64, 2.0f64),
        (2.0, 0.5),
        (2.0, -0.5),
        (0.5, -2.0),
        (-0.5, -2.0),
        (-2.0, -0.5),
        (-2.0, 0.5),
        (-0.5, 2.0),
    ] {
        let mut a = heme_math::atan2(bb64(oy), bb64(ox));
        assert!(a > -std::f64::consts::PI);
        assert!(a <= std::f64::consts::PI);
        assert!((a.to_bits() >> 63) == (oy.to_bits() >> 63));
    }
    assert!(
        heme_math::atan2(bb64(-0.0), bb64(-0.0)).to_bits() == (-std::f64::consts::PI).to_bits()
    );
    assert!(heme_math::atan2(bb64(0.0), bb64(-0.0)).to_bits() == std::f64::consts::PI.to_bits());
    assert!(heme_math::atan2(bb64(-0.0), bb64(0.0)).to_bits() == SIGN64);
    assert!(heme_math::atan2(bb64(1.0), bb64(0.0)) > 1.57);
    assert!(heme_math::atan2(bb64(-1.0), bb64(0.0)) < -1.57);
    for (x, y, wb) in [
        (2.0f64, 1024.0f64, f64::INFINITY.to_bits()),
        (2.0, -1074.0, 1),
        (-1.0, f64::INFINITY, (1.0f64).to_bits()),
        (-0.0, 3.0, SIGN64),
        (-0.0, -3.0, f64::NEG_INFINITY.to_bits()),
        (f64::NAN, 0.0, (1.0f64).to_bits()),
        (1.0, f64::NAN, (1.0f64).to_bits()),
        (f64::from_bits(1), 1.0, 1),
    ] {
        assert!(heme_math::pow(bb64(x), bb64(y)).to_bits() == wb);
    }
}

#[derive(Clone, Copy)]
enum DrawDomain {
    Any,
    Ordered,
    Finite,
}

fn draw_unit_f64(t: &mut Tape) -> f64 {
    (t.uint_span(0, 0x0010_0000) as f64) / 1_048_576.0
}

fn draw_f64_bits(t: &mut Tape, domain: DrawDomain) -> u64 {
    let mut sign = if t.bool() { SIGN64 } else { 0 };
    let mut frac = t.uint_span(0, 0x000f_ffff_ffff_ffff);
    let mut raw: u64 = match t.pick(8) {
        0 => t.uint_span(0, u64::MAX),
        1 => sign | t.uint_span(1, 0x000f_ffff_ffff_ffff),
        2 => sign | (t.uint_span(960, 1022) << 52) | frac,
        3 => sign | (t.uint_span(1023, 1032) << 52) | frac,
        4 => sign | (t.uint_span(1033, 1055) << 52) | frac,
        5 => sign | (t.uint_span(1056, 2046) << 52) | frac,
        6 => sign | (if t.bool() { 0 } else { INF64 }),
        _ => sign | INF64 | t.uint_span(1, 0x000f_ffff_ffff_ffff),
    };
    let mut mag = raw & 0x7fff_ffff_ffff_ffff;
    let mut rsign = raw & SIGN64;
    match domain {
        DrawDomain::Any => raw,
        DrawDomain::Ordered => {
            if mag > INF64 {
                rsign | (t.uint_span(0, 2046) << 52) | frac
            } else {
                raw
            }
        }
        DrawDomain::Finite => {
            if mag >= INF64 {
                rsign | (t.uint_span(0, 2046) << 52) | frac
            } else {
                raw
            }
        }
    }
}

fn draw_f32_bits(t: &mut Tape, domain: DrawDomain) -> u32 {
    let mut sign = if t.bool() { SIGN32 } else { 0 };
    let mut frac = (t.uint_span(0, 0x007f_ffff) as u32);
    let mut raw: u32 = match t.pick(8) {
        0 => (t.uint_span(0, 0xffff_ffff) as u32),
        1 => sign | (t.uint_span(1, 0x007f_ffff) as u32),
        2 => sign | ((t.uint_span(100, 126) as u32) << 23) | frac,
        3 => sign | ((t.uint_span(127, 134) as u32) << 23) | frac,
        4 => sign | ((t.uint_span(135, 145) as u32) << 23) | frac,
        5 => sign | ((t.uint_span(146, 254) as u32) << 23) | frac,
        6 => sign | (if t.bool() { 0 } else { INF32 }),
        _ => sign | INF32 | (t.uint_span(1, 0x007f_ffff) as u32),
    };
    let mut mag = raw & 0x7fff_ffff;
    let mut rsign = raw & SIGN32;
    match domain {
        DrawDomain::Any => raw,
        DrawDomain::Ordered => {
            if mag > INF32 {
                rsign | ((t.uint_span(0, 254) as u32) << 23) | frac
            } else {
                raw
            }
        }
        DrawDomain::Finite => {
            if mag >= INF32 {
                rsign | ((t.uint_span(0, 254) as u32) << 23) | frac
            } else {
                raw
            }
        }
    }
}

#[derive(Clone, Copy)]
enum InfRule {
    Exact,
    AllowOverflowUlp,
}

fn assert_f32_oracle(got: f32, want: f32, max_ulp: u32, inf_rule: InfRule, label: &str) {
    if want.is_nan() {
        assert_msg(got.is_nan(), label);
        return;
    }
    assert_msg(!got.is_nan(), label);
    if got.to_bits() == want.to_bits() {
        return;
    }
    if want.is_infinite() || got.is_infinite() {
        let mut same_sign = (got.to_bits() & SIGN32) == (want.to_bits() & SIGN32);
        let mut ok = match inf_rule {
            InfRule::Exact => false,
            InfRule::AllowOverflowUlp => same_sign && ulp32(got, want) <= 1,
        };
        assert_msg(ok, label);
        return;
    }
    assert_msg(ulp32(got, want) <= max_ulp, label)
}

fn assert_f32_trig_oracle(x: f32, got: f32, want: f32, which: TrigFn, label: &str) {
    let mut xb = x.to_bits();
    let mut mag = xb & 0x7fff_ffff;
    if mag >= INF32 {
        assert_msg(got.is_nan(), label);
        return;
    }
    if mag < 0x3980_0000 {
        match which {
            TrigFn::Sin => {
                assert_msg(got.to_bits() == xb, label);
            }
            TrigFn::Cos => {
                assert_msg(got.to_bits() == (1.0f32).to_bits(), label);
            }
        }
        return;
    }
    let mut ax = x.abs();
    if ax <= std::f32::consts::PI || ax >= 10_000.0 {
        assert_f32_oracle(got, want, 3, InfRule::Exact, label);
    } else {
        assert_msg((got - want).abs() <= 2.0e-6, label)
    }
}

/// Allows up to `max_inv` ULPs of reversal because approximations within 1 ULP of the correctly rounded result can invert by up to 2 ULPs across adjacent inputs.
fn assert_monotone64(flo: f64, fhi: f64, max_inv: u64, label: &str) {
    assert_msg(!flo.is_nan(), label);
    assert_msg(!fhi.is_nan(), label);
    if flo > fhi {
        assert_msg(ordered_u64(flo) - ordered_u64(fhi) <= max_inv, label);
    }
}

fn check_hypot_pair64(x: f64, y: f64) {
    let mut h = heme_math::hypot(x, y);
    if x.is_infinite() || y.is_infinite() {
        assert!(h == f64::INFINITY);
        assert!(heme_math::hypot(y, x) == f64::INFINITY);
        return;
    }
    if x.is_nan() || y.is_nan() {
        assert!(h.is_nan());
        assert!(heme_math::hypot(y, x).is_nan());
        return;
    }
    let mut hb = h.to_bits();
    let mut nx = f64::from_bits(x.to_bits() ^ SIGN64);
    let mut ny = f64::from_bits(y.to_bits() ^ SIGN64);
    assert!((hb >> 63) == 0);
    for (px, py) in [(y, x), (nx, y), (x, ny), (nx, ny)] {
        assert!(heme_math::hypot(px, py).to_bits() == hb);
    }
    let mut ax = x.abs();
    let mut ay = y.abs();
    assert!(h >= ax);
    assert!(h >= ay);
    assert!(h <= ax + ay);
    if ax <= f64::MAX * 0.5 && ay <= f64::MAX * 0.5 {
        assert!(h.is_finite());
    }
    if ax >= 1.0e-140 && ay >= 1.0e-140 && ax <= 1.0e140 && ay <= 1.0e140 {
        assert!(heme_math::hypot(x * 1024.0, y * 1024.0).to_bits() == (h * 1024.0).to_bits());
    }
}

fn check_hypot_pair32(x: f32, y: f32) {
    let mut h = heme_math::single::hypot(x, y);
    if x.is_infinite() || y.is_infinite() {
        assert!(h == f32::INFINITY);
        assert!(heme_math::single::hypot(y, x) == f32::INFINITY);
        return;
    }
    if x.is_nan() || y.is_nan() {
        assert!(h.is_nan());
        assert!(heme_math::single::hypot(y, x).is_nan());
        return;
    }
    let mut hb = h.to_bits();
    let mut nx = f32::from_bits(x.to_bits() ^ SIGN32);
    let mut ny = f32::from_bits(y.to_bits() ^ SIGN32);
    assert!((hb >> 31) == 0);
    for (px, py) in [(y, x), (nx, y), (x, ny), (nx, ny)] {
        assert!(heme_math::single::hypot(px, py).to_bits() == hb);
    }
    let mut ax = x.abs();
    let mut ay = y.abs();
    assert!(h >= ax);
    assert!(h >= ay);
    assert!(h <= ax + ay);
    if ax <= f32::MAX * 0.5 && ay <= f32::MAX * 0.5 {
        assert!(h.is_finite());
    }
}

// Seeded differential and algebraic tests
#[test]
fn f32_transcendental_pow_hypot_and_fma_match_widened_f64_across_random_bit_patterns() {
    for seed in SEEDS {
        let mut t = Tape::fresh(seed);
        for _ in 0..192 {
            let mut x = bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Any)));
            let mut y = bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Any)));
            let mut z = bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Any)));
            let mut dx = (x as f64);
            let mut dy = (y as f64);
            assert_f32_trig_oracle(
                x,
                heme_math::single::sin(x),
                (heme_math::sin(dx) as f32),
                TrigFn::Sin,
                "f32.sin",
            );
            assert_f32_trig_oracle(
                x,
                heme_math::single::cos(x),
                (heme_math::cos(dx) as f32),
                TrigFn::Cos,
                "f32.cos",
            );
            assert_f32_oracle(
                heme_math::single::exp(x),
                (heme_math::exp(dx) as f32),
                2,
                InfRule::Exact,
                "f32.exp",
            );
            let mut rows: [(f32, f32, u32, InfRule, &str); 14] = [
                (
                    heme_math::single::tan(x),
                    (heme_math::tan(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.tan",
                ),
                (
                    heme_math::single::asin(x),
                    (heme_math::asin(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.asin",
                ),
                (
                    heme_math::single::acos(x),
                    (heme_math::acos(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.acos",
                ),
                (
                    heme_math::single::atan(x),
                    (heme_math::atan(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.atan",
                ),
                (
                    heme_math::single::atan2(y, x),
                    (heme_math::atan2(dy, dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.atan2",
                ),
                (
                    heme_math::single::exp2(x),
                    (heme_math::exp2(dx) as f32),
                    2,
                    InfRule::Exact,
                    "f32.exp2",
                ),
                (
                    heme_math::single::expm1(x),
                    (heme_math::expm1(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.expm1",
                ),
                (
                    heme_math::single::ln(x),
                    (heme_math::ln(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.ln",
                ),
                (
                    heme_math::single::log2(x),
                    (heme_math::log2(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.log2",
                ),
                (
                    heme_math::single::log10(x),
                    (heme_math::log10(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.log10",
                ),
                (
                    heme_math::single::tanh(x),
                    (heme_math::tanh(dx) as f32),
                    0,
                    InfRule::Exact,
                    "f32.tanh",
                ),
                (
                    heme_math::single::pow(x, y),
                    (heme_math::pow(dx, dy) as f32),
                    0,
                    InfRule::Exact,
                    "f32.pow",
                ),
                (
                    heme_math::single::hypot(x, y),
                    (heme_math::hypot(dx, dy) as f32),
                    1,
                    InfRule::AllowOverflowUlp,
                    "f32.hypot",
                ),
                (
                    x.mul_add(y, z),
                    (dx.mul_add(dy, (z as f64)) as f32),
                    1,
                    InfRule::AllowOverflowUlp,
                    "f32.fma",
                ),
            ];
            for (got, want, max_ulp, inf_rule, label) in rows {
                assert_f32_oracle(got, want, max_ulp, inf_rule, label);
            }
        }
    }
}

#[test]
fn f64_and_f32_sin_cos_match_sin_cos_bit_for_bit_with_exact_parity_and_unit_norm() {
    for seed in SEEDS {
        let mut t = Tape::fresh(seed);
        for _ in 0..192 {
            let mut xb64 = draw_f64_bits(&mut t, DrawDomain::Any);
            let mut x64 = bb64(f64::from_bits(xb64));
            let (s64, c64) = heme_math::sin_cos(x64);
            if x64.is_finite() {
                check_sin_cos_bits(x64);
                let mut nx64 = f64::from_bits(xb64 ^ SIGN64);
                assert!(heme_math::sin(nx64).to_bits() == (s64.to_bits() ^ SIGN64));
                assert!(heme_math::cos(nx64).to_bits() == c64.to_bits());
                assert!(s64.abs() <= 1.0);
                assert!(c64.abs() <= 1.0);
                assert_near64(s64 * s64 + c64 * c64, 1.0, 1.0e-14);
            } else {
                let (ms64, mc64) = x64.b_sin_cos();
                for v in [s64, c64, ms64, mc64] {
                    assert!(v.is_nan());
                }
            }
            let mut xb32 = draw_f32_bits(&mut t, DrawDomain::Any);
            let mut x32 = bb32(f32::from_bits(xb32));
            let (s32, c32) = heme_math::single::sin_cos(x32);
            if x32.is_finite() {
                check_sin_cos32_bits(x32);
                let mut nx32 = f32::from_bits(xb32 ^ SIGN32);
                assert!(heme_math::single::sin(nx32).to_bits() == (s32.to_bits() ^ SIGN32));
                assert!(heme_math::single::cos(nx32).to_bits() == c32.to_bits());
                assert!(s32.abs() <= 1.0);
                assert!(c32.abs() <= 1.0);
                assert_near32(s32 * s32 + c32 * c32, 1.0, 2.0e-6);
            } else {
                let (ms32, mc32) = x32.b_sin_cos();
                for v in [s32, c32, ms32, mc32] {
                    assert!(v.is_nan());
                }
            }
        }
    }
}

#[test]
fn exp_log_tanh_and_atan_satisfy_symmetry_2_ulp_bounded_monotonicity_and_scaling_laws() {
    for seed in SEEDS {
        let mut t = Tape::fresh(seed);
        let mut ln2 = heme_math::ln(2.0);
        let mut ln10 = heme_math::ln(10.0);
        for _ in 0..192 {
            let mut a = bb64(f64::from_bits(draw_f64_bits(&mut t, DrawDomain::Ordered)));
            let mut b = bb64(f64::from_bits(draw_f64_bits(&mut t, DrawDomain::Ordered)));
            let mut lo = f64::min(a, b);
            let mut hi = f64::max(a, b);
            let mut na = f64::from_bits(a.to_bits() ^ SIGN64);
            assert!(heme_math::tanh(a).abs() <= 1.0);
            assert!(heme_math::tanh(na).to_bits() == (heme_math::tanh(a).to_bits() ^ SIGN64));
            assert!(heme_math::atan(na).to_bits() == (heme_math::atan(a).to_bits() ^ SIGN64));
            assert!(heme_math::expm1(a) >= -1.0);
            if a.is_finite() && a.abs() >= 1.0 && a <= 709.0 {
                assert_ulp64(heme_math::expm1(a), heme_math::exp(a) - 1.0, 4);
            }

            let mut a32 = bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Ordered)));
            let mut na32 = f32::from_bits(a32.to_bits() ^ SIGN32);
            assert!(heme_math::single::tanh(a32).abs() <= 1.0);
            assert!(
                heme_math::single::tanh(na32).to_bits()
                    == (heme_math::single::tanh(a32).to_bits() ^ SIGN32)
            );
            assert!(
                heme_math::single::atan(na32).to_bits()
                    == (heme_math::single::atan(a32).to_bits() ^ SIGN32)
            );
            assert!(heme_math::single::expm1(a32) >= -1.0);

            assert_monotone64(heme_math::tanh(lo), heme_math::tanh(hi), 2, "tanh mono");
            assert_monotone64(heme_math::expm1(lo), heme_math::expm1(hi), 2, "expm1 mono");
            assert_monotone64(heme_math::exp(lo), heme_math::exp(hi), 2, "exp mono");
            assert_monotone64(heme_math::exp2(lo), heme_math::exp2(hi), 2, "exp2 mono");
            assert_monotone64(heme_math::atan(lo), heme_math::atan(hi), 2, "atan mono");

            let mut pa = bb64(f64::from_bits(
                draw_f64_bits(&mut t, DrawDomain::Finite) & 0x7fff_ffff_ffff_ffff,
            ));
            let mut pb = bb64(f64::from_bits(
                draw_f64_bits(&mut t, DrawDomain::Finite) & 0x7fff_ffff_ffff_ffff,
            ));
            if pa > 0.0 {
                assert_near64(pa.b_log2(), pa.b_ln() / ln2, 1.0e-13);
                assert_near64(pa.b_log10(), pa.b_ln() / ln10, 1.0e-13);
                if pb > 0.0 {
                    let mut plo = f64::min(pa, pb);
                    let mut phi = f64::max(pa, pb);
                    assert_monotone64(plo.b_log2(), phi.b_log2(), 2, "log2 mono");
                    assert_monotone64(plo.b_log10(), phi.b_log10(), 2, "log10 mono");
                }
            }
            let mut k64 = t.int_span(-1074, 1023);
            assert!(heme_math::exp2(bb64(k64 as f64)).to_bits() == pow2_bits64(k64));
            let mut k32 = (t.int_span(-149, 127) as i32);
            assert!(heme_math::single::exp2(bb32(k32 as f32)).to_bits() == pow2_bits32(k32));
            let mut shift = t.int_span(-200, 200);
            let mut frac = t.uint_span(0, 0x000f_ffff_ffff_ffff);
            let mut mant = f64::from_bits(0x3ff0_0000_0000_0000 | frac);
            assert!(
                (mant * heme_math::exp2(shift as f64)).to_bits()
                    == ((((shift + 1023) as u64) << 52) | frac)
            );
        }
    }
}

#[test]
fn f64_and_f32_hypot_satisfy_symmetry_sign_invariance_and_overflow_free_triangle_bounds() {
    for seed in SEEDS {
        let mut t = Tape::fresh(seed);
        for _ in 0..192 {
            check_hypot_pair64(
                bb64(f64::from_bits(draw_f64_bits(&mut t, DrawDomain::Any))),
                bb64(f64::from_bits(draw_f64_bits(&mut t, DrawDomain::Any))),
            );
            let (elo64, ehi64): (u64, u64) = if t.bool() { (1523, 2046) } else { (0, 538) };
            let mut s1 = if t.bool() { SIGN64 } else { 0 };
            let mut s2 = if t.bool() { SIGN64 } else { 0 };
            let mut ex1 =
                s1 | (t.uint_span(elo64, ehi64) << 52) | t.uint_span(0, 0x000f_ffff_ffff_ffff);
            let mut ex2 =
                s2 | (t.uint_span(elo64, ehi64) << 52) | t.uint_span(0, 0x000f_ffff_ffff_ffff);
            check_hypot_pair64(bb64(f64::from_bits(ex1)), bb64(f64::from_bits(ex2)));

            check_hypot_pair32(
                bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Any))),
                bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Any))),
            );
            let (elo32, ehi32): (u64, u64) = if t.bool() { (157, 254) } else { (0, 97) };
            let mut fs1 = if t.bool() { SIGN32 } else { 0 };
            let mut fs2 = if t.bool() { SIGN32 } else { 0 };
            let mut fx1 = fs1
                | ((t.uint_span(elo32, ehi32) as u32) << 23)
                | (t.uint_span(0, 0x007f_ffff) as u32);
            let mut fx2 = fs2
                | ((t.uint_span(elo32, ehi32) as u32) << 23)
                | (t.uint_span(0, 0x007f_ffff) as u32);
            check_hypot_pair32(bb32(f32::from_bits(fx1)), bb32(f32::from_bits(fx2)));
        }
    }
}

#[test]
fn f64_and_f32_atan2_symmetry_f64_inverse_trig_and_f64_pow_identities() {
    for seed in SEEDS {
        let mut t = Tape::fresh(seed);
        for _ in 0..128 {
            let mut x = bb64(f64::from_bits(draw_f64_bits(&mut t, DrawDomain::Any)));
            let mut y = bb64(f64::from_bits(draw_f64_bits(&mut t, DrawDomain::Any)));
            let mut a = heme_math::atan2(y, x);
            if x.is_nan() || y.is_nan() {
                assert!(a.is_nan());
            } else {
                assert!(a >= -std::f64::consts::PI);
                assert!(a <= std::f64::consts::PI);
                assert!((a.to_bits() >> 63) == (y.to_bits() >> 63));
                assert!(
                    heme_math::atan2(f64::from_bits(y.to_bits() ^ SIGN64), x).to_bits()
                        == (a.to_bits() ^ SIGN64)
                );
            }
            let mut x32 = bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Any)));
            let mut y32 = bb32(f32::from_bits(draw_f32_bits(&mut t, DrawDomain::Any)));
            let mut a32 = heme_math::single::atan2(y32, x32);
            if x32.is_nan() || y32.is_nan() {
                assert!(a32.is_nan());
            } else {
                assert!(a32 >= -std::f32::consts::PI);
                assert!(a32 <= std::f32::consts::PI);
                assert!((a32.to_bits() >> 31) == (y32.to_bits() >> 31));
                assert!(
                    heme_math::single::atan2(f32::from_bits(y32.to_bits() ^ SIGN32), x32).to_bits()
                        == (a32.to_bits() ^ SIGN32)
                );
            }
            let mut u = draw_unit_f64(&mut t) * 2.0 - 1.0;
            let mut sign = if t.bool() { SIGN64 } else { 0 };
            let mut u_small = f64::from_bits(
                sign | (t.uint_span(960, 1022) << 52) | t.uint_span(0, 0x000f_ffff_ffff_ffff),
            );
            for v in [u, u_small] {
                let mut s = v.b_asin();
                let mut c = v.b_acos();
                assert!(
                    f64::from_bits(v.to_bits() ^ SIGN64).b_asin().to_bits()
                        == (s.to_bits() ^ SIGN64)
                );
                assert_near64(s + c, std::f64::consts::FRAC_PI_2, 1.0e-14);
                assert_near64(s.b_sin(), v, 1.0e-14);
                assert_near64(c.b_cos(), v, 1.0e-14);
            }
            assert!(heme_math::pow(x, 0.0).to_bits() == (1.0f64).to_bits());
            assert!(heme_math::pow(x, -0.0).to_bits() == (1.0f64).to_bits());
            assert!(heme_math::pow(1.0, y).to_bits() == (1.0f64).to_bits());
            let mut ax = x.abs();
            if x.is_finite() && ax >= 1.0e-100 && ax <= 1.0e100 {
                assert_ulp64(heme_math::pow(ax, 0.5), ax.sqrt(), 1);
                assert_ulp64(heme_math::pow(ax, 2.0), ax * ax, 1);
                assert_ulp64(heme_math::pow(ax, -1.0), 1.0 / ax, 1);
            }
        }
    }
}

fn c_log1p64_neg0() -> f64 {
    heme_math::log1p(-0.0)
}

fn c_log1p64_small() -> f64 {
    heme_math::log1p(1.0e-12)
}

fn c_log1p64_neg_near1() -> f64 {
    heme_math::log1p(f64::from_bits(0xbfef_ffff_ffff_ffffu64))
}

fn c_log1p64_max() -> f64 {
    heme_math::log1p(f64::MAX)
}

fn c_log1p32_small() -> f32 {
    heme_math::single::log1p(1.0e-7f32)
}

fn c_sinh64_neg0() -> f64 {
    heme_math::sinh(-0.0)
}

fn c_sinh64_small() -> f64 {
    heme_math::sinh(-1.0e-8)
}

fn c_sinh64_one() -> f64 {
    heme_math::sinh(1.0)
}

fn c_sinh64_max_fin() -> f64 {
    heme_math::sinh(f64::from_bits(0x4086_33ce_8fb9_f87du64))
}

fn c_sinh32_max_fin() -> f32 {
    heme_math::single::sinh(f32::from_bits(0x42b2_d4fcu32))
}

fn c_cosh64_zero() -> f64 {
    heme_math::cosh(-0.0)
}

fn c_cosh64_one() -> f64 {
    heme_math::cosh(-1.0)
}

fn c_cosh64_max_fin() -> f64 {
    heme_math::cosh(f64::from_bits(0x4086_33ce_8fb9_f87du64))
}

fn c_cosh32_max_fin() -> f32 {
    heme_math::single::cosh(f32::from_bits(0x42b2_d4fcu32))
}

fn c_erf64_neg0() -> f64 {
    heme_math::erf(-0.0)
}

fn c_erf64_sub() -> f64 {
    heme_math::erf(f64::from_bits(5u64))
}

fn c_erf64_one() -> f64 {
    heme_math::erf(1.0)
}

fn c_erf32_one() -> f32 {
    heme_math::single::erf(1.0f32)
}

fn c_erfc64_neg0() -> f64 {
    heme_math::erfc(-0.0)
}

fn c_erfc64_mid() -> f64 {
    heme_math::erfc(f64::from_bits(0x3fea_a149_3c23_0bd3u64))
}

fn c_erfc64_tail() -> f64 {
    heme_math::erfc(f64::from_bits(0x403b_3814_6134_f675u64))
}

fn c_erfc32_tail() -> f32 {
    heme_math::single::erfc(f32::from_bits(0x4120_ddfbu32))
}

fn exercise_heap_free(a: f32, b: f64) -> f64 {
    (a.b_log1p() as f64)
        + (a.b_sinh() as f64)
        + (a.b_cosh() as f64)
        + (a.b_erf() as f64)
        + (a.b_erfc() as f64)
        + b.b_log1p()
        + b.b_sinh()
        + b.b_cosh()
        + b.b_erf()
        + b.b_erfc()
}

#[test]
fn log1p_sinh_cosh_erf_erfc_match_const_eval_and_stay_heap_free() {
    assert!(c_log1p64_neg0().to_bits() == SIGN64);
    assert!(c_log1p64_small().to_bits() == heme_math::log1p(bb64(1.0e-12)).to_bits());
    assert!(
        c_log1p64_neg_near1().to_bits()
            == heme_math::log1p(bb64(f64::from_bits(0xbfef_ffff_ffff_ffffu64))).to_bits()
    );
    assert!(c_log1p64_max().to_bits() == heme_math::log1p(bb64(f64::MAX)).to_bits());
    assert!(c_log1p32_small().to_bits() == heme_math::single::log1p(bb32(1.0e-7f32)).to_bits());
    assert!(c_sinh64_neg0().to_bits() == SIGN64);
    assert!(c_sinh64_small().to_bits() == heme_math::sinh(bb64(-1.0e-8)).to_bits());
    assert!(c_sinh64_one().to_bits() == heme_math::sinh(bb64(1.0)).to_bits());
    assert!(c_sinh64_max_fin().to_bits() == 0x7fef_ffff_ffff_fd3bu64);
    assert!(
        c_sinh64_max_fin().to_bits()
            == heme_math::sinh(bb64(f64::from_bits(0x4086_33ce_8fb9_f87du64))).to_bits()
    );
    assert!(c_sinh32_max_fin().to_bits() == 0x7f7f_ffecu32);
    assert!(c_cosh64_zero().to_bits() == (1.0f64).to_bits());
    assert!(c_cosh64_one().to_bits() == heme_math::cosh(bb64(-1.0)).to_bits());
    assert!(c_cosh64_max_fin().to_bits() == 0x7fef_ffff_ffff_fd3bu64);
    assert!(
        c_cosh64_max_fin().to_bits()
            == heme_math::cosh(bb64(f64::from_bits(0x4086_33ce_8fb9_f87du64))).to_bits()
    );
    assert!(c_cosh32_max_fin().to_bits() == 0x7f7f_ffecu32);
    assert!(c_erf64_neg0().to_bits() == SIGN64);
    assert!(c_erf64_sub().to_bits() == 6u64);
    assert!(c_erf64_one().to_bits() == heme_math::erf(bb64(1.0)).to_bits());
    assert!(c_erf32_one().to_bits() == heme_math::single::erf(bb32(1.0f32)).to_bits());
    assert!(c_erfc64_neg0().to_bits() == (1.0f64).to_bits());
    assert!(
        c_erfc64_mid().to_bits()
            == heme_math::erfc(bb64(f64::from_bits(0x3fea_a149_3c23_0bd3u64))).to_bits()
    );
    assert!(c_erfc64_tail().to_bits() == 1u64);
    assert!(
        c_erfc64_tail().to_bits()
            == heme_math::erfc(bb64(f64::from_bits(0x403b_3814_6134_f675u64))).to_bits()
    );
    assert!(c_erfc32_tail().to_bits() == 1u32);
    for (a, b) in [
        (0.25f32, 0.25f64),
        (0.5, 0.5),
        (1.0, 1.0),
        (2.5, 2.5),
        (25.0, 25.0),
    ] {
        assert!(exercise_heap_free(bb32(a), bb64(b)).is_finite());
    }
}

#[test]
fn f64_and_f32_log1p_preserve_specials_avoid_cancellation_and_match_mpfr() {
    for bad in [
        f64::NAN,
        -f64::NAN,
        f64::from_bits(0x7ff8_1234_5678_9abcu64),
        f64::from_bits(0xbff0_0000_0000_0001u64),
        -2.0,
        f64::NEG_INFINITY,
    ] {
        let mut x: f64 = bb64(bad);
        assert!(heme_math::log1p(x).is_nan() && x.b_log1p().is_nan());
    }
    for bad32 in [
        f32::NAN,
        -f32::NAN,
        f32::from_bits(0xbf80_0001u32),
        -2.0f32,
        f32::NEG_INFINITY,
    ] {
        let mut x: f32 = bb32(bad32);
        assert!(heme_math::single::log1p(x).is_nan() && x.b_log1p().is_nan());
    }
    assert!(heme_math::log1p(bb64(-1.0)) == f64::NEG_INFINITY);
    assert!(heme_math::log1p(bb64(f64::INFINITY)) == f64::INFINITY);
    assert!(heme_math::log1p(bb64(0.0)).to_bits() == 0u64);
    assert!(heme_math::log1p(bb64(-0.0)).to_bits() == SIGN64);
    assert!(heme_math::single::log1p(bb32(-1.0f32)) == f32::NEG_INFINITY);
    assert!(heme_math::single::log1p(bb32(f32::INFINITY)) == f32::INFINITY);
    assert!(heme_math::single::log1p(bb32(0.0f32)).to_bits() == 0u32);
    assert!(heme_math::single::log1p(bb32(-0.0f32)).to_bits() == SIGN32);

    // Subnormals and tiny values return x identically.
    for bits in [
        1u64,
        0x000f_ffff_ffff_ffffu64,
        0x0010_0000_0000_0000u64,
        0x3c8f_ffff_ffff_ffffu64,
    ] {
        let mut p: f64 = bb64(f64::from_bits(bits));
        let mut n: f64 = bb64(f64::from_bits(bits | SIGN64));
        assert!(p.b_log1p().to_bits() == bits);
        assert!(n.b_log1p().to_bits() == (bits | SIGN64));
    }
    for bits32 in [1u32, 0x007f_ffffu32, 0x0080_0000u32, 0x337f_ffffu32] {
        let mut p: f32 = bb32(f32::from_bits(bits32));
        let mut n: f32 = bb32(f32::from_bits(bits32 | SIGN32));
        assert!(p.b_log1p().to_bits() == bits32);
        assert!(n.b_log1p().to_bits() == (bits32 | SIGN32));
    }

    let mut vecs64: [(u64, u64); 30] = [
        (0x3c9c_d2b2_97d8_89bcu64, 0x3c9c_d2b2_97d8_89bcu64),
        (0xbc9c_d2b2_97d8_89bcu64, 0xbc9c_d2b2_97d8_89bcu64),
        (0x3d71_9799_812d_ea11u64, 0x3d71_9799_812d_e065u64),
        (0xbd71_9799_812d_ea11u64, 0xbd71_9799_812d_f3bdu64),
        (0x3e45_798e_e230_8c3au64, 0x3e45_798e_e063_6111u64),
        (0xbe45_798e_e230_8c3au64, 0xbe45_798e_e3fd_b764u64),
        (0x3f1a_36e2_eb1c_432du64, 0x3f1a_368d_0658_0001u64),
        (0xbf1a_36e2_eb1c_432du64, 0xbf1a_3738_d2cf_1fefu64),
        (0x3f84_7ae1_47ae_147bu64, 0x3f84_60d6_ccca_3677u64),
        (0xbf84_7ae1_47ae_147bu64, 0xbf84_9545_3e6f_d4b7u64),
        (0x3fd0_0000_0000_0000u64, 0x3fcc_8ff7_c79a_9a22u64),
        (0xbfd0_0000_0000_0000u64, 0xbfd2_6962_1134_db92u64),
        (0xbfd2_bec3_3301_8866u64, 0xbfd6_2e42_fefa_39eeu64),
        (0xbfd2_bec3_3301_8867u64, 0xbfd6_2e42_fefa_39efu64),
        (0x3fda_8279_99fc_ef32u64, 0x3fd6_2e42_fefa_39efu64),
        (0x3fda_8279_99fc_ef33u64, 0x3fd6_2e42_fefa_39f0u64),
        (0x3fe0_0000_0000_0000u64, 0x3fd9_f323_ecbf_984cu64),
        (0xbfe0_0000_0000_0000u64, 0xbfe6_2e42_fefa_39efu64),
        (0x3ff0_0000_0000_0000u64, 0x3fe6_2e42_fefa_39efu64),
        (0x4000_0000_0000_0000u64, 0x3ff1_93ea_7aad_030bu64),
        (0x4024_0000_0000_0000u64, 0x4003_2ee3_b77f_374cu64),
        (0x4059_0000_0000_0000u64, 0x4012_75e2_271b_ba31u64),
        (0x4341_c379_37e0_8000u64, 0x4042_6bb1_bbb5_5516u64),
        (0x54b2_49ad_2594_c37du64, 0x406c_c845_b54b_54f2u64),
        (0x7fef_ffff_ffff_ffffu64, 0x4086_2e42_fefa_39efu64),
        (0xbfef_0000_0000_0000u64, 0xc00b_b9d3_beb8_c86bu64),
        (0xbfef_0000_0000_0001u64, 0xc00b_b9d3_beb8_c873u64),
        (0xbfef_ffff_ffff_ffffu64, 0xc042_5e4f_7b27_37fau64),
        (0xbfef_0000_0000_0002u64, 0xc00b_b9d3_beb8_c87bu64),
        (0x3ffb_7e15_1628_aed2u64, 0x3ff0_0000_0000_0000u64),
    ];
    for row in vecs64 {
        let mut x: f64 = bb64(f64::from_bits(row.0));
        let mut got: f64 = heme_math::log1p(x);
        assert!(got.to_bits() == x.b_log1p().to_bits());
        assert!(ulp64(got, f64::from_bits(row.1)) <= 1u64);
    }

    // The double-rounding rows match `(float)round_f64(exact)`, 1 f32 ulp from 24-bit
    // round-to-nearest-even MPFR.
    let mut vecs32: [(u32, u32); 21] = [
        (0x33d6_bf95u32, 0x33d6_bf94u32),
        (0xb3d6_bf95u32, 0xb3d6_bf96u32),
        (0x38d1_b717u32, 0x38d1_b468u32),
        (0xb8d1_b717u32, 0xb8d1_b9c6u32),
        (0x3f00_0000u32, 0x3ecf_991fu32),
        (0xbf00_0000u32, 0xbf31_7218u32),
        (0x3f80_0000u32, 0x3f31_7218u32),
        (0x4000_0000u32, 0x3f8c_9f54u32),
        (0x4120_0000u32, 0x4019_771eu32),
        (0x42b2_0000u32, 0x408f_fe71u32),
        (0xbf7f_ffffu32, 0xc185_1592u32),
        (0x7f7f_ffffu32, 0x42b1_7218u32),
        (0x3540_0003u32, 0x353f_fffeu32),
        (0x3710_001bu32, 0x370f_fff2u32),
        (0x3efd_81adu32, 0x3ecd_eee2u32),
        (0x4107_8febu32, 0x400f_e5e8u32),
        (0x65d8_90d3u32, 0x4254_d1f8u32),
        (0x6f31_a8ecu32, 0x4284_5a88u32),
        (0xb53f_fffdu32, 0xb540_0002u32),
        (0xb70f_ffe5u32, 0xb710_000eu32),
        (0xbb0e_c8c4u32, 0xbb0e_f0a4u32),
    ];
    for row in vecs32 {
        let mut x: f32 = bb32(f32::from_bits(row.0));
        assert!(heme_math::single::log1p(x).to_bits() == row.1);
    }

    for base in [
        0xbc90_0000_0000_0000u64,
        0x3c90_0000_0000_0000u64,
        0xbfd2_bec3_3301_8866u64,
        0x3fda_8279_99fc_ef32u64,
    ] {
        let mut cur: u64 = if (base >> 63u64) != 0u64 {
            base + 64u64
        } else {
            base - 64u64
        };
        let mut prev: f64 = f64::NEG_INFINITY;
        for _ in 0i32..129i32 {
            let mut v: f64 = heme_math::log1p(bb64(f64::from_bits(cur)));
            assert!(v >= prev);
            prev = v;
            cur = step_up64(cur);
        }
    }
}

#[test]
fn f64_and_f32_sinh_and_cosh_preserve_specials_symmetry_overflow_range_and_match_mpfr() {
    assert!(heme_math::sinh(bb64(f64::NAN)).is_nan());
    assert!(heme_math::cosh(bb64(f64::NAN)).is_nan());
    assert!(heme_math::single::sinh(bb32(f32::NAN)).is_nan());
    assert!(heme_math::single::cosh(bb32(f32::NAN)).is_nan());
    assert!(heme_math::sinh(bb64(f64::from_bits(0xfff8_0000_0000_0000u64))).is_nan());
    assert!(heme_math::cosh(bb64(f64::from_bits(0xfff8_0000_0000_0000u64))).is_nan());
    assert!(heme_math::sinh(bb64(f64::from_bits(0x7ff8_0000_0000_1234u64))).is_nan());
    assert!(heme_math::cosh(bb64(f64::from_bits(0x7ff8_0000_0000_1234u64))).is_nan());
    assert!(heme_math::single::sinh(bb32(f32::from_bits(0xfff8_0000u32))).is_nan());
    assert!(heme_math::single::cosh(bb32(f32::from_bits(0xfff8_0000u32))).is_nan());
    assert!(heme_math::single::sinh(bb32(f32::from_bits(0x7ff8_1234u32))).is_nan());
    assert!(heme_math::single::cosh(bb32(f32::from_bits(0x7ff8_1234u32))).is_nan());

    assert!(heme_math::sinh(bb64(0.0)).to_bits() == 0u64);
    assert!(heme_math::sinh(bb64(-0.0)).to_bits() == SIGN64);
    assert!(heme_math::cosh(bb64(0.0)).to_bits() == (1.0f64).to_bits());
    assert!(heme_math::cosh(bb64(-0.0)).to_bits() == (1.0f64).to_bits());
    assert!(heme_math::sinh(bb64(f64::INFINITY)) == f64::INFINITY);
    assert!(heme_math::sinh(bb64(f64::NEG_INFINITY)) == f64::NEG_INFINITY);
    assert!(heme_math::cosh(bb64(f64::INFINITY)) == f64::INFINITY);
    assert!(heme_math::cosh(bb64(f64::NEG_INFINITY)) == f64::INFINITY);

    assert!(heme_math::single::sinh(bb32(0.0f32)).to_bits() == 0u32);
    assert!(heme_math::single::sinh(bb32(-0.0f32)).to_bits() == SIGN32);
    assert!(heme_math::single::cosh(bb32(0.0f32)).to_bits() == (1.0f32).to_bits());
    assert!(heme_math::single::cosh(bb32(-0.0f32)).to_bits() == (1.0f32).to_bits());
    assert!(heme_math::single::sinh(bb32(f32::INFINITY)) == f32::INFINITY);
    assert!(heme_math::single::sinh(bb32(f32::NEG_INFINITY)) == f32::NEG_INFINITY);
    assert!(heme_math::single::cosh(bb32(f32::INFINITY)) == f32::INFINITY);
    assert!(heme_math::single::cosh(bb32(f32::NEG_INFINITY)) == f32::INFINITY);

    // Subnormals preserved for sinh, 1.0 for cosh.
    for bits in [
        1u64,
        0x000f_ffff_ffff_ffffu64,
        0x0010_0000_0000_0000u64,
        0x3e2f_ffff_ffff_ffffu64,
        0x3e3f_ffff_ffff_ffffu64,
    ] {
        let mut p: f64 = bb64(f64::from_bits(bits));
        let mut n: f64 = bb64(f64::from_bits(bits | SIGN64));
        assert!(p.b_sinh().to_bits() == bits);
        assert!(n.b_sinh().to_bits() == (bits | SIGN64));
        assert!(p.b_cosh().to_bits() == (1.0f64).to_bits());
        assert!(n.b_cosh().to_bits() == (1.0f64).to_bits());
    }
    for bits32 in [
        1u32,
        0x007f_ffffu32,
        0x0080_0000u32,
        0x397f_ffffu32,
        0x38ff_ffffu32,
    ] {
        let mut p: f32 = bb32(f32::from_bits(bits32));
        let mut n: f32 = bb32(f32::from_bits(bits32 | SIGN32));
        assert!(p.b_sinh().to_bits() == bits32);
        assert!(n.b_sinh().to_bits() == (bits32 | SIGN32));
        assert!(p.b_cosh().to_bits() == (1.0f32).to_bits());
        assert!(n.b_cosh().to_bits() == (1.0f32).to_bits());
    }

    let mut sinh64_vecs: [(u64, u64); 19] = [
        (0x3ddb_7cdf_d9d7_bdbbu64, 0x3ddb_7cdf_d9d7_bdbbu64),
        (0x3e45_798e_e230_8c3au64, 0x3e45_798e_e230_8c3au64),
        (0x3f1a_36e2_eb1c_432du64, 0x3f1a_36e2_ebd7_e992u64),
        (0x3f84_7ae1_47ae_147bu64, 0x3f84_7af7_a654_e9efu64),
        (0x3fb9_9999_9999_999au64, 0x3fb9_a487_337b_59b3u64),
        (0x3fe0_0000_0000_0000u64, 0x3fe0_acd0_0fe6_3b97u64),
        (0x3ff0_0000_0000_0000u64, 0x3ff2_cd9f_c44e_b982u64),
        (0x4000_0000_0000_0000u64, 0x400d_03cf_63b6_e19fu64),
        (0x4024_0000_0000_0000u64, 0x40c5_829d_ced6_9992u64),
        (0x4035_e666_6666_6666u64, 0x41d8_2afc_ca72_7c17u64),
        (0x4036_0000_0000_0000u64, 0x41da_b5ad_b9c4_3600u64),
        (0x4036_1999_9999_999au64, 0x41dd_84cd_b5ac_2c90u64),
        (0x4059_0000_0000_0000u64, 0x48e3_494a_9b17_1bf5u64),
        (0x407f_4000_0000_0000u64, 0x6cf4_5ba2_a9f7_e439u64),
        (0x4086_2800_0000_0000u64, 0x7fcd_422d_2be5_dc9bu64),
        (0x4086_2e42_fefa_39efu64, 0x7fdf_ffff_ffff_ff2au64),
        (0x4086_3000_0000_0000u64, 0x7fe3_e21a_4645_07f9u64),
        (0x4086_33ce_8fb9_f87cu64, 0x7fef_ffff_ffff_f93bu64),
        (0x4086_33ce_8fb9_f87du64, 0x7fef_ffff_ffff_fd3bu64),
    ];
    for row in sinh64_vecs {
        let mut x: f64 = bb64(f64::from_bits(row.0));
        let mut g: f64 = heme_math::sinh(x);
        assert!(g.to_bits() == x.b_sinh().to_bits());
        assert!(ulp64(g, f64::from_bits(row.1)) <= 1u64);
        assert!(heme_math::sinh(-x).to_bits() == (g.to_bits() ^ SIGN64));
    }

    let mut cosh64_vecs: [(u64, u64); 19] = [
        (0x3ddb_7cdf_d9d7_bdbbu64, 0x3ff0_0000_0000_0000u64),
        (0x3e45_798e_e230_8c3au64, 0x3ff0_0000_0000_0000u64),
        (0x3f1a_36e2_eb1c_432du64, 0x3ff0_0000_0157_98eeu64),
        (0x3f84_7ae1_47ae_147bu64, 0x3ff0_0034_6de2_7853u64),
        (0x3fb9_9999_9999_999au64, 0x3ff0_147f_4022_4b38u64),
        (0x3fe0_0000_0000_0000u64, 0x3ff2_0ac1_862a_e8d0u64),
        (0x3ff0_0000_0000_0000u64, 0x3ff8_b075_51d9_f550u64),
        (0x4000_0000_0000_0000u64, 0x400e_18fa_0df2_d9bcu64),
        (0x4024_0000_0000_0000u64, 0x40c5_829d_d053_712du64),
        (0x4035_e666_6666_6666u64, 0x41d8_2afc_ca72_7c17u64),
        (0x4036_0000_0000_0000u64, 0x41da_b5ad_b9c4_3600u64),
        (0x4036_1999_9999_999au64, 0x41dd_84cd_b5ac_2c90u64),
        (0x4059_0000_0000_0000u64, 0x48e3_494a_9b17_1bf5u64),
        (0x407f_4000_0000_0000u64, 0x6cf4_5ba2_a9f7_e439u64),
        (0x4086_2800_0000_0000u64, 0x7fcd_422d_2be5_dc9bu64),
        (0x4086_2e42_fefa_39efu64, 0x7fdf_ffff_ffff_ff2au64),
        (0x4086_3000_0000_0000u64, 0x7fe3_e21a_4645_07f9u64),
        (0x4086_33ce_8fb9_f87cu64, 0x7fef_ffff_ffff_f93bu64),
        (0x4086_33ce_8fb9_f87du64, 0x7fef_ffff_ffff_fd3bu64),
    ];
    for row in cosh64_vecs {
        let mut x: f64 = bb64(f64::from_bits(row.0));
        let mut g: f64 = heme_math::cosh(x);
        assert!(g.to_bits() == x.b_cosh().to_bits());
        assert!(ulp64(g, f64::from_bits(row.1)) <= 1u64);
        assert!(heme_math::cosh(-x).to_bits() == g.to_bits());
    }

    // Exact overflow boundaries (and identity cosh^2 - sinh^2 == 1).
    let mut ovf64: f64 = bb64(f64::from_bits(0x4086_33ce_8fb9_f87eu64));
    assert!(ovf64.b_sinh() == f64::INFINITY && (-ovf64).b_sinh() == f64::NEG_INFINITY);
    assert!(ovf64.b_cosh() == f64::INFINITY && (-ovf64).b_cosh() == f64::INFINITY);
    assert!(bb64(710.0).b_sinh().is_finite());
    assert!(bb64(710.0).b_cosh().is_finite());
    let mut ovf32: f32 = bb32(f32::from_bits(0x42b2_d4fdu32));
    assert!(ovf32.b_sinh() == f32::INFINITY && (-ovf32).b_sinh() == f32::NEG_INFINITY);
    assert!(ovf32.b_cosh() == f32::INFINITY && (-ovf32).b_cosh() == f32::INFINITY);
    let mut max_fin32: f32 = bb32(f32::from_bits(0x42b2_d4fcu32));
    assert!(max_fin32.b_sinh().to_bits() == 0x7f7f_ffecu32);
    assert!(max_fin32.b_cosh().to_bits() == 0x7f7f_ffecu32);

    let mut id_xs: [f64; 5] = [0.0, 0.25, 1.0, 3.0, 5.0];
    for x in id_xs {
        let mut s: f64 = bb64(x).b_sinh();
        let mut c: f64 = bb64(x).b_cosh();
        assert!(((c - s) * (c + s) - 1.0).abs() <= 4.0 * f64::EPSILON * c * c);
    }

    // The last two rows match `(float)round_f64(exact)`, 1 f32 ulp from 24-bit MPFR.
    let mut sinh32_vecs: [(u32, u32); 13] = [
        (0x33d6_bf95u32, 0x33d6_bf95u32),
        (0xb3d6_bf95u32, 0xb3d6_bf95u32),
        (0x38d1_b717u32, 0x38d1_b717u32),
        (0xb8d1_b717u32, 0xb8d1_b717u32),
        (0x3f00_0000u32, 0x3f05_6680u32),
        (0xbf00_0000u32, 0xbf05_6680u32),
        (0x3f80_0000u32, 0x3f96_6cfeu32),
        (0xbf80_0000u32, 0xbf96_6cfeu32),
        (0x4000_0000u32, 0x4068_1e7bu32),
        (0x4120_0000u32, 0x462c_14eeu32),
        (0x42b2_0000u32, 0x7f28_e166u32),
        (0x3a12_85ffu32, 0x3a12_8600u32),
        (0xba12_85ffu32, 0xba12_8600u32),
    ];
    for row in sinh32_vecs {
        assert!(heme_math::single::sinh(bb32(f32::from_bits(row.0))).to_bits() == row.1);
    }
    let mut cosh32_vecs: [(u32, u32); 11] = [
        (0x33d6_bf95u32, 0x3f80_0000u32),
        (0xb3d6_bf95u32, 0x3f80_0000u32),
        (0x38d1_b717u32, 0x3f80_0000u32),
        (0xb8d1_b717u32, 0x3f80_0000u32),
        (0x3f00_0000u32, 0x3f90_560cu32),
        (0xbf00_0000u32, 0x3f90_560cu32),
        (0x3f80_0000u32, 0x3fc5_83abu32),
        (0xbf80_0000u32, 0x3fc5_83abu32),
        (0x4000_0000u32, 0x4070_c7d0u32),
        (0x4120_0000u32, 0x462c_14efu32),
        (0x42b2_0000u32, 0x7f28_e166u32),
    ];
    for row in cosh32_vecs {
        assert!(heme_math::single::cosh(bb32(f32::from_bits(row.0))).to_bits() == row.1);
    }

    for base in [
        0x3e30_0000_0000_0000u64,
        0x3e40_0000_0000_0000u64,
        0x4036_0000_0000_0000u64,
        0x4086_33ce_8fb9_f87du64,
    ] {
        let mut cur: u64 = base - 64u64;
        let mut prev_s: f64 = 0.0;
        let mut prev_c: f64 = 1.0;
        for _ in 0i32..129i32 {
            let mut x: f64 = bb64(f64::from_bits(cur));
            let mut s: f64 = x.b_sinh();
            let mut c: f64 = x.b_cosh();
            assert!(s >= prev_s && c >= prev_c);
            prev_s = s;
            prev_c = c;
            cur = cur + 1u64;
        }
    }
}

#[test]
fn f64_and_f32_erf_and_erfc_preserve_specials_symmetry_deep_tail_and_match_mpfr() {
    assert!(heme_math::erf(bb64(f64::NAN)).is_nan());
    assert!(heme_math::erfc(bb64(f64::NAN)).is_nan());
    assert!(heme_math::single::erf(bb32(f32::NAN)).is_nan());
    assert!(heme_math::single::erfc(bb32(f32::NAN)).is_nan());
    assert!(heme_math::erf(bb64(f64::from_bits(0xfff8_0000_0000_0000u64))).is_nan());
    assert!(heme_math::erfc(bb64(f64::from_bits(0xfff8_0000_0000_0000u64))).is_nan());
    assert!(heme_math::erf(bb64(f64::from_bits(0x7ff8_0000_0000_1234u64))).is_nan());
    assert!(heme_math::erfc(bb64(f64::from_bits(0x7ff8_0000_0000_1234u64))).is_nan());
    assert!(heme_math::single::erf(bb32(f32::from_bits(0xfff8_0000u32))).is_nan());
    assert!(heme_math::single::erfc(bb32(f32::from_bits(0xfff8_0000u32))).is_nan());
    assert!(heme_math::single::erf(bb32(f32::from_bits(0x7ff8_1234u32))).is_nan());
    assert!(heme_math::single::erfc(bb32(f32::from_bits(0x7ff8_1234u32))).is_nan());

    assert!(heme_math::erf(bb64(0.0)).to_bits() == 0u64);
    assert!(heme_math::erf(bb64(-0.0)).to_bits() == SIGN64);
    assert!(heme_math::erf(bb64(f64::INFINITY)).to_bits() == (1.0f64).to_bits());
    assert!(heme_math::erf(bb64(f64::NEG_INFINITY)).to_bits() == (-1.0f64).to_bits());
    assert!(heme_math::erfc(bb64(0.0)).to_bits() == (1.0f64).to_bits());
    assert!(heme_math::erfc(bb64(-0.0)).to_bits() == (1.0f64).to_bits());
    assert!(heme_math::erfc(bb64(f64::INFINITY)).to_bits() == 0u64);
    assert!(heme_math::erfc(bb64(f64::NEG_INFINITY)).to_bits() == (2.0f64).to_bits());

    assert!(heme_math::single::erf(bb32(0.0f32)).to_bits() == 0u32);
    assert!(heme_math::single::erf(bb32(-0.0f32)).to_bits() == SIGN32);
    assert!(heme_math::single::erf(bb32(f32::INFINITY)).to_bits() == (1.0f32).to_bits());
    assert!(heme_math::single::erf(bb32(f32::NEG_INFINITY)).to_bits() == (-1.0f32).to_bits());
    assert!(heme_math::single::erfc(bb32(0.0f32)).to_bits() == (1.0f32).to_bits());
    assert!(heme_math::single::erfc(bb32(-0.0f32)).to_bits() == (1.0f32).to_bits());
    assert!(heme_math::single::erfc(bb32(f32::INFINITY)).to_bits() == 0u32);
    assert!(heme_math::single::erfc(bb32(f32::NEG_INFINITY)).to_bits() == (2.0f32).to_bits());

    let mut erf64_vecs: [(u64, u64); 21] = [
        (0x0000_0000_0000_0001u64, 0x0000_0000_0000_0001u64),
        (0x0000_0000_0000_0005u64, 0x0000_0000_0000_0006u64),
        (0x2b2b_ff2e_e48e_0530u64, 0x2b2f_974c_d8b0_0f7eu64),
        (0x3d71_9799_812d_ea11u64, 0x3d73_d9c4_9b6a_903eu64),
        (0x3e45_798e_e230_8c3au64, 0x3e48_3b54_7fb7_9514u64),
        (0x3f1a_36e2_eb1c_432du64, 0x3f1d_946c_a440_1e6eu64),
        (0x3fb9_9999_9999_999au64, 0x3fbc_ca5e_a24f_b334u64),
        (0x3fd0_0000_0000_0000u64, 0x3fd1_af54_e232_d609u64),
        (0x3fde_6687_f455_a7d2u64, 0x3fdf_e393_f654_a787u64),
        (0x3fe0_0000_0000_0000u64, 0x3fe0_a7ef_5c18_edd2u64),
        (0x3fe8_0000_0000_0000u64, 0x3fe6_c1c9_759d_0e5fu64),
        (0x3feb_0000_0000_0000u64, 0x3fe8_8d1c_d474_a2e0u64),
        (0x3ff0_0000_0000_0000u64, 0x3fea_f767_a741_088bu64),
        (0x3ff4_0000_0000_0000u64, 0x3fed_8865_d98a_be01u64),
        (0x3ff8_0000_0000_0000u64, 0x3fee_ea55_5713_7ae0u64),
        (0x4000_0000_0000_0000u64, 0x3fef_d9ae_1427_95e3u64),
        (0x4006_cccc_cccc_cccdu64, 0x3fef_ff8b_47c3_20c2u64),
        (0x4008_0000_0000_0000u64, 0x3fef_ffd1_ac41_35f9u64),
        (0x4014_0000_0000_0000u64, 0x3fef_ffff_ffff_c9e8u64),
        (0x4017_9999_9999_999au64, 0x3fef_ffff_ffff_ffffu64),
        (0x4018_0000_0000_0000u64, 0x3ff0_0000_0000_0000u64),
    ];
    for row in erf64_vecs {
        let mut x: f64 = bb64(f64::from_bits(row.0));
        let mut g: f64 = heme_math::erf(x);
        assert!(g.to_bits() == x.b_erf().to_bits());
        assert!(ulp64(g, f64::from_bits(row.1)) <= 1u64);
        assert!(heme_math::erf(-x).to_bits() == (g.to_bits() ^ SIGN64));
    }

    let mut erfc64_vecs: [(u64, u64); 33] = [
        (0x0000_0000_0000_0001u64, 0x3ff0_0000_0000_0000u64),
        (0x000f_ffff_ffff_ffffu64, 0x3ff0_0000_0000_0000u64),
        (0x8000_0000_0000_0001u64, 0x3ff0_0000_0000_0000u64),
        (0xc018_0000_0000_0000u64, 0x4000_0000_0000_0000u64),
        (0xc014_0000_0000_0000u64, 0x3fff_ffff_ffff_e4f4u64),
        (0xc000_0000_0000_0000u64, 0x3fff_ecd7_0a13_caf2u64),
        (0xbff0_0000_0000_0000u64, 0x3ffd_7bb3_d3a0_8445u64),
        (0xbfe0_0000_0000_0000u64, 0x3ff8_53f7_ae0c_76e9u64),
        (0xbe45_798e_e230_8c3au64, 0x3ff0_0000_0307_6a90u64),
        (0xbca0_0000_0000_0000u64, 0x3ff0_0000_0000_0001u64),
        (0x3ca0_0000_0000_0000u64, 0x3fef_ffff_ffff_ffffu64),
        (0x3fb9_9999_9999_999au64, 0x3fec_66b4_2bb6_0999u64),
        (0x3fd0_0000_0000_0000u64, 0x3fe7_2855_8ee6_94fcu64),
        (0x3fe0_0000_0000_0000u64, 0x3fde_b021_47ce_245cu64),
        (0x3fea_a149_3c23_0bd3u64, 0x3fce_9f5f_4ec3_36c2u64),
        (0x3feb_0000_0000_0000u64, 0x3fcd_cb8c_ae2d_747fu64),
        (0x3ff0_0000_0000_0000u64, 0x3fc4_2261_62fb_ddd5u64),
        (0x3ff3_3333_3333_3333u64, 0x3fb6_f5a9_c269_7cc6u64),
        (0x3ff4_0000_0000_0000u64, 0x3fb3_bcd1_33aa_0ffcu64),
        (0x3ff8_ac58_d698_6146u64, 0x3f9d_e5a1_5e52_4eeau64),
        (0x4000_0000_0000_0000u64, 0x3f73_28f5_ec35_0e67u64),
        (0x4006_cccc_cccc_cccdu64, 0x3f0d_2e0f_37cf_7dffu64),
        (0x4008_0000_0000_0000u64, 0x3ef7_29df_6503_422au64),
        (0x4014_0000_0000_0000u64, 0x3d7b_0c1a_759f_7739u64),
        (0x4024_0000_0000_0000u64, 0x36a7_d8a7_f2a8_a2d0u64),
        (0x4034_0000_0000_0000u64, 0x1b8b_54f2_44df_93dfu64),
        (0x403a_0000_0000_0000u64, 0x02a2_84bf_e1cd_ea24u64),
        (0x403a_8000_0000_0000u64, 0x0043_df67_25a6_0cf5u64),
        (0x403a_cccc_cccc_cccdu64, 0x0000_0001_2bc9_e6c8u64),
        (0x403b_0000_0000_0000u64, 0x0000_0000_0001_9e0fu64),
        (0x403b_3333_3333_3333u64, 0x0000_0000_0000_0002u64),
        (0x403b_3814_6134_f675u64, 0x0000_0000_0000_0001u64),
        (0x403b_4ccc_cccc_cccdu64, 0x0000_0000_0000_0000u64),
    ];
    for row in erfc64_vecs {
        let mut x: f64 = bb64(f64::from_bits(row.0));
        let mut g: f64 = heme_math::erfc(x);
        assert!(g.to_bits() == x.b_erfc().to_bits());
        assert!(ulp64(g, f64::from_bits(row.1)) <= 1u64);
    }
    for sub in [
        0x0000_0000_0000_0001u64,
        0x000f_ffff_ffff_ffffu64,
        0x8000_0000_0000_0001u64,
    ] {
        assert!(heme_math::erfc(bb64(f64::from_bits(sub))).to_bits() == (1.0f64).to_bits());
    }
    // Pinned worst-case points: integer ulp64 distance to the nearest f64 and unrounded real ulp.
    // 2^-4 cliff peak: 2 integer ulp, +2.383 real ulp (...56a7 vs nearest ...56a5).
    assert!(
        heme_math::erfc(bb64(f64::from_bits(0x3ff5_133e_4a0e_7630u64))).to_bits()
            == 0x3faf_fec1_2127_56a7u64
    );
    assert!(
        ulp64(
            heme_math::erfc(bb64(f64::from_bits(0x3ff5_133e_4a0e_7630u64))),
            f64::from_bits(0x3faf_fec1_2127_56a5u64),
        ) == 2u64
    );
    // [26.5, 27.3], worst of a billion points (still normal at 26.532): 1 integer ulp, -1.301 real ulp
    // (...5b21 vs nearest ...5b22).
    assert!(
        heme_math::erfc(bb64(f64::from_bits(0x403a_8847_d9f0_d635u64))).to_bits()
            == 0x001c_9083_da03_5b21u64
    );
    assert!(
        ulp64(
            heme_math::erfc(bb64(f64::from_bits(0x403a_8847_d9f0_d635u64))),
            f64::from_bits(0x001c_9083_da03_5b22u64),
        ) == 1u64
    );
    // True subnormal (x = 26.5456): the nearest `f64`.
    assert!(
        heme_math::erfc(bb64(f64::from_bits(0x403a_8bad_ff45_8985u64))).to_bits()
            == 0x000e_1c53_5459_a47bu64
    );
    assert!(heme_math::erfc(bb64(28.0)).to_bits() == 0u64);
    assert!(heme_math::erfc(bb64(100.0)).to_bits() == 0u64);
    assert!(heme_math::erfc(bb64(-100.0)).to_bits() == (2.0f64).to_bits());

    // f32 exact boundaries and pinned MPFR vectors.
    assert!(heme_math::single::erf(bb32(f32::from_bits(0x407a_d444u32))) < 1.0f32);
    assert!(
        heme_math::single::erf(bb32(f32::from_bits(0x407a_d445u32))).to_bits()
            == (1.0f32).to_bits()
    );
    assert!(heme_math::single::erfc(bb32(f32::from_bits(0x4120_ddfbu32))).to_bits() == 1u32);
    assert!(heme_math::single::erfc(bb32(f32::from_bits(0x4120_ddfcu32))).to_bits() == 0u32);
    let mut erf32_vecs: [(u32, u32); 14] = [
        (0x0000_0001u32, 0x0000_0001u32),
        (0x007f_ffffu32, 0x0090_6eb9u32),
        (0x8000_0001u32, 0x8000_0001u32),
        (0x33d6_bf95u32, 0x33f2_514du32),
        (0xb3d6_bf95u32, 0xb3f2_514du32),
        (0x38d1_b717u32, 0x38ec_a365u32),
        (0xb8d1_b717u32, 0xb8ec_a365u32),
        (0x3f00_0000u32, 0x3f05_3f7bu32),
        (0xbf00_0000u32, 0xbf05_3f7bu32),
        (0x3f80_0000u32, 0x3f57_bb3du32),
        (0xbf80_0000u32, 0xbf57_bb3du32),
        (0x4000_0000u32, 0x3f7e_cd71u32),
        (0x4120_0000u32, 0x3f80_0000u32),
        (0x42b2_0000u32, 0x3f80_0000u32),
    ];
    for row in erf32_vecs {
        assert!(heme_math::single::erf(bb32(f32::from_bits(row.0))).to_bits() == row.1);
    }
    let mut erfc32_vecs: [(u32, u32); 17] = [
        (0x0000_0001u32, 0x3f80_0000u32),
        (0x007f_ffffu32, 0x3f80_0000u32),
        (0x8000_0001u32, 0x3f80_0000u32),
        (0x33d6_bf95u32, 0x3f7f_fffeu32),
        (0xb3d6_bf95u32, 0x3f80_0001u32),
        (0x38d1_b717u32, 0x3f7f_f89bu32),
        (0xb8d1_b717u32, 0x3f80_03b3u32),
        (0x3f00_0000u32, 0x3ef5_810au32),
        (0xbf00_0000u32, 0x3fc2_9fbdu32),
        (0x3f80_0000u32, 0x3e21_130bu32),
        (0xbf80_0000u32, 0x3feb_dd9fu32),
        (0x4000_0000u32, 0x3b99_47afu32),
        (0x4120_0000u32, 0x0000_0001u32),
        (0x42b2_0000u32, 0x0000_0000u32),
        // Double-rounding midpoint: (float)round_f64(exact), 1 f32 ulp from 24-bit MPFR.
        (0xb76c_9f62u32, 0x3f80_0086u32),
        // Negative saturation transition into 2.0f32.
        (0xc075_47cau32, 0x3fff_ffffu32),
        (0xc075_47cbu32, 0x4000_0000u32),
    ];
    for row in erfc32_vecs {
        assert!(heme_math::single::erfc(bb32(f32::from_bits(row.0))).to_bits() == row.1);
    }

    // Monotonicity across interval boundaries and erf + erfc == 1.
    let mut sum_xs: [f64; 6] = [-1.5, -0.5, 0.0, 0.5, 1.0, 1.5];
    for x in sum_xs {
        let mut bx: f64 = bb64(x);
        assert!((bx.b_erf() + bx.b_erfc() - 1.0).abs() <= 1.0e-15);
    }
    for base in [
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
    ] {
        // Start 64 ulps below `base` in numeric order and walk upward: negative IEEE-754 bit
        // patterns increase as values decrease, so `step_up64` subtracts one from negative bits.
        let mut cur: u64 = if (base >> 63u64) != 0u64 {
            base + 64u64
        } else {
            base - 64u64
        };
        let mut prev_e: f64 = -1.0;
        let mut prev_c: f64 = 2.0;
        for _ in 0i32..129i32 {
            let mut x: f64 = bb64(f64::from_bits(cur));
            let mut e: f64 = x.b_erf();
            let mut c: f64 = x.b_erfc();
            assert!(e >= prev_e && c <= prev_c);
            prev_e = e;
            prev_c = c;
            cur = step_up64(cur);
        }
    }
}

// New in v0.0.24 and v0.0.25.

const TRIG64_EXACT_VECS: [(TrigFn, u64, u64); 14] = [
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

#[test]
fn f64_sin_and_cos_are_exact_where_the_former_kernels_were_one_ulp_off() {
    // The rows that upstream added to "f64 sin and cos and f32 cos preserve accuracy on large Cody-Waite and cancellation angles".
    for (which, xbits, want_bits) in TRIG64_EXACT_VECS {
        let x = bb64(f64::from_bits(xbits));
        let nx = bb64(f64::from_bits(xbits ^ SIGN64));
        match which {
            TrigFn::Sin => {
                assert_eq!(heme_math::sin(x).to_bits(), want_bits);
                assert_eq!(heme_math::sin(nx).to_bits(), want_bits ^ SIGN64);
            }
            TrigFn::Cos => {
                assert_eq!(heme_math::cos(x).to_bits(), want_bits);
                assert_eq!(heme_math::cos(nx).to_bits(), want_bits);
            }
        }
        check_sin_cos_bits(x);
        check_sin_cos_bits(nx);
    }
}

#[test]
fn f64_atan2_keeps_low_part_of_pi_for_negative_x() {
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
        let bx = bb64(x);
        let ny = f64::from_bits(y.to_bits() ^ SIGN64);
        assert_eq!(heme_math::atan2(bb64(y), bx).to_bits(), wb);
        assert_eq!(heme_math::atan2(bb64(ny), bx).to_bits(), (wb | SIGN64));
    }
    assert_eq!(
        heme_math::atan2(2.5e-16, -1.0).to_bits(),
        0x4009_21fb_5444_2d18
    );
    assert_eq!(
        heme_math::atan2(1.0e16, -1.0).to_bits(),
        0x3ff9_21fb_5444_2d19
    );
}

#[test]
fn f64_atan2_positive_x_branch_matches_mpfr_boundary_and_cliff_vectors() {
    let exact_rows: [(u64, u64, u64); 4] = [
        (0xe52149c0cdece74e, 0x6540f4a7d6ff959f, 0xbfcff270cf92f3bf),
        (0xd2a046ca7f47fb07, 0x52ae21e983c19567, 0xbfdfb25d948f6b13),
        (0xe6f47659ee38ae72, 0x66f1daa336a170cd, 0xbfeb4ec3f86745b9),
        (0x80038dc55501dab2, 0x000e26b8eb4b55cb, 0xbfcf7e45a6f8b026),
    ];
    for &(yb, xb, wb) in exact_rows.iter() {
        let y = bb64(f64::from_bits(yb));
        let x = bb64(f64::from_bits(xb));
        assert_eq!(heme_math::atan2(y, x).to_bits(), wb);
        let ny = bb64(f64::from_bits(yb ^ SIGN64));
        assert_eq!(heme_math::atan2(ny, x).to_bits(), (wb ^ SIGN64));
    }
    // Worst-case measured vectors stay within 1 integer ulp.
    let worst_rows: [(u64, u64, u64); 4] = [
        (0x551d5f3fc5b0c2ec, 0x55252adb1f278c95, 0x3fe368e72886ff1b),
        (0xb3ae47c439af9622, 0x3399267c5c1e18ef, 0xbff2d5b813890917),
        (0x5505dc878bffbbea, 0xd4fdd42fdeb6f8bd, 0x40015b1f28d0077d),
        (0x7fe19c50f94ef916, 0x7fe97df787a8502b, 0x3fe3586b13b6a09d),
    ];
    for &(yb, xb, target) in worst_rows.iter() {
        let y = bb64(f64::from_bits(yb));
        let x = bb64(f64::from_bits(xb));
        assert_ulp64(heme_math::atan2(y, x), f64::from_bits(target), 1);
    }
    assert_eq!(
        heme_math::atan2(bb64(1.0e-9), bb64(1.0)).to_bits(),
        0x3e11_2e0b_e826_d695
    );
    assert_eq!(
        heme_math::atan2(bb64(1.0), bb64(1.0e-300)).to_bits(),
        0x3ff9_21fb_5444_2d18
    );
    assert_eq!(
        heme_math::atan2(bb64(f64::from_bits(1)), bb64(f64::from_bits(1))).to_bits(),
        0x3fe9_21fb_5444_2d18
    );
    assert_eq!(
        heme_math::atan2(bb64(f64::MAX), bb64(f64::MIN_POSITIVE)).to_bits(),
        0x3ff9_21fb_5444_2d18
    );
    assert_eq!(heme_math::atan2(bb64(0.0), bb64(1.0)).to_bits(), 0);
    assert_eq!(heme_math::atan2(bb64(-0.0), bb64(1.0)).to_bits(), SIGN64);
    for &xb in [0x1a70_0000_0000_0000u64, 0x6570_0000_0000_0000].iter() {
        let x = f64::from_bits(xb);
        assert_eq!(heme_math::atan2(bb64(0.0), bb64(x)).to_bits(), 0);
        assert_eq!(heme_math::atan2(bb64(-0.0), bb64(x)).to_bits(), SIGN64);
    }
    // Power-of-two scaling across the 2^-511/2^513 cutoffs is bit-exact for every interval.
    for &sb in [
        0x1a70_0000_0000_0000u64,
        0x6570_0000_0000_0000,
        0x07b0_0000_0000_0000,
        0x7830_0000_0000_0000,
    ]
    .iter()
    {
        let scale: f64 = f64::from_bits(sb);
        for &(y, x) in [
            (0.3f64, 1.0f64),
            (0.5, 1.0),
            (1.0, 1.0),
            (1.5, 1.0),
            (4.0, 1.0),
        ]
        .iter()
        {
            let a = heme_math::atan2(bb64(y), bb64(x));
            let scaled = heme_math::atan2(bb64(y * scale), bb64(x * scale));
            assert_eq!(scaled.to_bits(), a.to_bits());
        }
    }
}

#[test]
fn f32_sin_and_cos_match_mpfr_near_k_pi_2_and_preserve_subnormal_bits() {
    // MPFR RNE targets near k*pi/2 (including worst-case binary32 cancellation) and cutoffs.
    let trig_rows: [(u32, u32, u32); 11] = [
        (0x43fce5f1, 0xb20fd1de, 0xbf800000),
        (0x45d1d93c, 0xbf800000, 0xb439f432),
        (0x45fce5f1, 0x340fd1de, 0x3f800000),
        (0xc4c71933, 0x3467d587, 0xbf800000),
        (0xc5b6f2dd, 0x3f800000, 0x344dcdee),
        (0x461c3ec2, 0xb81a229a, 0xbf800000),
        (0x4aea9230, 0x3f35d044, 0xbf3438bd),
        (0x44101edd, 0xbf800000, 0xb75cdbca),
        (0x6f79be45, 0x3f800000, 0xb0ddeea9),
        (0x50a3e87f, 0x3f800000, 0xb10a4ed8),
        (0x437ce5f1, 0x3f800000, 0xb18fd1de),
    ];
    for &(xb, ws, wc) in trig_rows.iter() {
        let x = bb32(f32::from_bits(xb));
        let s: f32 = heme_math::single::sin(x);
        let c: f32 = heme_math::single::cos(x);
        assert_eq!(s.to_bits(), ws);
        assert_eq!(c.to_bits(), wc);
        let (scs, scc) = heme_math::single::sin_cos(x);
        assert!(scs.to_bits() == ws && scc.to_bits() == wc);
        let nx = bb32(f32::from_bits(xb ^ SIGN32));
        assert_eq!(heme_math::single::sin(nx).to_bits(), (ws ^ SIGN32));
        assert_eq!(heme_math::single::cos(nx).to_bits(), wc);
    }
    for &bits in [
        0u32,
        0x8000_0000,
        1,
        2,
        0x0000_ffff,
        0x0040_0000,
        0x007f_ffff,
        0x0080_0000,
        0x8000_0001,
        0x8000_0002,
        0x8000_ffff,
        0x8040_0000,
        0x807f_ffff,
        0x8080_0000,
    ]
    .iter()
    {
        let x = bb32(f32::from_bits(bits));
        assert_eq!(heme_math::single::sin(x).to_bits(), bits);
        assert_eq!(heme_math::single::cos(x).to_bits(), 1.0f32.to_bits());
        let (s, c) = heme_math::single::sin_cos(x);
        assert!(s.to_bits() == bits && c.to_bits() == 1.0f32.to_bits());
    }
}

#[test]
fn f32_exp_keeps_ieee_754_subnormals_down_to_2_149() {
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
    let mut prev: u32 = INF32;
    for &(xb, wb) in rows.iter() {
        let got = heme_math::single::exp(bb32(f32::from_bits(xb))).to_bits();
        assert_eq!(got, wb);
        assert!(got <= prev);
        prev = got;
    }
    assert_eq!(
        heme_math::single::exp(bb32(f32::from_bits(0x42b1_7217))).to_bits(),
        0x7f7f_ff84
    );
    assert_eq!(
        heme_math::single::exp(bb32(f32::from_bits(0x42b1_7218))).to_bits(),
        INF32
    );
    assert!(heme_math::single::exp(bb32(f32::from_bits(0xffc0_0001))).is_nan());
}

#[test]
fn erf_of_small_arguments_is_exact_on_two_cliffs() {
    // The rows that upstream added to `std/math/special_tests.blood`.
    for (xb, wb) in [
        (0x3efc_5bbc_64d0_c85d, 0x3eff_ffbc_194f_8fcd),
        (0x3efc_5bbc_64d0_c4e5, 0x3eff_ffbc_194f_8be3),
        (0x3fac_634f_01d4_3a9a, 0x3faf_ffe2_671b_9347),
        (0x3fac_6363_ca6b_c857, 0x3faf_fff9_c853_279f),
        (0x3f9c_5cba_21b1_1fe6, 0x3f9f_fec2_33da_a94b),
    ] {
        assert_eq!(heme_math::erf(bb64(f64::from_bits(xb))).to_bits(), wb);
        assert_eq!(
            heme_math::erf(bb64(f64::from_bits(xb ^ SIGN64))).to_bits(),
            wb ^ SIGN64
        );
    }
}
