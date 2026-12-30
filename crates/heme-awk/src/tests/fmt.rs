//! `apps/bawk2/fmt_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_eval_parity::*;
#[allow(unused_imports)]
use crate::tests_inline_budget::*;
#[allow(unused_imports)]
use crate::tests_num::*;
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

pub(crate) fn ft_bytes(xs: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(xs.len());
rt::push_bytes(&mut b, xs);
b
}

pub(crate) fn ft_render_enc(fmt: &[u8], args: &[FmtArg], pool: &StrPool, consts: &[u8], spans: &[ByteSpan], convfmt: &[u8], enc: Encoding) -> Result<Bytes, RuntimeError> {
let plan: FmtPlan = fmt_compile(fmt)?;
let mut out: Bytes = Bytes::new();
let mut scratch = Bytes::new();
fmt_render_with_rec(&mut out, &mut scratch, &plan, args, pool, consts, spans, b"", convfmt, enc)?;
Ok(out)
}

pub(crate) fn ft_render(fmt: &[u8], args: &[FmtArg], enc: Encoding) -> Result<Bytes, RuntimeError> {
let pool: StrPool = StrPool::new();
let spans: [ByteSpan; 1] = [ByteSpan { off: 0, len: 0 }];
ft_render_enc(fmt, args, &pool, b"", &spans, b"%.6g", enc)
}

pub(crate) fn ft_float_expected(x: f64, conv: FmtConv, flags: u8, width: i32, prec: i32, enc: Encoding) -> Bytes {
let mut out: Bytes = Bytes::new();
format_float_spec_into(&mut out, x, conv, flags, width, prec, enc);
out
}

pub(crate) fn ft_compile_fails(fmt: &[u8]) -> bool {
match 'try_1: {
let _ = match fmt_compile(fmt) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, }
}

pub(crate) fn ft_compile_err_msg(fmt: &[u8]) -> Str {
match 'try_2: {
let _ = match fmt_compile(fmt) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => msg, }
}

pub(crate) fn ft_render_fails(fmt: &[u8], args: &[FmtArg]) -> bool {
match 'try_3: {
let _ = match ft_render(fmt, args, Encoding::Utf8) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, }
}

#[test]
fn fmt_percent_literals_and_length_modifiers_compile_and_render() {
rt::testing::check(|| {
let p_empty: FmtPlan = fmt_compile(b"")?;
assert!(p_empty.parts.is_empty() && p_empty.arg_count == 0);
let o_pct: Bytes = ft_render(b"%%|%5%|a%%b", &[], Encoding::Utf8)?;
assert!(&o_pct == b"%|%|a%b");
let o_pct_star: Bytes = ft_render(b"[%*%][%d]", &[FmtArg::Int(5), FmtArg::Int(7)], Encoding::Utf8)?;
assert!(&o_pct_star == b"[%][7]");
let o_mods: Bytes = ft_render(b"%hd|%hhd|%ld|%lld|%jd|%zd|%td|%ji|%'d", &[FmtArg::Int(1), FmtArg::Int(2), FmtArg::Int(3), FmtArg::Int(4), FmtArg::Int(5), FmtArg::Int(6), FmtArg::Int(7), FmtArg::Int(-8), FmtArg::Int(1234)], Encoding::Utf8)?;
assert!(&o_mods == b"1|2|3|4|5|6|7|-8|1234");
// `%Lf` and all float conversions compile cleanly.
let p_lf: FmtPlan = fmt_compile(b"%Lf %f %F %e %E %g %G %a %A")?;
assert_eq!(p_lf.arg_count, 9);
// Extra args beyond `plan.arg_count` are ignored.
let o_extra: Bytes = ft_render(b"%d", &[FmtArg::Int(9), FmtArg::Int(10)], Encoding::Utf8)?;
assert!(&o_extra == b"9");
Ok(())
});
}

#[test]
fn fmt_decimal_integers_cover_1d_08d_signs_precision_i64_bounds_and_1e19() {
rt::testing::check(|| {
let vals: [FmtArg; 6] = [FmtArg::Int(0), FmtArg::Int(7), FmtArg::Int(-7), FmtArg::Int(42), FmtArg::Int(i64::MIN), FmtArg::Int(i64::MAX)];
for i in 0u64..6 {
let a: Bytes = ft_render(b"%d", &[vals[i as usize]], Encoding::Utf8)?;
let b: Bytes = ft_render(b"%1d", &[vals[i as usize]], Encoding::Utf8)?;
assert!(&a == &b);
}
let o_pad: Bytes = ft_render(b"[%08d][%08d][%+08d][% 08d][%-08d][%08.3d][%+ d]", &[FmtArg::Int(42), FmtArg::Int(-42), FmtArg::Int(42), FmtArg::Int(42), FmtArg::Int(42), FmtArg::Int(42), FmtArg::Int(3)], Encoding::Utf8)?;
assert!(&o_pad == b"[00000042][-0000042][+0000042][ 0000042][42      ][     042][+3]");
let o_zero_prec: Bytes = ft_render(b"[%.0d][%.d][%+.0d][%5.0d][%05.0d]", &[FmtArg::Int(0), FmtArg::Int(0), FmtArg::Int(0), FmtArg::Int(0), FmtArg::Int(0)], Encoding::Utf8)?;
assert!(&o_zero_prec == b"[][][+][     ][     ]");
// Large floats in `[2^63, 2^64)` and signed boundaries plus truncation and `-0.0`.
let o_1e19: Bytes = ft_render(b"%d", &[FmtArg::Float(1e19)], Encoding::Utf8)?;
assert!(&o_1e19 == b"10000000000000000000");
let o_2p63: Bytes = ft_render(b"%d|%d|%d|%d|%d|%d", &[FmtArg::Float(9223372036854775808.0), FmtArg::Float(-9223372036854775808.0), FmtArg::Float(neg_f64(0.0)), FmtArg::Float(3.9), FmtArg::Float(-3.9), FmtArg::Uninit], Encoding::Utf8)?;
assert!(&o_2p63 == b"9223372036854775808|-9223372036854775808|0|3|-3|0");
// Non-finite floats format as `0` in `%d` (matching `bawk` v1 regression suite).
let o_nf: Bytes = ft_render(b"%d|%d|%d", &[FmtArg::Float(1.0 / 0.0), FmtArg::Float(-1.0 / 0.0), FmtArg::Float(f64::NAN)], Encoding::Utf8)?;
assert!(&o_nf == b"0|0|0");
// Huge `%d` (`>= 2^64` / `< -2^63`) delegates digits to `format_float_spec_into(FixLo, 0)`.
let o_huge: Bytes = ft_render(b"%d", &[FmtArg::Float(1e20)], Encoding::Utf8)?;
let exp_huge: Bytes = ft_float_expected(1e20, FmtConv::FixLo, 0, 0, 0, Encoding::Utf8);
assert!(&o_huge == &exp_huge);
let o_neg_huge: Bytes = ft_render(b"%d", &[FmtArg::Float(-1e20)], Encoding::Utf8)?;
let mut exp_neg_huge: Bytes = Bytes::new();
rt::push_byte(&mut exp_neg_huge, b'-');
rt::push_bytes(&mut exp_neg_huge, &exp_huge);
assert!(&o_neg_huge == &exp_neg_huge);
// String prefix coercion and dynamic star width/precision on `%d`.
let mut pool: StrPool = StrPool::new();
let s42: StrId = pool.alloc_bytes(b"  42abc")?;
let sbad: StrId = pool.alloc_bytes(b"xyz")?;
let spans: [ByteSpan; 1] = [ByteSpan { off: 0, len: 0 }];
let o_str_d: Bytes = ft_render_enc(b"%d|%d|[%*.*d][%*.*d][%0*d]", &[FmtArg::StrId(s42), FmtArg::StrId(sbad), FmtArg::Int(-5), FmtArg::Int(-1), FmtArg::Int(42), FmtArg::Int(6), FmtArg::Int(3), FmtArg::Int(42), FmtArg::Int(-5), FmtArg::Int(42)], &pool, b"", &spans, b"%.6g", Encoding::Utf8)?;
assert!(&o_str_d == b"42|0|[42   ][   042][42   ]");
Ok(())
});
}

#[test]
fn fmt_unsigned_octal_and_hex_conversions_with_alternate_flags() {
rt::testing::check(|| {
let o_hex: Bytes = ft_render(b"%#x|%#X|%#x|%#.0x|%#06x|%#6.3x", &[FmtArg::Int(255), FmtArg::Int(255), FmtArg::Int(0), FmtArg::Int(0), FmtArg::Int(10), FmtArg::Int(10)], Encoding::Utf8)?;
assert!(&o_hex == b"0xff|0XFF|0||0x000a| 0x00a");
let o_oct: Bytes = ft_render(b"%#o|%#.0o|%#.3o|%#o|%#05o|[%#5.3o]", &[FmtArg::Int(0), FmtArg::Int(0), FmtArg::Int(0), FmtArg::Int(8), FmtArg::Int(8), FmtArg::Int(8)], Encoding::Utf8)?;
assert!(&o_oct == b"0|0|000|010|00010|[  010]");
let o_u: Bytes = ft_render(b"%u|%x|%o|%u", &[FmtArg::Int(-1), FmtArg::Int(-1), FmtArg::Int(-1), FmtArg::Float(1e19)], Encoding::Utf8)?;
assert!(&o_u == b"18446744073709551615|ffffffffffffffff|1777777777777777777777|10000000000000000000");
Ok(())
});
}

#[test]
fn fmt_strings_5s_3s_under_utf_8_single_byte_and_malformed_bytes() {
rt::testing::check(|| {
let mut pool: StrPool = StrPool::new();
let consts: Bytes = ft_bytes(&[b'c', b'a', b'f', 0xc3, 0xa9]);
let spans: [ByteSpan; 2] = [ByteSpan { off: 0, len: 0 }, ByteSpan { off: 0, len: 5 }];
let cafe_id: StrId = StrId::from_const(1);
let bad_b: Bytes = ft_bytes(&[b'a', 0xff, 0xc3, 0xa9]);
let bad_id: StrId = pool.alloc_bytes(&bad_b)?;
let o_utf: Bytes = ft_render_enc(b"[%5s][%-5s][%.3s][%5.4s][%05s][%.2s][%.-999999999999999999999999s]", &[FmtArg::StrId(cafe_id), FmtArg::StrId(cafe_id), FmtArg::StrId(cafe_id), FmtArg::StrId(cafe_id), FmtArg::StrId(STR_EMPTY), FmtArg::StrId(bad_id), FmtArg::StrId(cafe_id)], &pool, &consts, &spans, b"%.6g", Encoding::Utf8)?;
let exp_utf: Bytes = ft_bytes(&[b'[', b' ', b'c', b'a', b'f', 0xc3, 0xa9, b']', b'[', b'c', b'a', b'f', 0xc3, 0xa9, b' ', b']', b'[', b'c', b'a', b'f', b']', b'[', b' ', b'c', b'a', b'f', 0xc3, 0xa9, b']', b'[', b' ', b' ', b' ', b' ', b' ', b']', b'[', b'a', 0xff, b']', b'[', b'c', b'a', b'f', 0xc3, 0xa9, b']']);
assert!(&o_utf == &exp_utf);
// Single-byte mode counts raw bytes (`caf\xc3\xa9` is 5 bytes).
let o_sb: Bytes = ft_render_enc(b"[%5s][%.4s]", &[FmtArg::StrId(cafe_id), FmtArg::StrId(cafe_id)], &pool, &consts, &spans, b"%.6g", Encoding::Single)?;
let exp_sb: Bytes = ft_bytes(&[b'[', b'c', b'a', b'f', 0xc3, 0xa9, b']', b'[', b'c', b'a', b'f', 0xc3, b']']);
assert!(&o_sb == &exp_sb);
// Numeric and uninit arguments with `%s`.
let o_num: Bytes = ft_render(b"[%s][%4s][%.2s][%s]", &[FmtArg::Int(-12), FmtArg::Int(7), FmtArg::Int(987), FmtArg::Uninit], Encoding::Utf8)?;
assert!(&o_num == b"[-12][   7][98][]");
// Negative dynamic width/prec on `%s`.
let s_abc: StrId = pool.alloc_bytes(b"abcdef")?;
let o_star: Bytes = ft_render_enc(b"[%*.*s]", &[FmtArg::Int(-5), FmtArg::Int(-2), FmtArg::StrId(s_abc)], &pool, &consts, &spans, b"%.6g", Encoding::Utf8)?;
assert!(&o_star == b"[abcdef]");
Ok(())
});
}

#[test]
fn fmt_c_handles_nul_empty_string_ascii_utf_8_surrogates_and_malformed_bytes() {
rt::testing::check(|| {
let pool: StrPool = StrPool::new();
let consts: Bytes = ft_bytes(&[b'a', b'b', b'c', 0xc3, 0xa9, 0xff, b'z']);
let spans: [ByteSpan; 4] = [ByteSpan { off: 0, len: 0 }, ByteSpan { off: 0, len: 3 }, ByteSpan { off: 3, len: 2 }, ByteSpan { off: 5, len: 2 }];
let s_abc: StrId = StrId::from_const(1);
let s_ea: StrId = StrId::from_const(2);
let s_bad: StrId = StrId::from_const(3);
// Core `%c` cases: `0`, `""`, `"abc"`, `233`, `"é"`, `"\xffz"`, `Uninit`, emoji, surrogates, wrap.
let args: [FmtArg; 12] = [FmtArg::Int(0), FmtArg::StrId(STR_EMPTY), FmtArg::StrId(s_abc), FmtArg::Int(233), FmtArg::StrId(s_ea), FmtArg::StrId(s_bad), FmtArg::Uninit, FmtArg::Int(128512), FmtArg::Int(55296), FmtArg::Int(55300), FmtArg::Int(4294967361), FmtArg::Int(-1)];
let o_u: Bytes = ft_render_enc(b"%c%c%c%c%c%c%c%c%c%c%c%c", &args, &pool, &consts, &spans, b"%.6g", Encoding::Utf8)?;
let exp_u: Bytes = ft_bytes(&[0x00, 0x00, b'a', 0xc3, 0xa9, 0xc3, 0xa9, 0xff, 0x00, 0xf0, 0x9f, 0x98, 0x80, 0x00, 0x04, 0x41, 0xff]);
assert!(&o_u == &exp_u);
let o_s: Bytes = ft_render_enc(b"%c%c%c%c%c%c%c%c%c%c%c%c", &args, &pool, &consts, &spans, b"%.6g", Encoding::Single)?;
let exp_s: Bytes = ft_bytes(&[0x00, 0x00, b'a', 0xe9, 0xc3, 0xff, 0x00, 0x00, 0x00, 0x04, 0x41, 0xff]);
assert!(&o_s == &exp_s);
// Width padding and ignored precision on `%c` (including empty string emitting NUL of width 1).
let o_w: Bytes = ft_render_enc(b"[%4c][%-4c][%.0c]", &[FmtArg::StrId(s_abc), FmtArg::StrId(STR_EMPTY), FmtArg::StrId(s_abc)], &pool, &consts, &spans, b"%.6g", Encoding::Utf8)?;
let exp_w: Bytes = ft_bytes(&[b'[', b' ', b' ', b' ', b'a', b']', b'[', 0x00, b' ', b' ', b' ', b']', b'[', b'a', b']']);
assert!(&o_w == &exp_w);
// Float truncation and non-finite `%c`.
let o_f: Bytes = ft_render(b"%c%c%c", &[FmtArg::Float(65.9), FmtArg::Float(f64::NAN), FmtArg::Float(1.0 / 0.0)], Encoding::Utf8)?;
assert!(&o_f == &[b'A', 0x00, 0x00]);
Ok(())
});
}

#[test]
fn fmt_floats_delegate_f_and_6f_9007199255_3_to_num_blood() {
rt::testing::check(|| {
let plan: FmtPlan = fmt_compile(b"%*.*f")?;
assert_eq!(plan.arg_count, 3);
assert_eq!(plan.parts.len() as u64, 1);
match plan.parts[0] {
FmtPart::Spec(spec) => {
assert!(spec.conv == FmtConv::FixLo);
assert_eq!(spec.flags, 0);
assert!(spec.width == FmtDim::Star);
assert!(spec.prec == FmtDim::Star);
},
FmtPart::Lit { .. } => { assert!(false); },
}
let got_star: Bytes = ft_render(b"%*.*f", &[FmtArg::Int(8), FmtArg::Int(2), FmtArg::Float(3.5)], Encoding::Utf8)?;
let exp_star: Bytes = ft_float_expected(3.5, FmtConv::FixLo, 0, 8, 2, Encoding::Utf8);
assert!(&got_star == &exp_star);
let got_big: Bytes = ft_render(b"%.6f", &[FmtArg::Float(9007199255.3)], Encoding::Utf8)?;
let exp_big: Bytes = ft_float_expected(9007199255.3, FmtConv::FixLo, 0, 0, 6, Encoding::Utf8);
assert!(&got_big == &exp_big);
// Negative dynamic width sets LEFT and clears ZERO; negative dynamic prec passes `-1`.
let got_neg: Bytes = ft_render(b"%+0*.*a", &[FmtArg::Int(-10), FmtArg::Int(-3), FmtArg::Float(1.5)], Encoding::Utf8)?;
let exp_neg: Bytes = ft_float_expected(1.5, FmtConv::HexFloatLo, FMT_FLAG_LEFT | FMT_FLAG_PLUS, 10, -1, Encoding::Utf8);
assert!(&got_neg == &exp_neg);
assert!(&got_star == b"    3.50");
assert!(&got_big == b"9007199255.299999");
Ok(())
});
}

#[test]
fn fmt_validation_errors_rollback_output_and_respect_width_cap() {
rt::testing::check(|| {
assert!(ft_compile_fails(b"%"));
assert!(ft_compile_fails(b"abc%05"));
assert!(ft_compile_fails(b"%q"));
assert!(ft_compile_fails(b"%lllld"));
assert!(ft_compile_fails(b"%hjd"));
assert_eq!(&*ft_compile_err_msg(&[b'%', b'1', b'$', b'd']), "'$' not permitted in awk formats");
assert_eq!(&*ft_compile_err_msg(&[b'%', b'*', b'$', b'd']), "'$' not permitted in awk formats");
assert_eq!(&*ft_compile_err_msg(&[b'%', b'.', b'*', b'$', b'd']), "'$' not permitted in awk formats");
assert_eq!(&*ft_compile_err_msg(b"%1000001s"), "printf width or precision exceeds 1000000");
assert_eq!(&*ft_compile_err_msg(b"%.1000001s"), "printf width or precision exceeds 1000000");
assert_eq!(&*ft_compile_err_msg(b"%999999999999999999999999s"), "printf width or precision exceeds 1000000");
assert!(ft_render_fails(b"%d %s", &[FmtArg::Int(1)]));
assert!(ft_render_fails(b"%*d", &[FmtArg::Int(5)]));
assert!(ft_render_fails(b"%*s", &[FmtArg::Int(1_000_001), FmtArg::Uninit]));
assert!(ft_render_fails(b"%*s", &[FmtArg::Int(-1_000_001), FmtArg::Uninit]));
assert!(ft_render_fails(b"%.*s", &[FmtArg::Int(1_000_001), FmtArg::Uninit]));
assert!(ft_render_fails(b"%*s", &[FmtArg::Float(1.0 / 0.0), FmtArg::Uninit]));
assert!(ft_render_fails(b"%*s", &[FmtArg::Float(-1.0 / 0.0), FmtArg::Uninit]));
assert!(ft_render_fails(b"%.*s", &[FmtArg::Float(1e19), FmtArg::Uninit]));
assert!(ft_render_fails(b"%*s", &[FmtArg::Float(1e19), FmtArg::Uninit]));
assert_eq!(&*ft_compile_err_msg(&[b'%', b'.', b'1', b'$', b'd']), "'$' not permitted in awk formats");
// Negative huge precision is omitted cleanly per POSIX.
let o_neg_inf_p: Bytes = ft_render(b"%.*d", &[FmtArg::Float(-1e19), FmtArg::Int(0)], Encoding::Utf8)?;
assert!(&o_neg_inf_p == b"0");
// Rollback preserves prior contents of `out` when a later specifier fails.
let pool: StrPool = StrPool::new();
let spans: [ByteSpan; 1] = [ByteSpan { off: 0, len: 0 }];
let plan: FmtPlan = fmt_compile(b"prefix %*s")?;
let mut out: Bytes = Bytes::new();
rt::push_bytes(&mut out, "keep:".as_bytes());
let mut scratch = Bytes::new();
let failed: bool = match 'try_5: {
match fmt_render_with_rec(&mut out, &mut scratch, &plan, &[FmtArg::Int(1_000_001), FmtArg::Uninit], &pool, b"", &spans, b"", b"%.6g", Encoding::Utf8) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(failed);
assert!(&out == b"keep:");
// Exact 1,000,000 width succeeds via chunked `SpareWriter.fill`.
let big: Bytes = ft_render(b"%1000000s", &[FmtArg::Uninit], Encoding::Utf8)?;
assert!(big.len() == 1_000_000 && big[0] == b' ' && big[999_999] == b' ');
Ok(())
});
}

pub(crate) fn make_numbered_fmt(k: u64) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(16);
rt::push_bytes(&mut b, "k".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, k);
rt::push_bytes(&mut b, "=%d".as_bytes());
b
}

#[test]
fn fmtcache_hit_lru_eviction_generation_bump_pinning_and_byte_budget() {
rt::testing::check(|| {
let mut cache: FmtCache = FmtCache::new();
assert!(!cache.is_live(FmtHandle { id: 0, gen_: 0 }));
assert!(!cache.is_live(FmtHandle { id: 0, gen_: 1 }));
// Register 1 const slot at index 0; it must never be evicted.
let cplan: FmtPlan = fmt_compile(b"const=%s")?;
cache.entries.push(FmtCacheEntry { active: true, gen_: 1, pins: 0, stamp: 0, plan: cplan });
cache.const_count = 1;
let hc: FmtHandle = FmtHandle { id: 0, gen_: 1 };
// Hit on const entry returns same handle without adding a dynamic slot.
let hc2: FmtHandle = cache.get_or_compile(b"const=%s")?;
assert!(hc2 == hc && cache.entries.len() == 1);
// Fill all 256 dynamic slots.
let f0: Bytes = make_numbered_fmt(0);
let f1: Bytes = make_numbered_fmt(1);
let f2: Bytes = make_numbered_fmt(2);
let h0: FmtHandle = cache.get_or_compile(&f0)?;
let h1: FmtHandle = cache.get_or_compile(&f1)?;
let h2: FmtHandle = cache.get_or_compile(&f2)?;
assert!(h0.id == 1 && h0.gen_ == 1);
for k in 3u64..256 {
let fk: Bytes = make_numbered_fmt(k);
let _ = cache.get_or_compile(&fk)?;
}
assert_eq!(cache.entries.len() as u64, 1 + FMT_CACHE_MAX_DYNAMIC);
// Refresh `h0` (LRU touch) and pin `h1`; `h2` is now the oldest unpinned dynamic entry.
let h0_hit: FmtHandle = cache.get_or_compile(&f0)?;
assert!(h0_hit == h0);
assert!(cache.pin(h1));
// Invalid format string does not evict `h2`.
let bad: bool = match 'try_7: {
let _ = match cache.get_or_compile(b"%q") { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(bad);
assert!(cache.is_live(h2));
// Inserting 257th dynamic entry evicts `h2` and bumps its generation.
let f999: Bytes = make_numbered_fmt(999);
let h_new: FmtHandle = cache.get_or_compile(&f999)?;
assert_eq!(cache.entries.len() as u64, 1 + FMT_CACHE_MAX_DYNAMIC);
assert!(cache.is_live(hc));
assert!(cache.is_live(h0));
assert!(cache.is_live(h1));
assert!(!cache.is_live(h2));
assert!(h_new.id == h2.id && h_new.gen_ == h2.gen_ + 1);
assert!(cache.is_live(h_new));
// Unpin `h1` and verify stale handle cannot be pinned.
assert!(!cache.pin(h2));
assert!(cache.unpin(h1));
// Pinning all 256 dynamic slots causes a miss to fail cleanly instead of evicting pinned entries.
for i in 1..(1 + FMT_CACHE_MAX_DYNAMIC) {
let h: FmtHandle = FmtHandle { id: i as u32, gen_: cache.entries[i as usize].gen_ };
assert!(cache.pin(h));
}
let full_err: bool = match 'try_9: {
let _ = match cache.get_or_compile(b"overflow=%d") { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(full_err);
// Byte-budget eviction: two 5 MiB entries exceed 8 MiB, so the first is evicted.
let mut bcache: FmtCache = FmtCache::new();
let mut big1: Bytes = Bytes::with_capacity(5_000_000);
let mut big2: Bytes = Bytes::with_capacity(5_000_000);
let _ = write_spare(&mut big1, 5_000_000, |w: &mut SpareWriter| w.fill(b'a', 5_000_000));
let _ = write_spare(&mut big2, 5_000_000, |w: &mut SpareWriter| w.fill(b'b', 5_000_000));
let hb1: FmtHandle = bcache.get_or_compile(&big1)?;
let hb2: FmtHandle = bcache.get_or_compile(&big2)?;
assert!(!bcache.is_live(hb1));
assert!(bcache.is_live(hb2));
assert!(hb2.id == hb1.id && hb2.gen_ != hb1.gen_);
// Pinning `hb2` rejects `big1` instead of growing past 8 MiB or evicting live unpinned entries.
let h_small: FmtHandle = bcache.get_or_compile(b"small=%d")?;
assert!(bcache.pin(hb2));
let budget_err: bool = match 'try_10: {
let _ = match bcache.get_or_compile(&big1) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(budget_err);
assert!(bcache.is_live(hb2));
assert!(bcache.is_live(h_small));
assert_eq!(bcache.entries.len() as u64, 2);
assert!(bcache.unpin(hb2));
// A single format exceeding `FMT_CACHE_MAX_BYTES` fails without disturbing existing entries.
let _ = write_spare(&mut big1, 3_500_000, |w: &mut SpareWriter| w.fill(b'a', 3_500_000));
let over_err: bool = match 'try_11: {
let _ = match bcache.get_or_compile(&big1) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(over_err);
assert!(bcache.is_live(hb2));
assert!(bcache.is_live(h_small));
assert_eq!(bcache.entries.len() as u64, 2);
Ok(())
});
}

#[test]
fn fmt_recspan_zero_pin_and_canonical_int_pass_through_edge_cases() {
rt::testing::check(|| {
let pool: StrPool = StrPool::new();
let consts: Bytes = Bytes::new();
let spans: Vec<ByteSpan> = Vec::new();
let mut out: Bytes = Bytes::new();
let mut scratch: Bytes = Bytes::new();
let rec0 = "42|-0|007|0|1e19|9007199255.3|café".as_bytes();
// 42
// -0
// 007
// 0
// 0
// 42
// 42
// 1e19
// 9007199255.3
// café
let args: [FmtArg; 10] = [FmtArg::RecSpan { lo: 0, hi: 2 }, FmtArg::RecSpan { lo: 3, hi: 5 }, FmtArg::RecSpan { lo: 6, hi: 9 }, FmtArg::RecSpan { lo: 10, hi: 11 }, FmtArg::RecSpan { lo: 10, hi: 11 }, FmtArg::RecSpan { lo: 0, hi: 2 }, FmtArg::RecSpan { lo: 0, hi: 2 }, FmtArg::RecSpan { lo: 12, hi: 16 }, FmtArg::RecSpan { lo: 17, hi: 29 }, FmtArg::RecSpan { lo: 30, hi: 35 }];
let plan: FmtPlan = fmt_compile(b"%d|%d|%05d|%.0d|%d|%+d|% d|%s|%.1f|%5s")?;
fmt_render_with_rec(&mut out, &mut scratch, &plan, &args, &pool, &consts, &spans, rec0, b"%.6g", Encoding::Utf8)?;
assert!(&out == "42|0|00007||0|+42| 42|1e19|9007199255.3| café".as_bytes());
Ok(())
});
}

#[test]
fn w33fmt_utf_prefix_and_count_inspects_only_the_bounded_prefix_in_utf_8_mode() {
rt::testing::check(|| {
let s: &[u8] = b"ab\xc3\xa9cd";
assert!(utf_prefix_and_count(s, true, 0, Encoding::Utf8) == (0, 0));
assert!(utf_prefix_and_count(s, true, 1, Encoding::Utf8) == (1, 1));
assert!(utf_prefix_and_count(s, true, 2, Encoding::Utf8) == (2, 2));
assert!(utf_prefix_and_count(s, true, 3, Encoding::Utf8) == (4, 3));
assert!(utf_prefix_and_count(s, true, 10, Encoding::Utf8) == (6, 5));
assert!(utf_prefix_and_count(s, false, 0, Encoding::Utf8) == (6, 5));
assert!(utf_prefix_and_count(s, true, 3, Encoding::Single) == (3, 3));
Ok(())
});
}

pub(crate) fn exercise_fmt_zero_alloc(cache: &mut FmtCache, live: FmtHandle, stale: FmtHandle, invalid: FmtHandle, zero_generation: FmtHandle) {
let _budget = AllocBudget::new(0);
let dynamic_start = cache.const_count;
assert_eq!(find_lru_unpinned(cache, dynamic_start), 2);
assert!(cache.is_live(live));
assert!(cache.pin(live));
assert_eq!(find_lru_unpinned(cache, dynamic_start), 3);
assert!(!cache.is_live(stale));
assert!(!cache.is_live(invalid));
assert!(!cache.is_live(zero_generation));
assert!(!cache.pin(stale));
assert!(!cache.pin(invalid));
assert!(cache.unpin(live));
assert_eq!(find_lru_unpinned(cache, dynamic_start), 2);
assert!(cache.unpin(live));
assert!(!cache.unpin(stale));
assert!(!cache.unpin(invalid));
assert!(cache.pin(live));
assert!(cache.pin(FmtHandle { id: 1, gen_: 1 }));
assert!(cache.pin(FmtHandle { id: 3, gen_: 1 }));
assert!(cache.pin(FmtHandle { id: 4, gen_: 1 }));
assert_eq!(find_lru_unpinned(cache, dynamic_start), FMT_NONE_SLOT);
assert!(is_canon_int_slice(b"42", false));
assert!(is_canon_int_slice(b"-42", true));
assert!(!is_canon_int_slice(b"-42", false));
assert!(!is_canon_int_slice(b"007", false));
assert!(!is_canon_int_slice(b"-0", true));
assert!(!is_canon_int_slice(b"12a", false));
assert!(is_canon_int_slice(b"0", false));
assert!(!is_canon_int_slice(b"+7", false));
assert!(!is_canon_int_slice(b"", false));
let utf_bytes = *b"\xc3\xa9x";
assert!(utf_prefix_and_count(&utf_bytes, true, 1, Encoding::Utf8) == (2, 1));
assert!(utf_prefix_and_count(&utf_bytes, false, 0, Encoding::Utf8) == (3, 2));
assert!(utf_prefix_and_count(&utf_bytes, true, 1, Encoding::Single) == (1, 1));
assert!(utf_prefix_and_count(&utf_bytes, false, 0, Encoding::Single) == (3, 3));
}

#[test]
fn bawk2_fmt_entry_points_perform_zero_heap_allocations() {
rt::testing::check(|| {
let mut cache = FmtCache::new();
let const_plan = fmt_compile(b"const=%d")?;
cache.entries.push(FmtCacheEntry { active: true, gen_: 1, pins: 0, stamp: 1, plan: const_plan });
cache.const_count = 1;
let one_plan = fmt_compile(b"one=%d")?;
cache.entries.push(FmtCacheEntry { active: true, gen_: 1, pins: 0, stamp: 30, plan: one_plan });
let two_plan = fmt_compile(b"two=%d")?;
cache.entries.push(FmtCacheEntry { active: true, gen_: 1, pins: 0, stamp: 10, plan: two_plan });
let three_plan = fmt_compile(b"three=%d")?;
cache.entries.push(FmtCacheEntry { active: true, gen_: 1, pins: 0, stamp: 20, plan: three_plan });
let four_plan = fmt_compile(b"four=%d")?;
cache.entries.push(FmtCacheEntry { active: true, gen_: 1, pins: 0, stamp: 40, plan: four_plan });
let live = FmtHandle { id: 2, gen_: 1 };
let stale = FmtHandle { id: 2, gen_: 2 };
let invalid = FmtHandle { id: 99, gen_: 1 };
let zero_generation = FmtHandle { id: 2, gen_: 0 };
exercise_fmt_zero_alloc(&mut cache, live, stale, invalid, zero_generation);
Ok(())
});
}
