//! `apps/bsort/radix/version.blood`.
use crate::*;

/// Builds the 256-byte code table for `rdx_version_ext`: `5` for `'~'`, `c` for ASCII letters,
/// `0` for ASCII digits (handled separately), and `128 + min(c, 127)` for all other bytes.
pub(crate) const fn rdx_build_ver_code() -> [u8; 256] {
let mut lut: [u8; 256] = [0u8; 256];
let mut i_next__: u64 = 0u64;
while i_next__ < 256 {
let i = i_next__;
i_next__ += 1;

let c: u8 = i as u8;
if key_is_digit(c) {
lut[i as usize] = 0;
} else if c == b'~' {
lut[i as usize] = 5;
} else if key_is_alpha(c) {
lut[i as usize] = c;
} else if c < 127 {
lut[i as usize] = 128u8.wrapping_add(c);
} else {
lut[i as usize] = 255;
}
}
lut
}

pub(crate) const RDX_VER_CODE: [u8; 256] = rdx_build_ver_code();

/// One window of GNU filevercmp's first pass plus `has_more` (`true` when additional
/// prefix bytes remain past `skip + 8`). Checks trailing extension runs directly from
/// `i` instead of rescanning from `0`.
pub(crate) fn rdx_version_ext(s: &[u8], skip: u64) -> (u64, bool) {
let n_in: u64 = s.len() as u64;
if n_in == 0 {
return (0, false);
}
let mut key: u64 = 0;
let mut pos: u64 = 0;
let mut i: u64 = 0;
if s[0] == b'.' {
if n_in == 1 {
return (1u64 << 56u64, false);
}
if n_in == 2 && s[1] == b'.' {
return (2u64 << 56u64, false);
}
if skip == 0 {
key = 3;
}
pos = 1;
i = 1;
}
if skip > u64::MAX.wrapping_sub(8) {
return (0x0606_0606_0606_0606, false);
}
rdx_version_ext_inner(s, skip, key, i, pos)
}

/// Shared window-packing loop for `rdx_version_0`, `rdx_version_ext`, and `rdx_version_ext_from`.
/// Callers must guarantee `start_i <= s.len()` and `skip <= std.u64.MAX - 8`.
#[inline(always)]
pub(crate) fn rdx_version_ext_inner(s: &[u8], skip: u64, key_init: u64, start_i: u64, start_pos: u64) -> (u64, bool) {
let stop: u64 = skip.wrapping_add(8);
let mut key: u64 = key_init;
let mut pos: u64 = start_pos;
let mut i: u64 = start_i;
let mut n: u64 = s.len() as u64;
let mut checked_to: u64 = start_i;
let mut saturated: bool = false;
let mut pending_hi: bool = false;
// Phase 1: fast-skip emitted positions strictly below `skip` without packing `key`.
while pos < skip && i < n {
let c: u8 = s[i as usize];
let code_u8: u8 = RDX_VER_CODE[c as u64 as usize];
if code_u8 > 0 && code_u8 < 128 {
pos = pos.wrapping_add(1);
i = i.wrapping_add(1);
} else if code_u8 == 0 {
if c == b'0' {
while i < n && s[i as usize] == b'0' {
i = i.wrapping_add(1);
}
}
let digits: u64 = i;
while i < n && key_is_digit(s[i as usize]) {
i = i.wrapping_add(1);
}
let len: u64 = i.wrapping_sub(digits);
pos = pos.wrapping_add(1);
if len >= 58 {
saturated = true;
break;
}
let pairs: u64 = len.wrapping_add(1) >> 1u64;
let need_skip: u64 = skip.wrapping_sub(pos);
if pairs <= need_skip {
pos = pos.wrapping_add(pairs);
} else {
pos = skip;
let mut j: u64 = digits.wrapping_add((need_skip << 1u64));
while j < i && pos < stop {
let mut pair: u64 = s[j as usize].wrapping_sub(b'0') as u64;
j = j.wrapping_add(1);
if j < i {
pair = pair.wrapping_mul(10).wrapping_add(s[j as usize].wrapping_sub(b'0') as u64);
j = j.wrapping_add(1);
}
key = (key << 8u64) | pair;
pos = pos.wrapping_add(1);
}
if j < i {
i = j;
}
}
} else {
if code_u8 == 174 && i >= checked_to && i.wrapping_add(1) < n {
let nc: u8 = RDX_VER_CODE[s[i.wrapping_add(1) as usize] as u64 as usize];
if nc > 0 && nc < 128 {
let mut k: u64 = i;
while k.wrapping_add(1) < n && s[k as usize] == b'.' && RDX_VER_CODE[s[k.wrapping_add(1) as usize] as u64 as usize] > 0 && RDX_VER_CODE[s[k.wrapping_add(1) as usize] as u64 as usize] < 128 {
k = k.wrapping_add(2);
while k < n && RDX_VER_CODE[s[k as usize] as u64 as usize] < 128 {
k = k.wrapping_add(1);
}
}
if k == n {
n = i;
break;
}
checked_to = k;
}
}
pos = pos.wrapping_add(1);
if code_u8 == 255 {
if pos == skip {
key = c as u64;
}
pos = pos.wrapping_add(1);
}
i = i.wrapping_add(1);
}
}
// Phase 2: pack `skip..stop` directly without per-byte `pos >= skip` checks.
if !saturated {
while pos < stop && i < n {
let c: u8 = s[i as usize];
let code_u8: u8 = RDX_VER_CODE[c as u64 as usize];
if code_u8 > 0 && code_u8 < 128 {
key = (key << 8u64) | code_u8 as u64;
pos = pos.wrapping_add(1);
i = i.wrapping_add(1);
} else if code_u8 == 0 {
if c == b'0' {
while i < n && s[i as usize] == b'0' {
i = i.wrapping_add(1);
}
}
let digits: u64 = i;
while i < n && key_is_digit(s[i as usize]) {
i = i.wrapping_add(1);
}
let len: u64 = i.wrapping_sub(digits);
key = (key << 8u64) | 6u64.wrapping_add(rdx_min(len, 58));
pos = pos.wrapping_add(1);
if len >= 58 {
saturated = true;
break;
}
if len == 0 {
continue;
}
if len <= 2 {
if pos < stop {
let pair: u64 = if len == 1 {
s[digits as usize].wrapping_sub(b'0') as u64
} else {
(s[digits as usize].wrapping_sub(b'0') as u64).wrapping_mul(10).wrapping_add(s[digits.wrapping_add(1) as usize].wrapping_sub(b'0') as u64)
};
key = (key << 8u64) | pair;
pos = pos.wrapping_add(1);
} else {
i = digits;
}
continue;
}
let mut j: u64 = digits;
while j < i && pos < stop {
let mut pair: u64 = s[j as usize].wrapping_sub(b'0') as u64;
j = j.wrapping_add(1);
if j < i {
pair = pair.wrapping_mul(10).wrapping_add(s[j as usize].wrapping_sub(b'0') as u64);
j = j.wrapping_add(1);
}
key = (key << 8u64) | pair;
pos = pos.wrapping_add(1);
}
if j < i {
i = j;
}
} else {
if code_u8 == 174 && i >= checked_to && i.wrapping_add(1) < n {
let nc: u8 = RDX_VER_CODE[s[i.wrapping_add(1) as usize] as u64 as usize];
if nc > 0 && nc < 128 {
let mut k: u64 = i;
while k.wrapping_add(1) < n && s[k as usize] == b'.' && RDX_VER_CODE[s[k.wrapping_add(1) as usize] as u64 as usize] > 0 && RDX_VER_CODE[s[k.wrapping_add(1) as usize] as u64 as usize] < 128 {
k = k.wrapping_add(2);
while k < n && RDX_VER_CODE[s[k as usize] as u64 as usize] < 128 {
k = k.wrapping_add(1);
}
}
if k == n {
n = i;
break;
}
checked_to = k;
}
}
let code: u64 = code_u8 as u64;
key = (key << 8u64) | code;
pos = pos.wrapping_add(1);
if code == 255 {
if pos < stop {
key = (key << 8u64) | c as u64;
pos = pos.wrapping_add(1);
} else {
pending_hi = true;
}
}
i = i.wrapping_add(1);
}
}
}
let has_more: bool = (!saturated && i < n) || pending_hi;
if pos < skip {
pos = skip;
}
let rem: u64 = stop.wrapping_sub(pos);
if rem >= 8 {
key = 0x0606_0606_0606_0606;
} else if rem > 0 {
let sh: u64 = rem.wrapping_mul(8);
key = key.wrapping_shl(sh as u32) | 0x0606_0606_0606_0606u64.wrapping_shr(64u64.wrapping_sub(sh) as u32);
}
(key, has_more)
}

/// One window of GNU filevercmp's first pass. A digit run emits its significant
/// length followed by digit pairs. End-of-name behaves like infinitely many
/// zero runs: `a0` ties `a`, and `a0~` still precedes it. Tildes precede both.
/// Suffixes are intentionally absent: only the exact second pass may order them.
/// `skip == 0` entry point of `rdx_version_ext` returning only the packed 64-bit word.
pub(crate) fn rdx_version_0(s: &[u8]) -> u64 {
let n_in: u64 = s.len() as u64;
if n_in == 0 {
return 0;
}
let mut key: u64 = 0;
let mut pos: u64 = 0;
let mut i: u64 = 0;
if s[0] == b'.' {
if n_in == 1 {
return 1u64 << 56u64;
}
if n_in == 2 && s[1] == b'.' {
return 2u64 << 56u64;
}
key = 3;
pos = 1;
i = 1;
}
let (k, _) = rdx_version_ext_inner(s, 0, key, i, pos);
k
}

/// Computes a safe token-boundary anchor `(anchor_i, anchor_pos)` with `anchor_pos <= skip`
/// inside non-dotfile `s`: any string `t` matching `s[0..anchor_i]` (and, when `anchor_i > 0`
/// and `s[anchor_i - 1] == '.'`, having a non-suffix byte `t[anchor_i]`) produces the exact
/// same `anchor_pos` leading version-key bytes. Returns `(0, 0)` when no safe anchor exists.
pub(crate) fn rdx_version_anchor(s: &[u8], skip: u64) -> (u64, u64) {
let n: u64 = s.len() as u64;
if n < 2 || skip == 0 || s[0] == b'.' {
return (0, 0);
}
let mut i: u64 = 0;
let mut pos: u64 = 0;
let mut checked_to: u64 = 0;
let mut best_i: u64 = 0;
let mut best_pos: u64 = 0;
while pos < skip && i < n {
let c: u8 = s[i as usize];
let code_u8: u8 = RDX_VER_CODE[c as u64 as usize];
if code_u8 == 0 {
if c == b'0' {
while i < n && s[i as usize] == b'0' {
i = i.wrapping_add(1);
}
}
let digits: u64 = i;
while i < n && key_is_digit(s[i as usize]) {
i = i.wrapping_add(1);
}
let len: u64 = i.wrapping_sub(digits);
pos = pos.wrapping_add(1);
if len >= 58 {
break;
}
pos = pos.wrapping_add(len.wrapping_add(1) >> 1u64);
if pos <= skip && i > checked_to && i < n {
best_i = i;
best_pos = pos;
}
} else {
if code_u8 == 174 && i >= checked_to && i.wrapping_add(1) < n {
let nc: u8 = RDX_VER_CODE[s[i.wrapping_add(1) as usize] as u64 as usize];
if nc > 0 && nc < 128 {
let mut k: u64 = i;
while k.wrapping_add(1) < n && s[k as usize] == b'.' && RDX_VER_CODE[s[k.wrapping_add(1) as usize] as u64 as usize] > 0 && RDX_VER_CODE[s[k.wrapping_add(1) as usize] as u64 as usize] < 128 {
k = k.wrapping_add(2);
while k < n && RDX_VER_CODE[s[k as usize] as u64 as usize] < 128 {
k = k.wrapping_add(1);
}
}
if k == n {
break;
}
checked_to = k;
}
}
pos = pos.wrapping_add(1);
if code_u8 == 255 {
pos = pos.wrapping_add(1);
}
i = i.wrapping_add(1);
if pos <= skip && i > checked_to && code_u8 != 255 {
best_i = i;
best_pos = pos;
}
}
}
(best_i, best_pos)
}

/// Resumes `rdx_version_ext` from a validated safe anchor `(start_i, start_pos)` with
/// `start_i <= s.len()` and `start_pos <= skip` (falls back to `rdx_version_ext` otherwise).
pub(crate) fn rdx_version_ext_from(s: &[u8], skip: u64, start_i: u64, start_pos: u64) -> (u64, bool) {
let n_in: u64 = s.len() as u64;
if start_i == 0 || start_i > n_in || start_pos > skip || skip > u64::MAX.wrapping_sub(8) {
return rdx_version_ext(s, skip);
}
rdx_version_ext_inner(s, skip, 0, start_i, start_pos)
}

#[inline]
pub(crate) fn rdx_version(s: &[u8], skip: u64) -> u64 {
if skip == 0 {
return rdx_version_0(s);
}
let (k, _) = rdx_version_ext(s, skip);
k
}

#[inline]
pub(crate) fn rdx_reverse(k: u64, reverse: bool) -> u64 {
if reverse {
k ^ u64::MAX
} else {
k
}
}

pub(crate) fn rdx_pack(s: &[u8], flags: KeyFlags, seed: u64, skip: u64, filter_buf: &mut Bytes) -> u64 {
let key: u64 = match flags.mode {
SortMode::Byte => rdx_text(s, flags, skip),
SortMode::Numeric => rdx_number_fast(s),
SortMode::GeneralNumeric => cmp_general_key(s).hi,
SortMode::HumanNumeric => rdx_human_key(s, flags.ignore_case),
SortMode::Version => {
if types_has_text_mods(flags) {
let _ = cmp_transform_into(s, flags, filter_buf);
rdx_version(filter_buf, skip)
} else {
rdx_version(s, skip)
}
},
SortMode::Month => cmp_month_val(s) as u64,
SortMode::Random => {
if types_has_text_mods(flags) {
cmp_filtered_hash(s, flags, seed)
} else {
rt::hash::wyhash(s, seed)
}
},
};
rdx_reverse(key, flags.reverse)
}

#[inline]
pub(crate) fn rdx_key(s: &[u8], plan: Primary, filter_buf: &mut Bytes) -> u64 {
if plan.plain {
return rdx_reverse(rdx_bytes(s), plan.spec.flags.reverse);
}
rdx_pack(rdx_span(s, plan), plan.spec.flags, plan.seed, 0, filter_buf)
}

/// A stripe starts as a delimiter-aligned slice of the input. After transposing
/// local histograms it covers a contiguous *key* interval instead. No key can
/// straddle two destination stripes, so they can be finished independently.
#[derive(Debug)]
pub(crate) struct Stripe {
pub(crate) rows: Vec<LineRec>,
pub(crate) ends: Vec<u64>,
pub(crate) min: u64,
pub(crate) max: u64,
pub(crate) has_nul: bool,
pub(crate) all_le8: bool,
}

pub(crate) fn rdx_empty() -> Stripe {
Stripe { rows: Vec::new(), ends: Vec::new(), min: u64::MAX, max: 0, has_nul: true, all_le8: false }
}

/// Allocates `count` empty stripes initialized through `rdx_empty`.
pub(crate) fn rdx_empty_stripes(count: u64) -> Vec<Stripe> {
let mut out: Vec<Stripe> = Vec::with_capacity(count as usize);
for _i in 0..count {
out.push(rdx_empty());
}
out
}

/// Exact sizing matters on both short records and inputs with a long first
/// record. Reuse `std.bytes.count_byte`'s vectorized lane accumulator.
#[inline]
pub(crate) fn rdx_count(data: &[u8], delim: u8) -> u64 {
if data.is_empty() {
return 0;
}
let n = rt::bytes::count_byte(data, delim);
if data[data.len() - 1] == delim {
n
} else {
n + 1
}
}

/// Estimates record count from four 4 KiB windows (with 12.5% headroom, exact for
/// `<= 64 KiB`, clamped to `data.len()`) to skip a redundant full-file delimiter scan
/// only when `rdx_can_skip_count` holds.
pub(crate) fn rdx_estimate_lines(data: &[u8], delim: u8) -> u64 {
let dn: u64 = data.len() as u64;
if dn <= 65_536 {
return rdx_count(data, delim);
}
let span: u64 = dn.wrapping_sub(4096);
let step: u64 = span / 3;
let hits: u64 = rt::bytes::count_byte(&data[..4096], delim).wrapping_add(rt::bytes::count_byte(&data[step as usize..step.wrapping_add(4096) as usize], delim)).wrapping_add(rt::bytes::count_byte(&data[step.wrapping_mul(2) as usize..step.wrapping_mul(2).wrapping_add(4096) as usize], delim)).wrapping_add(rt::bytes::count_byte(&data[span as usize..dn as usize], delim));
if hits == 0 {
return 256;
}
let est: u64 = hits.wrapping_mul((dn >> 14u64)).wrapping_add((hits.wrapping_mul((dn & 16_383)) >> 14u64));
let e8: u64 = est.wrapping_add((est >> 3u64));
if e8 < est || e8 > dn.wrapping_sub(128) {
dn
} else {
e8.wrapping_add(128)
}
}

#[inline]
pub(crate) fn rdx_record(data: &[u8], lo: u64, hi: u64, plan: Primary, filter_buf: &mut Bytes) -> LineRec {
let key = rdx_key(&data[lo as usize..hi as usize], plan, filter_buf);
LineRec { key, off: lo as u32, len: hi.wrapping_sub(lo) as u32 }
}
