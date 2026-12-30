//! `apps/bcsv/ops/filter.blood`.
use crate::*;

/// Fast pure-safe signed decimal parser over `data[start..end)` matching `std.num.parse_i64`
/// exactly (optional leading `+`/`-`, >= 1 ASCII digits, exact `i64` bounds, zero exceptions).
#[inline]
pub(crate) fn parse_i64_range(data: &[u8], start: u64, end: u64) -> Option<i64> {
assert!(start <= end && end <= data.len() as u64);
if start >= end {
return None;
}
let b0: u8 = data[start as usize];
let neg: bool = b0 == 45;
let mut i: u64 = if neg || b0 == 43 {
start.wrapping_add(1)
} else {
start
};
if i >= end {
return None;
}
let limit: u64 = if neg {
9223372036854775808
} else {
9223372036854775807
};
let digits: u64 = end.wrapping_sub(i);
let mut acc: u64 = 0;
if digits <= 18 {
while i < end {
let d: u8 = data[i as usize].wrapping_sub(48);
if d > 9 {
return None;
}
acc = acc.wrapping_mul(10).wrapping_add(d as u64);
i = i.wrapping_add(1);
}
} else {
while i < end {
let d: u8 = data[i as usize].wrapping_sub(48);
if d > 9 {
return None;
}
let du: u64 = d as u64;
if acc > limit.wrapping_sub(du) / 10 {
return None;
}
acc = acc.wrapping_mul(10).wrapping_add(du);
i = i.wrapping_add(1);
}
}
let v: i64 = if neg {
0i64.wrapping_sub(acc as i64)
} else {
acc as i64
};
Some(v)
}

/// Exact 64-bit integer (signed or unsigned) or finite IEEE 754 `f64` for numeric `filter`
/// `>`/`<`/`>=`/`<=`.
#[derive(Clone, Copy, Debug)]
pub enum NumVal {
Int(i64),
Uint(u64),
Float(f64),
}

/// Fast-path exact parser for `data[start..end)` as `i64`/`u64`, correctly-rounded `<= 15`-digit
/// simple decimal `f64` (single IEEE 754 divide, zero exceptions/arena), or general finite
/// `std.num.parse_f64`.
/// Rejects `inf`, `nan`, whitespace, and non-numeric strings (e.g. `"abc"`, dates).
#[inline]
pub(crate) fn parse_num_range(data: &[u8], start: u64, end: u64) -> Option<NumVal> {
assert!(start <= end && end <= data.len() as u64);
if start >= end {
return None;
}
let b0: u8 = data[start as usize];
let neg: bool = b0 == 45;
let mut i: u64 = if neg || b0 == 43 {
start.wrapping_add(1)
} else {
start
};
if i >= end {
return None;
}
let mut acc: u64 = 0;
let mut digits: u64 = 0;
let mut frac: u64 = 0;
let mut saw_dot: bool = false;
let mut need_slow: bool = false;
while i < end {
let b: u8 = data[i as usize];
let d: u8 = b.wrapping_sub(48);
if d <= 9 {
digits = digits.wrapping_add(1);
if digits <= 15 {
acc = acc.wrapping_mul(10).wrapping_add(d as u64);
if saw_dot {
frac = frac.wrapping_add(1);
}
} else {
need_slow = true;
break;
}
} else if b == b'.' && !saw_dot {
saw_dot = true;
} else if b == 101 || b == 69 {
need_slow = true;
break;
} else {
return None;
}
i = i.wrapping_add(1);
}
if !need_slow {
if digits == 0 {
return None;
}
if !saw_dot {
let v: i64 = if neg {
0i64.wrapping_sub(acc as i64)
} else {
acc as i64
};
return Some(NumVal::Int(v));
}
let mag: f64 = acc as i64 as f64 / POW10_F64[frac as usize];
return Some(NumVal::Float(if neg {
0.0 - mag
} else {
mag
}));
}
parse_num_slow(data, start, end)
}

pub(crate) fn parse_num_slow(data: &[u8], start: u64, end: u64) -> Option<NumVal> {
assert!(start <= end && end <= data.len() as u64);
match parse_i64_range(data, start, end) {
Some(value) => return Some(NumVal::Int(value)),
None => {},
}
let mut has_digit: bool = false;
let mut has_float_tok: bool = false;
let mut i: u64 = start;
while i < end {
let b: u8 = data[i as usize];
if b >= b'0' && b <= b'9' {
has_digit = true;
} else if b == b'.' || b == 101 || b == 69 {
has_float_tok = true;
} else if b != b'-' && b != b'+' {
return None;
}
i += 1;
}
if !has_digit || (!has_float_tok && end - start < 19) {
return None;
}
let sv: Str = match bytes_to_str(&data[start as usize..end as usize]) { Ok(v) => v, Err(Malformed { .. }) => return None, };
if !has_float_tok && data[start as usize] != b'-' {
let u: Option<u64> = match 'try_5: {
Ok(Some(match rt::num::parse_u64(&sv) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => return None, Err(rt::OneOf2::B(Overflow {  })) => None, };
if let Some(v) = u {
return Some(NumVal::Uint(v));
}
}
let f: f64 = match rt::num::parse_f64(&sv) { Ok(v) => v, Err(Malformed { .. }) => return None, };
if !f.is_finite() {
return None;
}
Some(NumVal::Float(f))
}

pub fn num_of_str(s: &str) -> Option<NumVal> {
parse_num_range(s.as_bytes(), 0, s.len() as u64)
}

#[cold]
pub(crate) fn parse_f64_slow(data: &[u8], start: u64, end: u64) -> f64 {
if start > end || end > data.len() as u64 {
return f64::NAN;
}
match parse_num_range(data, start, end) {
Some(NumVal::Int(v)) => v as f64,
Some(NumVal::Uint(v)) => v as f64,
Some(NumVal::Float(v)) => v,
None => f64::NAN,
}
}

/// Compact finite `f64` parser for `data[start..end)` matching `parse_num_range` bit-for-bit,
/// returning `std.f64.NAN` on non-numeric or non-finite inputs.
#[inline(always)]
pub(crate) fn parse_f64_fast(data: &[u8], start: u64, end: u64) -> f64 {
if start >= end {
return f64::NAN;
}
let b0: u8 = data[start as usize];
let neg: bool = b0 == 45;
let mut i: u64 = if neg || b0 == 43 {
start.wrapping_add(1)
} else {
start
};
if i >= end {
return f64::NAN;
}
let rem: u64 = end.wrapping_sub(i);
if rem > 15 {
return parse_f64_slow(data, start, end);
}
let mut acc: u64 = 0;
let mut dot_pos: u64 = end;
while i < end {
let b: u8 = data[i as usize];
let d: u8 = b.wrapping_sub(48);
if d <= 9 {
acc = acc.wrapping_mul(10).wrapping_add(d as u64);
} else if b == 46 && dot_pos == end {
dot_pos = i;
} else if b == 101 || b == 69 {
return parse_f64_slow(data, start, end);
} else {
return f64::NAN;
}
i = i.wrapping_add(1);
}
if dot_pos < end {
if rem == 1 {
return f64::NAN;
}
let mag: f64 = acc as i64 as f64 / POW10_F64[(end.wrapping_sub(1).wrapping_sub(dot_pos) & 15) as usize];
return if neg {
0.0 - mag
} else {
mag
};
}
let v: f64 = acc as i64 as f64;
if neg {
0.0 - v
} else {
v
}
}

/// Exact ordering between an `i64` and a finite `f64` (preserving full 64-bit integer precision).
#[inline]
pub(crate) fn cmp_i64_f64(i: i64, f: f64) -> i64 {
if f < -9223372036854775808.0 {
return 1;
}
if f >= 9223372036854775808.0 {
return -1;
}
let t: f64 = f.trunc();
let ti: i64 = t as i64;
if i < ti {
return -1;
}
if i > ti {
return 1;
}
if f > t {
-1
} else if f < t {
1
} else {
0
}
}

#[inline]
pub(crate) fn cmp_u64(a: u64, b: u64) -> i64 {
if a < b {
-1
} else if a > b {
1
} else {
0
}
}

#[inline]
pub(crate) fn cmp_i64_u64(i: i64, u: u64) -> i64 {
if i < 0 {
-1
} else {
cmp_u64(i as u64, u)
}
}

/// Exact ordering between a `u64` and a finite `f64` (preserving full 64-bit integer precision).
#[inline]
pub(crate) fn cmp_u64_f64(u: u64, f: f64) -> i64 {
if f < 0.0 {
return 1;
}
if f >= 18446744073709551616.0 {
return -1;
}
let t = f.trunc();
let ord = cmp_u64(u, t as u64);
if ord != 0 {
return ord;
}
if f > t {
-1
} else {
0
}
}

#[inline]
pub(crate) fn cmp_num(a: NumVal, b: NumVal) -> i64 {
match a {
NumVal::Int(x) => match b {
NumVal::Int(y) => if x < y {
-1
} else if x > y {
1
} else {
0
},
NumVal::Uint(y) => cmp_i64_u64(x, y),
NumVal::Float(y) => cmp_i64_f64(x, y),
},
NumVal::Uint(x) => match b {
NumVal::Int(y) => 0 - cmp_i64_u64(y, x),
NumVal::Uint(y) => cmp_u64(x, y),
NumVal::Float(y) => cmp_u64_f64(x, y),
},
NumVal::Float(x) => match b {
NumVal::Int(y) => 0 - cmp_i64_f64(y, x),
NumVal::Uint(y) => 0 - cmp_u64_f64(y, x),
NumVal::Float(y) => if x < y {
-1
} else if x > y {
1
} else {
0
},
},
}
}

#[inline]
pub(crate) fn span_eq_hint(data: &[u8], start: u64, end: u64, escaped: bool, in_opts: heme_csv_lib::Options, scratch: &mut Bytes, want: &str, hint: QuoteHint) -> bool {
if !escaped {
return end - start == want.len() as u64 && rt::bytes::eq(&data[start as usize..end as usize], want.as_bytes());
}
if matches!(hint, QuoteHint::NoQuote) {
return false;
}
heme_csv_lib::unescape_into(data, in_opts, start, end, scratch);
rt::bytes::eq(scratch, want.as_bytes())
}

#[inline]
pub(crate) fn span_contains_hint(data: &[u8], start: u64, end: u64, escaped: bool, in_opts: heme_csv_lib::Options, scratch: &mut Bytes, want: &str, hint: QuoteHint) -> bool {
if want.is_empty() {
return true;
}
if !escaped || matches!(hint, QuoteHint::NoQuote) {
return rt::bytes::find(data, start, end, want.as_bytes()) < end;
}
heme_csv_lib::unescape_into(data, in_opts, start, end, scratch);
let b = &*scratch;
rt::bytes::find(b, 0, b.len() as u64, want.as_bytes()) < b.len() as u64
}

#[inline]
pub(crate) fn span_ord(data: &[u8], start: u64, end: u64, escaped: bool, in_opts: heme_csv_lib::Options, scratch: &mut Bytes, want: &str) -> i64 {
let ord = if !escaped {
rt::bytes::cmp(&data[start as usize..end as usize], want.as_bytes())
} else {
heme_csv_lib::unescape_into(data, in_opts, start, end, scratch);
rt::bytes::cmp(scratch, want.as_bytes())
};
match ord {
Ordering::Less => -1,
Ordering::Equal => 0,
Ordering::Greater => 1,
}
}

#[inline]
pub(crate) fn span_num(data: &[u8], start: u64, end: u64, escaped: bool, in_opts: heme_csv_lib::Options, scratch: &mut Bytes) -> Option<NumVal> {
if !escaped {
return parse_num_range(data, start, end);
}
heme_csv_lib::unescape_into(data, in_opts, start, end, scratch);
let v = &*scratch;
parse_num_range(v, 0, v.len() as u64)
}

pub(crate) fn field_matches_op(data: &[u8], start: u64, end: u64, escaped: bool, in_opts: heme_csv_lib::Options, op: FilterOp, val: &str, hint: QuoteHint, want_num: Option<NumVal>, scratch: &mut Bytes) -> bool {
match op {
FilterOp::Eq => span_eq_hint(data, start, end, escaped, in_opts, scratch, val, hint),
FilterOp::Ne => !span_eq_hint(data, start, end, escaped, in_opts, scratch, val, hint),
FilterOp::Contains => span_contains_hint(data, start, end, escaped, in_opts, scratch, val, hint),
FilterOp::Gt | FilterOp::Ge | FilterOp::Lt | FilterOp::Le => {
let order = match want_num {
None => span_ord(data, start, end, escaped, in_opts, scratch, val),
Some(want) => {
let Some(x) = span_num(data, start, end, escaped, in_opts, scratch) else {
return false;
};
cmp_num(x, want)
},
};
match op {
FilterOp::Gt => order > 0,
FilterOp::Ge => order >= 0,
FilterOp::Lt => order < 0,
FilterOp::Le => order <= 0,
FilterOp::Eq | FilterOp::Ne | FilterOp::Contains => false,
}
},
}
}

#[inline]
pub fn row_matches_hint(data: &[u8], spans: &Vec<heme_csv_lib::FieldSpan>, c: u64, in_opts: heme_csv_lib::Options, op: FilterOp, val: &str, hint: QuoteHint, want_num: Option<NumVal>, scratch: &mut Bytes) -> bool {
let mut start: u64 = 0;
let mut end: u64 = 0;
let mut escaped: bool = false;
if c < spans.len() as u64 {
let sp: heme_csv_lib::FieldSpan = spans[c as usize];
start = sp.start;
end = sp.end;
escaped = matches!(sp.quoting, heme_csv_lib::Quoting::Escaped);
}
field_matches_op(data, start, end, escaped, in_opts, op, val, hint, want_num, scratch)
}

/// Numeric summaries share filter's parser: blank, missing and non-finite
/// values don't contribute. Shifted-anchor Welford (`dx = x - anchor`) + Chan
/// parallel merge keep `m2`/`stddev` exact near `10^15` or `2^51`, while
/// unshifted Neumaier summation `(sum, sum_comp) * 2^sum_scale` keeps `sum`/`mean` accurate
/// under tight clustering, large mixed-sign cancellation (e.g. `[4e15, -4e15, 1]`), and
/// intermediate `f64` overflow. `sum_scale` stays `0` on the normal-range fast path.
/// The true second moment is `m2 * 2^(2 * m2_scale)`; `m2_scale` stays `0` on the
/// normal-range fast path and shifts by exact powers of two whenever intermediate
/// squares would overflow `f64` or underflow into subnormals/zero.
#[derive(Clone, Copy, Debug)]
pub struct Moments {
pub n: u64,
pub anchor: f64,
pub sum: f64,
pub sum_comp: f64,
pub min: f64,
pub max: f64,
pub mean_off: f64,
pub m2: f64,
pub(crate) m2_scale: i32,
pub(crate) sum_scale: i32,
}

pub(crate) const F64_MAX: f64 = 1.7976931348623157e308;

pub(crate) const HALF_MAX: f64 = F64_MAX * 0.5;

// Fast-path bounds: for |delta| in [2^-450, 2^450], delta^2 * n * weight stays strictly normal.
pub(crate) const FAST_DELTA_MIN: f64 = f64::from_bits(0x23d0_0000_0000_0000);

pub(crate) const FAST_DELTA_MAX: f64 = f64::from_bits(0x5c10_0000_0000_0000);

// 2^-900: above this, dividing unscaled m2 by any u64 count (<= 2^64) stays strictly normal.
pub(crate) const FAST_M2_MIN: f64 = f64::from_bits(0x07b0_0000_0000_0000);

/// Exact `2^exp` for normal IEEE-754 `f64` exponents `-1022 <= exp <= 1023`.
#[inline]
pub(crate) fn pow2_f64(exp: i32) -> f64 {
f64::from_bits(((exp + 1023) as u64) << 52u64)
}

/// Split finite non-zero `x` into `(m, e)` with `x == m * 2^e` and `1.0 <= |m| < 2.0` (exact).
#[inline]
pub(crate) fn split_f64(x: f64) -> (f64, i32) {
let bits: u64 = x.to_bits();
let biased: i32 = ((bits >> 52u64) & 0x7ff) as i32;
if biased == 0 {
// Subnormal: lift by 2^54 (exact) into normal range.
let lb: u64 = (x * pow2_f64(54)).to_bits();
let le: i32 = ((lb >> 52u64) & 0x7ff) as i32 - 1077;
let lm: f64 = f64::from_bits((lb & 0x800f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
return (lm, le);
}
let m: f64 = f64::from_bits((bits & 0x800f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
(m, biased - 1023)
}

/// Exact `x * 2^exp` with a single IEEE-754 rounding for finite `x` (including subnormals).
#[inline]
pub(crate) fn scale_pow2(x: f64, exp: i32) -> f64 {
if x == 0.0 || !x.is_finite() || exp == 0 {
return x;
}
let (m, e0) = split_f64(x);
let e: i64 = e0 as i64 + exp as i64;
if e > 1023 {
return if m < 0.0 {
f64::NEG_INFINITY
} else {
f64::INFINITY
};
}
if e < -1075 {
return if m < 0.0 {
-0.0
} else {
0.0
};
}
if e >= -1022 {
return m * pow2_f64(e as i32);
}
// -1075 <= e <= -1023: first multiply stays normal (exact), second rounds once into subnormal.
(m * pow2_f64((e + 54) as i32)) * pow2_f64(-54)
}

/// Normalize non-negative `val * 2^(2 * scale)` to `(m, s)` with `m == 0.0` (and `s == 0`)
/// or `1.0 <= m < 4.0` and `m * 2^(2 * s) == val * 2^(2 * scale)` exactly.
#[inline]
pub(crate) fn norm_m2(val: f64, scale: i32) -> (f64, i32) {
if val <= 0.0 {
return (0.0, 0);
}
if !val.is_finite() {
return (val, 0);
}
let (m, e) = split_f64(val);
let r: i32 = e & 1;
let k: i32 = (e - r) / 2;
(if r == 0 {
m
} else {
m * 2.0
}, scale + k)
}

impl Moments {
/// Accumulate a scaled non-negative second moment `b_m2 * 2^(2 * b_scale)` into `a` without
/// intermediate overflow or underflow.
#[cold]
pub(crate) fn add_m2(&mut self, b_m2: f64, b_scale: i32) {
if b_m2 <= 0.0 {
return;
}
let (bm, bs) = norm_m2(b_m2, b_scale);
if self.m2 <= 0.0 {
self.m2 = bm;
self.m2_scale = bs;
return;
}
let (am, a_s) = norm_m2(self.m2, self.m2_scale);
if !am.is_finite() || !bm.is_finite() {
self.m2 = am + bm;
self.m2_scale = 0;
return;
}
let (hi_m, hi_s, lo_m, lo_s) = if a_s >= bs {
(am, a_s, bm, bs)
} else {
(bm, bs, am, a_s)
};
let shift: i32 = (hi_s - lo_s) * 2;
// Both mantissas are in [1, 4), so when shift >= 60 the smaller term is < 2^-58 * hi_m.
let sum: f64 = if shift >= 60 {
hi_m
} else {
hi_m + lo_m * pow2_f64(-shift)
};
let (rm, rs) = norm_m2(sum, hi_s);
self.m2 = rm;
self.m2_scale = rs;
}
}

impl Moments {
/// Accumulate `(d * 2^d_scale)^2 * weight` (finite `weight > 0.0`) into `a` without
/// intermediate overflow or underflow.
#[cold]
pub(crate) fn add_m2_scaled(&mut self, d: f64, d_scale: i32, weight: f64) {
if d == 0.0 || weight <= 0.0 {
return;
}
if !d.is_finite() || !weight.is_finite() {
self.m2 = d * d * weight;
self.m2_scale = 0;
return;
}
let (dm, de) = split_f64(d);
let (wm, we) = split_f64(weight);
let prod: f64 = (dm * dm) * wm;
let r: i32 = we & 1;
let k: i32 = (we - r) / 2;
self.add_m2(if r == 0 {
prod
} else {
prod * 2.0
}, d_scale + de + k);
}
}

pub(crate) fn clamp_half_f64(v: f64) -> f64 {
if v > HALF_MAX {
HALF_MAX
} else if v < -HALF_MAX {
-HALF_MAX
} else {
v
}
}

pub(crate) fn clamp_finite_f64(v: f64) -> f64 {
if v.is_finite() {
v
} else if v > 0.0 {
F64_MAX
} else if v < 0.0 {
-F64_MAX
} else {
v
}
}

impl Moments {
/// Accumulate `v * 2^v_scale` into `(a.sum + a.sum_comp) * 2^a.sum_scale` with Neumaier
/// compensation, shifting `sum_scale` up by exact powers of two on finite `f64` overflow.
#[cold]
pub(crate) fn add_sum_scaled(&mut self, v: f64, v_scale: i32) {
if !self.sum.is_finite() || !v.is_finite() {
let t = self.sum + v;
self.sum = t;
self.sum_comp = if t.is_nan() {
t
} else {
0.0
};
self.sum_scale = 0;
return;
}
if v == 0.0 {
return;
}
let mut vs = if v_scale > self.sum_scale {
let shift = self.sum_scale - v_scale;
self.sum = scale_pow2(self.sum, shift);
self.sum_comp = scale_pow2(self.sum_comp, shift);
self.sum_scale = v_scale;
v
} else {
scale_pow2(v, v_scale - self.sum_scale)
};
let mut t = self.sum + vs;
if !t.is_finite() {
// Both operands are finite, so halving once guarantees a finite sum.
self.sum = self.sum * 0.5;
self.sum_comp = self.sum_comp * 0.5;
self.sum_scale += 1;
vs = vs * 0.5;
t = self.sum + vs;
}
let err = if self.sum.abs() >= vs.abs() {
(self.sum - t) + vs
} else {
(vs - t) + self.sum
};
let next_comp = self.sum_comp + err;
if !next_comp.is_finite() {
self.sum = t * 0.5;
self.sum_comp = self.sum_comp * 0.5 + err * 0.5;
self.sum_scale += 1;
return;
}
self.sum_comp = next_comp;
self.sum = t;
if self.sum == -self.sum_comp {
self.sum = 0.0;
self.sum_comp = 0.0;
self.sum_scale = 0;
}
}
}

impl Moments {
#[inline]
pub(crate) fn add_sum(&mut self, v: f64) {
if self.sum_scale == 0 {
let t = self.sum + v;
if t.is_finite() {
if self.sum.abs() >= v.abs() {
self.sum_comp += (self.sum - t) + v;
} else {
self.sum_comp += (v - t) + self.sum;
}
self.sum = t;
return;
}
}
self.add_sum_scaled(v, 0);
}
}

impl Moments {
#[inline]
pub fn total_sum(self) -> f64 {
if self.n == 0 {
return 0.0;
}
let s = self.sum + self.sum_comp;
if self.sum_scale == 0 {
s
} else {
scale_pow2(s, self.sum_scale)
}
}
}

impl Moments {
#[inline]
pub fn mean_val(self) -> f64 {
if self.n == 0 {
return 0.0;
}
let n_f = self.n as f64;
// Renormalize before scaling/dividing so nearly cancelling terms keep low bits;
// order by magnitude (FastTwoSum) so the subtraction cannot overflow near F64_MAX.
let t = self.sum + self.sum_comp;
let (s, c) = if t.is_finite() {
let err = if self.sum.abs() >= self.sum_comp.abs() {
(self.sum - t) + self.sum_comp
} else {
(self.sum_comp - t) + self.sum
};
(t, err)
} else {
(self.sum, self.sum_comp)
};
if self.sum_scale != 0 {
let hi = scale_pow2(s, self.sum_scale);
let lo = scale_pow2(c, self.sum_scale);
if hi.is_finite() && lo.is_finite() {
return hi / n_f + lo / n_f;
}
}
let m = s / n_f + c / n_f;
let scaled = if self.sum_scale == 0 {
m
} else {
scale_pow2(m, self.sum_scale)
};
if !scaled.is_finite() && self.sum.is_finite() && self.sum_comp.is_finite() {
clamp_finite_f64(scaled)
} else {
scaled
}
}
}

impl Moments {
/// Half-scaled Welford fallback used only when `x - anchor` or `dx - mean_off` overflows `f64`.
/// Re-anchors to `0.0` so the mean stays finite and accumulates the scaled second moment safely.
#[cold]
pub(crate) fn add_f64_wide(&mut self, x: f64, n0: u64, n_f: f64) {
let ha = clamp_half_f64(self.anchor * 0.5 + self.mean_off * 0.5);
let hx = x * 0.5;
let hdelta = hx - ha;
let hmean = clamp_half_f64(ha + hdelta / n_f);
self.anchor = 0.0;
self.mean_off = clamp_finite_f64(hmean * 2.0);
self.add_m2_scaled(hdelta, 1, n0 as f64 / n_f);
}
}

impl Moments {
#[inline(always)]
pub fn add_f64(&mut self, x: f64) {
let n0: u64 = self.n;
if n0 == 0 {
self.n = 1;
self.anchor = x;
self.sum = x;
self.sum_comp = 0.0;
self.min = x;
self.max = x;
self.mean_off = 0.0;
self.m2 = 0.0;
self.m2_scale = 0;
self.sum_scale = 0;
return;
}
if x < self.min {
self.min = x;
}
if x > self.max {
self.max = x;
}
self.add_sum(x);
let dx = x - self.anchor;
let n1: u64 = n0.wrapping_add(1);
self.n = n1;
let n_f: f64 = if n1 <= 9223372036854775807 {
n1 as i64 as f64
} else {
n1 as f64
};
let delta = dx - self.mean_off;
if !dx.is_finite() || !delta.is_finite() {
self.add_f64_wide(x, n0, n_f);
return;
}
if delta == 0.0 {
return;
}
self.mean_off += delta / n_f;
if self.m2_scale == 0 {
let da = delta.abs();
if da >= FAST_DELTA_MIN && da <= FAST_DELTA_MAX {
let next_m2 = self.m2 + delta * (dx - self.mean_off);
if next_m2.is_finite() {
self.m2 = next_m2;
return;
}
}
}
self.add_m2_scaled(delta, 0, n0 as f64 / n_f);
}
}

impl Moments {
#[inline(always)]
pub fn add(&mut self, bytes: &[u8]) {
let x = parse_f64_fast(bytes, 0, bytes.len() as u64);
if !x.is_nan() {
self.add_f64(x);
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StatsPlainRes {
pub(crate) ok: bool,
pub(crate) rows: u64,
}

/// Single-pass 64-byte `2x u8x32` `stats` over a complete LF- or CRLF-terminated prefix
/// `data[0..end]`. Validates no quote or bare CR inline (leaving `m` untouched on failure).
pub(crate) fn stats_plain_lf_chunk(data: &[u8], end: u64, delim: u8, quote: u8, target: u64, m: &mut Moments) -> StatsPlainRes {
let mut loc: Moments = *m;
let mut rows: u64 = 0;
let mut first: u64 = 0;
let mut start: u64 = 0;
let mut col: u64 = 0;
let mut base: u64 = 0;
let mut has_cr: bool = false;
let vd = U8x32::splat(delim);
let vq = U8x32::splat(quote);
let vcr = U8x32::splat(13);
let vnl = U8x32::splat(10);
if end >= 64 {
let lim64 = end.wrapping_sub(64);
while base <= lim64 {
let w = &data[base as usize..base.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
let bad = (v0.eq(vq) | v1.eq(vq) | v0.eq(vcr) | v1.eq(vcr)).bitmask();
if bad != 0 {
let nl_b = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
if (v0.eq(vq) | v1.eq(vq)).any() || !crlf_mask_ok(data, end, base.wrapping_add(64), v0.eq(vcr).bitmask(), v1.eq(vcr).bitmask(), nl_b) {
return StatsPlainRes { ok: false, rows: 0 };
}
has_cr = true;
}
let mut nl = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
let mut d_all = v0.eq(vd).bitmask() as u64 | ((v1.eq(vd).bitmask() as u64) << 32u64);
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = nl & nl.wrapping_sub(1);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let d = d_all & before;
d_all = d_all & !before;
if d != 0 {
let mut hs: u64 = 0;
let he = scan_target_delims(base, d, target, &mut col, &mut start, &mut hs);
if he != 0 {
let x = parse_f64_fast(data, hs, he.wrapping_sub(1));
if !x.is_nan() {
loc.add_f64(x);
}
}
}
let nl_pos = base.wrapping_add(ebit);
if first < nl_pos && col == target {
let rstop = if has_cr && data[nl_pos.wrapping_sub(1) as usize] == 13 {
nl_pos.wrapping_sub(1)
} else {
nl_pos
};
if first < rstop {
let x = parse_f64_fast(data, start, rstop);
if !x.is_nan() {
loc.add_f64(x);
}
}
}
rows = rows.wrapping_add(1);
first = nl_pos.wrapping_add(1);
start = first;
col = 0;
}
if d_all != 0 {
let mut hs: u64 = 0;
let he = scan_target_delims(base, d_all, target, &mut col, &mut start, &mut hs);
if he != 0 {
let x = parse_f64_fast(data, hs, he.wrapping_sub(1));
if !x.is_nan() {
loc.add_f64(x);
}
}
}
base = base.wrapping_add(64);
}
}
while base < end {
let b = data[base as usize];
if b == quote {
return StatsPlainRes { ok: false, rows: 0 };
}
if b == 13 {
has_cr = true;
if base.wrapping_add(1) >= end || data[base.wrapping_add(1) as usize] != 10 {
return StatsPlainRes { ok: false, rows: 0 };
}
} else if b == delim {
if col == target {
let x = parse_f64_fast(data, start, base);
if !x.is_nan() {
loc.add_f64(x);
}
}
col = col.wrapping_add(1);
start = base.wrapping_add(1);
} else if b == 10 {
let rstop = if has_cr && base > first && data[base.wrapping_sub(1) as usize] == 13 {
base.wrapping_sub(1)
} else {
base
};
if first < rstop && col == target {
let x = parse_f64_fast(data, start, rstop);
if !x.is_nan() {
loc.add_f64(x);
}
}
rows = rows.wrapping_add(1);
first = base.wrapping_add(1);
start = first;
col = 0;
}
base = base.wrapping_add(1);
}
*m = loc;
StatsPlainRes { ok: true, rows }
}

#[cold]
pub(crate) fn filter_match_slow(data: &[u8], fs: u64, fe: u64, op: FilterOp, val: &str, want_num: Option<NumVal>, opts: heme_csv_lib::Options) -> bool {
let mut sc = Bytes::new();
field_matches_op(data, fs, fe, false, opts, op, val, QuoteHint::NoQuote, want_num, &mut sc)
}

#[inline(always)]
pub(crate) fn filter_match_plain_cell(data: &[u8], fs: u64, fe: u64, op: FilterOp, val: &str, use_f64: bool, want_f: f64, want_num: Option<NumVal>, opts: heme_csv_lib::Options) -> bool {
let flen = fe.wrapping_sub(fs);
if use_f64 && flen <= 15 {
let x = parse_f64_fast(data, fs, fe);
return match op {
FilterOp::Gt => x > want_f,
FilterOp::Ge => x >= want_f,
FilterOp::Lt => x < want_f,
_ => x <= want_f,
};
}
match op {
FilterOp::Eq => flen == val.len() as u64 && rt::bytes::eq(&data[fs as usize..fe as usize], val.as_bytes()),
FilterOp::Ne => flen != val.len() as u64 || !rt::bytes::eq(&data[fs as usize..fe as usize], val.as_bytes()),
FilterOp::Contains => val.is_empty() || (flen >= val.len() as u64 && rt::bytes::find(data, fs, fe, val.as_bytes()) < fe),
_ => filter_match_slow(data, fs, fe, op, val, want_num, opts),
}
}

#[inline(always)]
pub(crate) fn filter_emit_row(data: &[u8], dst: &mut [u8], wp: &mut u64, run_start: &mut u64, first: u64, rstop: u64, strip_cr: bool, matched: bool) {
if !strip_cr {
if matched {
if *run_start == u64::MAX {
*run_start = first;
}
} else if *run_start != u64::MAX {
let rlen = first.wrapping_sub(*run_start);
let _ = rt::copy_into(&mut dst[*wp as usize..(*wp).wrapping_add(rlen) as usize], &data[*run_start as usize..first as usize]);
*wp = (*wp).wrapping_add(rlen);
*run_start = u64::MAX;
}
} else if matched {
let rlen = rstop.wrapping_sub(first);
if rlen > 0 {
*wp = copy_into(dst, *wp, data, first, rlen);
}
dst[*wp as usize] = 10;
*wp = (*wp).wrapping_add(1);
}
}

/// Filter verified quote-free LF/CRLF-only `data[0..end]` (ending in LF) into `out`.
/// Uses adaptive SIMD needle-skip for sparse multi-byte `==`/`contains`, and a `2x u8x32`
/// column scan with exact `f64` fast-path and LF run coalescing otherwise.
pub(crate) fn filter_plain_chunk(data: &[u8], end: u64, opts: heme_csv_lib::Options, strip_cr: bool, flt_col: u64, op: FilterOp, val: &str, want_num: Option<NumVal>, empty_matches: bool, out: &mut Out) {
if end == 0 || end > data.len() as u64 {
return;
}
let delim = opts.delimiter;
let is_eq = matches!(op, FilterOp::Eq);
let is_cnt = matches!(op, FilterOp::Contains);
if (is_eq || is_cnt || matches!(op, FilterOp::Ne)) && has_any(val.as_bytes(), delim, 10, 13) {
if matches!(op, FilterOp::Ne) {
if strip_cr {
append_plain_crlf_mapped(out, data, 0, end, 0, 0);
} else {
out.append(data, 0, end);
}
}
return;
}
let mut base: u64 = 0;
if (is_eq || is_cnt) && !empty_matches && val.len() >= 2 {
let m = val.len() as u64;
let mut at: u64 = 0;
let mut last_end: u64 = 0;
let mut hits: u64 = 0;
let mut back: u64 = 0;
let mut dense = false;
while at < end {
let hit = rt::bytes::find(data, at, end, val.as_bytes());
if hit >= end || hit.wrapping_add(m) >= end {
break;
}
hits = hits.wrapping_add(1);
if hits >= 24 && hits.wrapping_mul(342) > hit {
dense = true;
break;
}
let ra = hit.wrapping_add(m);
if is_eq {
let rb = data[ra as usize];
if (rb != delim && rb != 10 && !(strip_cr && rb == 13)) || (flt_col == 0 && hit > 0 && data[hit.wrapping_sub(1) as usize] != 10) || (flt_col > 0 && (hit == 0 || data[hit.wrapping_sub(1) as usize] != delim)) {
at = hit.wrapping_add(1);
continue;
}
}
let mut rs = hit;
let mut dc: u64 = 0;
let mut skip_row = false;
if !(flt_col == 0 && is_eq) {
while rs > last_end && data[rs.wrapping_sub(1) as usize] != 10 {
rs = rs.wrapping_sub(1);
if data[rs as usize] == delim {
dc = dc.wrapping_add(1);
if dc > flt_col {
skip_row = true;
break;
}
}
}
back = back.wrapping_add(hit.wrapping_sub(rs));
if back >= 8192 {
dense = true;
break;
}
}
if !skip_row && dc == flt_col {
let re = rt::bytes::find_byte(data, ra, end, 10).wrapping_add(1);
if strip_cr && re >= rs.wrapping_add(2) && data[re.wrapping_sub(2) as usize] == 13 {
out.append(data, rs, re.wrapping_sub(2).wrapping_sub(rs));
out.push_byte(10);
} else {
out.append(data, rs, re.wrapping_sub(rs));
}
last_end = re;
at = re;
} else {
at = if skip_row {
rt::bytes::find_byte(data, ra, end, 10).wrapping_add(1)
} else {
hit.wrapping_add(1)
};
}
}
if !dense {
return;
}
base = last_end;
}
let (use_f64, want_f) = if !is_eq && !is_cnt && !matches!(op, FilterOp::Ne) {
match want_num {
Some(NumVal::Float(v)) => (true, v),
Some(NumVal::Int(v)) if v >= -9007199254740992 && v <= 9007199254740992 => (true, v as f64),
_ => (false, 0.0f64),
}
} else {
(false, 0.0f64)
};
let out_base = out.len;
out.ensure(end.wrapping_sub(base));
let dst = &mut out.b[out_base as usize..out_base.wrapping_add(end.wrapping_sub(base)) as usize];
let mut wp: u64 = 0;
let mut run_start: u64 = u64::MAX;
let mut first: u64 = base;
let mut start: u64 = base;
let mut col: u64 = 0;
let mut matched: bool = empty_matches;
let vd = U8x32::splat(delim);
let vnl = U8x32::splat(10);
while end.wrapping_sub(base) >= 64 {
let w = &data[base as usize..base.wrapping_add(64) as usize];
let w1_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w1_, 0);
let v1 = U8x32::load(w1_, 32);
let mut nl = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
let mut d_all = v0.eq(vd).bitmask() as u64 | ((v1.eq(vd).bitmask() as u64) << 32u64);
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = nl & nl.wrapping_sub(1);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let d = d_all & before;
d_all = d_all & !before;
if d != 0 {
let mut hs: u64 = 0;
let he = scan_target_delims(base, d, flt_col, &mut col, &mut start, &mut hs);
if he != 0 {
matched = filter_match_plain_cell(data, hs, he.wrapping_sub(1), op, val, use_f64, want_f, want_num, opts);
}
}
let nl_pos = base.wrapping_add(ebit);
let rstop = if strip_cr && nl_pos > first && data[nl_pos.wrapping_sub(1) as usize] == 13 {
nl_pos.wrapping_sub(1)
} else {
nl_pos
};
if first < rstop && col == flt_col {
matched = filter_match_plain_cell(data, start, rstop, op, val, use_f64, want_f, want_num, opts);
}
filter_emit_row(data, dst, &mut wp, &mut run_start, first, rstop, strip_cr, matched);
first = nl_pos.wrapping_add(1);
start = first;
col = 0;
matched = empty_matches;
}
if d_all != 0 {
let mut hs: u64 = 0;
let he = scan_target_delims(base, d_all, flt_col, &mut col, &mut start, &mut hs);
if he != 0 {
matched = filter_match_plain_cell(data, hs, he.wrapping_sub(1), op, val, use_f64, want_f, want_num, opts);
}
}
base = base.wrapping_add(64);
}
while base < end {
let b = data[base as usize];
if b == delim {
if col == flt_col {
matched = filter_match_plain_cell(data, start, base, op, val, use_f64, want_f, want_num, opts);
}
col = col.wrapping_add(1);
start = base.wrapping_add(1);
} else if b == 10 {
let rstop = if strip_cr && base > first && data[base.wrapping_sub(1) as usize] == 13 {
base.wrapping_sub(1)
} else {
base
};
if first < rstop && col == flt_col {
matched = filter_match_plain_cell(data, start, rstop, op, val, use_f64, want_f, want_num, opts);
}
filter_emit_row(data, dst, &mut wp, &mut run_start, first, rstop, strip_cr, matched);
first = base.wrapping_add(1);
start = first;
col = 0;
matched = empty_matches;
}
base = base.wrapping_add(1);
}
if !strip_cr && run_start != u64::MAX {
let rlen = end.wrapping_sub(run_start);
let _ = rt::copy_into(&mut dst[wp as usize..wp.wrapping_add(rlen) as usize], &data[run_start as usize..end as usize]);
wp = wp.wrapping_add(rlen);
}
out.len = out_base.wrapping_add(wp);
}

impl Moments {
/// Merge two independent shifted-anchor Welford accumulators via Chan's formula
/// and combine their Neumaier-compensated sums directly.
pub fn merge(&mut self, b: Moments) {
if b.n == 0 {
return;
}
if self.n == 0 {
*self = b;
return;
}
let n_a = self.n as f64;
let n_b = b.n as f64;
let n = self.n + b.n;
let n_f = n as f64;
let shift = b.anchor - self.anchor;
let delta = shift + (b.mean_off - self.mean_off);
let weight = n_b / n_f;
let next_mean = self.mean_off + delta * weight;
if delta.is_finite() && next_mean.is_finite() {
self.mean_off = next_mean;
let da = delta.abs();
let merged_fast = if self.m2_scale == 0 && b.m2_scale == 0 && (da == 0.0 || (da >= FAST_DELTA_MIN && da <= FAST_DELTA_MAX)) {
let next_m2 = self.m2 + (b.m2 + delta * delta * n_a * weight);
if next_m2.is_finite() {
self.m2 = next_m2;
true
} else {
false
}
} else {
false
};
if !merged_fast {
self.add_m2(b.m2, b.m2_scale);
self.add_m2_scaled(delta, 0, n_a * weight);
}
} else {
let ha = clamp_half_f64(self.anchor * 0.5 + self.mean_off * 0.5);
let hb = clamp_half_f64(b.anchor * 0.5 + b.mean_off * 0.5);
let hdelta = hb - ha;
self.anchor = 0.0;
self.mean_off = clamp_finite_f64(clamp_half_f64(ha + hdelta * weight) * 2.0);
self.add_m2(b.m2, b.m2_scale);
self.add_m2_scaled(hdelta, 1, n_a * weight);
}
if self.sum_scale == 0 && b.sum_scale == 0 {
self.add_sum(b.sum);
self.add_sum(b.sum_comp);
} else {
self.add_sum_scaled(b.sum, b.sum_scale);
self.add_sum_scaled(b.sum_comp, b.sum_scale);
}
self.n = n;
if b.min < self.min {
self.min = b.min;
}
if b.max > self.max {
self.max = b.max;
}
}
}

impl Moments {
/// Population standard deviation `sqrt(m2 * 2^(2 * m2_scale) / n)` without overflow or underflow.
pub fn stddev_val(self) -> f64 {
if self.n == 0 || self.m2 <= 0.0 {
return 0.0;
}
if !self.m2.is_finite() {
return self.m2;
}
if self.m2_scale == 0 && self.m2 >= FAST_M2_MIN {
return (self.m2 / self.n as f64).sqrt();
}
let (m, s) = norm_m2(self.m2, self.m2_scale);
// `m` is in [1, 4) and `n` is in [1, 2^64], so `m / n` stays strictly normal (in [2^-64, 4)).
let q: f64 = m / self.n as f64;
clamp_finite_f64(scale_pow2(q.sqrt(), s))
}
}

impl Moments {
pub fn render(self) -> Str {
let mut text = rt::text(&[&"count,sum,min,max,mean,stddev\n", &self.n, &","]);
if self.n == 0 {
text.push_str("0,,,,\n");
return text;
}
rt::text::push_f64_shortest(&mut text, self.total_sum());
for &x in [self.min, self.max, self.mean_val(), self.stddev_val()].iter() {
text.push_str(",");
rt::text::push_f64_shortest(&mut text, x);
}
text.push_str("\n");
text
}
}

pub(crate) fn is_num_byte(b: u8) -> bool {
(b >= b'0' && b <= b'9') || b == b'.' || b == b'+' || b == b'-' || b == b'e' || b == b'E'
}

#[derive(Clone, Copy, Debug)]
pub struct StatsSink {
pub target: u64,
pub col: u64,
pub quote: u8,
pub has_pending: bool,
pub pending: f64,
pub values: Moments,
}

impl heme_csv_lib::FieldSink for StatsSink {
fn unescape(&self) -> bool {
true
}
fn on_field(&mut self, bytes: &[u8], _o: heme_csv_lib::Options, _sp: heme_csv_lib::FieldSpan) {
if self.col == self.target {
self.values.add(bytes);
}
self.col += 1;
}
fn on_row(&mut self, _row: heme_csv_lib::Row) {
self.col = 0;
}
}

impl heme_csv_lib::PlainSink for StatsSink {
fn accepts(&self) -> bool {
true
}
#[inline]
fn next_column(&self) -> Option<u64> {
Some(self.target)
}
#[inline]
fn on_plain_field(&mut self, field: &[u8]) {
self.values.add(field);
}
fn on_plain_row(&mut self, _raw: &[u8], _row: heme_csv_lib::Row) {
}
}

impl heme_csv_lib::QuotedSink for StatsSink {
fn accepts_quoted(&self) -> bool {
!is_num_byte(self.quote)
}
#[inline]
fn next_quoted_col(&self) -> Option<u64> {
Some(self.target)
}
#[inline]
fn on_quoted_field(&mut self, field: &[u8], span: heme_csv_lib::FieldSpan, _need_quotes: bool) {
self.has_pending = false;
if !matches!(span.quoting, heme_csv_lib::Quoting::Escaped) {
let x = parse_f64_fast(field, 0, field.len() as u64);
if !x.is_nan() {
self.pending = x;
self.has_pending = true;
}
}
}
#[inline]
fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, _row: heme_csv_lib::Row) {
if self.has_pending {
{ let x = self.pending; self.values.add_f64(x) };
self.has_pending = false;
}
}
fn rollback_row(&mut self) {
self.col = 0;
self.has_pending = false;
}
}
