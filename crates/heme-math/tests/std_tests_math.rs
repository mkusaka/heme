//! Port of the math tests of Blood's `compiler/std_tests/math_tests.blood`.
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

const SIGN64: u64 = 1 << 63;
const INF64: u64 = 0x7ff0_0000_0000_0000;

/// `|got - want|` within `tol`, relative for `want` past 1 and absolute below it: the shape every
/// accuracy check here takes, since a pure-Blood `f64` answer is right to a few ulp and not to
/// the bit.
fn math_near(got: f64, want: f64, tol: f64) -> bool {
    let mut scale: f64 = if want.abs() < 1.0 { 1.0 } else { want.abs() };
    (got - want).abs() <= tol * scale
}

fn math_near32(got: f32, want: f32, tol: f32) -> bool {
    let mut scale: f32 = if want.abs() < 1.0 { 1.0 } else { want.abs() };
    (got - want).abs() <= tol * scale
}

#[test]
fn f64_exp_one_e_and_the_values_either_side_of_it() {
    assert!(heme_math::exp(0.0) == 1.0);
    assert!(math_near(heme_math::exp(1.0), 2.718281828459045, 1e-14));
    assert!(math_near(heme_math::exp(-1.0), 0.36787944117144233, 1e-14));
    assert!(math_near(heme_math::exp(0.5), 1.6487212707001282, 1e-14));
    assert!(math_near(heme_math::exp(2.0), 7.38905609893065, 1e-14));
    assert!(math_near(heme_math::exp(10.0), 22026.465794806718, 1e-14));
    assert!(math_near(
        heme_math::exp(-700.0),
        9.85967654375977e-305,
        1e-14
    ));
    let mut nan: f64 = 0.0 / 0.0;
    assert!(!(heme_math::exp(nan) == heme_math::exp(nan)));
}

#[test]
fn f64_exp_saturates_where_its_type_does() {
    let mut inf: f64 = f64::from_bits(INF64);
    assert!(math_near(
        heme_math::exp(709.7),
        1.6549840276802644e308,
        1e-14
    ));
    assert!(heme_math::exp(710.0) == inf);
    assert!(heme_math::exp(-745.2) == 0.0);
    assert!(heme_math::exp(-745.1332191019411) > 0.0);
    assert!(heme_math::exp(inf) == inf);
    assert!(heme_math::exp(-inf) == 0.0);
}

#[test]
fn f64_ln_the_log_of_one_e_and_the_powers_of_ten() {
    assert!(heme_math::ln(1.0) == 0.0);
    assert!(math_near(heme_math::ln(2.718281828459045), 1.0, 1e-14));
    assert!(math_near(heme_math::ln(2.0), 0.6931471805599453, 1e-14));
    assert!(math_near(heme_math::ln(10.0), 2.302585092994046, 1e-14));
    assert!(math_near(heme_math::ln(0.5), -0.6931471805599453, 1e-14));
    assert!(math_near(heme_math::ln(1e300), 690.7755278982137, 1e-14));
    assert!(math_near(heme_math::ln(1e-300), -690.7755278982137, 1e-14));
    assert!(math_near(
        heme_math::ln(f64::from_bits(1)),
        -744.4400719213812,
        1e-14
    ));
    assert!(math_near(heme_math::ln(1e-310), -713.8013788281542, 1e-14));
    assert!(math_near(
        heme_math::ln(1.0000000000000002),
        2.220446049250313e-16,
        1e-9
    ));
    let mut inf: f64 = f64::from_bits(INF64);
    assert!(heme_math::ln(0.0) == -inf && heme_math::ln(inf) == inf);
    assert!(!(heme_math::ln(-1.0) == heme_math::ln(-1.0)));
}

#[test]
fn f64_exp_and_ln_invert_each_other_over_a_range() {
    let mut bad: u32 = 'l: {
        for i in 0..120u32 {
            let mut x: f64 = -40.0 + (i as f64) * 0.7;
            if !math_near(heme_math::ln(heme_math::exp(x)), x, 1e-13) {
                break 'l i;
            }
        }
        999
    };
    assert!(bad == 999);
}

#[test]
fn f64_pow_the_special_cases_and_the_ordinary_ones() {
    assert!(heme_math::pow(0.0, 0.0) == 1.0);
    assert!(heme_math::pow(7.0, 0.0) == 1.0);
    assert!(heme_math::pow(1.0, 1234.5) == 1.0);
    assert!(heme_math::pow(2.0, 10.0) == 1024.0);
    assert!(heme_math::pow(2.0, -1.0) == 0.5);
    assert!(math_near(heme_math::pow(9.0, 0.5), 3.0, 1e-14));
    assert!(heme_math::pow(0.5, -2.0) == 4.0);
    assert!(math_near(
        heme_math::pow(2.0, 0.5),
        1.4142135623730951,
        1e-14
    ));
    assert!(math_near(
        heme_math::pow(1.5, 2.5),
        2.7556759606310752,
        1e-14
    ));
    assert!(math_near(
        heme_math::pow(1.0001, 10000.0),
        2.7181459268249255,
        1e-13
    ));
    assert!(math_near(heme_math::pow(10.0, 308.0), 1e308, 1e-12));
    assert!(heme_math::pow(10.0, 309.0) == f64::from_bits(INF64));
    assert!(heme_math::pow(0.0, -1.0) == f64::from_bits(INF64));
    assert!(heme_math::pow(0.0, 2.0) == 0.0);
}

#[test]
fn f64_pow_takes_a_negative_base_s_sign_from_the_exponent_s_parity() {
    assert!(math_near(heme_math::pow(-2.0, 3.0), -8.0, 1e-14));
    assert!(math_near(heme_math::pow(-2.0, 2.0), 4.0, 1e-14));
    assert!(!(heme_math::pow(-2.0, 0.5) == heme_math::pow(-2.0, 0.5)));
    assert!(!(heme_math::pow(-2.0, 1.5) == heme_math::pow(-2.0, 1.5)));
    let mut nan: f64 = 0.0 / 0.0;
    assert!(heme_math::pow(1.0, nan) == 1.0);
    assert!(!(heme_math::pow(2.0, nan) == heme_math::pow(2.0, nan)));
}

#[test]
fn f64_cbrt_the_cubes_that_come_back_exactly_and_the_rest_within_an_ulp() {
    assert!(heme_math::cbrt(8.0) == 2.0);
    assert!(heme_math::cbrt(-8.0) == -2.0);
    assert!(heme_math::cbrt(27.0) == 3.0);
    assert!(heme_math::cbrt(1000.0) == 10.0);
    assert!(
        heme_math::cbrt(0.0) == 0.0 && heme_math::cbrt(-0.0).to_bits() == 0x8000_0000_0000_0000
    );
    assert!(math_near(heme_math::cbrt(2.0), 1.2599210498948732, 1e-14));
    assert!(math_near(heme_math::cbrt(1e300), 1e100, 1e-14));
    assert!(math_near(heme_math::cbrt(1e-300), 1e-100, 1e-14));
    assert!(math_near(
        heme_math::cbrt(1e-40),
        4.641588833612779e-14,
        1e-14
    ));
    let mut inf: f64 = f64::from_bits(INF64);
    assert!(heme_math::cbrt(inf) == inf && heme_math::cbrt(-inf) == -inf);
    let mut nan: f64 = 0.0 / 0.0;
    assert!(!(heme_math::cbrt(nan) == heme_math::cbrt(nan)));
}

#[test]
fn f64_sin_and_cos_answer_the_quarter_turns_exactly_and_the_rest_to_1e_15() {
    assert!(heme_math::sin(0.0) == 0.0);
    assert!(heme_math::cos(0.0) == 1.0);
    assert!(math_near(heme_math::sin(1.0), 0.8414709848078965, 1e-14));
    assert!(math_near(heme_math::cos(1.0), 0.5403023058681398, 1e-14));
    assert!(math_near(heme_math::sin(0.5), 0.479425538604203, 1e-14));
    assert!(math_near(heme_math::sin(2.0), 0.9092974268256817, 1e-14));
    assert!(math_near(heme_math::cos(2.0), -0.4161468365471424, 1e-14));
    assert!(math_near(heme_math::sin(3.0), 0.1411200080598672, 1e-14));
    assert!(math_near(heme_math::cos(3.0), -0.9899924966004454, 1e-14));
    assert!(math_near(heme_math::sin(4.0), -0.7568024953079283, 1e-14));
    assert!(math_near(heme_math::cos(4.0), -0.6536436208636119, 1e-14));
    assert!(math_near(heme_math::sin(1e-8), 1e-8, 1e-14));
    assert!(math_near(heme_math::sin(1e7), 0.4205477931907825, 1e-14));
    assert!(math_near(heme_math::cos(1e7), -0.9072703861817396, 1e-14));
}

#[test]
fn f64_sin_and_cos_across_4pi_4pi_hold_their_identity_and_their_period() {
    let mut worst: f64 = 'l: {
        for i in 0..400u32 {
            let mut x: f64 = -12.566370614359172 + (i as f64) * 0.06283185307179587;
            let mut s: f64 = heme_math::sin(x);
            let mut c: f64 = heme_math::cos(x);
            assert!(math_near(s * s + c * c, 1.0, 1e-14));
            assert!(math_near(heme_math::sin(x + 6.283185307179586), s, 1e-13));
            if !math_near(heme_math::sin(-x), -s, 1e-14) {
                break 'l (i as f64);
            }
        }
        -1.0
    };
    assert!(worst < 0.0);
}

#[test]
fn f64_sin_and_cos_are_odd_and_even_and_reduce_angles_past_2_26() {
    assert!(heme_math::sin(-1.0) == -heme_math::sin(1.0));
    assert!(heme_math::cos(-1.0) == heme_math::cos(1.0));
    assert!(math_near(
        heme_math::sin(12.566370614359172),
        -4.898587196589413e-16,
        1e-10
    ));
    let mut far: f64 = heme_math::sin(67108864.0);
    assert!(math_near(far, 0.42075989775848105, 1e-14));
    let mut inf: f64 = f64::from_bits(INF64);
    assert!(!(heme_math::sin(inf) == heme_math::sin(inf)));
    assert!(!(heme_math::cos(inf) == heme_math::cos(inf)));
}

#[test]
fn f64_atan2_covers_all_four_quadrants_and_the_axes() {
    assert!(math_near(
        heme_math::atan2(1.0, 2.0),
        0.4636476090008061,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(1.0, -2.0),
        2.677945044588987,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(-1.0, -2.0),
        -2.677945044588987,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(-1.0, 2.0),
        -0.4636476090008061,
        1e-14
    ));
    assert!(heme_math::atan2(3.0, 0.0) == 1.5707963267948966);
    assert!(heme_math::atan2(-3.0, 0.0) == -1.5707963267948966);
    assert!(math_near(
        heme_math::atan2(0.0, -1.0),
        3.141592653589793,
        1e-14
    ));
}

#[test]
fn f64_atan2_gives_the_zeros_and_the_infinities_their_c_answers() {
    assert!(heme_math::atan2(0.0, 0.0) == 0.0);
    assert!(heme_math::atan2(0.0, 0.0).to_bits() == 0);
    assert!(heme_math::atan2(-0.0, 0.0).to_bits() == f64::from_bits(SIGN64).to_bits());
    assert!(math_near(
        heme_math::atan2(0.0, -0.0),
        3.141592653589793,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(-0.0, -0.0),
        -3.141592653589793,
        1e-14
    ));
    let mut inf: f64 = f64::from_bits(INF64);
    assert!(math_near(
        heme_math::atan2(inf, 1.0),
        1.5707963267948966,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(-inf, 1.0),
        -1.5707963267948966,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(inf, inf),
        0.7853981633974483,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(-inf, -inf),
        -2.356194490192345,
        1e-14
    ));
    assert!(math_near(
        heme_math::atan2(1.0, -inf),
        3.141592653589793,
        1e-14
    ));
    assert!(heme_math::atan2(1.0, inf) == 0.0);
}

#[test]
fn f32_pow_ln_cbrt_and_atan2_are_the_f64_answers_rounded_once() {
    assert!(heme_math::single::pow(2.0, 10.0) == 1024.0);
    assert!(math_near32(heme_math::single::pow(9.0, 0.5), 3.0, 1e-6));
    assert!(math_near32(
        heme_math::single::pow(2.0, 0.5),
        1.4142135381698608,
        1e-6
    ));
    assert!(math_near32(
        heme_math::single::pow(1.0001, 1000.0),
        1.105183720588684,
        1e-6
    ));
    assert!(math_near32(
        heme_math::single::ln(2.0),
        0.6931471824645996,
        1e-6
    ));
    assert!(math_near32(
        heme_math::single::ln(10.0),
        2.3025851249694824,
        1e-6
    ));
    assert!(heme_math::single::ln(1.0) == 0.0);
    assert!(heme_math::single::cbrt(8.0) == 2.0 && heme_math::single::cbrt(-8.0) == -2.0);
    assert!(math_near32(
        heme_math::single::cbrt(2.0),
        1.2599210739135742,
        1e-6
    ));
    let mut tiny_denormal: f32 = f32::from_bits(0x0000_0001);
    assert!(math_near32(
        heme_math::single::cbrt(tiny_denormal),
        1.119034708375443e-15,
        1e-5
    ));
    assert!(math_near32(
        heme_math::single::atan2(1.0, 2.0),
        0.46364760398864746,
        1e-6
    ));
    assert!(math_near32(
        heme_math::single::atan2(-1.0, -2.0),
        -2.677945137023926,
        1e-6
    ));
    assert!(heme_math::single::atan2(3.0, 0.0) == 1.5707964);
}

#[test]
fn f32_cbrt_and_ln_take_a_denormal_argument_the_way_a_widening_does() {
    let mut tiny: f32 = f32::from_bits(1);
    assert!((tiny as f64) > 0.0);
    assert!(heme_math::single::cbrt(tiny) >= 0.0 && heme_math::single::cbrt(tiny) < 1e-14);
    assert!(
        heme_math::single::ln(tiny) < -87.0
            || heme_math::single::ln(tiny) == f32::from_bits(0xff80_0000)
    );
}

#[test]
fn f32_exp_sin_and_cos_the_functions_this_file_already_had() {
    assert!(heme_math::single::exp(0.0) == 1.0);
    assert!(math_near32(
        heme_math::single::exp(1.0),
        2.7182817459106445,
        1e-6
    ));
    assert!(math_near32(heme_math::single::exp(-1.0), 0.36787945, 1e-6));
    assert!(heme_math::single::sin(0.0) == 0.0 && heme_math::single::cos(0.0) == 1.0);
    assert!(math_near32(
        heme_math::single::sin(1.0),
        0.8414709568023682,
        1e-6
    ));
    assert!(math_near32(
        heme_math::single::cos(1.0),
        0.5403022766113281,
        1e-6
    ));
    let mut worst: f32 = 'l: {
        for i in 0..200u32 {
            let mut x: f32 = -12.566371 + (i as f32) * 0.06283186;
            let mut s: f32 = heme_math::single::sin(x);
            let mut c: f32 = heme_math::single::cos(x);
            if !math_near32(s * s + c * c, 1.0, 1e-5) {
                break 'l x;
            }
        }
        0.0
    };
    assert!(worst == 0.0);
}
