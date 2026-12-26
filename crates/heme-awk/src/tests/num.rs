//! Port of `num_tests.blood`: reading numbers, arithmetic and number formatting.

use super::*;
use crate::format::ported::{format_spec, format_spec_into, sign_byte};
use crate::tests::*;

const SIGN: u64 = 1 << 63;

fn nt_bytes_eq(b: impl AsRef<[u8]>, expected: &str) -> bool {
    b.as_ref() == expected.as_bytes()
}

fn nt_fmt_awk(x: f64, fmt: &str) -> Vec<u8> {
    let mut out = vec![];
    push_num(&mut out, x, fmt.as_bytes(), UTF8);
    out
}

fn nt_fmt_spec(x: f64, conv: u8, flags: u8, width: i32, prec: i32) -> Vec<u8> {
    format_spec(x, conv, flags, width, prec, UTF8)
}

/// Blood's result also has the length of the number and whether there is one. Nothing here
/// needs them, so only the value and `strnum` are compared.
fn parse_awk_num_bytes(s: &str) -> Parsed {
    parse(s.as_bytes())
}

/// The remainder, or `None` where the interpreter reports a division by zero.
fn awk_mod(a: f64, b: f64) -> Option<f64> {
    crate::vm::ported::modulo(a, b)
}

/// The decimal exponent of `x`, from its exact digits.
fn num_exact_floor_log10(x: f64) -> i32 {
    digits(x, 800).1
}

/// The smallest numbers not below `10^-m`, for `m` from 1.
const NEG_POW10_CEIL: [u64; 22] = [
    0x3fb9_9999_9999_999a,
    0x3f84_7ae1_47ae_147b,
    0x3f50_624d_d2f1_a9fc,
    0x3f1a_36e2_eb1c_432d,
    0x3ee4_f8b5_88e3_68f1,
    0x3eb0_c6f7_a0b5_ed8e,
    0x3e7a_d7f2_9abc_af49,
    0x3e45_798e_e230_8c3a,
    0x3e11_2e0b_e826_d695,
    0x3ddb_7cdf_d9d7_bdbb,
    0x3da5_fd7f_e179_6496,
    0x3d71_9799_812d_ea12,
    0x3d3c_25c2_6849_7682,
    0x3d06_849b_86a1_2b9c,
    0x3cd2_03af_9ee7_5616,
    0x3c9c_d2b2_97d8_89bd,
    0x3c67_0ef5_4646_d497,
    0x3c32_725d_d1d2_43ac,
    0x3bfd_83c9_4fb6_d2ad,
    0x3bc7_9ca1_0c92_4224,
    0x3b92_e3b4_0a0e_9b50,
    0x3b5e_3920_1017_5ee6,
];
/// The smallest numbers above `10^m`, for `m` from 23.
const POS_POW10_CEIL: [u64; 15] = [
    0x44b5_2d02_c7e1_4af7,
    0x44ea_7843_79d9_9db5,
    0x4520_8b2a_2c28_0291,
    0x4554_adf4_b732_0335,
    0x4589_d971_e4fe_8402,
    0x45c0_27e7_2f1f_1282,
    0x45f4_31e0_fae6_d722,
    0x4629_3e59_39a0_8cea,
    0x465f_8def_8808_b025,
    0x4693_b8b5_b505_6e17,
    0x46c8_a6e3_2246_c99d,
    0x46fe_d09b_ead8_7c04,
    0x4733_4261_72c7_4d83,
    0x4768_12f9_cf79_20e3,
    0x479e_17b8_4357_691c,
];

#[test]
fn parse_awk_num_bytes_handles_whitespace_strnum_prefixes_hex_and_non_finite() {
    let a = parse_awk_num_bytes("  -12.50e2  ");
    assert!(a.strnum && a.val == -1250.0);

    let ws = parse_awk_num_bytes("\t\n\x0b\x0c\r 42 \r\n\t");
    assert!(ws.strnum && ws.val == 42.0);

    let b = parse_awk_num_bytes("12.5xyz");
    assert!(!b.strnum && b.val == 12.5);

    let hex = parse_awk_num_bytes("0x10");
    assert!(!hex.strnum && hex.val == 0.0);
    let nhex = parse_awk_num_bytes("-0x10");
    assert!(!nhex.strnum && nhex.val.to_bits() == 0);
    let phex = parse_awk_num_bytes("+0x1p4");
    assert!(!phex.strnum && phex.val == 0.0);

    let dot_l = parse_awk_num_bytes(".5");
    assert!(dot_l.strnum && dot_l.val == 0.5);
    let dot_r = parse_awk_num_bytes("5.");
    assert!(dot_r.strnum && dot_r.val == 5.0);
    let dot_e = parse_awk_num_bytes("5.e2");
    assert!(dot_e.strnum && dot_e.val == 500.0);
    let bad_e = parse_awk_num_bytes("1e+abc");
    assert!(!bad_e.strnum && bad_e.val == 1.0);

    let rejected = [
        "",
        "   \t\n",
        "+",
        "-",
        ".",
        "+.",
        "-.",
        "inf",
        "nan",
        "+infinity",
        "-INFINITY",
        "+nanfoo",
        "-inffoo",
        "+infx",
    ];
    for s in rejected {
        let p = parse_awk_num_bytes(s);
        assert!(!p.strnum && p.val == 0.0);
    }

    let pinf = parse_awk_num_bytes(" +INF\t");
    assert!(pinf.strnum && pinf.val.is_infinite() && pinf.val > 0.0);
    let ninf = parse_awk_num_bytes("-inf");
    assert!(ninf.strnum && ninf.val.is_infinite() && ninf.val < 0.0);
    let nnan = parse_awk_num_bytes("-NaN");
    assert!(nnan.strnum && nnan.val.is_nan() && (nnan.val.to_bits() >> 63) != 0);
    let pnan = parse_awk_num_bytes("+nan");
    assert!(pnan.strnum && pnan.val.is_nan() && (pnan.val.to_bits() >> 63) == 0);
    let inf_trail = parse_awk_num_bytes("+inf x");
    assert!(!inf_trail.strnum && inf_trail.val.is_infinite());

    let ovf = parse_awk_num_bytes("2e1000");
    assert!(!ovf.strnum && ovf.val.is_infinite() && ovf.val > 0.0);
    let novf = parse_awk_num_bytes("-2e1000");
    assert!(!novf.strnum && novf.val.is_infinite() && novf.val < 0.0);
    let unf = parse_awk_num_bytes("1e-400");
    assert!(!unf.strnum && unf.val == 0.0);

    let nz_bits = (-0.0f64).to_bits();
    let nunf = parse_awk_num_bytes("-1e-400");
    assert!(!nunf.strnum && nunf.val.to_bits() == nz_bits);
    assert!(parse_awk_num_bytes("-0").val.to_bits() == nz_bits);
    assert!(parse_awk_num_bytes("-0.0").val.to_bits() == nz_bits);
    assert!(parse_awk_num_bytes("-0e5").val.to_bits() == nz_bits);
    assert!(parse_awk_num_bytes("-0e999999").val.to_bits() == nz_bits);
    assert!(
        parse_awk_num_bytes("-0.0000000000000000000000000")
            .val
            .to_bits()
            == nz_bits
    );
    assert!(parse_awk_num_bytes("0e999999").strnum && parse_awk_num_bytes("0e999999").val == 0.0);
    let tiny = parse_awk_num_bytes("0.00000000000000000000001");
    assert!(tiny.strnum && tiny.val == 1e-23);
}

#[test]
fn parse_field_f64_fast_matches_parse_awk_num_bytes_across_fast_and_fallback_paths() {
    let vals = [
        "",
        "0",
        "-0",
        "0.0",
        "-0.0",
        "193",
        "-193",
        "12345678",
        "-12345678",
        "12345678.5",
        "123456789012345",
        "-123456789012345",
        "1234567890123456",
        "10000000000000000000",
        "423.7",
        "-0.000024",
        ".5",
        "-.5",
        "5.",
        ".",
        "-.",
        "1.25e4",
        " 8 ",
        "abc",
        "0x10",
        "-0x10",
        "+7.25",
        "12.5xyz",
    ];
    for s in vals {
        let f = to_num(s.as_bytes());
        let g = parse_awk_num_bytes(s).val;
        assert!(f.to_bits() == g.to_bits());
    }
}

#[test]
fn awk_mod_is_exact_ieee_754_fmod_and_rejects_zero_divisor() {
    assert!(awk_mod(-7.0, 3.0).unwrap() == -1.0);
    assert!(awk_mod(7.0, -3.0).unwrap() == 1.0);
    assert!(awk_mod(-7.0, -3.0).unwrap() == -1.0);
    assert!(awk_mod(7.5, 2.0).unwrap() == 1.5);
    assert!(awk_mod(-7.5, 2.0).unwrap() == -1.5);
    assert!(awk_mod(1e20, 3.0).unwrap() == 1.0);
    assert!(awk_mod(-1e20, 3.0).unwrap() == -1.0);
    assert!(awk_mod(1e20, 7.0).unwrap() == 2.0);
    assert!(awk_mod(1e300, 7.0).unwrap() == 1.0);
    assert!(nt_bytes_eq(
        nt_fmt_spec(awk_mod(1.5, 0.4).unwrap(), b'g', 0u8, 0, 17),
        "0.29999999999999993"
    ));
    let nz_bits = (-0.0f64).to_bits();
    assert!(awk_mod(-6.0, 3.0).unwrap().to_bits() == nz_bits);
    assert!(awk_mod(-6.0, 6.0).unwrap().to_bits() == nz_bits);
    assert!(awk_mod(3.5, f64::INFINITY).unwrap() == 3.5);
    assert!(awk_mod(f64::INFINITY, 3.0).unwrap().is_nan());
    assert!(awk_mod(3.0, f64::NAN).unwrap().is_nan());

    let min_sub = f64::from_bits(1);
    assert!(
        awk_mod(f64::from_bits(5), f64::from_bits(2))
            .unwrap()
            .to_bits()
            == min_sub.to_bits()
    );
    assert!(awk_mod(1.0, min_sub).unwrap() == 0.0);

    let trapped_pos = awk_mod(5.0, 0.0).is_none();
    let trapped_neg = awk_mod(5.0, -0.0).is_none();
    assert!(trapped_pos && trapped_neg);
}

#[test]
fn fmt_i64_into_fmt_u64_into_and_integer_specs_cover_i64_min_2_63_2_64_and_2_64() {
    let mut b = Vec::<u8>::with_capacity(64);
    push_int(&mut b, i64::MIN);
    assert!(nt_bytes_eq(&b, "-9223372036854775808"));
    b.clear();
    push_int(&mut b, i64::MAX);
    assert!(nt_bytes_eq(&b, "9223372036854775807"));
    b.clear();
    b.extend_from_slice(fmt_u64(u64::MAX, &mut [0; 24]));
    assert!(nt_bytes_eq(&b, "18446744073709551615"));

    assert!(nt_bytes_eq(
        nt_fmt_spec(-9223372036854775808.0, b'd', 0u8, 0, -1),
        "-9223372036854775808"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(9223372036854774784.0, b'd', 0u8, 0, -1),
        "9223372036854774784"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(9223372036854775808.0, b'd', 0u8, 0, -1),
        "9223372036854775808"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1e19, b'd', 0u8, 0, -1),
        "10000000000000000000"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x43ef_ffff_ffff_ffffu64), b'd', 0u8, 0, -1),
        "18446744073709549568"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(18446744073709551616.0, b'd', 0u8, 0, -1),
        "18446744073709551616"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1e20, b'd', 0u8, 0, -1),
        "100000000000000000000"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1e30, b'd', 0u8, 0, -1),
        "1000000000000000019884624838656"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(-1e30, b'd', 0u8, 0, -1),
        "-1000000000000000019884624838656"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1e30, b'd', 0u8, 0, 35),
        "00001000000000000000019884624838656"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(-0.0, b'd', 0u8, 0, -1), "0"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'd', 0u8, 0, 0), ""));
    assert!(nt_bytes_eq(
        nt_fmt_spec(-1.0, b'u', 0u8, 0, -1),
        "18446744073709551615"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(255.0, b'x', 8u8, 0, -1), "0xff"));
    assert!(nt_bytes_eq(nt_fmt_spec(255.0, b'X', 8u8, 6, -1), "  0XFF"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'x', 8u8, 0, -1), "0"));
    assert!(nt_bytes_eq(nt_fmt_spec(8.0, b'o', 8u8, 0, -1), "010"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'o', 8u8, 0, 0), "0"));
}

#[test]
fn exact_rounding_across_fast_path_bignum_fallback_and_post_rounding_g() {
    assert!(nt_bytes_eq(
        nt_fmt_spec(9007199255.3, b'f', 0u8, 0, 6),
        "9007199255.299999"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(-9007199255.3, b'f', 0u8, 0, 6),
        "-9007199255.299999"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1000000000000.5, b'f', 0u8, 0, 6),
        "1000000000000.500000"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(0.15, b'f', 0u8, 0, 1), "0.1"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.005, b'f', 0u8, 0, 2), "1.00"));
    assert!(nt_bytes_eq(nt_fmt_spec(2.675, b'f', 0u8, 0, 2), "2.67"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.005, b'f', 0u8, 0, 2), "0.01"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.25, b'f', 0u8, 0, 1), "0.2"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.75, b'f', 0u8, 0, 1), "0.8"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.5, b'f', 0u8, 0, 0), "0"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'f', 0u8, 0, 0), "2"));
    assert!(nt_bytes_eq(nt_fmt_spec(2.5, b'f', 0u8, 0, 0), "2"));
    assert!(nt_bytes_eq(nt_fmt_spec(3.5, b'f', 0u8, 0, 0), "4"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.25, b'f', 0u8, 0, 1), "1.2"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.35, b'f', 0u8, 0, 1), "1.4"));

    // %e = P + 1 sig digits; %g = max(1, P) sig digits, fixed vs exp chosen AFTER rounding.
    assert!(nt_bytes_eq(nt_fmt_spec(9.5, b'e', 0u8, 0, 0), "1e+01"));
    assert!(nt_bytes_eq(nt_fmt_spec(9.99, b'e', 0u8, 0, 1), "1.0e+01"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(0.00009999999, b'e', 0u8, 0, 6),
        "9.999999e-05"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(9.999999, b'g', 0u8, 0, 6), "10"));
    assert!(nt_bytes_eq(nt_fmt_spec(9.999995, b'g', 0u8, 0, 6), "10"));
    assert!(nt_bytes_eq(nt_fmt_spec(9.9, b'g', 0u8, 0, 0), "1e+01"));
    assert!(nt_bytes_eq(nt_fmt_spec(999999.5, b'g', 0u8, 0, 6), "1e+06"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(999999.4, b'g', 0u8, 0, 6),
        "999999"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(0.00009999999, b'g', 0u8, 0, 6),
        "0.0001"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(0.00009999994, b'g', 0u8, 0, 6),
        "9.99999e-05"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(0.000095, b'g', 0u8, 0, 1),
        "0.0001"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'G', 0u8, 0, -1), "1.5"));
    assert!(nt_bytes_eq(nt_fmt_spec(1e7, b'G', 0u8, 0, 6), "1E+07"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'g', 8u8, 0, 6), "0.00000"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'g', 8u8, 0, 0), "0."));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'g', 8u8, 0, 6), "1.50000"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(123456.0, b'g', 8u8, 0, 6),
        "123456."
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'f', 8u8, 0, 0), "0."));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'e', 8u8, 0, 0), "0.e+00"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'g', 8u8, 0, 10),
        "1.500000000"
    ));
}

#[test]
fn adjacent_ulp_boundaries_around_10_k_2_52_2_53_2_63_2_64_and_subnormals() {
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x432f_ffff_ffff_ffffu64), b'f', 0u8, 0, 0),
        "4503599627370496"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x432f_ffff_ffff_ffffu64), b'f', 0u8, 0, 1),
        "4503599627370495.5"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x4330_0000_0000_0000), b'f', 0u8, 0, 0),
        "4503599627370496"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x4330_0000_0000_0001), b'f', 0u8, 0, 0),
        "4503599627370497"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x433f_ffff_ffff_ffffu64), b'f', 0u8, 0, 0),
        "9007199254740991"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x4340_0000_0000_0000), b'f', 0u8, 0, 0),
        "9007199254740992"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x4340_0000_0000_0001), b'f', 0u8, 0, 0),
        "9007199254740994"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x43df_ffff_ffff_ffffu64), b'f', 0u8, 0, 0),
        "9223372036854774784"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x43e0_0000_0000_0000), b'f', 0u8, 0, 0),
        "9223372036854775808"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x43e0_0000_0000_0001), b'f', 0u8, 0, 0),
        "9223372036854777856"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x43ef_ffff_ffff_ffffu64), b'f', 0u8, 0, 0),
        "18446744073709549568"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x43f0_0000_0000_0000), b'f', 0u8, 0, 0),
        "18446744073709551616"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x43f0_0000_0000_0001), b'f', 0u8, 0, 0),
        "18446744073709555712"
    ));

    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x4023_ffff_583a_53b8), b'g', 0u8, 0, 6),
        "9.99999"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x4023_ffff_583a_53b9), b'g', 0u8, 0, 6),
        "10"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x3f1a_36e2_eb1c_432cu64), b'g', 0u8, 0, 6),
        "0.0001"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x3f1a_36e2_eb1c_432du64), b'g', 0u8, 0, 6),
        "0.0001"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x412e_847f_ffff_ffffu64), b'g', 0u8, 0, 6),
        "1e+06"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1e23, b'f', 0u8, 0, 0),
        "99999999999999991611392"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(1e-22, b'g', 0u8, 0, 6), "1e-22"));
    assert!(nt_bytes_eq(nt_fmt_spec(1e-23, b'g', 0u8, 0, 6), "1e-23"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(1), b'g', 0u8, 0, 6),
        "4.94066e-324"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(1), b'e', 0u8, 0, 6),
        "4.940656e-324"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1e-300, b'f', 0u8, 0, 6),
        "0.000000"
    ));

    let log10 = |bits| num_exact_floor_log10(f64::from_bits(bits));
    assert!(log10(0x3eb0_c6f7_a0b5_ed8d) == -7 && log10(0x3eb0_c6f7_a0b5_ed8e) == -6);
    assert!(log10(0x44b5_2d02_c7e1_4af6) == 22 && log10(0x44b5_2d02_c7e1_4af7) == 23);
    let pow2 = |e: i32| num_exact_floor_log10(2f64.powi(e));
    assert!(pow2(-1) == -1 && pow2(-4) == -2 && pow2(-10) == -4);
}

#[test]
fn negative_zero_non_finite_a_a_large_precision_flags_and_format_awk_num_into() {
    assert!(nt_bytes_eq(nt_fmt_spec(-0.0, b'g', 0u8, 0, 6), "-0"));
    assert!(nt_bytes_eq(nt_fmt_spec(-0.0, b'f', 0u8, 0, 6), "-0.000000"));
    assert!(nt_bytes_eq(nt_fmt_spec(-0.0, b'f', 0u8, 0, 0), "-0"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(-0.0, b'e', 0u8, 0, 6),
        "-0.000000e+00"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(-0.0, b'a', 0u8, 0, -1), "-0x0p+0"));
    assert!(nt_bytes_eq(nt_fmt_spec(-0.0, b'A', 0u8, 0, -1), "-0X0P+0"));

    let pnan = f64::NAN;
    let nnan = f64::NAN.copysign(-1.0);
    assert!(nt_bytes_eq(nt_fmt_spec(pnan, b'g', 0u8, 0, 6), "nan"));
    assert!(nt_bytes_eq(nt_fmt_spec(nnan, b'g', 0u8, 0, 6), "-nan"));
    assert!(nt_bytes_eq(nt_fmt_spec(pnan, b'G', 0u8, 0, 6), "NAN"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::INFINITY, b'f', 0u8, 0, 6),
        "inf"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::NEG_INFINITY, b'f', 0u8, 0, 6),
        "-inf"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::INFINITY, b'F', 0u8, 0, 6),
        "INF"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::INFINITY, b'g', 16u8, 6, 6),
        "   inf"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::INFINITY, b'g', 2u8, 0, 6),
        "+inf"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::NEG_INFINITY, b'g', 1u8, 6, 6),
        "-inf  "
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::INFINITY, b'd', 0u8, 0, -1),
        "inf"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::NEG_INFINITY, b'd', 0u8, 0, -1),
        "-inf"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(nnan, b'd', 0u8, 0, -1), "-nan"));

    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'a', 0u8, 0, -1), "0x1.8p+0"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'A', 0u8, 0, -1), "0X1.8P+0"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'a', 0u8, 0, 2), "0x1.80p+0"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'a', 0u8, 0, 0), "0x1p+1"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'a', 8u8, 0, -1), "0x0.p+0"));
    assert!(nt_bytes_eq(nt_fmt_spec(1.0, b'A', 8u8, 0, -1), "0X1.P+0"));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(1), b'a', 0u8, 0, -1),
        "0x0.0000000000001p-1022"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::from_bits(0x000f_ffff_ffff_ffffu64), b'a', 0u8, 0, 0),
        "0x1p-1022"
    ));

    assert!(nt_bytes_eq(
        nt_fmt_spec(12.34, b'f', 16u8, 8, 2),
        "00012.34"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(12.34, b'f', 0u8, -8, 2),
        "12.34   "
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'f', 2u8 | 16u8, 7, 2),
        "+001.50"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'f', 4u8, 0, 2), " 1.50"));

    let big_p = nt_fmt_spec(0.5, b'f', 0u8, 0, 2000);
    assert!(
        big_p.len() == 2002
            && big_p[0] == b'0'
            && big_p[1] == b'.'
            && big_p[2] == b'5'
            && big_p[2001] == b'0'
    );
    assert!(nt_bytes_eq(
        nt_fmt_spec(0.5, b'f', 0u8, 0, 50),
        "0.50000000000000000000000000000000000000000000000000"
    ));

    assert!(nt_bytes_eq(nt_fmt_awk(f64::INFINITY, "%.6g"), "+inf"));
    assert!(nt_bytes_eq(nt_fmt_awk(f64::NEG_INFINITY, "%.6g"), "-inf"));
    assert!(nt_bytes_eq(nt_fmt_awk(pnan, "%.6g"), "+nan"));
    assert!(nt_bytes_eq(nt_fmt_awk(nnan, "%.6g"), "-nan"));
    assert!(nt_bytes_eq(nt_fmt_awk(-0.0, "%.6g"), "0"));
    assert!(nt_bytes_eq(nt_fmt_awk(-0.0, "%.2f"), "0"));
    assert!(nt_bytes_eq(nt_fmt_awk(42.0, "%.2f"), "42"));
    assert!(nt_bytes_eq(
        nt_fmt_awk(1e19, "%.6g"),
        "10000000000000000000"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_awk(1e20, "%.6g"),
        "100000000000000000000"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_awk(-1e20, "%.6g"),
        "-100000000000000000000"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_awk(1e30, "%.6g"),
        "1.00000000000000001988462483866e+30"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_awk(-9223372036854775808.0, "%.6g"),
        "-9223372036854775808"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_awk(9223372036854775808.0, "%.6g"),
        "9223372036854775808"
    ));
    assert!(nt_bytes_eq(nt_fmt_awk(1.0 / 3.0, "%.6g"), "0.333333"));
    assert!(nt_bytes_eq(
        nt_fmt_awk(1.0 / 3.0, "%.17g"),
        "0.33333333333333331"
    ));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "val=%+.2jf!"), "val=+1.50!"));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "%%%.2f%%"), "%1.50%"));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "%s"), "1.5"));
    assert!(nt_bytes_eq(nt_fmt_awk(65.5, "%c"), "A"));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "%jd"), "1"));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "no spec"), "no spec"));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, ""), ""));

    let sur = nt_fmt_spec(55296.0, b'c', 0u8, 0, -1);
    assert!(sur.len() == 3 && sur[0] == 0xefu8 && sur[1] == 0xbfu8 && sur[2] == 0xbdu8);
    assert!(nt_bytes_eq(
        format_spec(65.0, b'c', 0u8, 0, -1, SINGLE),
        "A"
    ));
}

#[test]
fn fast_decimal_formatting_path_is_strictly_zero_heap_allocation() {
    let mut out = Vec::<u8>::with_capacity(256);
    #[expect(clippy::approx_constant, reason = "the digits matter")]
    without_heap(|| format_spec_into(&mut out, 3.1415926, b'g', 6));
    assert!(nt_bytes_eq(&out, "3.14159"));
    out.clear();
    without_heap(|| format_spec_into(&mut out, 9.999999, b'g', 6));
    assert!(nt_bytes_eq(&out, "10"));
    out.clear();
    without_heap(|| format_spec_into(&mut out, 0.0001, b'g', 6));
    assert!(nt_bytes_eq(&out, "0.0001"));
    out.clear();
    without_heap(|| format_spec_into(&mut out, 1234.5678, b'f', 2));
    assert!(nt_bytes_eq(&out, "1234.57"));
    out.clear();
    without_heap(|| format_spec_into(&mut out, 42.125, b'e', 4));
    assert!(nt_bytes_eq(&out, "4.2125e+01"));
    out.clear();
    without_heap(|| format_spec_into(&mut out, 1e-300, b'f', 6));
    assert!(nt_bytes_eq(&out, "0.000000"));
    out.clear();
    without_heap(|| push_num(&mut out, 0.3333333333333, b"%.6g", SINGLE));
    assert!(nt_bytes_eq(&out, "0.333333"));
}

#[test]
fn dbl_max_dbl_min_negative_int_overflow_octal_char_edge_cases_and_fast_vs_bignum_parity() {
    let dbl_max = f64::from_bits(0x7fef_ffff_ffff_ffffu64);
    let dbl_min = f64::from_bits(0x0010_0000_0000_0000);
    assert!(nt_bytes_eq(
        nt_fmt_spec(dbl_max, b'g', 0u8, 0, 6),
        "1.79769e+308"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(dbl_max, b'e', 0u8, 0, 16),
        "1.7976931348623157e+308"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(dbl_min, b'g', 0u8, 0, 6),
        "2.22507e-308"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(-9223372036854777856.0, b'd', 0u8, 0, -1),
        "-9223372036854777856"
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(-0.5, b'd', 0u8, 0, -1), "0"));
    assert!(nt_bytes_eq(nt_fmt_spec(0.0, b'o', 0u8, 0, 0), ""));
    assert!(nt_bytes_eq(nt_fmt_spec(8.0, b'o', 8u8, 0, 2), "010"));
    assert!(nt_bytes_eq(nt_fmt_spec(8.0, b'o', 8u8, 0, 3), "010"));
    // UTF-8 `%3c` on 2-byte scalar U+00E9 pads 2 spaces (1 char wide), not 1 space.
    let e_acute = nt_fmt_spec(233.0, b'c', 0u8, 3, -1);
    assert!(
        e_acute.len() == 4
            && e_acute[0] == b' '
            && e_acute[1] == b' '
            && e_acute[2] == 0xc3u8
            && e_acute[3] == 0xa9u8
    );
    // Left-align overrides '0'; '+' overrides ' '.
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'f', 1u8 | 16u8, 6, 1),
        "1.5   "
    ));
    assert!(nt_bytes_eq(nt_fmt_spec(1.5, b'f', 2u8 | 4u8, 0, 1), "+1.5"));
    // Custom OFMT edge cases: second spec, positional '$', unknown conv, star, unterminated.
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "%.1f %.1f"), "1.5 "));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "a=%1$f"), "a="));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "a=%*f"), "a="));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "a=%q"), "a="));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "a=%10"), "a=%10"));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "a=%"), "a=%"));
    assert!(nt_bytes_eq(nt_fmt_awk(1.5, "%5% %.1f"), "% 1.5"));

    // Exhaustive `num_exact_floor_log10` boundary verification for all 10^-22..10^37 tables.
    for (m, cb) in (1..).zip(NEG_POW10_CEIL) {
        assert!(num_exact_floor_log10(f64::from_bits(cb - 1)) == -m - 1);
        assert!(num_exact_floor_log10(f64::from_bits(cb)) == -m);
    }
    for (m, cb) in (23..).zip(POS_POW10_CEIL) {
        assert!(num_exact_floor_log10(f64::from_bits(cb - 1)) == m - 1);
        assert!(num_exact_floor_log10(f64::from_bits(cb)) == m);
    }
    // Fast-path vs bignum parity across adjacent-ULP samples around powers of 10 and halfways.
    let probes = [
        0x3fb9_9999_9999_9999,
        0x3fb9_9999_9999_999au64,
        0x3fb9_9999_9999_999bu64,
        0x3f1a_36e2_eb1c_432cu64,
        0x3f1a_36e2_eb1c_432du64,
        0x3f1a_36e2_eb1c_432eu64,
        0x4023_ffff_583a_53b8,
        0x4023_ffff_583a_53b9,
        0x4023_ffff_583a_53bau64,
        0x4009_21fb_5444_2d18,
        0x412e_847f_ffff_ffffu64,
        0x412e_8480_0000_0000,
        0x432f_ffff_ffff_ffffu64,
        0x4330_0000_0000_0000,
        0x4480_f0cf_064d_d592,
    ];
    // The reference is the formatter of the standard library, which is exact.
    let mut hits = 0;
    for bits in probes {
        let x = f64::from_bits(bits);
        for prec in [0, 1, 2, 6, 12, 14] {
            let show = |mode| {
                let mut out = vec![];
                push_float(&mut out, x, mode, false, prec, false);
                lossy(out)
            };
            hits += usize::from(round_scaled(x, prec).is_some());
            assert!(show(b'f') == format!("{x:.prec$}"));
            let exact = |prec: usize| {
                let s = format!("{x:.prec$e}");
                let (d, e) = s.split_once('e').unwrap();
                (d.to_string(), e.parse::<i32>().unwrap())
            };
            let exp = |e: i32| format!("e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
            let (d, e) = exact(prec);
            assert!(show(b'e') == d + &exp(e));
            let sig = prec.max(1);
            let (d, e) = exact(sig - 1);
            let trim = |s: String| match s.contains('.') {
                true => s.trim_end_matches('0').trim_end_matches('.').to_string(),
                false => s,
            };
            let want = if e < -4 || e >= sig as i32 {
                trim(d) + &exp(e)
            } else {
                trim(format!("{x:.*}", (sig as i32 - 1 - e) as usize))
            };
            assert!(show(b'g') == want);
        }
    }
    assert!(hits > 0);
}

#[test]
fn awk_pow_exact_small_integer_exponents_and_ieee_754_edge_cases() {
    assert!(pow(25.0, 2.0) == 625.0);
    assert!(pow(31.0, 2.0) == 961.0);
    assert!(pow(100.0, 2.0) == 10000.0);
    assert!(pow(2.0, 53.0) == 9_007_199_254_740_992.0);
    assert!(pow(10.0, 15.0) == 1_000_000_000_000_000.0);
    assert!(pow(0.0, 0.0) == 1.0);
    assert!(pow(-0.0, 0.0) == 1.0);
    assert!(pow(-2.0, 3.0) == -8.0);
    assert!(pow(-2.0, 2.0) == 4.0);
    assert!(pow(2.0, -3.0) == 0.125);
    assert!(pow(-2.0, 0.5).is_nan());
    assert!(pow(-0.0, 3.0).to_bits() == SIGN);
    assert!(pow(-0.0, 2.0).to_bits() == 0);
    assert!(pow(1e200, 2.0) > 0.0 && !pow(1e200, 2.0).is_finite());
    let sub1 = pow(1e155, -2.0);
    assert!(sub1 > 0.0 && sub1.is_finite() && (sub1 - 1e-310).abs() <= 1e-322);
    let sub2 = pow(2e154, -2.0);
    assert!(sub2 > 0.0 && sub2.is_finite() && (sub2 - 2.5e-309).abs() <= 1e-321);
    assert!(pow(-1e155, -2.0) == sub1);
    assert!(pow(-1e155, -3.0).to_bits() == SIGN);
    let sub_neg = pow(-1e103, -3.0);
    assert!(sub_neg < 0.0 && sub_neg.is_finite() && (sub_neg + 1e-309).abs() <= 1e-321);
    assert!(pow(0.0, -2.0) == f64::INFINITY);
    assert!(pow(-0.0, -2.0) == f64::INFINITY);
    assert!(pow(-0.0, -3.0) == f64::NEG_INFINITY);
    assert!(pow(f64::INFINITY, -2.0).to_bits() == 0);
    assert!(pow(f64::NEG_INFINITY, -2.0).to_bits() == 0);
    assert!(pow(f64::NEG_INFINITY, -3.0).to_bits() == SIGN);
    assert!(pow(f64::NAN, -2.0).is_nan());
    assert!(pow(f64::NAN, -3.0).is_nan());
}

#[test]
fn awk_mod_exact_i53_fast_path_preserves_dividend_sign_and_traps_on_zero() {
    assert!(awk_mod(-6.0, 3.0).unwrap().to_bits() == SIGN);
    assert!(awk_mod(-6.0, -3.0).unwrap().to_bits() == SIGN);
    assert!(awk_mod(6.0, -3.0).unwrap().to_bits() == 0);
    assert!(awk_mod(6.0, 3.0).unwrap().to_bits() == 0);
    assert!(awk_mod(-7.0, 3.0).unwrap() == -1.0);
    assert!(awk_mod(7.0, -3.0).unwrap() == 1.0);
    assert!(awk_mod(-7.0, -3.0).unwrap() == -1.0);
    assert!(rem(-3.0, 3.0).to_bits() == SIGN);
    assert!(rem(9_007_199_254_740_992.0, 2.0) == 0.0);
    assert!(rem(9_007_199_254_740_992.0, 3.0) == 2.0);
    let z_err = awk_mod(7.0, -0.0).is_none();
    assert!(z_err);
}

#[test]
fn a_and_a_zero_padding_is_inserted_after_sign_and_0x_0x_prefix() {
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'a', 16u8, 10, -1),
        "0x001.8p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'a', 2u8 | 16u8, 10, -1),
        "+0x01.8p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'a', 1u8 | 16u8, 10, -1),
        "0x1.8p+0  "
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'a', 4u8 | 16u8, 10, -1),
        " 0x01.8p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'A', 16u8, 10, -1),
        "0X001.8P+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(-1.5, b'a', 16u8, 10, -1),
        "-0x01.8p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(0.0, b'a', 16u8, 10, -1),
        "0x00000p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(-0.0, b'a', 16u8, 10, -1),
        "-0x0000p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.0, b'a', 8u8 | 16u8, 10, 0),
        "0x0001.p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(1.5, b'a', 0u8, 10, -1),
        "  0x1.8p+0"
    ));
    assert!(nt_bytes_eq(
        nt_fmt_spec(f64::INFINITY, b'a', 16u8, 6, -1),
        "   inf"
    ));
}

/// Blood's helpers for the first byte of a number, for `inf` and `nan`, and for capping a
/// width have no counterpart as functions: `parse` handles those cases itself.
fn exercise_num_zero_alloc() {
    for b in *b" \t\n\r" {
        assert!(is_space(b));
    }
    assert!(!is_space(b'5'));
    assert!(!is_space(b'x'));

    for (s, starts) in [
        ("5", true),
        ("-5", true),
        ("+5", true),
        (".5", true),
        (" 5", true),
        ("\t5", true),
        ("x5", false),
        (":5", false),
        ("/5", false),
    ] {
        assert!((to_num(s.as_bytes()) != 0.0) == starts);
    }
    assert!(to_num(b"+InF") == f64::INFINITY);
    assert!(to_num(b"+inn") == 0.0);
    assert!(to_num(b"+in") == 0.0);

    let empty = NOT_A_NUMBER;
    assert!(!empty.strnum);
    assert!(empty.val.to_bits() == 0);

    assert!(to_num(b"0").to_bits() == 0);
    assert!(to_num(b"-0").to_bits() == SIGN);

    assert!(rem(7.5, 2.0) == 1.5);
    assert!(rem(-7.5, 2.0) == -1.5);

    assert!(sign_byte(false, false, false) == 0);
    assert!(sign_byte(true, false, false) == b'-');
    assert!(sign_byte(true, true, false) == b'-');
    assert!(sign_byte(true, false, true) == b'-');
    assert!(sign_byte(true, true, true) == b'-');
    assert!(sign_byte(false, true, false) == b'+');
    assert!(sign_byte(false, true, true) == b'+');
    assert!(sign_byte(false, false, true) == b' ');

    let (two_pow_63, two_pow_64) = (9_223_372_036_854_775_808.0, 18_446_744_073_709_551_616.0);
    assert!(to_i64_wrap(3.9) == 3);
    assert!(to_i64_wrap(-3.9) == -3);
    assert!(to_i64_wrap(two_pow_63) == i64::MIN);
    assert!(to_i64_wrap(two_pow_64) == i64::MAX);
    assert!(to_i64_wrap(-1e20) == i64::MIN);
    assert!(to_i64_wrap(f64::NAN) == 0);
    assert!(to_i64_wrap(f64::INFINITY) == 0);

    assert!(to_u64_wrap(3.9) == 3);
    assert!(to_u64_wrap(-3.9) == u64::MAX - 2);
    assert!(to_u64_wrap(1e19) == 10_000_000_000_000_000_000);
    assert!(to_u64_wrap(-1e20) == 0);
    assert!(to_u64_wrap(two_pow_64) == u64::MAX);
    assert!(to_u64_wrap(f64::NAN) == 0);
    assert!(to_u64_wrap(f64::INFINITY) == 0);
}

#[test]
fn bawk2_num_entry_points_perform_zero_heap_allocations() {
    without_heap(exercise_num_zero_alloc);
}
