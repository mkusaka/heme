//! `apps/bawk2/num_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_eval_parity::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_inline_budget::*;
#[allow(unused_imports)]
use crate::tests_opt::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_pinv::*;
#[allow(unused_imports)]
use crate::tests_prefilter_arr_len::*;
#[allow(unused_imports)]
use crate::tests_record::*;
#[allow(unused_imports)]
use crate::tests_regex_ere::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_streams::*;
#[allow(unused_imports)]
use crate::tests_value_parity::*;
#[allow(unused_imports)]
use crate::tests_vm::*;

pub(crate) fn nt_bytes_eq(b: &Bytes, expected: &str) -> bool {
let view = b;
view == expected.as_bytes()
}

pub(crate) fn nt_fmt_awk(x: f64, fmt: &str) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(64);
format_awk_num_into(&mut out, x, fmt.as_bytes(), Encoding::Utf8);
out
}

pub(crate) fn nt_fmt_spec(x: f64, conv: FmtConv, flags: u8, width: i32, prec: i32) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(64);
format_float_spec_into(&mut out, x, conv, flags, width, prec, Encoding::Utf8);
out
}

pub(crate) fn nt_fmt_spec_single(x: f64, conv: FmtConv, flags: u8, width: i32, prec: i32) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(64);
format_float_spec_into(&mut out, x, conv, flags, width, prec, Encoding::Single);
out
}

pub(crate) fn nt_zero_alloc_fmt_spec(out: &mut Bytes, x: f64, conv: FmtConv, prec: i32) {
let _budget = AllocBudget::new(0);
format_float_spec_into(out, x, conv, 0, 0, prec, Encoding::Single);
}

pub(crate) fn nt_zero_alloc_fmt_awk_6g(out: &mut Bytes, x: f64) {
let _budget = AllocBudget::new(0);
format_awk_num_into(out, x, b"%.6g", Encoding::Single);
}

#[test]
fn parse_awk_num_bytes_handles_whitespace_strnum_prefixes_hex_and_non_finite() {
rt::testing::check(|| {
let a: NumParse = parse_awk_num_bytes(b"  -12.50e2  ");
assert!(a.has_prefix && a.is_strnum && a.val == -1250.0 && a.consumed == 10);
let ws: NumParse = parse_awk_num_bytes(b"\t\n\x0b\x0c\r 42 \r\n\t");
assert!(ws.has_prefix && ws.is_strnum && ws.val == 42.0 && ws.consumed == 8);
let b: NumParse = parse_awk_num_bytes(b"12.5xyz");
assert!(b.has_prefix && !b.is_strnum && b.val == 12.5 && b.consumed == 4);
let hex: NumParse = parse_awk_num_bytes(b"0x10");
assert!(hex.has_prefix && !hex.is_strnum && hex.val == 0.0 && hex.consumed == 1);
let nhex: NumParse = parse_awk_num_bytes(b"-0x10");
assert!(nhex.has_prefix && !nhex.is_strnum && nhex.val.to_bits() == 0 && nhex.consumed == 2);
let phex: NumParse = parse_awk_num_bytes(b"+0x1p4");
assert!(!phex.is_strnum && phex.val == 0.0);
let dot_l: NumParse = parse_awk_num_bytes(b".5");
assert!(dot_l.has_prefix && dot_l.is_strnum && dot_l.val == 0.5 && dot_l.consumed == 2);
let dot_r: NumParse = parse_awk_num_bytes(b"5.");
assert!(dot_r.has_prefix && dot_r.is_strnum && dot_r.val == 5.0 && dot_r.consumed == 2);
let dot_e: NumParse = parse_awk_num_bytes(b"5.e2");
assert!(dot_e.has_prefix && dot_e.is_strnum && dot_e.val == 500.0 && dot_e.consumed == 4);
let bad_e: NumParse = parse_awk_num_bytes(b"1e+abc");
assert!(bad_e.has_prefix && !bad_e.is_strnum && bad_e.val == 1.0 && bad_e.consumed == 1);
let rejected: &[Str] = &[Str::new(), Str::lit("   \t\n"), Str::lit("+"), Str::lit("-"), Str::lit("."), Str::lit("+."), Str::lit("-."), Str::lit("inf"), Str::lit("nan"), Str::lit("+infinity"), Str::lit("-INFINITY"), Str::lit("+nanfoo"), Str::lit("-inffoo"), Str::lit("+infx")];
for i in 0u64..rejected.len() as u64 {
let p: NumParse = parse_awk_num_bytes(rejected[i as usize].as_bytes());
assert!(!p.has_prefix && !p.is_strnum && p.val == 0.0 && p.consumed == 0);
}
let pinf: NumParse = parse_awk_num_bytes(b" +INF\t");
assert!(pinf.has_prefix && pinf.is_strnum && pinf.val.is_infinite() && pinf.val > 0.0 && pinf.consumed == 5);
let ninf: NumParse = parse_awk_num_bytes(b"-inf");
assert!(ninf.has_prefix && ninf.is_strnum && ninf.val.is_infinite() && ninf.val < 0.0 && ninf.consumed == 4);
let nnan: NumParse = parse_awk_num_bytes(b"-NaN");
assert!(nnan.has_prefix && nnan.is_strnum && nnan.val.is_nan() && (nnan.val.to_bits() >> 63u64) != 0);
let pnan: NumParse = parse_awk_num_bytes(b"+nan");
assert!(pnan.has_prefix && pnan.is_strnum && pnan.val.is_nan() && (pnan.val.to_bits() >> 63u64) == 0);
let inf_trail: NumParse = parse_awk_num_bytes(b"+inf x");
assert!(inf_trail.has_prefix && !inf_trail.is_strnum && inf_trail.val.is_infinite() && inf_trail.consumed == 4);
let ovf: NumParse = parse_awk_num_bytes(b"2e1000");
assert!(ovf.has_prefix && !ovf.is_strnum && ovf.val.is_infinite() && ovf.val > 0.0);
let novf: NumParse = parse_awk_num_bytes(b"-2e1000");
assert!(novf.has_prefix && !novf.is_strnum && novf.val.is_infinite() && novf.val < 0.0);
let unf: NumParse = parse_awk_num_bytes(b"1e-400");
assert!(unf.has_prefix && !unf.is_strnum && unf.val == 0.0);
let nz_bits: u64 = (-0.0f64).to_bits();
let nunf: NumParse = parse_awk_num_bytes(b"-1e-400");
assert!(nunf.has_prefix && !nunf.is_strnum && nunf.val.to_bits() == nz_bits);
assert_eq!(parse_awk_num_bytes(b"-0").val.to_bits(), nz_bits);
assert_eq!(parse_awk_num_bytes(b"-0.0").val.to_bits(), nz_bits);
assert_eq!(parse_awk_num_bytes(b"-0e5").val.to_bits(), nz_bits);
assert_eq!(parse_awk_num_bytes(b"-0e999999").val.to_bits(), nz_bits);
assert_eq!(parse_awk_num_bytes(b"-0.0000000000000000000000000").val.to_bits(), nz_bits);
assert!(parse_awk_num_bytes(b"0e999999").is_strnum && parse_awk_num_bytes(b"0e999999").val == 0.0);
let tiny: NumParse = parse_awk_num_bytes(b"0.00000000000000000000001");
assert!(tiny.is_strnum && tiny.val == 1e-23);
Ok(())
});
}

#[test]
fn parse_field_f64_fast_matches_parse_awk_num_bytes_across_fast_and_fallback_paths() {
rt::testing::check(|| {
let vals: &[Str] = &[Str::new(), Str::lit("0"), Str::lit("-0"), Str::lit("0.0"), Str::lit("-0.0"), Str::lit("193"), Str::lit("-193"), Str::lit("12345678"), Str::lit("-12345678"), Str::lit("12345678.5"), Str::lit("123456789012345"), Str::lit("-123456789012345"), Str::lit("1234567890123456"), Str::lit("10000000000000000000"), Str::lit("423.7"), Str::lit("-0.000024"), Str::lit(".5"), Str::lit("-.5"), Str::lit("5."), Str::lit("."), Str::lit("-."), Str::lit("1.25e4"), Str::lit(" 8 "), Str::lit("abc"), Str::lit("0x10"), Str::lit("-0x10"), Str::lit("+7.25"), Str::lit("12.5xyz")];
for i in 0u64..vals.len() as u64 {
let f: f64 = parse_field_f64_fast(vals[i as usize].as_bytes());
let g: f64 = parse_awk_num_bytes(vals[i as usize].as_bytes()).val;
assert_eq!(f.to_bits(), g.to_bits());
assert_eq!(parse_prefix_f64(vals[i as usize].as_bytes()).to_bits(), g.to_bits());
}
Ok(())
});
}

#[test]
fn awk_mod_is_exact_ieee_754_fmod_and_rejects_zero_divisor() {
rt::testing::check(|| {
assert!(awk_mod(-7.0, 3.0)? == -1.0);
assert!(awk_mod(7.0, -3.0)? == 1.0);
assert!(awk_mod(-7.0, -3.0)? == -1.0);
assert!(awk_mod(7.5, 2.0)? == 1.5);
assert!(awk_mod(-7.5, 2.0)? == -1.5);
assert!(awk_mod(1e20, 3.0)? == 1.0);
assert!(awk_mod(-1e20, 3.0)? == -1.0);
assert!(awk_mod(1e20, 7.0)? == 2.0);
assert!(awk_mod(1e300, 7.0)? == 1.0);
assert!(nt_bytes_eq(&nt_fmt_spec(awk_mod(1.5, 0.4)?, FmtConv::GenLo, 0, 0, 17), "0.29999999999999993"));
let nz_bits: u64 = (-0.0f64).to_bits();
assert_eq!(awk_mod(-6.0, 3.0)?.to_bits(), nz_bits);
assert_eq!(awk_mod(-6.0, 6.0)?.to_bits(), nz_bits);
assert!(awk_mod(3.5, f64::INFINITY)? == 3.5);
assert!(awk_mod(f64::INFINITY, 3.0)?.is_nan());
assert!(awk_mod(3.0, f64::NAN)?.is_nan());
let min_sub: f64 = f64::from_bits(1);
assert_eq!(awk_mod(f64::from_bits(5), f64::from_bits(2))?.to_bits(), min_sub.to_bits());
assert!(awk_mod(1.0, min_sub)? == 0.0);
let trapped_pos: bool = match 'try_3: {
let _ = match awk_mod(5.0, 0.0) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
let trapped_neg: bool = match 'try_4: {
let _ = match awk_mod(5.0, -0.0) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(trapped_pos && trapped_neg);
Ok(())
});
}

#[test]
fn fmt_i64_into_fmt_u64_into_and_integer_specs_cover_i64_min_2_63_2_64_and_2_64() {
rt::testing::check(|| {
let mut b: Bytes = Bytes::with_capacity(64);
fmt_i64_into(&mut b, i64::MIN);
assert!(nt_bytes_eq(&b, "-9223372036854775808"));
b.clear();
fmt_i64_into(&mut b, i64::MAX);
assert!(nt_bytes_eq(&b, "9223372036854775807"));
b.clear();
fmt_u64_into(&mut b, u64::MAX);
assert!(nt_bytes_eq(&b, "18446744073709551615"));
assert!(nt_bytes_eq(&nt_fmt_spec(-9223372036854775808.0, FmtConv::Dec, 0, 0, -1), "-9223372036854775808"));
assert!(nt_bytes_eq(&nt_fmt_spec(9223372036854774784.0, FmtConv::Dec, 0, 0, -1), "9223372036854774784"));
assert!(nt_bytes_eq(&nt_fmt_spec(9223372036854775808.0, FmtConv::Dec, 0, 0, -1), "9223372036854775808"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e19, FmtConv::Dec, 0, 0, -1), "10000000000000000000"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x43ef_ffff_ffff_ffff), FmtConv::Dec, 0, 0, -1), "18446744073709549568"));
assert!(nt_bytes_eq(&nt_fmt_spec(18446744073709551616.0, FmtConv::Dec, 0, 0, -1), "18446744073709551616"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e20, FmtConv::Dec, 0, 0, -1), "100000000000000000000"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e30, FmtConv::Dec, 0, 0, -1), "1000000000000000019884624838656"));
assert!(nt_bytes_eq(&nt_fmt_spec(-1e30, FmtConv::Dec, 0, 0, -1), "-1000000000000000019884624838656"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e30, FmtConv::Dec, 0, 0, 35), "00001000000000000000019884624838656"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::Dec, 0, 0, -1), "0"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::Dec, 0, 0, 0), ""));
assert!(nt_bytes_eq(&nt_fmt_spec(-1.0, FmtConv::Uint, 0, 0, -1), "18446744073709551615"));
assert!(nt_bytes_eq(&nt_fmt_spec(255.0, FmtConv::HexLo, 8, 0, -1), "0xff"));
assert!(nt_bytes_eq(&nt_fmt_spec(255.0, FmtConv::HexHi, 8, 6, -1), "  0XFF"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::HexLo, 8, 0, -1), "0"));
assert!(nt_bytes_eq(&nt_fmt_spec(8.0, FmtConv::Oct, 8, 0, -1), "010"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::Oct, 8, 0, 0), "0"));
Ok(())
});
}

#[test]
fn exact_rounding_across_fast_path_bignum_fallback_and_post_rounding_g() {
rt::testing::check(|| {
assert!(nt_bytes_eq(&nt_fmt_spec(9007199255.3, FmtConv::FixLo, 0, 0, 6), "9007199255.299999"));
assert!(nt_bytes_eq(&nt_fmt_spec(-9007199255.3, FmtConv::FixLo, 0, 0, 6), "-9007199255.299999"));
assert!(nt_bytes_eq(&nt_fmt_spec(1000000000000.5, FmtConv::FixLo, 0, 0, 6), "1000000000000.500000"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.15, FmtConv::FixLo, 0, 0, 1), "0.1"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.005, FmtConv::FixLo, 0, 0, 2), "1.00"));
assert!(nt_bytes_eq(&nt_fmt_spec(2.675, FmtConv::FixLo, 0, 0, 2), "2.67"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.005, FmtConv::FixLo, 0, 0, 2), "0.01"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.25, FmtConv::FixLo, 0, 0, 1), "0.2"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.75, FmtConv::FixLo, 0, 0, 1), "0.8"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.5, FmtConv::FixLo, 0, 0, 0), "0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::FixLo, 0, 0, 0), "2"));
assert!(nt_bytes_eq(&nt_fmt_spec(2.5, FmtConv::FixLo, 0, 0, 0), "2"));
assert!(nt_bytes_eq(&nt_fmt_spec(3.5, FmtConv::FixLo, 0, 0, 0), "4"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.25, FmtConv::FixLo, 0, 0, 1), "1.2"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.35, FmtConv::FixLo, 0, 0, 1), "1.4"));
// %e = P + 1 sig digits; %g = max(1, P) sig digits, fixed vs exp chosen AFTER rounding.
assert!(nt_bytes_eq(&nt_fmt_spec(9.5, FmtConv::ExpLo, 0, 0, 0), "1e+01"));
assert!(nt_bytes_eq(&nt_fmt_spec(9.99, FmtConv::ExpLo, 0, 0, 1), "1.0e+01"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.00009999999, FmtConv::ExpLo, 0, 0, 6), "9.999999e-05"));
assert!(nt_bytes_eq(&nt_fmt_spec(9.999999, FmtConv::GenLo, 0, 0, 6), "10"));
assert!(nt_bytes_eq(&nt_fmt_spec(9.999995, FmtConv::GenLo, 0, 0, 6), "10"));
assert!(nt_bytes_eq(&nt_fmt_spec(9.9, FmtConv::GenLo, 0, 0, 0), "1e+01"));
assert!(nt_bytes_eq(&nt_fmt_spec(999999.5, FmtConv::GenLo, 0, 0, 6), "1e+06"));
assert!(nt_bytes_eq(&nt_fmt_spec(999999.4, FmtConv::GenLo, 0, 0, 6), "999999"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.00009999999, FmtConv::GenLo, 0, 0, 6), "0.0001"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.00009999994, FmtConv::GenLo, 0, 0, 6), "9.99999e-05"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.000095, FmtConv::GenLo, 0, 0, 1), "0.0001"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::GenHi, 0, 0, -1), "1.5"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e7, FmtConv::GenHi, 0, 0, 6), "1E+07"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::GenLo, 8, 0, 6), "0.00000"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::GenLo, 8, 0, 0), "0."));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::GenLo, 8, 0, 6), "1.50000"));
assert!(nt_bytes_eq(&nt_fmt_spec(123456.0, FmtConv::GenLo, 8, 0, 6), "123456."));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::FixLo, 8, 0, 0), "0."));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::ExpLo, 8, 0, 0), "0.e+00"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::GenLo, 8, 0, 10), "1.500000000"));
Ok(())
});
}

#[test]
fn adjacent_ulp_boundaries_around_10_k_2_52_2_53_2_63_2_64_and_subnormals() {
rt::testing::check(|| {
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x432f_ffff_ffff_ffff), FmtConv::FixLo, 0, 0, 0), "4503599627370496"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x432f_ffff_ffff_ffff), FmtConv::FixLo, 0, 0, 1), "4503599627370495.5"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x4330_0000_0000_0000), FmtConv::FixLo, 0, 0, 0), "4503599627370496"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x4330_0000_0000_0001), FmtConv::FixLo, 0, 0, 0), "4503599627370497"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x433f_ffff_ffff_ffff), FmtConv::FixLo, 0, 0, 0), "9007199254740991"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x4340_0000_0000_0000), FmtConv::FixLo, 0, 0, 0), "9007199254740992"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x4340_0000_0000_0001), FmtConv::FixLo, 0, 0, 0), "9007199254740994"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x43df_ffff_ffff_ffff), FmtConv::FixLo, 0, 0, 0), "9223372036854774784"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x43e0_0000_0000_0000), FmtConv::FixLo, 0, 0, 0), "9223372036854775808"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x43e0_0000_0000_0001), FmtConv::FixLo, 0, 0, 0), "9223372036854777856"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x43ef_ffff_ffff_ffff), FmtConv::FixLo, 0, 0, 0), "18446744073709549568"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x43f0_0000_0000_0000), FmtConv::FixLo, 0, 0, 0), "18446744073709551616"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x43f0_0000_0000_0001), FmtConv::FixLo, 0, 0, 0), "18446744073709555712"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x4023_ffff_583a_53b8), FmtConv::GenLo, 0, 0, 6), "9.99999"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x4023_ffff_583a_53b9), FmtConv::GenLo, 0, 0, 6), "10"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x3f1a_36e2_eb1c_432c), FmtConv::GenLo, 0, 0, 6), "0.0001"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x3f1a_36e2_eb1c_432d), FmtConv::GenLo, 0, 0, 6), "0.0001"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x412e_847f_ffff_ffff), FmtConv::GenLo, 0, 0, 6), "1e+06"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e23, FmtConv::FixLo, 0, 0, 0), "99999999999999991611392"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e-22, FmtConv::GenLo, 0, 0, 6), "1e-22"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e-23, FmtConv::GenLo, 0, 0, 6), "1e-23"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(1), FmtConv::GenLo, 0, 0, 6), "4.94066e-324"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(1), FmtConv::ExpLo, 0, 0, 6), "4.940656e-324"));
assert!(nt_bytes_eq(&nt_fmt_spec(1e-300, FmtConv::FixLo, 0, 0, 6), "0.000000"));
let (ok_lo, e_lo) = num_exact_floor_log10(f64::from_bits(0x3eb0_c6f7_a0b5_ed8d));
let (ok_hi, e_hi) = num_exact_floor_log10(f64::from_bits(0x3eb0_c6f7_a0b5_ed8e));
assert!(ok_lo && e_lo == -7 && ok_hi && e_hi == -6);
let (ok_p23_lo, e_p23_lo) = num_exact_floor_log10(f64::from_bits(0x44b5_2d02_c7e1_4af6));
let (ok_p23_hi, e_p23_hi) = num_exact_floor_log10(f64::from_bits(0x44b5_2d02_c7e1_4af7));
assert!(ok_p23_lo && e_p23_lo == 22 && ok_p23_hi && e_p23_hi == 23);
assert!(num_floor_log10_pow2(-1) == -1 && num_floor_log10_pow2(-4) == -2 && num_floor_log10_pow2(-10) == -4);
Ok(())
});
}

#[test]
fn negative_zero_non_finite_a_a_large_precision_flags_and_format_awk_num_into() {
rt::testing::check(|| {
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::GenLo, 0, 0, 6), "-0"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::FixLo, 0, 0, 6), "-0.000000"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::FixLo, 0, 0, 0), "-0"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::ExpLo, 0, 0, 6), "-0.000000e+00"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::HexFloatLo, 0, 0, -1), "-0x0p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::HexFloatHi, 0, 0, -1), "-0X0P+0"));
let pnan: f64 = f64::NAN;
let nnan: f64 = f64::NAN.copysign(-1.0);
assert!(nt_bytes_eq(&nt_fmt_spec(pnan, FmtConv::GenLo, 0, 0, 6), "nan"));
assert!(nt_bytes_eq(&nt_fmt_spec(nnan, FmtConv::GenLo, 0, 0, 6), "-nan"));
assert!(nt_bytes_eq(&nt_fmt_spec(pnan, FmtConv::GenHi, 0, 0, 6), "NAN"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::INFINITY, FmtConv::FixLo, 0, 0, 6), "inf"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::NEG_INFINITY, FmtConv::FixLo, 0, 0, 6), "-inf"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::INFINITY, FmtConv::FixHi, 0, 0, 6), "INF"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::INFINITY, FmtConv::GenLo, 16, 6, 6), "   inf"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::INFINITY, FmtConv::GenLo, 2, 0, 6), "+inf"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::NEG_INFINITY, FmtConv::GenLo, 1, 6, 6), "-inf  "));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::INFINITY, FmtConv::Dec, 0, 0, -1), "inf"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::NEG_INFINITY, FmtConv::Dec, 0, 0, -1), "-inf"));
assert!(nt_bytes_eq(&nt_fmt_spec(nnan, FmtConv::Dec, 0, 0, -1), "-nan"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 0, 0, -1), "0x1.8p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatHi, 0, 0, -1), "0X1.8P+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 0, 0, 2), "0x1.80p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 0, 0, 0), "0x1p+1"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::HexFloatLo, 8, 0, -1), "0x0.p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.0, FmtConv::HexFloatHi, 8, 0, -1), "0X1.P+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(1), FmtConv::HexFloatLo, 0, 0, -1), "0x0.0000000000001p-1022"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::from_bits(0x000f_ffff_ffff_ffff), FmtConv::HexFloatLo, 0, 0, 0), "0x1p-1022"));
assert!(nt_bytes_eq(&nt_fmt_spec(12.34, FmtConv::FixLo, 16, 8, 2), "00012.34"));
assert!(nt_bytes_eq(&nt_fmt_spec(12.34, FmtConv::FixLo, 0, -8, 2), "12.34   "));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::FixLo, 2 | 16, 7, 2), "+001.50"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::FixLo, 4, 0, 2), " 1.50"));
let big_p: Bytes = nt_fmt_spec(0.5, FmtConv::FixLo, 0, 0, 2000);
assert!(big_p.len() == 2002 && big_p[0] == b'0' && big_p[1] == b'.' && big_p[2] == b'5' && big_p[2001] == b'0');
assert!(nt_bytes_eq(&nt_fmt_spec(0.5, FmtConv::FixLo, 0, 0, 50), "0.50000000000000000000000000000000000000000000000000"));
assert!(nt_bytes_eq(&nt_fmt_awk(f64::INFINITY, "%.6g"), "+inf"));
assert!(nt_bytes_eq(&nt_fmt_awk(f64::NEG_INFINITY, "%.6g"), "-inf"));
assert!(nt_bytes_eq(&nt_fmt_awk(pnan, "%.6g"), "+nan"));
assert!(nt_bytes_eq(&nt_fmt_awk(nnan, "%.6g"), "-nan"));
assert!(nt_bytes_eq(&nt_fmt_awk(-0.0, "%.6g"), "0"));
assert!(nt_bytes_eq(&nt_fmt_awk(-0.0, "%.2f"), "0"));
assert!(nt_bytes_eq(&nt_fmt_awk(42.0, "%.2f"), "42"));
assert!(nt_bytes_eq(&nt_fmt_awk(1e19, "%.6g"), "10000000000000000000"));
assert!(nt_bytes_eq(&nt_fmt_awk(1e20, "%.6g"), "100000000000000000000"));
assert!(nt_bytes_eq(&nt_fmt_awk(-1e20, "%.6g"), "-100000000000000000000"));
assert!(nt_bytes_eq(&nt_fmt_awk(1e30, "%.6g"), "1.00000000000000001988462483866e+30"));
assert!(nt_bytes_eq(&nt_fmt_awk(-9223372036854775808.0, "%.6g"), "-9223372036854775808"));
assert!(nt_bytes_eq(&nt_fmt_awk(9223372036854775808.0, "%.6g"), "9223372036854775808"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.0 / 3.0, "%.6g"), "0.333333"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.0 / 3.0, "%.17g"), "0.33333333333333331"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "val=%+.2jf!"), "val=+1.50!"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "%%%.2f%%"), "%1.50%"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "%s"), "1.5"));
assert!(nt_bytes_eq(&nt_fmt_awk(65.5, "%c"), "A"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "%jd"), "1"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "no spec"), "no spec"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, ""), ""));
let sur: Bytes = nt_fmt_spec(55296.0, FmtConv::Chr, 0, 0, -1);
assert!(sur.len() == 3 && sur[0] == 0xef && sur[1] == 0xbf && sur[2] == 0xbd);
assert!(nt_bytes_eq(&nt_fmt_spec_single(65.0, FmtConv::Chr, 0, 0, -1), "A"));
Ok(())
});
}

#[test]
fn fast_decimal_formatting_path_is_strictly_zero_heap_allocation() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(256);
nt_zero_alloc_fmt_spec(&mut out, 3.1415926, FmtConv::GenLo, 6);
assert!(nt_bytes_eq(&out, "3.14159"));
out.clear();
nt_zero_alloc_fmt_spec(&mut out, 9.999999, FmtConv::GenLo, 6);
assert!(nt_bytes_eq(&out, "10"));
out.clear();
nt_zero_alloc_fmt_spec(&mut out, 0.0001, FmtConv::GenLo, 6);
assert!(nt_bytes_eq(&out, "0.0001"));
out.clear();
nt_zero_alloc_fmt_spec(&mut out, 1234.5678, FmtConv::FixLo, 2);
assert!(nt_bytes_eq(&out, "1234.57"));
out.clear();
nt_zero_alloc_fmt_spec(&mut out, 42.125, FmtConv::ExpLo, 4);
assert!(nt_bytes_eq(&out, "4.2125e+01"));
out.clear();
nt_zero_alloc_fmt_spec(&mut out, 1e-300, FmtConv::FixLo, 6);
assert!(nt_bytes_eq(&out, "0.000000"));
out.clear();
nt_zero_alloc_fmt_awk_6g(&mut out, 0.3333333333333);
assert!(nt_bytes_eq(&out, "0.333333"));
Ok(())
});
}

#[test]
fn dbl_max_dbl_min_negative_int_overflow_octal_char_edge_cases_and_fast_vs_bignum_parity() {
rt::testing::check(|| {
let dbl_max: f64 = f64::from_bits(0x7fef_ffff_ffff_ffff);
let dbl_min: f64 = f64::from_bits(0x0010_0000_0000_0000);
assert!(nt_bytes_eq(&nt_fmt_spec(dbl_max, FmtConv::GenLo, 0, 0, 6), "1.79769e+308"));
assert!(nt_bytes_eq(&nt_fmt_spec(dbl_max, FmtConv::ExpLo, 0, 0, 16), "1.7976931348623157e+308"));
assert!(nt_bytes_eq(&nt_fmt_spec(dbl_min, FmtConv::GenLo, 0, 0, 6), "2.22507e-308"));
assert!(nt_bytes_eq(&nt_fmt_spec(-9223372036854777856.0, FmtConv::Dec, 0, 0, -1), "-9223372036854777856"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.5, FmtConv::Dec, 0, 0, -1), "0"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::Oct, 0, 0, 0), ""));
assert!(nt_bytes_eq(&nt_fmt_spec(8.0, FmtConv::Oct, 8, 0, 2), "010"));
assert!(nt_bytes_eq(&nt_fmt_spec(8.0, FmtConv::Oct, 8, 0, 3), "010"));
// UTF-8 `%3c` on 2-byte scalar U+00E9 pads 2 spaces (1 char wide), not 1 space.
let e_acute: Bytes = nt_fmt_spec(233.0, FmtConv::Chr, 0, 3, -1);
assert!(e_acute.len() == 4 && e_acute[0] == b' ' && e_acute[1] == b' ' && e_acute[2] == 0xc3 && e_acute[3] == 0xa9);
// Left-align overrides '0'; '+' overrides ' '.
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::FixLo, 1 | 16, 6, 1), "1.5   "));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::FixLo, 2 | 4, 0, 1), "+1.5"));
// Custom OFMT edge cases: second spec, positional '$', unknown conv, star, unterminated.
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "%.1f %.1f"), "1.5 "));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "a=%1$f"), "a="));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "a=%*f"), "a="));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "a=%q"), "a="));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "a=%10"), "a=%10"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "a=%"), "a=%"));
assert!(nt_bytes_eq(&nt_fmt_awk(1.5, "%5% %.1f"), "% 1.5"));
// Exhaustive `num_exact_floor_log10` boundary verification for all 10^-22..10^37 tables.
for m in 1u64..23 {
let cb: u64 = NUM_NEG_POW10_CEIL[m as usize];
let (ok_lo, e_lo) = num_exact_floor_log10(f64::from_bits(cb - 1));
let (ok_hi, e_hi) = num_exact_floor_log10(f64::from_bits(cb));
let expected: i64 = 0 - m as i64;
if ok_lo {
assert_eq!(e_lo, expected - 1);
}
assert!(ok_hi && e_hi == expected);
}
for i in 0u64..15 {
let cb: u64 = NUM_POS_POW10_CEIL[i as usize];
let (ok_lo, e_lo) = num_exact_floor_log10(f64::from_bits(cb - 1));
let (ok_hi, e_hi) = num_exact_floor_log10(f64::from_bits(cb));
let expected: i64 = 23 + i as i64;
assert!(ok_lo && e_lo == expected - 1);
if ok_hi {
assert_eq!(e_hi, expected);
}
}
// Fast-path vs bignum parity across adjacent-ULP samples around powers of 10 and halfways.
let probes: &[u64] = &[0x3fb9_9999_9999_9999, 0x3fb9_9999_9999_999a, 0x3fb9_9999_9999_999b, 0x3f1a_36e2_eb1c_432c, 0x3f1a_36e2_eb1c_432d, 0x3f1a_36e2_eb1c_432e, 0x4023_ffff_583a_53b8, 0x4023_ffff_583a_53b9, 0x4023_ffff_583a_53ba, 0x4009_21fb_5444_2d18, 0x412e_847f_ffff_ffff, 0x412e_8480_0000_0000, 0x432f_ffff_ffff_ffff, 0x4330_0000_0000_0000, 0x4480_f0cf_064d_d592];
let modes: &[u8] = &[b'f', b'e', b'g'];
let precs: &[u64] = &[0, 1, 2, 6, 12, 14];
let mut hits: u64 = 0;
for pi in 0u64..probes.len() as u64 {
let x: f64 = f64::from_bits(probes[pi as usize]);
let (digits, exp10) = num_exact_decimal(x);
for mi in 0u64..modes.len() as u64 {
let mode: u8 = modes[mi as usize];
for ki in 0u64..precs.len() as u64 {
let prec: u64 = precs[ki as usize];
let mut fast_out: Bytes = Bytes::with_capacity(64);
if num_try_format_fast(&mut fast_out, x, mode, prec, false, b'e') {
hits += 1;
let mut ref_out: Bytes = Bytes::with_capacity(64);
if mode == b'f' {
let (rd, rexp) = num_round_sig(&digits, exp10, exp10 + 1 + prec as i64);
if rd.is_empty() {
rt::push_byte(&mut ref_out, b'0');
if prec > 0 {
rt::push_byte(&mut ref_out, b'.');
num_push_repeated(&mut ref_out, b'0', prec);
}
} else if rexp >= 0 {
let il: u64 = (rexp + 1) as u64;
num_push_digits_pad(&mut ref_out, &rd, 0, il);
if prec > 0 {
rt::push_byte(&mut ref_out, b'.');
num_push_digits_pad(&mut ref_out, &rd, il, prec);
}
} else {
rt::push_byte(&mut ref_out, b'0');
if prec > 0 {
rt::push_byte(&mut ref_out, b'.');
let lz: u64 = (0 - rexp - 1) as u64;
let zt: u64 = if lz < prec {
lz
} else {
prec
};
num_push_repeated(&mut ref_out, b'0', zt);
num_push_digits_pad(&mut ref_out, &rd, 0, prec - zt);
}
}
} else {
let is_exp: bool = mode == b'e';
let sig: u64 = if is_exp {
prec + 1
} else if prec == 0 {
1
} else {
prec
};
let (rd, rexp) = num_round_sig(&digits, exp10, sig as i64);
num_emit_exp_or_gen(&mut ref_out, &rd, rexp, is_exp, prec, false, b'e');
}
let fv = &fast_out[..];
let rv = &ref_out[..];
assert!(fv == rv);
}
}
}
}
assert!(hits > 0);
Ok(())
});
}

#[test]
fn awk_pow_exact_small_integer_exponents_and_ieee_754_edge_cases() {
rt::testing::check(|| {
assert!(awk_pow(25.0, 2.0) == 625.0);
assert!(awk_pow(31.0, 2.0) == 961.0);
assert!(awk_pow(100.0, 2.0) == 10000.0);
assert!(awk_pow(2.0, 53.0) == 9_007_199_254_740_992.0);
assert!(awk_pow(10.0, 15.0) == 1_000_000_000_000_000.0);
assert!(awk_pow(0.0, 0.0) == 1.0);
assert!(awk_pow(-0.0, 0.0) == 1.0);
assert!(awk_pow(-2.0, 3.0) == -8.0);
assert!(awk_pow(-2.0, 2.0) == 4.0);
assert!(awk_pow(2.0, -3.0) == 0.125);
assert!(awk_pow(-2.0, 0.5).is_nan());
assert_eq!(awk_pow(-0.0, 3.0).to_bits(), (1u64 << 63));
assert_eq!(awk_pow(-0.0, 2.0).to_bits(), 0);
assert!(awk_pow(1e200, 2.0) > 0.0 && !awk_pow(1e200, 2.0).is_finite());
let sub1: f64 = awk_pow(1e155, -2.0);
assert!(sub1 > 0.0 && sub1.is_finite() && (sub1 - 1e-310).abs() <= 1e-322);
let sub2: f64 = awk_pow(2e154, -2.0);
assert!(sub2 > 0.0 && sub2.is_finite() && (sub2 - 2.5e-309).abs() <= 1e-321);
assert!(awk_pow(-1e155, -2.0) == sub1);
assert_eq!(awk_pow(-1e155, -3.0).to_bits(), (1u64 << 63));
let sub_neg: f64 = awk_pow(-1e103, -3.0);
assert!(sub_neg < 0.0 && sub_neg.is_finite() && (sub_neg + 1e-309).abs() <= 1e-321);
assert!(awk_pow(0.0, -2.0) == f64::INFINITY);
assert!(awk_pow(-0.0, -2.0) == f64::INFINITY);
assert!(awk_pow(-0.0, -3.0) == f64::NEG_INFINITY);
assert_eq!(awk_pow(f64::INFINITY, -2.0).to_bits(), 0);
assert_eq!(awk_pow(f64::NEG_INFINITY, -2.0).to_bits(), 0);
assert_eq!(awk_pow(f64::NEG_INFINITY, -3.0).to_bits(), (1u64 << 63));
assert!(awk_pow(f64::NAN, -2.0).is_nan());
assert!(awk_pow(f64::NAN, -3.0).is_nan());
Ok(())
});
}

#[test]
fn awk_mod_exact_i53_fast_path_preserves_dividend_sign_and_traps_on_zero() {
rt::testing::check(|| {
assert_eq!(awk_mod(-6.0, 3.0)?.to_bits(), (1u64 << 63));
assert_eq!(awk_mod(-6.0, -3.0)?.to_bits(), (1u64 << 63));
assert_eq!(awk_mod(6.0, -3.0)?.to_bits(), 0);
assert_eq!(awk_mod(6.0, 3.0)?.to_bits(), 0);
assert!(awk_mod(-7.0, 3.0)? == -1.0);
assert!(awk_mod(7.0, -3.0)? == 1.0);
assert!(awk_mod(-7.0, -3.0)? == -1.0);
assert_eq!(num_mod_nonzero(-3.0, 3.0).to_bits(), (1u64 << 63));
assert!(num_mod_nonzero(9_007_199_254_740_992.0, 2.0) == 0.0);
assert!(num_mod_nonzero(9_007_199_254_740_992.0, 3.0) == 2.0);
let z_err: bool = match 'try_10: {
let _ = match awk_mod(7.0, -0.0) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(z_err);
Ok(())
});
}

#[test]
fn a_and_a_zero_padding_is_inserted_after_sign_and_0x_0x_prefix() {
rt::testing::check(|| {
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 16, 10, -1), "0x001.8p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 2 | 16, 10, -1), "+0x01.8p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 1 | 16, 10, -1), "0x1.8p+0  "));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 4 | 16, 10, -1), " 0x01.8p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatHi, 16, 10, -1), "0X001.8P+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(-1.5, FmtConv::HexFloatLo, 16, 10, -1), "-0x01.8p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(0.0, FmtConv::HexFloatLo, 16, 10, -1), "0x00000p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(-0.0, FmtConv::HexFloatLo, 16, 10, -1), "-0x0000p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.0, FmtConv::HexFloatLo, 8 | 16, 10, 0), "0x0001.p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(1.5, FmtConv::HexFloatLo, 0, 10, -1), "  0x1.8p+0"));
assert!(nt_bytes_eq(&nt_fmt_spec(f64::INFINITY, FmtConv::HexFloatLo, 16, 6, -1), "   inf"));
Ok(())
});
}

pub(crate) fn exercise_num_zero_alloc() {
let _budget = AllocBudget::new(0);
assert!(num_is_space(b' '));
assert!(num_is_space(b'\t'));
assert!(num_is_space(b'\n'));
assert!(num_is_space(b'\r'));
assert!(!num_is_space(b'5'));
assert!(!num_is_space(b'x'));
assert!(num_can_start(b'5'));
assert!(num_can_start(b'-'));
assert!(num_can_start(b'+'));
assert!(num_can_start(b'.'));
assert!(num_can_start(b' '));
assert!(num_can_start(b'\t'));
assert!(!num_can_start(b'x'));
assert!(!num_can_start(b':'));
assert!(!num_can_start(b'/'));
assert!(num_match_ci3(b"InF", 0, b'i', b'n', b'f'));
assert!(num_match_ci3(b"xinf", 1, b'i', b'n', b'f'));
assert!(!num_match_ci3(b"inn", 0, b'i', b'n', b'f'));
assert!(!num_match_ci3(b"in", 0, b'i', b'n', b'f'));
assert!(!num_match_ci3(b"in", 5, b'i', b'n', b'f'));
let empty = num_empty_parse();
assert!(!empty.has_prefix && !empty.is_strnum);
assert!(empty.consumed == 0 && empty.val.to_bits() == 0);
assert_eq!(num_signed_zero(false).to_bits(), 0);
assert_eq!(num_signed_zero(true).to_bits(), (1u64 << 63));
assert!(num_mod_nonzero(7.5, 2.0) == 1.5);
assert!(num_mod_nonzero(-7.5, 2.0) == -1.5);
assert_eq!(num_clamp_dim(NUM_MAX_DIM - 1), NUM_MAX_DIM - 1);
assert_eq!(num_clamp_dim(NUM_MAX_DIM), NUM_MAX_DIM);
assert_eq!(num_clamp_dim(NUM_MAX_DIM + 1), NUM_MAX_DIM);
assert_eq!(num_sign_byte(false, false, false), 0);
assert_eq!(num_sign_byte(true, false, false), b'-');
assert_eq!(num_sign_byte(true, true, false), b'-');
assert_eq!(num_sign_byte(true, false, true), b'-');
assert_eq!(num_sign_byte(true, true, true), b'-');
assert_eq!(num_sign_byte(false, true, false), b'+');
assert_eq!(num_sign_byte(false, true, true), b'+');
assert_eq!(num_sign_byte(false, false, true), b' ');
assert_eq!(num_f64_to_i64_wrap(3.9), 3);
assert_eq!(num_f64_to_i64_wrap(-3.9), -3);
assert_eq!(num_f64_to_i64_wrap(NUM_TWO_POW_63), i64::MIN);
assert_eq!(num_f64_to_i64_wrap(NUM_TWO_POW_64), i64::MAX);
assert_eq!(num_f64_to_i64_wrap(-1e20), i64::MIN);
assert_eq!(num_f64_to_i64_wrap(f64::NAN), 0);
assert_eq!(num_f64_to_i64_wrap(f64::INFINITY), 0);
assert_eq!(num_f64_to_u64_wrap(3.9), 3);
assert_eq!(num_f64_to_u64_wrap(-3.9), u64::MAX - 2);
assert_eq!(num_f64_to_u64_wrap(1e19), 10_000_000_000_000_000_000);
assert_eq!(num_f64_to_u64_wrap(-1e20), 0);
assert_eq!(num_f64_to_u64_wrap(NUM_TWO_POW_64), u64::MAX);
assert_eq!(num_f64_to_u64_wrap(f64::NAN), 0);
assert_eq!(num_f64_to_u64_wrap(f64::INFINITY), 0);
}

#[test]
fn bawk2_num_entry_points_perform_zero_heap_allocations() {
rt::testing::check(|| {
exercise_num_zero_alloc();
Ok(())
});
}
