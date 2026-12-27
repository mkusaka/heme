//! `apps/bawk2/num.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumParse {
pub val: f64,
pub has_prefix: bool,
pub is_strnum: bool,
pub consumed: u64,
}

pub const NUM_FLAG_LEFT: u8 = 1;

pub const NUM_FLAG_PLUS: u8 = 2;

pub const NUM_FLAG_SPACE: u8 = 4;

pub const NUM_FLAG_HASH: u8 = 8;

pub const NUM_FLAG_ZERO: u8 = 16;

pub const NUM_MAX_DIM: u64 = 1_000_000;

pub(crate) const NUM_BIG_BASE: u64 = 1_000_000_000;

pub(crate) const NUM_TWO_POW_52: f64 = 4503599627370496.0;

pub(crate) const NUM_TWO_POW_63: f64 = 9223372036854775808.0;

pub(crate) const NUM_NEG_TWO_POW_63: f64 = -9223372036854775808.0;

pub(crate) const NUM_TWO_POW_64: f64 = 18446744073709551616.0;

/// Exact IEEE-754 binary64 powers of 10 (`10^0 ..= 10^22`).
pub(crate) const NUM_POW10_FAST: [f64; 23] = [1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22];

/// Exact integer powers of 10 (`10^0 ..= 10^16`).
pub(crate) const NUM_POW10_U64: [u64; 17] = [1, 10, 100, 1_000, 10_000, 100_000, 1_000_000, 10_000_000, 100_000_000, 1_000_000_000, 10_000_000_000, 100_000_000_000, 1_000_000_000_000, 10_000_000_000_000, 100_000_000_000_000, 1_000_000_000_000_000, 10_000_000_000_000_000];

/// Bits of the smallest binary64 strictly greater than `10^-m` for `m = 1..=22` (index 0 unused).
pub(crate) const NUM_NEG_POW10_CEIL: [u64; 23] = [0x0000_0000_0000_0000, 0x3fb9_9999_9999_999a, 0x3f84_7ae1_47ae_147b, 0x3f50_624d_d2f1_a9fc, 0x3f1a_36e2_eb1c_432d, 0x3ee4_f8b5_88e3_68f1, 0x3eb0_c6f7_a0b5_ed8e, 0x3e7a_d7f2_9abc_af49, 0x3e45_798e_e230_8c3a, 0x3e11_2e0b_e826_d695, 0x3ddb_7cdf_d9d7_bdbb, 0x3da5_fd7f_e179_6496, 0x3d71_9799_812d_ea12, 0x3d3c_25c2_6849_7682, 0x3d06_849b_86a1_2b9c, 0x3cd2_03af_9ee7_5616, 0x3c9c_d2b2_97d8_89bd, 0x3c67_0ef5_4646_d497, 0x3c32_725d_d1d2_43ac, 0x3bfd_83c9_4fb6_d2ad, 0x3bc7_9ca1_0c92_4224, 0x3b92_e3b4_0a0e_9b50, 0x3b5e_3920_1017_5ee6];

/// Bits of the smallest binary64 strictly greater than `10^(23 + i)` for `i = 0..15` (`10^23..=10^37`).
pub(crate) const NUM_POS_POW10_CEIL: [u64; 15] = [0x44b5_2d02_c7e1_4af7, 0x44ea_7843_79d9_9db5, 0x4520_8b2a_2c28_0291, 0x4554_adf4_b732_0335, 0x4589_d971_e4fe_8402, 0x45c0_27e7_2f1f_1282, 0x45f4_31e0_fae6_d722, 0x4629_3e59_39a0_8cea, 0x465f_8def_8808_b025, 0x4693_b8b5_b505_6e17, 0x46c8_a6e3_2246_c99d, 0x46fe_d09b_ead8_7c04, 0x4733_4261_72c7_4d83, 0x4768_12f9_cf79_20e3, 0x479e_17b8_4357_691c];

pub(crate) const NUM_ZEROS_64: [u8; 64] = [b'0'; 64];

pub(crate) const NUM_SPACES_64: [u8; 64] = [b' '; 64];

// --- POSIX AWK numeric parsing ---
#[inline]
pub(crate) fn num_is_space(b: u8) -> bool {
b == b' ' || (b >= b'\t' && b <= b'\r')
}

#[inline]
pub(crate) fn num_can_start(b: u8) -> bool {
b <= b'9' && (b >= b'0' || b == b' ' || b == b'-' || b == b'+' || b == b'.' || (b >= b'\t' && b <= b'\r'))
}

#[inline]
pub(crate) fn num_match_ci3(bytes: &[u8], at: u64, c0: u8, c1: u8, c2: u8) -> bool {
at <= bytes.len() as u64 && (bytes.len() as u64).wrapping_sub(at) >= 3 && (bytes[at as usize] | 32) == c0 && (bytes[at.wrapping_add(1) as usize] | 32) == c1 && (bytes[at.wrapping_add(2) as usize] | 32) == c2
}

#[inline]
pub(crate) fn num_empty_parse() -> NumParse {
NumParse { val: 0.0, has_prefix: false, is_strnum: false, consumed: 0 }
}

#[inline]
pub(crate) fn num_signed_zero(neg: bool) -> f64 {
if neg {
0.0f64.copysign(-1.0)
} else {
0.0
}
}

/// Parses an AWK numeric prefix and classifies `strnum` (full trimmed valid number).
/// Rejects bare `inf`/`nan`, `±infinity`, and C99 hex `0x...` literals; accepts signed `±inf`/`±nan`
/// delimited by end-of-slice or POSIX whitespace. Overflow yields `val: ±inf, is_strnum: false`;
/// underflow to zero yields `val: ±0.0, is_strnum: false`.
#[inline]
pub fn parse_awk_num_bytes(src: &[u8]) -> NumParse {
let n: u64 = src.len() as u64;
if n == 0 {
return num_empty_parse();
}
let b0: u8 = src[0];
if !num_can_start(b0) || (n == 1 && b0 < b'0') {
return num_empty_parse();
}
if ((b0 >= b'0' && b0 <= b'9') || b0 == b'-' || b0 == b'.') && n <= 16 {
let neg: bool = b0 == b'-';
let mut i: u64 = if neg {
1
} else {
0
};
let mut acc: u64 = 0;
let mut digits: u64 = 0;
let mut frac: u64 = 0;
let mut dot: bool = false;
let mut ok: bool = true;
while i < n {
let c: u8 = src[i as usize];
if c >= b'0' && c <= b'9' {
acc = acc.wrapping_mul(10).wrapping_add(c.wrapping_sub(b'0') as u64);
digits = digits.wrapping_add(1);
if dot {
frac = frac.wrapping_add(1);
}
} else if c == b'.' && !dot {
dot = true;
} else {
ok = false;
break;
}
i = i.wrapping_add(1);
}
if ok && digits >= 1 && digits <= 15 {
let v: f64 = if frac > 0 {
acc as f64 / NUM_POW10_FAST[frac as usize]
} else {
acc as f64
};
return NumParse { val: if neg {
v.copysign(-1.0)
} else {
v
}, has_prefix: true, is_strnum: true, consumed: n };
}
}
num_parse_slow(src)
}

#[cold]
pub(crate) fn num_parse_slow(bytes: &[u8]) -> NumParse {
let n: u64 = bytes.len() as u64;
let mut i: u64 = 0;
while i < n && num_is_space(bytes[i as usize]) {
i = i.wrapping_add(1);
}
if i >= n {
return num_empty_parse();
}
let tok_start: u64 = i;
let mut neg: bool = false;
let mut has_sign: bool = false;
if bytes[i as usize] == b'-' {
neg = true;
has_sign = true;
i = i.wrapping_add(1);
} else if bytes[i as usize] == b'+' {
has_sign = true;
i = i.wrapping_add(1);
}
if i >= n {
return num_empty_parse();
}
// Reject C99 hex literals (`0x10`, `±0x1p4`): treat as prefix `+0.0`, never `strnum`.
if bytes[i as usize] == b'0' && i.wrapping_add(2) < n && (bytes[i.wrapping_add(1) as usize] | 32) == b'x' {
let h: u8 = bytes[i.wrapping_add(2) as usize];
if (h >= b'0' && h <= b'9') || ((h | 32) >= b'a' && (h | 32) <= b'f') {
return NumParse { val: 0.0, has_prefix: true, is_strnum: false, consumed: i.wrapping_add(1) };
}
}
// Signed `+inf`/`-inf`/`+nan`/`-nan` delimited by end-of-slice or POSIX whitespace.
let c0: u8 = bytes[i as usize];
if (c0 < b'0' || c0 > b'9') && c0 != b'.' {
if has_sign {
let end3: u64 = i.wrapping_add(3);
if num_match_ci3(bytes, i, b'i', b'n', b'f') && (end3 == n || num_is_space(bytes[end3 as usize])) {
let mut t: u64 = end3;
while t < n && num_is_space(bytes[t as usize]) {
t = t.wrapping_add(1);
}
let v: f64 = if neg {
f64::NEG_INFINITY
} else {
f64::INFINITY
};
return NumParse { val: v, has_prefix: true, is_strnum: t == n, consumed: end3 };
}
if num_match_ci3(bytes, i, b'n', b'a', b'n') && (end3 == n || num_is_space(bytes[end3 as usize])) {
let mut t: u64 = end3;
while t < n && num_is_space(bytes[t as usize]) {
t = t.wrapping_add(1);
}
let v: f64 = if neg {
f64::NAN.copysign(-1.0)
} else {
f64::NAN
};
return NumParse { val: v, has_prefix: true, is_strnum: t == n, consumed: end3 };
}
}
return num_empty_parse();
}
let mut mant: u64 = 0;
let mut sig_digits: u64 = 0;
let mut total_digits: u64 = 0;
let mut frac_exp: i64 = 0;
let mut seen_dot: bool = false;
let mut overflow_mant: bool = false;
while i < n {
let b: u8 = bytes[i as usize];
if b >= b'0' && b <= b'9' {
total_digits = total_digits.wrapping_add(1);
let d: u64 = b.wrapping_sub(b'0') as u64;
if mant > 0 || d > 0 {
if sig_digits < 15 {
mant = mant.wrapping_mul(10).wrapping_add(d);
sig_digits = sig_digits.wrapping_add(1);
if seen_dot {
frac_exp = frac_exp.wrapping_sub(1);
}
} else {
overflow_mant = true;
if !seen_dot {
frac_exp = frac_exp.wrapping_add(1);
}
}
} else if seen_dot {
frac_exp = frac_exp.wrapping_sub(1);
}
i = i.wrapping_add(1);
} else if b == b'.' && !seen_dot {
seen_dot = true;
i = i.wrapping_add(1);
} else {
break;
}
}
if total_digits == 0 {
return num_empty_parse();
}
let mut has_exp: bool = false;
let mut tok_end: u64 = i;
if i < n && (bytes[i as usize] == b'e' || bytes[i as usize] == b'E') {
let mut j: u64 = i.wrapping_add(1);
if j < n && (bytes[j as usize] == b'+' || bytes[j as usize] == b'-') {
j = j.wrapping_add(1);
}
if j < n && bytes[j as usize] >= b'0' && bytes[j as usize] <= b'9' {
has_exp = true;
while j < n && bytes[j as usize] >= b'0' && bytes[j as usize] <= b'9' {
j = j.wrapping_add(1);
}
tok_end = j;
}
}
let mut tail: u64 = tok_end;
while tail < n && num_is_space(bytes[tail as usize]) {
tail = tail.wrapping_add(1);
}
let clean_end: bool = tail == n;
if mant == 0 {
return NumParse { val: num_signed_zero(neg), has_prefix: true, is_strnum: clean_end, consumed: tok_end };
}
// Exact Clinger fast path: `<= 15` sig digits (`< 2^53`), no exponent, `|frac_exp| <= 22`.
if !overflow_mant && !has_exp && frac_exp >= -22 && frac_exp <= 22 {
let mut v: f64 = mant as f64;
if frac_exp > 0 {
v = v * NUM_POW10_FAST[frac_exp as u64 as usize];
} else if frac_exp < 0 {
v = v / NUM_POW10_FAST[0i64.wrapping_sub(frac_exp) as u64 as usize];
}
if neg {
v = v.copysign(-1.0);
}
return NumParse { val: v, has_prefix: true, is_strnum: clean_end, consumed: tok_end };
}
let mut parsed: f64 = match rt::num::parse_f64_bytes(&bytes[tok_start as usize..tok_end as usize]) { Ok(v) => v, Err(Malformed { .. }) => return num_empty_parse(), };
if neg {
parsed = parsed.copysign(-1.0);
}
if parsed.is_infinite() || parsed == 0.0 {
return NumParse { val: parsed, has_prefix: true, is_strnum: false, consumed: tok_end };
}
NumParse { val: parsed, has_prefix: true, is_strnum: clean_end, consumed: tok_end }
}

/// Fast zero-alloc numeric parser for raw ASCII fields (`1..=15` digits, optional `-` and `.`).
#[inline(always)]
pub fn parse_field_f64_fast(src: &[u8]) -> f64 {
let n: u64 = src.len() as u64;
if n == 0 {
return 0.0;
}
let b0: u8 = src[0];
let mut i: u64 = 0;
let mut neg: bool = false;
if b0 == b'-' {
neg = true;
i = 1;
if n == 1 {
return 0.0;
}
} else if (b0 < b'0' || b0 > b'9') && b0 != b'.' {
return parse_awk_num_bytes(src).val;
}
if n.wrapping_sub(i) > 16 {
return parse_awk_num_bytes(src).val;
}
let mut acc: u64 = 0;
let mut frac_digits: u64 = 0;
let mut seen_dot: bool = false;
let mut digits: u64 = 0;
if n.wrapping_sub(i) >= 8 {
let d: u64 = load_u64_le(src, i) ^ 0x3030_3030_3030_3030;
if ((d | d.wrapping_add(0x0606_0606_0606_0606)) & 0xf0f0_f0f0_f0f0_f0f0) == 0 {
let a1: u64 = (d.wrapping_mul(2561) >> 8u64) & 0x00ff_00ff_00ff_00ff;
let a2: u64 = a1.wrapping_mul(6553601) >> 16u64;
acc = (a2 & 0xffff).wrapping_mul(10000).wrapping_add((a2 >> 32u64));
digits = 8;
i = i.wrapping_add(8);
}
}
while i < n {
let c: u8 = src[i as usize];
let d: u8 = c.wrapping_sub(b'0');
if d <= 9 {
acc = acc.wrapping_mul(10).wrapping_add(d as u64);
digits = digits.wrapping_add(1);
if seen_dot {
frac_digits = frac_digits.wrapping_add(1);
}
i = i.wrapping_add(1);
} else if c == b'.' && !seen_dot {
seen_dot = true;
i = i.wrapping_add(1);
} else {
return parse_awk_num_bytes(src).val;
}
}
if digits == 0 {
return 0.0;
}
if digits > 15 {
return parse_awk_num_bytes(src).val;
}
let mut v: f64 = acc as f64;
if frac_digits > 0 {
v = v / NUM_POW10_FAST[frac_digits as usize];
}
if neg {
v.copysign(-1.0)
} else {
v
}
}

/// Parses a numeric prefix (`+v` coercion); returns `0.0` when no numeric prefix exists.
#[inline]
pub fn parse_prefix_f64(src: &[u8]) -> f64 {
parse_field_f64_fast(src)
}

// --- Exact IEEE-754 `fmod` ---
/// POSIX AWK floating-point remainder (truncated quotient, exact IEEE-754 `fmod` semantics).
/// Preserves dividend sign (including `-0.0`). Fails with `RuntimeError` on zero divisor.
pub fn awk_mod(lhs: f64, rhs: f64) -> Result<f64, RuntimeError> {
if rhs == 0.0 {
return Err(RuntimeError { msg: Str::lit("division by zero attempted in %"), safe: false });
}
Ok(num_mod_nonzero(lhs, rhs))
}

pub fn num_mod_nonzero(a: f64, b: f64) -> f64 {
if b.is_nan() || !a.is_finite() {
return (a * b) / (a * b);
}
let a_bits: u64 = a.to_bits();
let b_bits: u64 = b.to_bits();
let sign: u64 = a_bits & (1u64 << 63);
let a_abs: u64 = a_bits << 1u64;
let b_abs: u64 = b_bits << 1u64;
if a_abs <= b_abs {
return if a_abs == b_abs {
f64::from_bits(sign)
} else {
a
};
}
// Exact integer fast path: 0 < |b| < |a| <= 2^53 (0x4340_0000_0000_0000 << 1).
if a_abs <= 0x8680_0000_0000_0000 && a.trunc() == a && b.trunc() == b {
let r: i64 = a as i64 % b as i64;
return if r == 0 {
f64::from_bits(sign)
} else {
r as f64
};
}
let mask: u64 = 0x000f_ffff_ffff_ffff;
let hidden: u64 = 0x0010_0000_0000_0000;
let mut ux: u64 = a_bits & mask;
let mut uy: u64 = b_bits & mask;
let mut ex: i64 = ((a_bits >> 52u64) & 0x7ff) as i64;
let mut ey: i64 = ((b_bits >> 52u64) & 0x7ff) as i64;
if ex == 0 {
let s: u64 = (ux.leading_zeros() as u64).wrapping_sub(11);
ux = ux.wrapping_shl(s as u32);
ex = 1i64.wrapping_sub(s as i64);
} else {
ux |= hidden;
}
if ey == 0 {
let s: u64 = (uy.leading_zeros() as u64).wrapping_sub(11);
uy = uy.wrapping_shl(s as u32);
ey = 1i64.wrapping_sub(s as i64);
} else {
uy |= hidden;
}
while ex > ey {
if ux >= uy {
ux = ux.wrapping_sub(uy);
if ux == 0 {
return f64::from_bits(sign);
}
}
ux <<= 1u64;
ex = ex.wrapping_sub(1);
}
if ux >= uy {
ux = ux.wrapping_sub(uy);
if ux == 0 {
return f64::from_bits(sign);
}
}
while (ux >> 52u64) == 0 {
ux <<= 1u64;
ex = ex.wrapping_sub(1);
}
if ex > 0 {
ux = ux.wrapping_sub(hidden) | ((ex as u64) << 52u64);
} else {
ux = ux.wrapping_shr(1i64.wrapping_sub(ex) as u64 as u32);
}
f64::from_bits(ux | sign)
}

/// POSIX AWK exponentiation with exact binary exponentiation for small integer exponents
/// (avoiding 1-ulp `exp(y * ln(x))` drift such as `25^2 != 625`) while preserving IEEE-754 edge cases.
pub fn awk_pow(x: f64, y: f64) -> f64 {
if y == 0.0 {
return 1.0;
}
if y == 2.0 {
return x * x;
}
if y == 1.0 {
return x;
}
if y.is_finite() && y.trunc() == y && y >= -64.0 && y <= 64.0 {
let neg: bool = y < 0.0;
let mut e: u64 = (if neg {
0.0 - y
} else {
y
}) as u64;
let mut acc: f64 = 1.0;
let mut base: f64 = x;
while e > 0 {
if (e & 1) != 0 {
acc = acc * base;
}
e = e >> 1u64;
if e > 0 {
base = base * base;
}
}
if neg && !acc.is_finite() {
return rt::math::pow(x, y);
}
return if neg {
1.0 / acc
} else {
acc
};
}
rt::math::pow(x, y)
}

// --- Integer, buffer, and padding helpers ---
/// Appends decimal `i64` to `out` (handles `i64.MIN` cleanly).
#[inline]
pub fn fmt_i64_into(out: &mut Bytes, x: i64) {
rt::bytes::bytes_::push_i64(out, x);
}

/// Appends decimal `u64` to `out`.
#[inline]
pub fn fmt_u64_into(out: &mut Bytes, x: u64) {
rt::bytes::bytes_::push_u64(out, x);
}

#[inline]
pub(crate) fn num_clamp_dim(n: u64) -> u64 {
if n > NUM_MAX_DIM {
NUM_MAX_DIM
} else {
n
}
}

#[inline]
pub(crate) fn num_sign_byte(neg: bool, plus: bool, space: bool) -> u8 {
if neg {
b'-'
} else if plus {
b'+'
} else if space {
b' '
} else {
0
}
}

pub(crate) fn num_push_repeated(out: &mut Bytes, ch: u8, count: u64) {
let mut rem: u64 = count;
if ch == b'0' {
while rem >= 64 {
rt::push_bytes(out, &NUM_ZEROS_64);
rem -= 64;
}
if rem > 0 {
rt::push_bytes(out, &NUM_ZEROS_64[..rem as usize]);
}
return;
}
while rem >= 64 {
rt::push_bytes(out, &NUM_SPACES_64);
rem -= 64;
}
if rem > 0 {
rt::push_bytes(out, &NUM_SPACES_64[..rem as usize]);
}
}

/// Copies `count` digits starting at `src[start]`, padding with trailing `'0'` past `src.len`.
pub(crate) fn num_push_digits_pad(out: &mut Bytes, src: &[u8], start: u64, count: u64) {
if count == 0 {
return;
}
let avail: u64 = if src.len() as u64 > start {
src.len() as u64 - start
} else {
0
};
let take: u64 = if count < avail {
count
} else {
avail
};
if take > 0 {
rt::push_bytes(out, &src[start as usize..(start + take) as usize]);
}
if count > take {
num_push_repeated(out, b'0', count - take);
}
}

pub(crate) fn num_push_exp_suffix(out: &mut Bytes, e_char: u8, exp10: i64) {
rt::push_byte(out, e_char);
let ae: u64 = if exp10 < 0 {
rt::push_byte(out, b'-');
(0 - exp10) as u64
} else {
rt::push_byte(out, b'+');
exp10 as u64
};
if ae < 10 {
rt::push_byte(out, b'0');
}
rt::bytes::bytes_::push_u64(out, ae);
}

pub(crate) fn num_emit_padded(out: &mut Bytes, prefix: &[u8], body: &[u8], left: bool, zero_pad: bool, width: u64) {
let total: u64 = prefix.len() as u64 + body.len() as u64;
let pad: u64 = if width > total {
width - total
} else {
0
};
if !left && pad > 0 {
if zero_pad {
rt::push_bytes(out, prefix);
num_push_repeated(out, b'0', pad);
rt::push_bytes(out, body);
return;
}
num_push_repeated(out, b' ', pad);
}
rt::push_bytes(out, prefix);
rt::push_bytes(out, body);
if left && pad > 0 {
num_push_repeated(out, b' ', pad);
}
}

pub(crate) fn num_emit_sign_padded(out: &mut Bytes, sign: u8, body: &[u8], left: bool, zero_pad: bool, width: u64) {
let pfx: [u8; 1] = [sign];
let plen: u64 = if sign != 0 {
1
} else {
0
};
num_emit_padded(out, &pfx[..plen as usize], body, left, zero_pad, width);
}

#[inline]
pub fn num_f64_to_i64_wrap(x: f64) -> i64 {
if !x.is_finite() {
return 0;
}
let t: f64 = x.trunc();
if t >= NUM_TWO_POW_63 {
return if t < NUM_TWO_POW_64 {
t as u64 as i64
} else {
i64::MAX
};
}
if t < NUM_NEG_TWO_POW_63 {
return i64::MIN;
}
t as i64
}

#[inline]
pub fn num_f64_to_u64_wrap(x: f64) -> u64 {
if !x.is_finite() {
return 0;
}
let t: f64 = x.trunc();
if t >= 0.0 {
return if t < NUM_TWO_POW_64 {
t as u64
} else {
u64::MAX
};
}
if t >= NUM_NEG_TWO_POW_63 {
t as i64 as u64
} else {
0
}
}

pub(crate) fn num_push_uint_radix(out: &mut Bytes, val: u64, radix: u64, upper: bool) {
if val == 0 {
rt::push_byte(out, b'0');
return;
}
let mut tmp: [u8; 64] = [0u8; 64];
let mut pos: u64 = 64;
let mut v: u64 = val;
let hex_base: u8 = if upper {
b'A'
} else {
b'a'
};
while v > 0 {
pos = pos.wrapping_sub(1);
let d: u8 = (v % radix) as u8;
tmp[pos as usize] = if d < 10 {
b'0'.wrapping_add(d)
} else {
hex_base.wrapping_add(d.wrapping_sub(10))
};
v = v / radix;
}
rt::push_bytes(out, &tmp[pos as usize..64]);
}

pub(crate) const NUM_DIGIT_PAIRS: &str = "00010203040506070809101112131415161718192021222324252627282930313233343536373839404142434445464748495051525354555657585960616263646566676869707172737475767778798081828384858687888990919293949596979899";

#[inline(always)]
pub(crate) fn num_u64_right(val: u64) -> ([u8; 20], u64) {
let mut buf: [u8; 20] = [b'0'; 20];
if val < 10 {
buf[19] = b'0'.wrapping_add(val as u8);
return (buf, 19);
}
let pairs: &[u8] = NUM_DIGIT_PAIRS.as_bytes();
let mut pos: u64 = 20;
let mut v: u64 = val;
while v >= 100 {
let q: u64 = v / 100;
let rem: u64 = v.wrapping_sub(q.wrapping_mul(100)) << 1u64;
pos = pos.wrapping_sub(2);
buf[pos as usize] = pairs[rem as usize];
buf[pos.wrapping_add(1) as usize] = pairs[rem.wrapping_add(1) as usize];
v = q;
}
if v >= 10 {
let rem: u64 = v << 1u64;
pos = pos.wrapping_sub(2);
buf[pos as usize] = pairs[rem as usize];
buf[pos.wrapping_add(1) as usize] = pairs[rem.wrapping_add(1) as usize];
} else {
pos = pos.wrapping_sub(1);
buf[pos as usize] = b'0'.wrapping_add(v as u8);
}
(buf, pos)
}

// --- Single-rounding zero-alloc decimal fast path ---
/// Exact `floor(e2 * log10(2))` for all `-1022 <= e2 <= 1023`.
#[inline(always)]
pub(crate) fn num_floor_log10_pow2(e2: i64) -> i64 {
e2.wrapping_mul(315653) >> 20i64
}

/// Exact `floor(log10(abs_val))` for positive normal `abs_val` with `exp10 + 1` in `-22..=37`.
#[inline(always)]
pub(crate) fn num_exact_floor_log10(abs_val: f64) -> (bool, i64) {
let bits: u64 = abs_val.to_bits();
let raw_exp: u64 = bits >> 52u64;
if raw_exp == 0 || raw_exp == 2047 {
return (false, 0);
}
let mut est: i64 = num_floor_log10_pow2((raw_exp as i64).wrapping_sub(1023));
let np1: i64 = est.wrapping_add(1);
if np1 >= 0 && np1 <= 22 {
if abs_val >= NUM_POW10_FAST[np1 as u64 as usize] {
est = est.wrapping_add(1);
}
return (true, est);
}
if np1 >= -22 && np1 < 0 {
if bits >= NUM_NEG_POW10_CEIL[0i64.wrapping_sub(np1) as u64 as usize] {
est = est.wrapping_add(1);
}
return (true, est);
}
if np1 >= 23 && np1 <= 37 {
if bits >= NUM_POS_POW10_CEIL[np1.wrapping_sub(23) as u64 as usize] {
est = est.wrapping_add(1);
}
return (true, est);
}
(false, 0)
}

/// Computes `round_half_even(abs_val * 10^k)` in one IEEE-754 op when provably exact
/// (`|k| <= 22`, `scaled < 2^52`, and `|frac(scaled) - 0.5| > ulp(scaled)`).
#[inline(always)]
pub(crate) fn num_try_round_scaled(abs_val: f64, k: i64) -> (bool, u64) {
if k == 0 {
if !(abs_val < NUM_TWO_POW_52) {
return (false, 0);
}
let fl: f64 = abs_val.floor();
let frac: f64 = abs_val - fl;
let n: u64 = fl as u64;
if frac > 0.5 {
return (true, n.wrapping_add(1));
}
if frac < 0.5 {
return (true, n);
}
return (true, n.wrapping_add((n & 1)));
}
if k < -22 || k > 22 {
return (false, 0);
}
let scaled: f64 = if k > 0 {
abs_val * NUM_POW10_FAST[k as u64 as usize]
} else {
abs_val / NUM_POW10_FAST[0i64.wrapping_sub(k) as u64 as usize]
};
if scaled < 0.25 {
return (true, 0);
}
if !(scaled < NUM_TWO_POW_52) {
return (false, 0);
}
let raw_exp: u64 = scaled.to_bits() >> 52u64;
if raw_exp < 53 {
return (false, 0);
}
let ulp: f64 = f64::from_bits(raw_exp.wrapping_sub(52) << 52u64);
let fl: f64 = scaled.floor();
let frac: f64 = scaled - fl;
let dist: f64 = if frac >= 0.5 {
frac - 0.5
} else {
0.5 - frac
};
if !(dist > ulp) {
return (false, 0);
}
let n: u64 = fl as u64;
(true, if frac > 0.5 {
n.wrapping_add(1)
} else {
n
})
}

pub(crate) fn num_emit_exp_or_gen(out: &mut Bytes, rd: &[u8], rexp: i64, is_exp: bool, prec: u64, alt_hash: bool, e_ch: u8) {
if is_exp {
rt::push_byte(out, rd[0]);
if prec > 0 || alt_hash {
rt::push_byte(out, b'.');
num_push_digits_pad(out, rd, 1, prec);
}
num_push_exp_suffix(out, e_ch, rexp);
return;
}
let g_prec: u64 = if prec == 0 {
1
} else {
prec
};
let mut last_nz: u64 = rd.len() as u64;
while last_nz > 1 && rd[last_nz.wrapping_sub(1) as usize] == b'0' {
last_nz = last_nz.wrapping_sub(1);
}
let target: u64 = if alt_hash {
g_prec
} else {
last_nz
};
if rexp < -4 || rexp >= g_prec as i64 {
rt::push_byte(out, rd[0]);
if target > 1 || alt_hash {
rt::push_byte(out, b'.');
if target > 1 {
num_push_digits_pad(out, rd, 1, target.wrapping_sub(1));
}
}
num_push_exp_suffix(out, e_ch, rexp);
} else if rexp >= 0 {
let int_len: u64 = rexp.wrapping_add(1) as u64;
if int_len <= 20 && target <= 20 {
let mut tmp: [u8; 24] = [0u8; 24];
let mut p: u64 = 0;
num_write_digits_pad(&mut tmp, &mut p, rd, 0, int_len);
if target > int_len || alt_hash {
tmp[p as usize] = b'.';
p = p.wrapping_add(1);
num_write_digits_pad(&mut tmp, &mut p, rd, int_len, target);
}
rt::push_bytes(out, &tmp[..p as usize]);
} else {
num_push_digits_pad(out, rd, 0, int_len);
if target > int_len || alt_hash {
rt::push_byte(out, b'.');
if target > int_len {
num_push_digits_pad(out, rd, int_len, target.wrapping_sub(int_len));
}
}
}
} else {
let lz: u64 = 0i64.wrapping_sub(rexp).wrapping_sub(1) as u64;
if lz <= 4 && target <= 20 {
let mut tmp: [u8; 28] = [0u8; 28];
tmp[0] = b'0';
tmp[1] = b'.';
let mut p: u64 = 2;
let mut z: u64 = 0;
while z < lz {
tmp[p as usize] = b'0';
p = p.wrapping_add(1);
z = z.wrapping_add(1);
}
num_write_digits_pad(&mut tmp, &mut p, rd, 0, target);
rt::push_bytes(out, &tmp[..p as usize]);
} else {
rt::push_byte(out, b'0');
rt::push_byte(out, b'.');
num_push_repeated(out, b'0', lz);
num_push_digits_pad(out, rd, 0, target);
}
}
}

#[inline(always)]
pub(crate) fn num_write_digits_pad(tmp: &mut [u8], p: &mut u64, rd: &[u8], from: u64, to: u64) {
let mut i: u64 = from;
let avail: u64 = if to < rd.len() as u64 {
to
} else {
rd.len() as u64
};
while i < avail {
tmp[*p as usize] = rd[i as usize];
*p = (*p).wrapping_add(1);
i = i.wrapping_add(1);
}
while i < to {
tmp[*p as usize] = b'0';
*p = (*p).wrapping_add(1);
i = i.wrapping_add(1);
}
}

pub(crate) fn num_try_format_fast(out: &mut Bytes, abs_val: f64, mode: u8, prec: u64, alt_hash: bool, e_ch: u8) -> bool {
if mode == b'f' {
if prec > 22 {
return false;
}
let (ok, rounded) = num_try_round_scaled(abs_val, prec as i64);
if !ok {
return false;
}
if rounded == 0 {
rt::push_byte(out, b'0');
if prec > 0 || alt_hash {
rt::push_byte(out, b'.');
num_push_repeated(out, b'0', prec);
}
return true;
}
let (buf, start) = num_u64_right(rounded);
let dlen: u64 = 20u64.wrapping_sub(start);
if dlen > prec {
let int_len: u64 = dlen.wrapping_sub(prec);
if prec > 0 || alt_hash {
let mut tmp: [u8; 24] = [0u8; 24];
let mut i: u64 = 0;
while i < int_len {
tmp[i as usize] = buf[start.wrapping_add(i) as usize];
i = i.wrapping_add(1);
}
tmp[int_len as usize] = b'.';
let mut j: u64 = 0;
while j < prec {
tmp[int_len.wrapping_add(1).wrapping_add(j) as usize] = buf[start.wrapping_add(int_len).wrapping_add(j) as usize];
j = j.wrapping_add(1);
}
rt::push_bytes(out, &tmp[..int_len.wrapping_add(1).wrapping_add(prec) as usize]);
} else {
rt::push_bytes(out, &buf[start as usize..20]);
}
} else {
let lz: u64 = prec.wrapping_sub(dlen);
let mut tmp: [u8; 28] = [0u8; 28];
tmp[0] = b'0';
tmp[1] = b'.';
let mut p: u64 = 2;
let mut z: u64 = 0;
while z < lz {
tmp[p as usize] = b'0';
p = p.wrapping_add(1);
z = z.wrapping_add(1);
}
let mut j: u64 = 0;
while j < dlen {
tmp[p as usize] = buf[start.wrapping_add(j) as usize];
p = p.wrapping_add(1);
j = j.wrapping_add(1);
}
rt::push_bytes(out, &tmp[..p as usize]);
}
return true;
}
let is_exp: bool = mode == b'e';
let sig: u64 = if is_exp {
prec.wrapping_add(1)
} else if prec == 0 {
1
} else {
prec
};
if sig > 15 {
return false;
}
let (ok_e, exp10) = num_exact_floor_log10(abs_val);
if !ok_e {
return false;
}
let (ok_r, rounded) = num_try_round_scaled(abs_val, (sig as i64).wrapping_sub(1).wrapping_sub(exp10));
if !ok_r {
return false;
}
let mut rexp: i64 = exp10;
let mut val: u64 = rounded;
if val >= NUM_POW10_U64[sig as usize] {
val = NUM_POW10_U64[sig.wrapping_sub(1) as usize];
rexp = rexp.wrapping_add(1);
} else if val < NUM_POW10_U64[sig.wrapping_sub(1) as usize] {
return false;
}
let (buf, start) = num_u64_right(val);
num_emit_exp_or_gen(out, &buf[start as usize..20], rexp, is_exp, prec, alt_hash, e_ch);
true
}

// --- Exact base-10^9 bignum fallback ---
pub(crate) fn num_b10_mul_add(limbs: &mut Vec<u32>, mul: u64, add: u64) {
let mut carry: u64 = add;
for limb in limbs.iter_mut() {
let cur: u64 = (*limb as u64).wrapping_mul(mul).wrapping_add(carry);
*limb = (cur % NUM_BIG_BASE) as u32;
carry = cur / NUM_BIG_BASE;
}
while carry > 0 {
limbs.push((carry % NUM_BIG_BASE) as u32);
carry = carry / NUM_BIG_BASE;
}
}

pub(crate) fn num_b10_shl(limbs: &mut Vec<u32>, bits: u64) {
let mut rem: u64 = bits;
while rem >= 29 {
num_b10_mul_add(limbs, 1u64 << 29u64, 0);
rem = rem.wrapping_sub(29);
}
if rem > 0 {
num_b10_mul_add(limbs, 1u64.wrapping_shl(rem as u32), 0);
}
}

pub(crate) fn num_b10_mul_pow5(limbs: &mut Vec<u32>, p: u64) {
let mut rem: u64 = p;
while rem >= 12 {
num_b10_mul_add(limbs, 244_140_625, 0);
rem = rem.wrapping_sub(12);
}
while rem >= 4 {
num_b10_mul_add(limbs, 625, 0);
rem = rem.wrapping_sub(4);
}
while rem > 0 {
num_b10_mul_add(limbs, 5, 0);
rem = rem.wrapping_sub(1);
}
}

#[cold]
pub(crate) fn num_exact_decimal(abs_val: f64) -> (Vec<u8>, i64) {
let bits: u64 = abs_val.to_bits() & 0x7fff_ffff_ffff_ffff;
let ieee_exp: u64 = bits >> 52u64;
let ieee_mant: u64 = bits & 0x000f_ffff_ffff_ffff;
let (m, e2): (u64, i64) = if ieee_exp == 0 {
(ieee_mant, -1074)
} else {
(ieee_mant | 0x0010_0000_0000_0000, (ieee_exp as i64).wrapping_sub(1075))
};
let mut limbs: Vec<u32> = Vec::with_capacity(128);
limbs.push((m % NUM_BIG_BASE) as u32);
let hi: u64 = m / NUM_BIG_BASE;
if hi > 0 {
limbs.push((hi % NUM_BIG_BASE) as u32);
let top: u64 = hi / NUM_BIG_BASE;
if top > 0 {
limbs.push(top as u32);
}
}
let mut scale10: i64 = 0;
if e2 >= 0 {
num_b10_shl(&mut limbs, e2 as u64);
} else {
num_b10_mul_pow5(&mut limbs, 0i64.wrapping_sub(e2) as u64);
scale10 = e2;
}
while limbs.len() > 1 && limbs[(limbs.len() as u64).wrapping_sub(1) as usize] == 0 {
let _ = limbs.pop().ok_or(NotFound {}).unwrap_or(0);
}
let mut digits: Vec<u8> = Vec::with_capacity((limbs.len() as u64).wrapping_mul(9) as usize);
let top_idx: u64 = (limbs.len() as u64).wrapping_sub(1);
let mut tmp: [u8; 9] = [0u8; 9];
let mut v: u32 = limbs[top_idx as usize];
if v == 0 {
digits.push(b'0');
} else {
let mut tlen: u64 = 0;
while v > 0 {
tmp[tlen as usize] = b'0'.wrapping_add((v % 10) as u8);
v = v / 10;
tlen = tlen.wrapping_add(1);
}
while tlen > 0 {
tlen = tlen.wrapping_sub(1);
digits.push(tmp[tlen as usize]);
}
}
let mut li: u64 = top_idx;
while li > 0 {
li = li.wrapping_sub(1);
let mut lv: u32 = limbs[li as usize];
for k in 0u64..9 {
tmp[8u64.wrapping_sub(k) as usize] = b'0'.wrapping_add((lv % 10) as u8);
lv = lv / 10;
}
for k in 0u64..9 {
digits.push(tmp[k as usize]);
}
}
{ let item_36__ = (digits.len() as u64 as i64).wrapping_sub(1).wrapping_add(scale10); (digits, item_36__) }
}

/// Round-half-to-even to `keep` significant digits; omits redundant trailing zeros.
pub(crate) fn num_round_sig(digits: &[u8], exp10: i64, keep: i64) -> (Vec<u8>, i64) {
if keep < 0 {
return (Vec::new(), exp10);
}
let k: u64 = keep as u64;
if k >= digits.len() as u64 {
let mut out: Vec<u8> = Vec::with_capacity(digits.len());
for i in 0u64..digits.len() as u64 {
out.push(digits[i as usize]);
}
return (out, exp10);
}
let next_d: u8 = digits[k as usize];
let mut has_tail: bool = false;
for j in k.wrapping_add(1)..digits.len() as u64 {
if digits[j as usize] > b'0' {
has_tail = true;
break;
}
}
let round_up: bool = if next_d > b'5' {
true
} else if next_d < b'5' {
false
} else if has_tail {
true
} else if k == 0 {
false
} else {
(digits[k.wrapping_sub(1) as usize].wrapping_sub(b'0') & 1) == 1
};
if k == 0 {
return if round_up {
(vec![b'1'], exp10.wrapping_add(1))
} else {
(Vec::new(), exp10)
};
}
let mut out: Vec<u8> = Vec::with_capacity(k as usize);
for i in 0u64..k {
out.push(digits[i as usize]);
}
if round_up {
let mut idx: u64 = k;
let mut carry: bool = true;
while idx > 0 && carry {
idx = idx.wrapping_sub(1);
if out[idx as usize] < b'9' {
out[idx as usize] = out[idx as usize].wrapping_add(1);
carry = false;
} else {
out[idx as usize] = b'0';
}
}
if carry {
return (vec![b'1'], exp10.wrapping_add(1));
}
}
(out, exp10)
}

// --- Float bodies (`%a`/`%A`, `%f`/`%e`/`%g`) ---
#[cold]
pub(crate) fn num_format_hex_float(out: &mut Bytes, abs_val: f64, upper: bool, has_prec: bool, prec: u64, alt_hash: bool) {
rt::push_byte(out, b'0');
rt::push_byte(out, if upper {
b'X'
} else {
b'x'
});
if abs_val == 0.0 {
rt::push_byte(out, b'0');
if (has_prec && prec > 0) || alt_hash {
rt::push_byte(out, b'.');
if has_prec {
num_push_repeated(out, b'0', prec);
}
}
rt::push_byte(out, if upper {
b'P'
} else {
b'p'
});
rt::push_bytes(out, "+0".as_bytes());
return;
}
let bits: u64 = abs_val.to_bits() & 0x7fff_ffff_ffff_ffff;
let raw_exp: u64 = bits >> 52u64;
let raw_mant: u64 = bits & 0x000f_ffff_ffff_ffff;
let mut lead: u8 = if raw_exp == 0 {
0
} else {
1
};
let mut exp2: i64 = if raw_exp == 0 {
-1022
} else {
(raw_exp as i64).wrapping_sub(1023)
};
let mut nibs: [u8; 13] = [0u8; 13];
for k in 0u64..13 {
nibs[k as usize] = (raw_mant.wrapping_shr(12u64.wrapping_sub(k).wrapping_mul(4) as u32) & 0x0f) as u8;
}
if has_prec && prec < 13 {
let cut: u8 = nibs[prec as usize];
let mut tail_nz: bool = false;
for j in prec.wrapping_add(1)..13 {
if nibs[j as usize] != 0 {
tail_nz = true;
break;
}
}
let prev_odd: bool = if prec == 0 {
(lead & 1) != 0
} else {
(nibs[prec.wrapping_sub(1) as usize] & 1) != 0
};
if cut > 8 || (cut == 8 && (tail_nz || prev_odd)) {
let mut carry: bool = true;
let mut idx: u64 = prec;
while idx > 0 && carry {
idx = idx.wrapping_sub(1);
if nibs[idx as usize] < 15 {
nibs[idx as usize] = nibs[idx as usize].wrapping_add(1);
carry = false;
} else {
nibs[idx as usize] = 0;
}
}
if carry {
lead = lead.wrapping_add(1);
if lead == 2 {
lead = 1;
exp2 = exp2.wrapping_add(1);
}
}
}
}
rt::push_byte(out, b'0'.wrapping_add(lead));
let eff: u64 = if has_prec {
prec
} else {
let mut ln: u64 = 13;
while ln > 0 && nibs[ln.wrapping_sub(1) as usize] == 0 {
ln = ln.wrapping_sub(1);
}
ln
};
if eff > 0 || alt_hash {
rt::push_byte(out, b'.');
let hex_base: u8 = if upper {
b'A'
} else {
b'a'
};
let emit_n: u64 = if eff < 13 {
eff
} else {
13
};
for k in 0u64..emit_n {
let d: u8 = nibs[k as usize];
rt::push_byte(out, if d < 10 {
b'0'.wrapping_add(d)
} else {
hex_base.wrapping_add(d.wrapping_sub(10))
});
}
if eff > emit_n {
num_push_repeated(out, b'0', eff.wrapping_sub(emit_n));
}
}
rt::push_byte(out, if upper {
b'P'
} else {
b'p'
});
if exp2 < 0 {
rt::push_byte(out, b'-');
rt::bytes::bytes_::push_u64(out, 0i64.wrapping_sub(exp2) as u64);
} else {
rt::push_byte(out, b'+');
rt::bytes::bytes_::push_u64(out, exp2 as u64);
}
}

pub(crate) fn num_format_float_body(out: &mut Bytes, abs_val: f64, mode: u8, upper: bool, prec: u64, alt_hash: bool) {
let e_ch: u8 = if upper {
b'E'
} else {
b'e'
};
if abs_val == 0.0 {
rt::push_byte(out, b'0');
if mode == b'f' {
if prec > 0 || alt_hash {
rt::push_byte(out, b'.');
}
num_push_repeated(out, b'0', prec);
} else if mode == b'e' {
if prec > 0 || alt_hash {
rt::push_byte(out, b'.');
}
num_push_repeated(out, b'0', prec);
num_push_exp_suffix(out, e_ch, 0);
} else if alt_hash {
rt::push_byte(out, b'.');
let g_prec: u64 = if prec == 0 {
1
} else {
prec
};
if g_prec > 1 {
num_push_repeated(out, b'0', g_prec.wrapping_sub(1));
}
}
return;
}
if num_try_format_fast(out, abs_val, mode, prec, alt_hash, e_ch) {
return;
}
let (digits, exp10) = num_exact_decimal(abs_val);
if mode == b'f' {
let (rd, rexp) = num_round_sig(&digits, exp10, exp10.wrapping_add(1).wrapping_add(prec as i64));
if rd.is_empty() {
rt::push_byte(out, b'0');
if prec > 0 || alt_hash {
rt::push_byte(out, b'.');
}
num_push_repeated(out, b'0', prec);
return;
}
if rexp >= 0 {
let int_len: u64 = rexp.wrapping_add(1) as u64;
num_push_digits_pad(out, &rd, 0, int_len);
if prec > 0 || alt_hash {
rt::push_byte(out, b'.');
num_push_digits_pad(out, &rd, int_len, prec);
}
} else {
rt::push_byte(out, b'0');
if prec > 0 || alt_hash {
rt::push_byte(out, b'.');
let lz: u64 = 0i64.wrapping_sub(rexp).wrapping_sub(1) as u64;
let z_take: u64 = if lz < prec {
lz
} else {
prec
};
num_push_repeated(out, b'0', z_take);
num_push_digits_pad(out, &rd, 0, prec.wrapping_sub(z_take));
}
}
return;
}
let is_exp: bool = mode == b'e';
let sig: u64 = if is_exp {
prec.wrapping_add(1)
} else if prec == 0 {
1
} else {
prec
};
let (rd, rexp) = num_round_sig(&digits, exp10, sig as i64);
num_emit_exp_or_gen(out, &rd, rexp, is_exp, prec, alt_hash, e_ch);
}

pub(crate) fn num_emit_nonfinite(out: &mut Bytes, x: f64, upper: bool, left: bool, plus: bool, space: bool, width: u64) {
let sign: u8 = num_sign_byte((x.to_bits() >> 63u64) != 0, plus, space);
let label: &str = if x.is_nan() {
&(if upper {
"NAN"
} else {
"nan"
})
} else if upper {
"INF"
} else {
"inf"
};
if width == 0 {
if sign != 0 {
rt::push_byte(out, sign);
}
rt::push_bytes(out, label.as_bytes());
return;
}
num_emit_sign_padded(out, sign, label.as_bytes(), left, false, width);
}

pub(crate) fn num_emit_char(out: &mut Bytes, x: f64, left: bool, width: u64, enc: Encoding) {
let cv: i64 = num_f64_to_i64_wrap(x);
let mut body: Bytes = Bytes::with_capacity(4);
if cv == 0 {
rt::push_byte(&mut body, 0);
} else if matches!(enc, Encoding::Single) || cv > 0x10ffff {
rt::push_byte(&mut body, (cv as u64 & 0xff) as u8);
} else if cv < 0 || (cv >= 0xd800 && cv <= 0xdfff) {
let _ = rt::bytes::bytes_::push_scalar(&mut body, 0xfffd);
} else if cv < 128 {
rt::push_byte(&mut body, cv as u8);
} else {
let _ = rt::bytes::bytes_::push_scalar(&mut body, cv as u32);
}
let pad: u64 = if width > 1 {
width - 1
} else {
0
};
if !left && pad > 0 {
num_push_repeated(out, b' ', pad);
}
rt::push_bytes(out, &body);
if left && pad > 0 {
num_push_repeated(out, b' ', pad);
}
}

pub(crate) fn num_emit_str(out: &mut Bytes, x: f64, left: bool, has_prec: bool, prec: u64, width: u64, enc: Encoding) {
let mut tmp: Bytes = Bytes::with_capacity(32);
format_awk_num_into(&mut tmp, x, b"%.6g", enc);
let sv = &tmp[..];
let (lo, hi): (u64, u64) = if has_prec {
utf_substr_range(sv, 1, prec as i64, enc)
} else {
(0, sv.len() as u64)
};
let piece = &sv[lo as usize..hi as usize];
let cw: u64 = utf_char_len(piece, enc);
let pad: u64 = if width > cw {
width - cw
} else {
0
};
if !left && pad > 0 {
num_push_repeated(out, b' ', pad);
}
rt::push_bytes(out, piece);
if left && pad > 0 {
num_push_repeated(out, b' ', pad);
}
}

// --- Public formatting entry points ---
/// Formats `x` for a single compiled `FmtSpec` into `out` (used by `fmt.blood` and custom `OFMT`).
/// `flags`: bit 0 `'-'`, 1 `'+'`, 2 `' '`, 3 `'#'`, 4 `'0'`. Negative `width` sets left-align
/// with `|width|`; negative `prec` means omitted. Both clamp to `1_000_000`.
/// Non-finite values emit `nan`/`-nan`/`inf`/`-inf` (uppercase for `F`/`E`/`G`/`A`/`X`), no zero-pad.
pub fn format_float_spec_into(out: &mut Bytes, x: f64, conv: FmtConv, flags: u8, width: i32, prec: i32, enc: Encoding) {
if matches!(conv, FmtConv::Pct) {
rt::push_byte(out, b'%');
return;
}
let mut left: bool = (flags & NUM_FLAG_LEFT) != 0;
let plus: bool = (flags & NUM_FLAG_PLUS) != 0;
let space: bool = (flags & NUM_FLAG_SPACE) != 0;
let hash: bool = (flags & NUM_FLAG_HASH) != 0;
let zero_flag: bool = (flags & NUM_FLAG_ZERO) != 0;
let w: u64 = if width < 0 {
left = true;
num_clamp_dim(if width == i32::MIN {
2147483648
} else {
0i32.wrapping_sub(width) as u64
})
} else {
num_clamp_dim(width as u64)
};
let has_prec: bool = prec >= 0;
let p: u64 = if has_prec {
num_clamp_dim(prec as u64)
} else {
0
};
if matches!(conv, FmtConv::Str) {
num_emit_str(out, x, left, has_prec, p, w, enc);
return;
}
if matches!(conv, FmtConv::Chr) {
num_emit_char(out, x, left, w, enc);
return;
}
if matches!(conv, FmtConv::Dec) {
if !x.is_finite() {
num_emit_nonfinite(out, x, false, left, plus, space, w);
return;
}
let tf: f64 = x.trunc();
let huge: bool = tf >= NUM_TWO_POW_64 || tf < NUM_NEG_TWO_POW_63;
let (neg, mag): (bool, u64) = if huge {
(tf < 0.0, 0)
} else if tf >= NUM_TWO_POW_63 {
(false, tf as u64)
} else {
let iv: i64 = tf as i64;
if iv == i64::MIN {
(true, 9223372036854775808)
} else if iv < 0 {
(true, 0i64.wrapping_sub(iv) as u64)
} else {
(false, iv as u64)
}
};
if !huge && w == 0 && !has_prec && !plus && !space {
if neg {
rt::push_byte(out, b'-');
}
rt::bytes::bytes_::push_u64(out, mag);
return;
}
let mut body: Bytes = Bytes::with_capacity(64);
if huge {
let mut raw: Bytes = Bytes::with_capacity(64);
num_format_float_body(&mut raw, if neg {
0.0 - tf
} else {
tf
}, b'f', false, 0, false);
if has_prec && p > raw.len() as u64 {
num_push_repeated(&mut body, b'0', p.wrapping_sub(raw.len() as u64));
}
rt::push_bytes(&mut body, &raw);
} else if !(has_prec && p == 0 && mag == 0) {
let dlen: u64 = rt::text::decimal_len(mag);
if has_prec && p > dlen {
num_push_repeated(&mut body, b'0', p.wrapping_sub(dlen));
}
rt::bytes::bytes_::push_u64(&mut body, mag);
}
num_emit_sign_padded(out, num_sign_byte(neg, plus, space), &body, left, zero_flag && !has_prec, w);
return;
}
if matches!(conv, FmtConv::Uint) || matches!(conv, FmtConv::Oct) || matches!(conv, FmtConv::HexLo) || matches!(conv, FmtConv::HexHi) {
let upper_u: bool = matches!(conv, FmtConv::HexHi);
if !x.is_finite() {
num_emit_nonfinite(out, x, upper_u, left, false, false, w);
return;
}
let uv: u64 = num_f64_to_u64_wrap(x);
if matches!(conv, FmtConv::Uint) && w == 0 && !has_prec {
rt::bytes::bytes_::push_u64(out, uv);
return;
}
let radix: u64 = if matches!(conv, FmtConv::Uint) {
10
} else if matches!(conv, FmtConv::Oct) {
8
} else {
16
};
let mut raw: Bytes = Bytes::with_capacity(32);
if !(has_prec && p == 0 && uv == 0) {
num_push_uint_radix(&mut raw, uv, radix, upper_u);
}
let mut body: Bytes = Bytes::with_capacity(32);
let mut pfx: [u8; 2] = [0u8; 2];
let mut plen: u64 = 0;
if hash {
if matches!(conv, FmtConv::Oct) {
let eff: u64 = if has_prec && p > raw.len() as u64 {
p
} else {
raw.len() as u64
};
if eff == 0 || (!raw.is_empty() && raw[0] != b'0' && eff == raw.len() as u64) {
rt::push_byte(&mut body, b'0');
}
} else if (matches!(conv, FmtConv::HexLo) || matches!(conv, FmtConv::HexHi)) && uv != 0 {
pfx[0] = b'0';
pfx[1] = if upper_u {
b'X'
} else {
b'x'
};
plen = 2;
}
}
let cur: u64 = (body.len() as u64).wrapping_add(raw.len() as u64);
if has_prec && p > cur {
num_push_repeated(&mut body, b'0', p.wrapping_sub(cur));
}
rt::push_bytes(&mut body, &raw);
num_emit_padded(out, &pfx[..plen as usize], &body, left, zero_flag && !has_prec, w);
return;
}
let is_hex_f: bool = matches!(conv, FmtConv::HexFloatLo) || matches!(conv, FmtConv::HexFloatHi);
let upper: bool = matches!(conv, FmtConv::FixHi) || matches!(conv, FmtConv::ExpHi) || matches!(conv, FmtConv::GenHi) || matches!(conv, FmtConv::HexFloatHi);
if !x.is_finite() {
num_emit_nonfinite(out, x, upper, left, plus, space, w);
return;
}
let sign: u8 = num_sign_byte((x.to_bits() >> 63u64) != 0, plus, space);
let abs_x: f64 = if x < 0.0 {
0.0 - x
} else {
x
};
let mode: u8 = if matches!(conv, FmtConv::FixLo) || matches!(conv, FmtConv::FixHi) {
b'f'
} else if matches!(conv, FmtConv::ExpLo) || matches!(conv, FmtConv::ExpHi) {
b'e'
} else {
b'g'
};
let eff_prec: u64 = if has_prec {
p
} else {
6
};
if w == 0 {
if sign != 0 {
rt::push_byte(out, sign);
}
if is_hex_f {
num_format_hex_float(out, abs_x, upper, has_prec, p, hash);
} else {
num_format_float_body(out, abs_x, mode, upper, eff_prec, hash);
}
return;
}
let mut body: Bytes = Bytes::with_capacity(64);
if is_hex_f {
num_format_hex_float(&mut body, abs_x, upper, has_prec, p, hash);
let mut pfx: [u8; 3] = [0, 0, 0];
let mut plen: u64 = 0;
if sign != 0 {
pfx[0] = sign;
plen = 1;
}
pfx[plen as usize] = b'0';
pfx[plen.wrapping_add(1) as usize] = if upper {
b'X'
} else {
b'x'
};
num_emit_padded(out, &pfx[..plen.wrapping_add(2) as usize], &(&body)[2..body.len()], left, zero_flag, w);
} else {
num_format_float_body(&mut body, abs_x, mode, upper, eff_prec, hash);
num_emit_sign_padded(out, sign, &body, left, zero_flag, w);
}
}

#[inline]
pub fn parse_conv_byte(c: u8) -> Option<FmtConv> {
if c == b's' {
Some(FmtConv::Str)
} else if c == b'd' || c == b'i' {
Some(FmtConv::Dec)
} else if c == b'u' {
Some(FmtConv::Uint)
} else if c == b'o' {
Some(FmtConv::Oct)
} else if c == b'x' {
Some(FmtConv::HexLo)
} else if c == b'X' {
Some(FmtConv::HexHi)
} else if c == b'f' {
Some(FmtConv::FixLo)
} else if c == b'F' {
Some(FmtConv::FixHi)
} else if c == b'e' {
Some(FmtConv::ExpLo)
} else if c == b'E' {
Some(FmtConv::ExpHi)
} else if c == b'g' {
Some(FmtConv::GenLo)
} else if c == b'G' {
Some(FmtConv::GenHi)
} else if c == b'a' {
Some(FmtConv::HexFloatLo)
} else if c == b'A' {
Some(FmtConv::HexFloatHi)
} else if c == b'c' {
Some(FmtConv::Chr)
} else {
None
}
}

pub(crate) fn num_format_custom_fmt(out: &mut Bytes, x: f64, fmt: &[u8], enc: Encoding) {
let mut i: u64 = 0;
let mut used_arg: bool = false;
while i < fmt.len() as u64 {
let pct: u64 = rt::bytes::find_byte(fmt, i, fmt.len() as u64, b'%');
if pct > i {
rt::push_bytes(out, &fmt[i as usize..pct as usize]);
}
if pct >= fmt.len() as u64 {
break;
}
let spec_start: u64 = pct;
i = pct.wrapping_add(1);
if i >= fmt.len() as u64 {
rt::push_byte(out, b'%');
break;
}
if fmt[i as usize] == b'%' {
rt::push_byte(out, b'%');
i = i.wrapping_add(1);
continue;
}
let mut flags: u8 = 0;
while i < fmt.len() as u64 {
let fb: u8 = fmt[i as usize];
if fb == b'-' {
flags |= NUM_FLAG_LEFT;
} else if fb == b'+' {
flags |= NUM_FLAG_PLUS;
} else if fb == b' ' {
flags |= NUM_FLAG_SPACE;
} else if fb == b'#' {
flags |= NUM_FLAG_HASH;
} else if fb == b'0' {
flags |= NUM_FLAG_ZERO;
} else if fb != b'\'' {
break;
}
i = i.wrapping_add(1);
}
let mut width: u64 = 0;
if i < fmt.len() as u64 && fmt[i as usize] == b'*' {
break;
}
while i < fmt.len() as u64 && fmt[i as usize] >= b'0' && fmt[i as usize] <= b'9' {
width = width.wrapping_mul(10).wrapping_add(fmt[i as usize].wrapping_sub(b'0') as u64);
if width > NUM_MAX_DIM {
return;
}
i = i.wrapping_add(1);
}
if i < fmt.len() as u64 && fmt[i as usize] == b'$' {
break;
}
let mut has_prec: bool = false;
let mut prec: u64 = 0;
if i < fmt.len() as u64 && fmt[i as usize] == b'.' {
i = i.wrapping_add(1);
has_prec = true;
if i < fmt.len() as u64 && fmt[i as usize] == b'*' {
break;
}
let neg_p: bool = i < fmt.len() as u64 && fmt[i as usize] == b'-';
if neg_p {
i = i.wrapping_add(1);
}
while i < fmt.len() as u64 && fmt[i as usize] >= b'0' && fmt[i as usize] <= b'9' {
if !neg_p {
prec = prec.wrapping_mul(10).wrapping_add(fmt[i as usize].wrapping_sub(b'0') as u64);
if prec > NUM_MAX_DIM {
return;
}
}
i = i.wrapping_add(1);
}
if neg_p {
has_prec = false;
prec = 0;
}
}
while i < fmt.len() as u64 {
let lb: u8 = fmt[i as usize];
if lb == b'l' || lb == b'h' || lb == b'L' || lb == b'z' || lb == b'j' || lb == b't' {
i = i.wrapping_add(1);
} else {
break;
}
}
if i >= fmt.len() as u64 {
rt::push_bytes(out, &fmt[spec_start as usize..fmt.len()]);
break;
}
let cb: u8 = fmt[i as usize];
i = i.wrapping_add(1);
if cb == b'%' {
rt::push_byte(out, b'%');
continue;
}
let Some(conv) = parse_conv_byte(cb) else {
break;
};
if used_arg {
break;
}
used_arg = true;
format_float_spec_into(out, x, conv, flags, width as i32, if has_prec {
prec as i32
} else {
-1
}, enc);
}
}

/// Formats `x` according to AWK `CONVFMT`/`OFMT` (`"%.6g"` default) into `out`.
/// Matches `gawk` on non-finite values (`+inf`/`-inf`/`+nan`/`-nan`) and `-0.0` (`"0"`).
/// Exact integers ignore `fmt` (`[-2^63, 2^64)` via integer emission; larger via `%.30g`).
pub fn format_awk_num_into(out: &mut Bytes, x: f64, fmt: &[u8], enc: Encoding) {
if x.is_nan() {
rt::push_bytes(out, (if (x.to_bits() >> 63u64) != 0 {
"-nan"
} else {
"+nan"
}).as_bytes());
return;
}
if x.is_infinite() {
rt::push_bytes(out, (if x < 0.0 {
"-inf"
} else {
"+inf"
}).as_bytes());
return;
}
if x == 0.0 {
rt::push_byte(out, b'0');
return;
}
if x.trunc() == x {
if x >= NUM_NEG_TWO_POW_63 && x < NUM_TWO_POW_63 {
rt::bytes::bytes_::push_i64(out, x as i64);
return;
}
if x >= 0.0 && x < NUM_TWO_POW_64 {
rt::bytes::bytes_::push_u64(out, x as u64);
return;
}
if x < 0.0 {
rt::push_byte(out, b'-');
num_format_float_body(out, 0.0 - x, b'g', false, 30, false);
} else {
num_format_float_body(out, x, b'g', false, 30, false);
}
return;
}
if rt::bytes::eq(fmt, b"%.6g") {
if x < 0.0 {
rt::push_byte(out, b'-');
num_format_float_body(out, 0.0 - x, b'g', false, 6, false);
} else {
num_format_float_body(out, x, b'g', false, 6, false);
}
return;
}
num_format_custom_fmt(out, x, fmt, enc);
}
