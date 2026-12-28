//! `apps/blood-sd/class.blood`.
use crate::*;

pub(crate) fn fast_class_spare_max(n: u64, repl_len: u64) -> Option<u64> {
if n == 0 {
return Some(0);
}
if repl_len <= 1 {
return if n <= heme_regex::FAST_SPARE_LIMIT {
Some(n)
} else {
None
};
}
let cap_lim = heme_regex::fast_lit_spare_cap_lim(n);
if n >= cap_lim {
return None;
}
let max_runs: u64 = n.wrapping_add(1) / 2;
let extra: u64 = repl_len.wrapping_sub(1);
if extra > cap_lim.wrapping_sub(n) / max_runs {
None
} else {
Some(n.wrapping_add(max_runs.wrapping_mul(extra)))
}
}

#[inline(always)]
pub(crate) fn fast_range_mask64(data: &[u8], at: u64, lo_v: U8x32, span: u8) -> u64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let m0: u32 = (U8x32::load(w0_, 0) - lo_v).le(U8x32::splat(span)).bitmask();
let m1: u32 = (U8x32::load(w0_, 32) - lo_v).le(U8x32::splat(span)).bitmask();
m0 as u64 | ((m1 as u64) << 32u64)
}

#[inline(always)]
pub(crate) fn fast_class_walk_dst(input: &[u8], rv: U8x32, rlen: u64, mask: u64, at: u64, emit_pos: u64, count: u64, wp_in: u64, dst: &mut [u8]) -> (u64, u64, u64, bool) {
let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
let mut emit: u64 = emit_pos;
let mut cnt: u64 = count;
let mut wp: u64 = wp_in;
let mut m: u64 = mask;
while m != 0 {
let tz: u64 = m.trailing_zeros() as u64;
let start: u64 = at.wrapping_add(tz);
wp = write_gap_and_repl32(dst, wp, input, emit, start.wrapping_sub(emit), rv, rlen);
cnt = cnt.wrapping_add(1);
let z: u64 = (!m) & all.wrapping_shl(tz as u32);
if z == 0 {
return (start, cnt, wp, true);
}
let rel: u64 = z.trailing_zeros() as u64;
emit = at.wrapping_add(rel);
m = m & all.wrapping_shl(rel as u32);
}
(emit, cnt, wp, false)
}

/// Shared 64-byte SIMD + scalar-tail traversal replacing contiguous byte-class runs into `dst`.
/// Callers pass `start_at <= input.len` and a pre-sized `dst` from `fast_class_spare_max`.
#[inline(always)]
pub(crate) fn fast_class_replace_dst(input: &[u8], start_at: u64, rv: U8x32, rlen: u64, dst: &mut [u8], mut mask64: impl FnMut(&[u8], u64) -> u64, mut has_byte: impl FnMut(u8) -> bool) -> (u64, u64) {
let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
let n: u64 = input.len() as u64;
let mut at: u64 = start_at;
let mut emit_pos: u64 = 0;
let mut cnt: u64 = 0;
let mut wp: u64 = 0;
let mut in_run: bool = false;
while n.wrapping_sub(at) >= 64 {
let m: u64 = mask64(input, at);
if in_run {
if m == all {
at = at.wrapping_add(64);
continue;
}
let rel_end: u64 = (!m).trailing_zeros() as u64;
emit_pos = at.wrapping_add(rel_end);
in_run = false;
let rest: u64 = m & all.wrapping_shl(rel_end as u32);
if rest != 0 {
let (e, c, w2, r) = fast_class_walk_dst(input, rv, rlen, rest, at, emit_pos, cnt, wp, dst);
emit_pos = e;
cnt = c;
wp = w2;
in_run = r;
}
at = at.wrapping_add(64);
continue;
}
if m == 0 {
at = at.wrapping_add(64);
continue;
}
let (e2, c2, w3, r2) = fast_class_walk_dst(input, rv, rlen, m, at, emit_pos, cnt, wp, dst);
emit_pos = e2;
cnt = c2;
wp = w3;
in_run = r2;
at = at.wrapping_add(64);
}
while at < n {
let cls: bool = has_byte(input[at as usize]);
if !in_run {
if cls {
wp = write_gap_and_repl32(dst, wp, input, emit_pos, at.wrapping_sub(emit_pos), rv, rlen);
cnt = cnt.wrapping_add(1);
emit_pos = at;
in_run = true;
}
} else if !cls {
emit_pos = at;
in_run = false;
}
at = at.wrapping_add(1);
}
if in_run {
emit_pos = n;
}
wp = write_slice32(dst, wp, input, emit_pos, n.wrapping_sub(emit_pos));
(cnt, wp)
}

#[cold]
pub(crate) fn replace_class_slow(input: &[u8], start_at: u64, repl: &str, max_repl: u64, out: &mut Bytes, mut has_byte: impl FnMut(u8) -> bool) -> u64 {
let n: u64 = input.len() as u64;
let mut i: u64 = start_at;
let mut emit_pos: u64 = 0;
let mut cnt: u64 = 0;
while i < n && (max_repl == 0 || cnt < max_repl) {
if !has_byte(input[i as usize]) {
i = i.wrapping_add(1);
continue;
}
let start: u64 = i;
i = i.wrapping_add(1);
while i < n && has_byte(input[i as usize]) {
i = i.wrapping_add(1);
}
if cnt == 0 {
out.clear();
bytes_reserve(out, n);
}
rt::push_bytes(out, &input[emit_pos as usize..start as usize]);
rt::push_bytes(out, repl.as_bytes());
emit_pos = i;
cnt = cnt.wrapping_add(1);
}
if cnt > 0 {
rt::push_bytes(out, &input[emit_pos as usize..n as usize]);
}
cnt
}

pub(crate) fn collect_class_spans(input: &[u8], max_repl: u64, mut has_byte: impl FnMut(u8) -> bool) -> Vec<heme_regex::Span> {
let mut spans: Vec<heme_regex::Span> = Vec::new();
let mut i: u64 = 0;
while i < input.len() as u64 && (max_repl == 0 || (spans.len() as u64) < max_repl) {
if has_byte(input[i as usize]) {
let start: u64 = i;
i = i + 1;
while i < input.len() as u64 && has_byte(input[i as usize]) {
i = i + 1;
}
spans.push(heme_regex::Span { lo: start, hi: i });
} else {
i = i + 1;
}
}
spans
}

pub(crate) fn replace_class_range_buf(input: &[u8], lo: u8, hi: u8, repl: &str, max_repl: u64, out: &mut Bytes) -> (u64, u64) {
if lo > hi {
return (0, 0);
}
let n: u64 = input.len() as u64;
let lo_v: U8x32 = U8x32::splat(lo);
let span: u8 = hi.wrapping_sub(lo);
let mut at: u64 = 0;
let mut found: bool = false;
if n >= 128 {
let lim128: u64 = n.wrapping_sub(128);
while at <= lim128 {
let w = &input[at as usize..at.wrapping_add(128) as usize];
let w1_: &[_; 128] = rt::window(w, 0);
let m0: M8x32 = (U8x32::load(w1_, 0) - lo_v).le(U8x32::splat(span));
let m1: M8x32 = (U8x32::load(w1_, 32) - lo_v).le(U8x32::splat(span));
let m2: M8x32 = (U8x32::load(w1_, 64) - lo_v).le(U8x32::splat(span));
let m3: M8x32 = (U8x32::load(w1_, 96) - lo_v).le(U8x32::splat(span));
if ((m0 | m1) | (m2 | m3)).any() {
found = true;
break;
}
at = at.wrapping_add(128);
}
}
if !found {
while at < n {
let b: u8 = input[at as usize];
if b >= lo && b <= hi {
found = true;
break;
}
at = at.wrapping_add(1);
}
}
if !found {
return (0, 0);
}
if max_repl == 0 && repl.len() <= 32 && let Some(max_add) = fast_class_spare_max(n, repl.len() as u64) {
ensure_out_buf(out, max_add);
let dst = &mut out[..];
let rv: U8x32 = U8x32::load_tail(repl.as_bytes(), 0, 0);
return fast_class_replace_dst(input, at, rv, repl.len() as u64, dst, |d, pos| fast_range_mask64(d, pos, lo_v, span), |b| b >= lo && b <= hi);
}
let cnt: u64 = replace_class_slow(input, at, repl, max_repl, out, |b| b >= lo && b <= hi);
(cnt, if cnt > 0 {
out.len() as u64
} else {
0
})
}

/// Replaces contiguous ASCII runs `[lo-hi]+` with `repl` via 2x `u8x32` bitmasks.
/// Leaves `out` untouched when `count == 0`.
pub fn replace_class_range_into(input: &[u8], lo: u8, hi: u8, repl: &str, max_repl: u64, out: &mut Bytes) -> u64 {
let (cnt, written) = replace_class_range_buf(input, lo, hi, repl, max_repl, out);
if cnt > 0 {
out.truncate(written as usize);
}
cnt
}

#[inline]
pub(crate) fn ascii_bits_swizzle_luts(bits_lo: u64, bits_hi: u64) -> (U8x32, U8x32) {
let mut lo_tbl: [u8; 16] = [0u8; 16];
let mut b: u64 = 0;
while b < 64 {
if (bits_lo.wrapping_shr(b as u32) & 1) != 0 {
let ln: u64 = b & 15;
lo_tbl[ln as usize] = lo_tbl[ln as usize] | 1u8.wrapping_shl((b >> 4u64) as u8 as u32);
}
if (bits_hi.wrapping_shr(b as u32) & 1) != 0 {
let c: u64 = b.wrapping_add(64);
let ln: u64 = c & 15;
lo_tbl[ln as usize] = lo_tbl[ln as usize] | 1u8.wrapping_shl((c >> 4u64) as u8 as u32);
}
b = b.wrapping_add(1);
}
let hi_tbl: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
(U8x32::from_array(rt::bytes::repeat_lut16_to_32(lo_tbl)), U8x32::from_array(rt::bytes::repeat_lut16_to_32(hi_tbl)))
}

#[inline(always)]
pub(crate) fn fast_ascii_class_mask64(data: &[u8], at: u64, lo_v: U8x32, hi_v: U8x32, mask_f: U8x32, sh4: U8x32) -> u64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w2_: &[_; 64] = rt::window(w, 0);
let v0: U8x32 = U8x32::load(w2_, 0);
let v1: U8x32 = U8x32::load(w2_, 32);
let h0: U8x32 = lo_v.swizzle(v0 & mask_f) & hi_v.swizzle(v0 >> sh4);
let h1: U8x32 = lo_v.swizzle(v1 & mask_f) & hi_v.swizzle(v1 >> sh4);
let m0: u32 = !h0.eq(U8x32::splat(0u8)).bitmask();
let m1: u32 = !h1.eq(U8x32::splat(0u8)).bitmask();
m0 as u64 | ((m1 as u64) << 32u64)
}

pub(crate) fn replace_class_ascii_buf(input: &[u8], bits_lo: u64, bits_hi: u64, repl: &str, max_repl: u64, out: &mut Bytes) -> (u64, u64) {
let n: u64 = input.len() as u64;
if n == 0 {
return (0, 0);
}
let (lo_v, hi_v) = ascii_bits_swizzle_luts(bits_lo, bits_hi);
let mask_f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let mut at: u64 = 0;
let mut found: bool = false;
while n.wrapping_sub(at) >= 64 {
if fast_ascii_class_mask64(input, at, lo_v, hi_v, mask_f, sh4) != 0 {
found = true;
break;
}
at = at.wrapping_add(64);
}
if !found {
while at < n {
if ascii_bits_has(bits_lo, bits_hi, input[at as usize]) {
found = true;
break;
}
at = at.wrapping_add(1);
}
}
if !found {
return (0, 0);
}
if max_repl == 0 && repl.len() <= 32 && let Some(max_add) = fast_class_spare_max(n, repl.len() as u64) {
ensure_out_buf(out, max_add);
let dst = &mut out[..];
let rv: U8x32 = U8x32::load_tail(repl.as_bytes(), 0, 0);
return fast_class_replace_dst(input, at, rv, repl.len() as u64, dst, |d, pos| fast_ascii_class_mask64(d, pos, lo_v, hi_v, mask_f, sh4), |b| ascii_bits_has(bits_lo, bits_hi, b));
}
let cnt: u64 = replace_class_slow(input, at, repl, max_repl, out, |b| ascii_bits_has(bits_lo, bits_hi, b));
(cnt, if cnt > 0 {
out.len() as u64
} else {
0
})
}

pub(crate) fn replace_class_ascii_into(input: &[u8], bits_lo: u64, bits_hi: u64, repl: &str, max_repl: u64, out: &mut Bytes) -> u64 {
let (cnt, written) = replace_class_ascii_buf(input, bits_lo, bits_hi, repl, max_repl, out);
if cnt > 0 {
out.truncate(written as usize);
}
cnt
}
