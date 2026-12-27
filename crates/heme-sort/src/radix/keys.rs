//! `apps/bsort/radix/keys.blood`.
use crate::*;

/// Returns whether equal packed words `key` prove two records have equal keys under `plan`.
#[inline]
pub(crate) fn rdx_key_exact(key: u64, plan: Primary) -> bool {
let raw: u64 = rdx_reverse(key, plan.spec.flags.reverse);
match plan.spec.flags.mode {
SortMode::Byte => plan.no_nul && (plan.all_le8 || (raw & 0xFF) == 0),
SortMode::Numeric => (raw & 1) == 0,
SortMode::HumanNumeric => (raw & 1) == 0,
SortMode::Month => true,
_ => false,
}
}

#[inline]
pub(crate) fn rdx_span(line: &[u8], plan: Primary) -> &[u8] {
if plan.whole {
return if plan.spec.flags.ignore_blanks_start {
key_skip_leading_blanks(line)
} else {
line
};
}
let span = if let Some(sep) = plan.sep && plan.sep_field {
key_extract_sep_field(line, 0, line.len() as u64, plan.spec.start_field, sep)
} else {
key_extract(line, 0, line.len() as u64, plan.spec, plan.sep)
};
&line[span.lo as usize..span.hi as usize]
}

/// The unsigned big-endian prefix orders just like memcmp. Short prefixes are
/// zero-padded. A genuine NUL and a padding zero can tie; never skip those bytes
/// when resolving a collision (e.g. "a" vs "a\0").
/// Cold byte-by-byte fallback for `rdx_bytes_in` when fewer than 8 bytes remain in `data`.
#[cold]
pub(crate) fn rdx_bytes_tail(data: &[u8], lo: u64, len: u64) -> u64 {
let dn: u64 = data.len() as u64;
if lo >= dn || len == 0 {
return 0;
}
let avail: u64 = dn.wrapping_sub(lo);
let n: u64 = if len < avail {
len
} else {
avail
};
if n >= 8 {
return load_u64_be(data, lo);
}
let mut key: u64 = 0;
let mut i: u64 = 0;
while i < n {
key |= (data[lo.wrapping_add(i) as usize] as u64).wrapping_shl(56u64.wrapping_sub(8u64.wrapping_mul(i)) as u32);
i = i.wrapping_add(1);
}
key
}

/// Zero-padded big-endian 8-byte prefix of `data[lo..lo + len]` using a single masked
/// 64-bit load whenever at least 8 bytes remain in `data` (avoids byte loops on short fields).
#[inline(always)]
pub(crate) fn rdx_bytes_in(data: &[u8], lo: u64, len: u64) -> u64 {
let dn: u64 = data.len() as u64;
if len == 0 || lo >= dn {
return 0;
}
let avail: u64 = dn.wrapping_sub(lo);
if avail >= 8 {
let w: u64 = load_u64_be(data, lo);
if len >= 8 {
return w;
}
return w & u64::MAX.wrapping_shl(8u64.wrapping_sub(len).wrapping_mul(8) as u32);
}
rdx_bytes_tail(data, lo, len)
}

/// SWAR ASCII lowercase-to-uppercase fold across all 8 bytes of `w` (zero inter-lane carry;
/// bytes >= 0x80 and non-lowercase bytes remain unchanged).
#[inline(always)]
pub(crate) fn rdx_fold_u64(w: u64) -> u64 {
let low7: u64 = w & 0x7F7F_7F7F_7F7F_7F7F;
let ge_a: u64 = low7.wrapping_add(0x1F1F_1F1F_1F1F_1F1F);
let gt_z: u64 = low7.wrapping_add(0x0505_0505_0505_0505);
let lower_msb: u64 = ge_a & (gt_z ^ 0x8080_8080_8080_8080) & (w ^ u64::MAX) & 0x8080_8080_8080_8080;
w ^ (lower_msb >> 2u64)
}

/// Branchless 8-byte key pack at `skip == 0` using a 256-byte filter/fold lookup table
/// where `0` means dropped and `1..255` is the emitted byte.
#[inline]
pub(crate) fn rdx_text_lut_0(s: &[u8], lut: &[u8]) -> u64 {
if lut.len() < 256 {
return 0;
}
let n: u64 = s.len() as u64;
let mut key: u64 = 0;
let mut pos: u64 = 0;
let mut i: u64 = 0;
if n >= 8 {
for j in 0u64..8 {
let b: u64 = lut[s[j as usize] as u64 as usize] as u64;
let keep: u64 = if b != 0 {
1
} else {
0
};
key = key.wrapping_shl((keep << 3u64) as u32) | b;
pos = pos.wrapping_add(keep);
}
if pos == 8 {
return key;
}
i = 8;
}
while i < n {
let b: u64 = lut[s[i as usize] as u64 as usize] as u64;
let keep: u64 = if b != 0 {
1
} else {
0
};
key = key.wrapping_shl((keep << 3u64) as u32) | b;
pos = pos.wrapping_add(keep);
if pos == 8 {
return key;
}
i = i.wrapping_add(1);
}
if pos > 0 {
key.wrapping_shl(8u64.wrapping_sub(pos).wrapping_mul(8) as u32)
} else {
0
}
}

/// 8-byte key pack at arbitrary `skip` using a 256-byte filter/fold lookup table.
pub(crate) fn rdx_text_lut(s: &[u8], skip: u64, lut: &[u8]) -> u64 {
if lut.len() < 256 {
return 0;
}
if skip == 0 {
return rdx_text_lut_0(s, lut);
}
if skip > u64::MAX.wrapping_sub(8) {
return 0;
}
let stop: u64 = skip.wrapping_add(8);
let n: u64 = s.len() as u64;
let mut key: u64 = 0;
let mut pos: u64 = 0;
let mut i: u64 = 0;
while i < n {
let b: u64 = lut[s[i as usize] as u64 as usize] as u64;
if b != 0 {
if pos >= skip {
key = (key << 8u64) | b;
}
pos = pos.wrapping_add(1);
if pos == stop {
return key;
}
}
i = i.wrapping_add(1);
}
if pos > skip {
key.wrapping_shl(stop.wrapping_sub(pos).wrapping_mul(8) as u32)
} else {
0
}
}

#[inline]
pub(crate) fn rdx_bytes(s: &[u8]) -> u64 {
rdx_bytes_in(s, 0, s.len() as u64)
}

pub(crate) fn rdx_text(s: &[u8], flags: KeyFlags, skip: u64) -> u64 {
let n: u64 = s.len() as u64;
if !flags.dictionary && !flags.ignore_nonprinting {
if skip >= n {
return 0;
}
let w: u64 = rdx_bytes_in(s, skip, n.wrapping_sub(skip));
return if flags.ignore_case {
rdx_fold_u64(w)
} else {
w
};
}
if flags.dictionary {
if flags.ignore_case {
return rdx_text_lut(s, skip, &KEY_LUT_DICT_FOLD);
}
return rdx_text_lut(s, skip, &KEY_LUT_DICT);
}
if skip == 0 && n >= 8 {
let w: u64 = load_u64_be(s, 0);
if key_is_all_print_u64(w) {
return if flags.ignore_case {
rdx_fold_u64(w)
} else {
w
};
}
}
if flags.ignore_case {
rdx_text_lut(s, skip, std::hint::black_box(&KEY_LUT_PRINT_FOLD))
} else {
rdx_text_lut(s, skip, std::hint::black_box(&KEY_LUT_PRINT))
}
}

/// Most -n keys fit a single multiply-add scan. Reserve four fractional places
/// through 14 integer digits, and place an inexact marker in bit 0 (0 = exact
/// value `(raw - RDX_SIGN) / 20_000`, 1 = truncated/nonzero tail). Because
/// `RDX_SIGN` is even, `RDX_SIGN +/- ((v << 1) | inexact)` preserves strict
/// monotonicity for both signs (e.g. `-1.00001 < -1.0000` and `1.0000 < 1.00001`)
/// while letting ties with bit 0 == 0 skip `cmp_numeric` completely.
/// Branchless SWAR parser for `1..=8` ASCII digits packed in the low `n` bytes of `w_le`.
/// Returns `std.u64.MAX` if `n == 0`, `n > 8`, or any of the `n` bytes is outside `'0'..='9'`.
#[inline(always)]
pub(crate) fn rdx_parse_u64_1to8(w_le: u64, n: u64) -> u64 {
if n == 0 || n > 8 {
return u64::MAX;
}
let padded: u64 = if n == 8 {
w_le
} else {
let sh: u64 = 8u64.wrapping_sub(n).wrapping_mul(8);
w_le.wrapping_shl(sh as u32) | 0x3030_3030_3030_3030u64.wrapping_shr(n.wrapping_mul(8) as u32)
};
let lo: u64 = padded & 0x0F0F_0F0F_0F0F_0F0F;
if (padded & 0xF0F0_F0F0_F0F0_F0F0) != 0x3030_3030_3030_3030 || (lo.wrapping_add(0x0606_0606_0606_0606) & 0x1010_1010_1010_1010) != 0 {
return u64::MAX;
}
let a: u64 = lo.wrapping_mul(2561) >> 8u64;
let b: u64 = (a & 0x00FF_00FF_00FF_00FF).wrapping_mul(6553601) >> 16u64;
(b & 0x0000_FFFF_0000_FFFF).wrapping_mul(42949672960001) >> 32u64
}

/// Always-inline SWAR numeric key packer over `data[lo..hi]` using full `data` slack so
/// `1..=14`-digit signed/unsigned integers and `1..=7`-int + `1..=8`-frac decimals bypass
/// scalar digit loops and `@cold rdx_number`.
#[inline(always)]
pub(crate) fn rdx_number_fast_at(data: &[u8], lo: u64, hi: u64) -> u64 {
let dn: u64 = data.len() as u64;
if lo > hi || hi > dn {
return RDX_SIGN;
}
let n: u64 = hi.wrapping_sub(lo);
if n == 0 {
return RDX_SIGN;
}
if n <= 16 && dn >= 16 && lo <= dn.wrapping_sub(16) {
let neg: bool = data[lo as usize] == b'-';
let i: u64 = if neg {
lo.wrapping_add(1)
} else {
lo
};
if i >= hi {
return RDX_SIGN;
}
let rem: u64 = hi.wrapping_sub(i);
let w0: u64 = load_u64_le(data, i);
if rem <= 8 {
let v: u64 = rdx_parse_u64_1to8(w0, rem);
if v != u64::MAX {
let mag: u64 = v.wrapping_mul(10_000) << 1u64;
return if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
};
}
} else if rem <= 14 {
let v0: u64 = rdx_parse_u64_1to8(w0, 8);
if v0 != u64::MAX {
let mut v: u64 = v0;
let mut j: u64 = i.wrapping_add(8);
let mut ok: bool = true;
while j < hi {
let d: u8 = data[j as usize].wrapping_sub(b'0');
if d > 9 {
ok = false;
break;
}
v = v.wrapping_mul(10).wrapping_add(d as u64);
j = j.wrapping_add(1);
}
if ok {
let mag: u64 = v.wrapping_mul(10_000) << 1u64;
return if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
};
}
}
}
return rdx_number_dec_at(data, lo, hi, neg, w0);
}
rdx_number(&data[lo as usize..hi as usize])
}

/// Out-of-line SWAR decimal helper for `1..=7` integer digits + `'.'` + `1..=8` fractional digits
/// (keeps `rdx_number_fast_at` compact so pure-integer callers avoid register spills).
/// Callers pass `w0 = std.bytes.load_u64_le(data, i)` (where `i = if neg { lo + 1 } else { lo }`);
/// remains bounds-safe for arbitrary `w0`.
pub(crate) fn rdx_number_dec_at(data: &[u8], lo: u64, hi: u64, neg: bool, w0: u64) -> u64 {
let dn: u64 = data.len() as u64;
if lo > hi || hi > dn || dn < 8 {
return RDX_SIGN;
}
let i: u64 = if neg {
lo.wrapping_add(1)
} else {
lo
};
if i >= hi || i > dn.wrapping_sub(8) {
return rdx_number(&data[lo as usize..hi as usize]);
}
let rem: u64 = hi.wrapping_sub(i);
let xd: u64 = w0 ^ 0x2E2E_2E2E_2E2E_2E2E;
let dm: u64 = xd.wrapping_sub(0x0101_0101_0101_0101) & (xd ^ u64::MAX) & 0x8080_8080_8080_8080;
if dm != 0 {
let dp: u64 = dm.trailing_zeros() as u64 >> 3u64;
if dp > 0 && dp < rem {
let iv: u64 = rdx_parse_u64_1to8(w0, dp);
let f_lo: u64 = i.wrapping_add(dp).wrapping_add(1);
let fn_rem: u64 = hi.wrapping_sub(f_lo);
if iv != u64::MAX && fn_rem >= 1 && fn_rem <= 8 && f_lo <= dn.wrapping_sub(8) {
let wf: u64 = load_u64_le(data, f_lo);
if fn_rem <= 4 {
let fv: u64 = rdx_parse_u64_1to8(wf, fn_rem);
if fv != u64::MAX {
let mag: u64 = iv.wrapping_mul(10_000).wrapping_add(fv.wrapping_mul(RDX_POW10_4[fn_rem as usize])) << 1u64;
return if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
};
}
} else {
let f4: u64 = rdx_parse_u64_1to8(wf, 4);
if f4 != u64::MAX {
let t_rem: u64 = fn_rem.wrapping_sub(4);
let tw: u64 = wf >> 32u64;
let tsh: u64 = 4u64.wrapping_sub(t_rem).wrapping_mul(8);
let tpad: u64 = (tw.wrapping_shl(tsh as u32) & 0xFFFF_FFFF) | 0x3030_3030u64.wrapping_shr(t_rem.wrapping_mul(8) as u32);
let tlo: u64 = tpad & 0x0F0F_0F0F;
if (tpad & 0xF0F0_F0F0) == 0x3030_3030 && (tlo.wrapping_add(0x0606_0606) & 0x1010_1010) == 0 {
let inx: u64 = if tlo != 0 {
1
} else {
0
};
let mag: u64 = (iv.wrapping_mul(10_000).wrapping_add(f4) << 1u64) | inx;
return if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
};
}
}
}
}
}
}
rdx_number(&data[lo as usize..hi as usize])
}

/// Always-inline fast path for plain signed/unsigned decimal integers of 1..14 bytes
/// (no leading blanks, no decimal point, no trailing non-digits), delegating all other
/// numeric strings to `rdx_number`.
#[inline(always)]
pub(crate) fn rdx_number_fast(s: &[u8]) -> u64 {
let n: u64 = s.len() as u64;
if n > 0 && n <= 14 {
let neg: bool = s[0] == b'-';
let mut i: u64 = if neg {
1
} else {
0
};
if i < n {
let mut v: u64 = 0;
if n.wrapping_sub(i) >= 8 {
let w: u64 = load_u64_le(s, i);
let lo: u64 = w & 0x0F0F_0F0F_0F0F_0F0F;
if (w & 0xF0F0_F0F0_F0F0_F0F0) == 0x3030_3030_3030_3030 && (lo.wrapping_add(0x0606_0606_0606_0606) & 0x1010_1010_1010_1010) == 0 {
let a: u64 = lo.wrapping_mul(2561) >> 8u64;
let b: u64 = (a & 0x00FF_00FF_00FF_00FF).wrapping_mul(6553601) >> 16u64;
v = (b & 0x0000_FFFF_0000_FFFF).wrapping_mul(42949672960001) >> 32u64;
i = i.wrapping_add(8);
} else {
let xd: u64 = w ^ 0x2E2E_2E2E_2E2E_2E2E;
let dm: u64 = xd.wrapping_sub(0x0101_0101_0101_0101) & (xd ^ u64::MAX) & 0x8080_8080_8080_8080;
if dm != 0 {
let dp: u64 = dm.trailing_zeros() as u64 >> 3u64;
if dp > 0 {
let iv: u64 = rdx_parse_u64_1to8(w, dp);
if iv != u64::MAX {
let mut j: u64 = i.wrapping_add(dp).wrapping_add(1);
let mut frac: u64 = 0;
let mut fc: u64 = 0;
let mut inx: u64 = 0;
while fc < 4 && j < n && key_is_digit(s[j as usize]) {
frac = frac.wrapping_mul(10).wrapping_add(s[j as usize].wrapping_sub(b'0') as u64);
fc = fc.wrapping_add(1);
j = j.wrapping_add(1);
}
while j < n && key_is_digit(s[j as usize]) {
if s[j as usize] != b'0' {
inx = 1;
break;
}
j = j.wrapping_add(1);
}
let mag: u64 = (iv.wrapping_mul(10_000).wrapping_add(frac.wrapping_mul(RDX_POW10_4[fc as usize])) << 1u64) | inx;
return if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
};
}
}
}
return rdx_number(s);
}
}
let mut ok: bool = true;
while i < n {
let d: u8 = s[i as usize].wrapping_sub(b'0');
if d > 9 {
ok = false;
break;
}
v = v.wrapping_mul(10).wrapping_add(d as u64);
i = i.wrapping_add(1);
}
if ok {
let mag: u64 = v.wrapping_mul(10_000) << 1u64;
return if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
};
}
if i < n && s[i as usize] == b'.' {
let mut j: u64 = i.wrapping_add(1);
let mut frac: u64 = 0;
let mut fc: u64 = 0;
let mut inx: u64 = 0;
while fc < 4 && j < n && key_is_digit(s[j as usize]) {
frac = frac.wrapping_mul(10).wrapping_add(s[j as usize].wrapping_sub(b'0') as u64);
fc = fc.wrapping_add(1);
j = j.wrapping_add(1);
}
while j < n && key_is_digit(s[j as usize]) {
if s[j as usize] != b'0' {
inx = 1;
break;
}
j = j.wrapping_add(1);
}
let mag: u64 = (v.wrapping_mul(10_000).wrapping_add(frac.wrapping_mul(RDX_POW10_4[fc as usize])) << 1u64) | inx;
return if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
};
}
}
}
rdx_number(s)
}

#[cold]
pub(crate) fn rdx_number(s: &[u8]) -> u64 {
let n: u64 = s.len() as u64;
let mut i: u64 = 0;
while i < n && key_is_blank(s[i as usize]) {
i = i.wrapping_add(1);
}
let neg: bool = i < n && s[i as usize] == b'-';
if neg {
i = i.wrapping_add(1);
}
while i < n && s[i as usize] == b'0' {
i = i.wrapping_add(1);
}
let start: u64 = i;
let end: u64 = rdx_min(n, i.wrapping_add(14));
let mut v: u64 = 0;
while i < end && key_is_digit(s[i as usize]) {
v = v.wrapping_mul(10).wrapping_add(s[i as usize].wrapping_sub(b'0') as u64);
i = i.wrapping_add(1);
}
let mag: u64 = if i < n && key_is_digit(s[i as usize]) {
while i < n && key_is_digit(s[i as usize]) {
i = i.wrapping_add(1);
}
let extra: u64 = i.wrapping_sub(start).wrapping_sub(14);
if extra >= 16_384 {
0x7FFF_FFFF_FFFF_FFFF
} else {
(1_000_000_000_000_000_000u64.wrapping_add((extra << 47u64)).wrapping_add(v) << 1u64) | 1
}
} else {
let mut frac: u64 = 0;
let mut fc: u64 = 0;
let mut inexact: u64 = 0;
if i < n && s[i as usize] == b'.' {
i = i.wrapping_add(1);
while fc < 4 && i < n && key_is_digit(s[i as usize]) {
frac = frac.wrapping_mul(10).wrapping_add(s[i as usize].wrapping_sub(b'0') as u64);
fc = fc.wrapping_add(1);
i = i.wrapping_add(1);
}
while i < n && key_is_digit(s[i as usize]) {
if s[i as usize] != b'0' {
inexact = 1;
break;
}
i = i.wrapping_add(1);
}
}
(v.wrapping_mul(10_000).wrapping_add(frac.wrapping_mul(RDX_POW10_4[fc as usize])) << 1u64) | inexact
};
if neg {
RDX_SIGN.wrapping_sub(mag)
} else {
RDX_SIGN.wrapping_add(mag)
}
}

/// Single-pass order-preserving 64-bit radix key for `-h` (human numeric).
/// Top 5 bits store `unit_order + 10` (`0..=20`); bottom 59 bits store signed fixed-point
/// magnitude centered at `RDX_HUM_MID` with bit 0 marking inexactness (`0` = exact equality
/// of unit, sign, and up to 13 integer + 4 fractional digits).
/// Cold full-width fallback for `rdx_human_key` (leading blanks, leading zeros, or `> 8` digits).
#[cold]
pub(crate) fn rdx_human_key_slow(s: &[u8], fold: bool) -> u64 {
let n: u64 = s.len() as u64;
let mut i: u64 = 0;
while i < n && key_is_blank(s[i as usize]) {
i = i.wrapping_add(1);
}
let neg: bool = i < n && s[i as usize] == b'-';
if neg {
i = i.wrapping_add(1);
}
while i < n && s[i as usize] == b'0' {
i = i.wrapping_add(1);
}
let start: u64 = i;
let end: u64 = if start.wrapping_add(13) < n {
start.wrapping_add(13)
} else {
n
};
let mut v: u64 = 0;
while i < end {
let d: u8 = s[i as usize].wrapping_sub(b'0');
if d > 9 {
break;
}
v = v.wrapping_mul(10).wrapping_add(d as u64);
i = i.wrapping_add(1);
}
let mut mag: u64 = 0;
let mut nonzero: bool = i > start;
if i < n && key_is_digit(s[i as usize]) {
while i < n && key_is_digit(s[i as usize]) {
i = i.wrapping_add(1);
}
let extra: u64 = i.wrapping_sub(start).wrapping_sub(13);
if i < n && s[i as usize] == b'.' {
i = i.wrapping_add(1);
while i < n && key_is_digit(s[i as usize]) {
i = i.wrapping_add(1);
}
}
mag = if extra >= 2048 {
RDX_HUM_MID.wrapping_sub(1)
} else {
(100_000_000_000_000_000u64.wrapping_add((extra << 44u64)).wrapping_add(v) << 1u64) | 1
};
} else {
let mut frac: u64 = 0;
let mut fc: u64 = 0;
let mut inexact: u64 = 0;
if i < n && s[i as usize] == b'.' {
i = i.wrapping_add(1);
while fc < 4 && i < n {
let d: u8 = s[i as usize].wrapping_sub(b'0');
if d > 9 {
break;
}
if d != 0 {
nonzero = true;
}
frac = frac.wrapping_mul(10).wrapping_add(d as u64);
fc = fc.wrapping_add(1);
i = i.wrapping_add(1);
}
while i < n {
let c: u8 = s[i as usize];
if c.wrapping_sub(b'0') > 9 {
break;
}
if c != b'0' {
nonzero = true;
inexact = 1;
}
i = i.wrapping_add(1);
}
}
mag = (v.wrapping_mul(10_000).wrapping_add(frac.wrapping_mul(RDX_POW10_4[fc as usize])) << 1u64) | inexact;
}
if !nonzero {
return (10u64 << 59u64) | RDX_HUM_MID;
}
let u_raw: u64 = if i < n {
if fold {
CMP_UNIT_LUT_FOLD[s[i as usize] as u64 as usize] as u64
} else {
CMP_UNIT_LUT[s[i as usize] as u64 as usize] as u64
}
} else {
0
};
let u_bucket: u64 = if neg {
10u64.wrapping_sub(u_raw)
} else {
10u64.wrapping_add(u_raw)
};
let low: u64 = if neg {
RDX_HUM_MID.wrapping_sub(mag)
} else {
RDX_HUM_MID.wrapping_add(mag)
};
(u_bucket << 59u64) | low
}

/// Always-inline fast path for common `-h` strings (`1..=8` leading digits, optional `.` and
/// `<= 4` fractional digits, optional 1-byte unit suffix), delegating everything else to `rdx_human_key_slow`.
#[inline(always)]
pub(crate) fn rdx_human_key(s: &[u8], fold: bool) -> u64 {
let n: u64 = s.len() as u64;
if n == 0 {
return (10u64 << 59u64) | RDX_HUM_MID;
}
let neg: bool = s[0] == b'-';
let mut i: u64 = if neg {
1
} else {
0
};
if i >= n {
return (10u64 << 59u64) | RDX_HUM_MID;
}
let c0: u8 = s[i as usize];
if c0 <= b'0' || c0 > b'9' {
return rdx_human_key_slow(s, fold);
}
let mut v: u64 = c0.wrapping_sub(b'0') as u64;
i = i.wrapping_add(1);
let ilim: u64 = if i.wrapping_add(7) < n {
i.wrapping_add(7)
} else {
n
};
while i < ilim {
let d: u8 = s[i as usize].wrapping_sub(b'0');
if d > 9 {
break;
}
v = v.wrapping_mul(10).wrapping_add(d as u64);
i = i.wrapping_add(1);
}
if i < n && key_is_digit(s[i as usize]) {
return rdx_human_key_slow(s, fold);
}
let mut frac: u64 = 0;
let mut fc: u64 = 0;
if i < n && s[i as usize] == b'.' {
i = i.wrapping_add(1);
let flim: u64 = if i.wrapping_add(4) < n {
i.wrapping_add(4)
} else {
n
};
while i < flim {
let d: u8 = s[i as usize].wrapping_sub(b'0');
if d > 9 {
break;
}
frac = frac.wrapping_mul(10).wrapping_add(d as u64);
fc = fc.wrapping_add(1);
i = i.wrapping_add(1);
}
if i < n && key_is_digit(s[i as usize]) {
return rdx_human_key_slow(s, fold);
}
}
let u_raw: u64 = if i < n {
if fold {
CMP_UNIT_LUT_FOLD[s[i as usize] as u64 as usize] as u64
} else {
CMP_UNIT_LUT[s[i as usize] as u64 as usize] as u64
}
} else {
0
};
let u_bucket: u64 = if neg {
10u64.wrapping_sub(u_raw)
} else {
10u64.wrapping_add(u_raw)
};
let mag: u64 = v.wrapping_mul(10_000).wrapping_add(frac.wrapping_mul(RDX_POW10_4[fc as usize])) << 1u64;
let low: u64 = if neg {
RDX_HUM_MID.wrapping_sub(mag)
} else {
RDX_HUM_MID.wrapping_add(mag)
};
(u_bucket << 59u64) | low
}
