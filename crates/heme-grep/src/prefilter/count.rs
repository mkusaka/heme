//! `apps/bgrep/prefilter/count.blood`.
use crate::*;

/// Combines one 64-byte newline mask and exact match-start mask via carry-propagating unsigned
/// subtraction. Because the needle contains no newline, the masks are disjoint: each match starts
/// a borrow cleared only by the next newline, leaving only the first match per line set in
/// `d2 & match_mask`. `borrow` (`0` or `1`) carries across 64-byte boundaries.
#[inline(always)]
pub(crate) fn accum_line_mask(nl_mask: u64, match_mask: u64, borrow: &mut u64) -> u64 {
let d1: u64 = nl_mask.wrapping_sub(match_mask);
let b1: u64 = if nl_mask < match_mask {
1
} else {
0
};
let d2: u64 = d1.wrapping_sub(*borrow);
*borrow = b1 | (if d1 < *borrow {
1
} else {
0
});
(d2 & match_mask).count_ones() as u64
}

#[inline]
pub(crate) fn sum_u8x32(v: U8x32) -> u64 {
let arr: [u8; 32] = v.to_array();
let mut s: u64 = 0;
let mut i: u64 = 0;
while i < 32 {
s = s.wrapping_add(arr[i as usize] as u64);
i = i.wrapping_add(1);
}
s
}

/// AVX2 256-byte/iter byte counter accumulating 8 `u8x32` lane vectors for up to 255 iterations
/// (65,280 bytes) before widening, amortizing horizontal reductions over large slices.
pub fn count_byte_avx2(data: &[u8], c: u8) -> u64 {
let n: u64 = data.len() as u64;
let mut at: u64 = 0;
let mut total: u64 = 0;
if n < 32 {
while at < n {
if data[at as usize] == c {
total = total.wrapping_add(1);
}
at = at.wrapping_add(1);
}
return total;
}
let vc: U8x32 = U8x32::splat(c);
if n >= 8192 {
let vzero: U8x32 = U8x32::splat(0);
let vone: U8x32 = U8x32::splat(1);
while n.wrapping_sub(at) >= 256 {
let rem_steps: u64 = n.wrapping_sub(at) >> 8u64;
let steps: u64 = if rem_steps < 255 {
rem_steps
} else {
255
};
let span: u64 = steps << 8u64;
let blk = &data[at as usize..at.wrapping_add(span) as usize];
let blen: u64 = blk.len() as u64;
if blen >= 256 {
let mut acc0: U8x32 = vzero;
let mut acc1: U8x32 = vzero;
let mut acc2: U8x32 = vzero;
let mut acc3: U8x32 = vzero;
let mut acc4: U8x32 = vzero;
let mut acc5: U8x32 = vzero;
let mut acc6: U8x32 = vzero;
let mut acc7: U8x32 = vzero;
let mut j: u64 = 0;
let limit256: u64 = blen.wrapping_sub(256);
while j <= limit256 {
let w0_: &[_; 256] = rt::window(blk, j);
acc0 = acc0 + U8x32::load(w0_, 0).eq(vc).select(vone, vzero);
acc1 = acc1 + U8x32::load(w0_, 32).eq(vc).select(vone, vzero);
acc2 = acc2 + U8x32::load(w0_, 64).eq(vc).select(vone, vzero);
acc3 = acc3 + U8x32::load(w0_, 96).eq(vc).select(vone, vzero);
acc4 = acc4 + U8x32::load(w0_, 128).eq(vc).select(vone, vzero);
acc5 = acc5 + U8x32::load(w0_, 160).eq(vc).select(vone, vzero);
acc6 = acc6 + U8x32::load(w0_, 192).eq(vc).select(vone, vzero);
acc7 = acc7 + U8x32::load(w0_, 224).eq(vc).select(vone, vzero);
j = j.wrapping_add(256);
}
total = total.wrapping_add(sum_u8x32(acc0).wrapping_add(sum_u8x32(acc1)).wrapping_add(sum_u8x32(acc2)).wrapping_add(sum_u8x32(acc3)));
total = total.wrapping_add(sum_u8x32(acc4).wrapping_add(sum_u8x32(acc5)).wrapping_add(sum_u8x32(acc6)).wrapping_add(sum_u8x32(acc7)));
}
at = at.wrapping_add(span);
}
}
if n >= 64 && at <= n.wrapping_sub(64) {
let limit64: u64 = n.wrapping_sub(64);
while at <= limit64 {
let w1_: &[_; 64] = rt::window(data, at);
let m0: u32 = U8x32::load(w1_, 0).eq(vc).bitmask();
let m1: u32 = U8x32::load(w1_, 32).eq(vc).bitmask();
total = total.wrapping_add((m0 as u64 | ((m1 as u64) << 32u64)).count_ones() as u64);
at = at.wrapping_add(64);
}
}
if n.wrapping_sub(at) >= 32 {
total = total.wrapping_add(U8x32::load(data, at as usize).eq(vc).bitmask().count_ones() as u32 as u64);
at = at.wrapping_add(32);
}
if at < n {
let base: u64 = n.wrapping_sub(32);
let m: u64 = U8x32::load(data, base as usize).eq(vc).bitmask() as u64;
total = total.wrapping_add(m.wrapping_shr(at.wrapping_sub(base) as u32).count_ones() as u64);
}
total
}

#[inline(always)]
pub(crate) fn clear_borrow_nl64(s0: &[u8], at: u64, vnl: U8x32) -> u64 {
assert!(at <= s0.len() as u64 && (s0.len() as u64).wrapping_sub(at) >= 64);
if (U8x32::load(s0, at as usize).eq(vnl) | U8x32::load(s0, at.wrapping_add(32) as usize).eq(vnl)).any() {
0
} else {
1
}
}

#[inline(always)]
pub(crate) fn nl_mask64_32(s: &[u8], at: u64, vnl: U8x32) -> u64 {
assert!(at <= s.len() as u64 && (s.len() as u64).wrapping_sub(at) >= 64);
let w2_: &[_; 64] = rt::window(s, at);
let m0: u32 = U8x32::load(w2_, 0).eq(vnl).bitmask();
let m1: u32 = U8x32::load(w2_, 32).eq(vnl).bitmask();
m0 as u64 | ((m1 as u64) << 32u64)
}

#[inline(always)]
pub(crate) fn begin_cand_borrow(cand: u64, nl_m: u64, borrow: &mut u64) -> u64 {
if *borrow == 0 {
cand
} else if nl_m == 0 {
0
} else {
*borrow = 0;
let cursor: u64 = (nl_m.trailing_zeros() as u64).wrapping_add(1);
if cursor >= 64 {
0
} else {
cand & 0xffff_ffff_ffff_ffffu64.wrapping_shl(cursor as u32)
}
}
}

#[inline(always)]
pub(crate) fn advance_after_match(rem: u64, bit: u64, nl_m: u64, borrow: &mut u64) -> u64 {
let after: u64 = if bit.wrapping_add(1) >= 64 {
0
} else {
nl_m.wrapping_shr(bit.wrapping_add(1) as u32)
};
if after == 0 {
*borrow = 1;
return 0;
}
let next_start: u64 = bit.wrapping_add(2).wrapping_add(after.trailing_zeros() as u64);
if next_start >= 64 {
0
} else {
rem & 0xffff_ffff_ffff_ffffu64.wrapping_shl(next_start as u32)
}
}

#[inline(always)]
pub(crate) fn accum_cand64_u32(s0: &[u8], d_hi: &[u8], data: &[u8], at: u64, cand: u64, vnl: U8x32, n_lo: u32, n_hi: u32, borrow: &mut u64) -> u64 {
assert!(at <= s0.len() as u64 && (s0.len() as u64).wrapping_sub(at) >= 64 && at <= data.len() as u64 && (data.len() as u64).wrapping_sub(at) >= 67 && at <= d_hi.len() as u64 && (d_hi.len() as u64).wrapping_sub(at) >= 67);
let nl_m: u64 = nl_mask64_32(s0, at, vnl);
let mut rem: u64 = begin_cand_borrow(cand, nl_m, borrow);
let mut hits: u64 = 0;
while rem != 0 {
let bit: u64 = rem.trailing_zeros() as u64;
let pos: u64 = at.wrapping_add(bit);
if load_u32_le(data, pos) == n_lo && load_u32_le(d_hi, pos) == n_hi {
hits = hits.wrapping_add(1);
rem = advance_after_match(rem, bit, nl_m, borrow);
} else {
rem = rem & rem.wrapping_sub(1);
}
}
hits
}

#[inline(always)]
pub(crate) fn accum_cand64_u64(s0: &[u8], d_hi: &[u8], data: &[u8], at: u64, cand: u64, vnl: U8x32, n_lo: u64, n_hi: u64, borrow: &mut u64) -> u64 {
assert!(at <= s0.len() as u64 && (s0.len() as u64).wrapping_sub(at) >= 64 && at <= data.len() as u64 && (data.len() as u64).wrapping_sub(at) >= 71 && at <= d_hi.len() as u64 && (d_hi.len() as u64).wrapping_sub(at) >= 71);
let nl_m: u64 = nl_mask64_32(s0, at, vnl);
let mut rem: u64 = begin_cand_borrow(cand, nl_m, borrow);
let mut hits: u64 = 0;
while rem != 0 {
let bit: u64 = rem.trailing_zeros() as u64;
let pos: u64 = at.wrapping_add(bit);
if load_u64_le(data, pos) == n_lo && load_u64_le(d_hi, pos) == n_hi {
hits = hits.wrapping_add(1);
rem = advance_after_match(rem, bit, nl_m, borrow);
} else {
rem = rem & rem.wrapping_sub(1);
}
}
hits
}

pub(crate) fn accum_cand64_long(s0: &[u8], data: &[u8], at: u64, cand: u64, needle: &[u8], borrow: &mut u64) -> u64 {
assert!(at <= s0.len() as u64 && (s0.len() as u64).wrapping_sub(at) >= 64);
let vnl: U8x32 = U8x32::splat(NL);
let nl_m: u64 = nl_mask64_32(s0, at, vnl);
let mut rem: u64 = begin_cand_borrow(cand, nl_m, borrow);
let mut hits: u64 = 0;
while rem != 0 {
let bit: u64 = rem.trailing_zeros() as u64;
if lit_holds_long(data, at.wrapping_add(bit), needle) {
hits = hits.wrapping_add(1);
rem = advance_after_match(rem, bit, nl_m, borrow);
} else {
rem = rem & rem.wrapping_sub(1);
}
}
hits
}

/// Shared scalar tail for [[count_literal_lines_simd]] tiers once `< 64` start positions remain.
#[inline]
pub(crate) fn count_lit_tail(data: &[u8], needle: &[u8], at_in: u64, starts: u64, borrow_in: u64) -> u64 {
let m: u64 = needle.len() as u64;
let n: u64 = data.len() as u64;
if m == 0 || n < m {
return 0;
}
let lim: u64 = n.wrapping_sub(m).wrapping_add(1);
let stop: u64 = if starts < lim {
starts
} else {
lim
};
let mut at: u64 = at_in;
let mut borrow: u64 = if borrow_in != 0 {
1
} else {
0
};
let mut count: u64 = 0;
while at < stop {
if data[at as usize] == NL {
borrow = 0;
} else if borrow == 0 && lit_holds(data, at, needle) {
count = count.wrapping_add(1);
borrow = 1;
}
at = at.wrapping_add(1);
}
count
}

#[inline]
pub(crate) fn count_lit_rare_prefix_inner(data: &[u8], needle: &[u8], k1: u64, c1: u8, m1: u8, fold: bool) -> (u64, u64) {
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 || n < m || k1 >= m || (needle[k1 as usize] | m1) != c1 || c1 == NL {
return (0, 0);
}
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
if starts < 256 {
return (0, 0);
}
let a = &data[k1 as usize..k1.wrapping_add(starts) as usize];
if a.len() as u64 != starts {
return (0, 0);
}
let mut at: u64 = 0;
let mut count: u64 = 0;
let mut events: u64 = 0;
let shift: u64 = if m == 1 {
10
} else {
11
};
while at < starts {
let hit: u64 = if fold {
next_fold_byte_hit256(a, at, c1, m1)
} else {
next_byte_hit256(a, at, c1)
};
if hit >= starts {
return (count, starts);
}
events = events.wrapping_add(1);
let matched: bool = if m == 1 {
true
} else if fold {
fold_holds(data, hit, needle)
} else {
lit_holds(data, hit, needle)
};
if matched {
count = count.wrapping_add(1);
let nl: u64 = rt::bytes::find_byte(data, hit.wrapping_add(m), n, NL);
if nl >= n || nl.wrapping_add(1) >= starts {
return (count, starts);
}
at = nl.wrapping_add(1);
} else {
at = hit.wrapping_add(1);
}
if events >= 4 && at.wrapping_shr(shift as u32) < events {
return (count, at);
}
}
(count, starts)
}

/// Adaptive 256-byte/iter rare-byte prefix counter reusing [[next_byte_hit256]].
/// Returns `(matched_lines, next_at)` where `next_at` always starts an unmatched line (`borrow == 0`),
/// or `starts` when the entire slice was consumed. Bails back to the 128-byte/iter SIMD borrow tier
/// once hit/false-positive density exceeds 1 per 1 KiB (`m == 1`) or 1 per 2 KiB (`m >= 2`).
pub(crate) fn count_lit_rare_prefix(data: &[u8], needle: &[u8], k1: u64, c1: u8) -> (u64, u64) {
count_lit_rare_prefix_inner(data, needle, k1, c1, 0, false)
}

pub(crate) fn count_lit_m1(data: &[u8], needle: &[u8], b0: u8) -> u64 {
let n: u64 = data.len() as u64;
if n == 0 || needle.len() != 1 || needle[0] != b0 {
return 0;
}
let mut at: u64 = 0;
let mut count: u64 = 0;
let mut borrow: u64 = 0;
let vnl: U8x32 = U8x32::splat(NL);
let vc0: U8x32 = U8x32::splat(b0);
let s0 = &data[..n as usize];
if n >= 64 && s0.len() as u64 == n {
if n >= 128 {
let limit128: u64 = n.wrapping_sub(128);
while at <= limit128 {
let w3_: &[_; 128] = rt::window(s0, at);
let v0: U8x32 = U8x32::load(w3_, 0);
let v1: U8x32 = U8x32::load(w3_, 32);
let v2: U8x32 = U8x32::load(w3_, 64);
let v3: U8x32 = U8x32::load(w3_, 96);
let h0: M8x32 = v0.eq(vc0);
let h1: M8x32 = v1.eq(vc0);
let h2: M8x32 = v2.eq(vc0);
let h3: M8x32 = v3.eq(vc0);
if ((h0 | h1) | (h2 | h3)).any() {
let mm0: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if mm0 != 0 {
let nl0: u64 = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
count = count.wrapping_add(accum_line_mask(nl0, mm0, &mut borrow));
} else if borrow != 0 {
if (v0.eq(vnl) | v1.eq(vnl)).any() {
borrow = 0;
}
}
let mm1: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
if mm1 != 0 {
let nl1: u64 = v2.eq(vnl).bitmask() as u64 | ((v3.eq(vnl).bitmask() as u64) << 32u64);
count = count.wrapping_add(accum_line_mask(nl1, mm1, &mut borrow));
} else if borrow != 0 {
if (v2.eq(vnl) | v3.eq(vnl)).any() {
borrow = 0;
}
}
} else if borrow != 0 {
if ((v0.eq(vnl) | v1.eq(vnl)) | (v2.eq(vnl) | v3.eq(vnl))).any() {
borrow = 0;
}
}
at = at.wrapping_add(128);
}
}
let limit64: u64 = n.wrapping_sub(64);
while at <= limit64 {
let w4_: &[_; 64] = rt::window(s0, at);
let v0: U8x32 = U8x32::load(w4_, 0);
let v1: U8x32 = U8x32::load(w4_, 32);
let h0: M8x32 = v0.eq(vc0);
let h1: M8x32 = v1.eq(vc0);
if (h0 | h1).any() || borrow != 0 {
let mm: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
let nl: u64 = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
count = count.wrapping_add(accum_line_mask(nl, mm, &mut borrow));
}
at = at.wrapping_add(64);
}
}
count.wrapping_add(count_lit_tail(data, needle, at, n, borrow))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LitSmallSpec {
pub k1: u64,
pub k2: u64,
pub kr1: u64,
pub kr2: u64,
pub b1: u8,
pub b2: u8,
pub extra: u8,
}

#[inline(always)]
pub(crate) fn step_lit_half64(s0: &[u8], at: u64, mm: u64, borrow: &mut u64) -> u64 {
let vnl: U8x32 = U8x32::splat(NL);
if mm != 0 {
accum_line_mask(nl_mask64_32(s0, at, vnl), mm, borrow)
} else if *borrow != 0 {
*borrow = clear_borrow_nl64(s0, at, vnl);
0
} else {
0
}
}

#[inline(always)]
pub(crate) fn refine_lit_mask64(sr1: &[u8], sr2: &[u8], at: u64, h0: M8x32, h1: M8x32, spec: LitSmallSpec) -> u64 {
if !(h0 | h1).any() {
return 0;
}
let mut m0: M8x32 = h0;
let mut m1: M8x32 = h1;
if spec.extra >= 1 {
let vcr1: U8x32 = U8x32::splat(spec.b1);
let w5_: &[_; 64] = rt::window(sr1, at);
m0 = m0 & U8x32::load(w5_, 0).eq(vcr1);
m1 = m1 & U8x32::load(w5_, 32).eq(vcr1);
}
if spec.extra >= 2 {
let vcr2: U8x32 = U8x32::splat(spec.b2);
let w6_: &[_; 64] = rt::window(sr2, at);
m0 = m0 & U8x32::load(w6_, 0).eq(vcr2);
m1 = m1 & U8x32::load(w6_, 32).eq(vcr2);
}
m0.bitmask() as u64 | ((m1.bitmask() as u64) << 32u64)
}

#[inline(always)]
pub(crate) fn count_lit_pair_small(data: &[u8], needle: &[u8], spec: LitSmallSpec) -> u64 {
let starts: u64 = (data.len() as u64).wrapping_sub((needle.len() as u64).wrapping_sub(1));
let mut at: u64 = 0;
let mut count: u64 = 0;
let mut borrow: u64 = 0;
let s0 = &data[..starts as usize];
let sa = &data[spec.k1 as usize..spec.k1.wrapping_add(starts) as usize];
let sb = &data[spec.k2 as usize..spec.k2.wrapping_add(starts) as usize];
let sr1 = &data[spec.kr1 as usize..spec.kr1.wrapping_add(starts) as usize];
let sr2 = &data[spec.kr2 as usize..spec.kr2.wrapping_add(starts) as usize];
if starts >= 64 && s0.len() as u64 == starts && sa.len() as u64 == starts && sb.len() as u64 == starts && sr1.len() as u64 == starts && sr2.len() as u64 == starts {
let vca: U8x32 = U8x32::splat(needle[spec.k1 as usize]);
let vcb: U8x32 = U8x32::splat(needle[spec.k2 as usize]);
if starts >= 128 {
let limit128: u64 = starts.wrapping_sub(128);
while at <= limit128 {
let w7_: &[_; 128] = rt::window(sa, at);
let w8_: &[_; 128] = rt::window(sb, at);
let h0: M8x32 = U8x32::load(w7_, 0).eq(vca) & U8x32::load(w8_, 0).eq(vcb);
let h1: M8x32 = U8x32::load(w7_, 32).eq(vca) & U8x32::load(w8_, 32).eq(vcb);
let h2: M8x32 = U8x32::load(w7_, 64).eq(vca) & U8x32::load(w8_, 64).eq(vcb);
let h3: M8x32 = U8x32::load(w7_, 96).eq(vca) & U8x32::load(w8_, 96).eq(vcb);
if ((h0 | h1) | (h2 | h3)).any() || borrow != 0 {
let mm0: u64 = refine_lit_mask64(sr1, sr2, at, h0, h1, spec);
count = count.wrapping_add(step_lit_half64(s0, at, mm0, &mut borrow));
let mm1: u64 = refine_lit_mask64(sr1, sr2, at.wrapping_add(64), h2, h3, spec);
count = count.wrapping_add(step_lit_half64(s0, at.wrapping_add(64), mm1, &mut borrow));
}
at = at.wrapping_add(128);
}
}
let limit64: u64 = starts.wrapping_sub(64);
while at <= limit64 {
let w9_: &[_; 64] = rt::window(sa, at);
let w10_: &[_; 64] = rt::window(sb, at);
let h0: M8x32 = U8x32::load(w9_, 0).eq(vca) & U8x32::load(w10_, 0).eq(vcb);
let h1: M8x32 = U8x32::load(w9_, 32).eq(vca) & U8x32::load(w10_, 32).eq(vcb);
if (h0 | h1).any() || borrow != 0 {
let mm: u64 = refine_lit_mask64(sr1, sr2, at, h0, h1, spec);
count = count.wrapping_add(step_lit_half64(s0, at, mm, &mut borrow));
}
at = at.wrapping_add(64);
}
}
count.wrapping_add(count_lit_tail(data, needle, at, starts, borrow))
}

pub(crate) fn count_lit_m2(data: &[u8], needle: &[u8]) -> u64 {
if data.len() < 2 || needle.len() != 2 {
return 0;
}
count_lit_pair_small(data, needle, LitSmallSpec { k1: 0, k2: 1, kr1: 0, kr2: 0, b1: 0, b2: 0, extra: 0 })
}

pub(crate) fn count_lit_m3(data: &[u8], needle: &[u8], k1: u64, k2: u64) -> u64 {
if data.len() < 3 || needle.len() != 3 || k1 >= 3 || k2 >= 3 || k1 == k2 {
return 0;
}
let kr: u64 = 3u64.wrapping_sub(k1).wrapping_sub(k2);
count_lit_pair_small(data, needle, LitSmallSpec { k1, k2, kr1: kr, kr2: kr, b1: needle[kr as usize], b2: 0, extra: 1 })
}

pub(crate) fn count_lit_m4(data: &[u8], needle: &[u8], k1: u64, k2: u64) -> u64 {
if data.len() < 4 || needle.len() != 4 || k1 >= 4 || k2 >= 4 || k1 == k2 {
return 0;
}
let mut kr1: u64 = 0;
while kr1 == k1 || kr1 == k2 {
kr1 = kr1.wrapping_add(1);
}
let kr2: u64 = 6u64.wrapping_sub(k1).wrapping_sub(k2).wrapping_sub(kr1);
count_lit_pair_small(data, needle, LitSmallSpec { k1, k2, kr1, kr2, b1: needle[kr1 as usize], b2: needle[kr2 as usize], extra: 2 })
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PairWordMode {
U32,
U64,
FoldU32 { c1: u8, m1: u8, c2: u8, m2: u8 },
}

/// Shared 128/64-byte SIMD pair-probe literal line counter across `count_lit_pair_u32`,
/// `count_lit_pair_u64`, and `count_lit_fold_pair_u32`. Inlined so `mode` folds away.
#[inline(always)]
pub(crate) fn count_lit_pair_word(data: &[u8], needle: &[u8], k1: u64, k2: u64, mode: PairWordMode) -> u64 {
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
let is_u64: bool = matches!(mode, PairWordMode::U64);
let is_fold: bool = matches!(mode, PairWordMode::FoldU32 { .. });
let min_m: u64 = if is_u64 {
8
} else {
4
};
let max_m: u64 = if is_u64 {
16
} else {
8
};
if m < min_m || m > max_m || n < m || k1 >= m || k2 >= m {
return 0;
}
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
let mut at: u64 = 0;
let mut count: u64 = 0;
let mut borrow: u64 = 0;
let s0 = &data[..starts as usize];
let a = &data[k1 as usize..k1.wrapping_add(starts) as usize];
let b = &data[k2 as usize..k2.wrapping_add(starts) as usize];
let d_hi = &data[m.wrapping_sub(min_m) as usize..n as usize];
let need_hi: u64 = starts.wrapping_add(min_m).wrapping_sub(1);
if starts >= 64 && s0.len() as u64 == starts && a.len() as u64 == starts && b.len() as u64 == starts && data.len() as u64 >= need_hi && d_hi.len() as u64 >= need_hi {
let vnl: U8x32 = U8x32::splat(NL);
let (b1, b2, m1b, m2b): (u8, u8, u8, u8) = match mode {
PairWordMode::FoldU32 { c1, m1, c2, m2 } => (c1, c2, m1, m2),
_ => (needle[k1 as usize], needle[k2 as usize], 0, 0),
};
let vc1: U8x32 = U8x32::splat(b1);
let vc2: U8x32 = U8x32::splat(b2);
let vm1: U8x32 = U8x32::splat(m1b);
let vm2: U8x32 = U8x32::splat(m2b);
let n_lo32: u32 = if is_u64 {
0
} else {
load_u32_le(needle, 0)
};
let n_hi32: u32 = if is_u64 {
0
} else {
load_u32_le(needle, m.wrapping_sub(4))
};
let n_lo64: u64 = if is_u64 {
load_u64_le(needle, 0)
} else {
0
};
let n_hi64: u64 = if is_u64 {
load_u64_le(needle, m.wrapping_sub(8))
} else {
0
};
let (c_lo, m_lo): (u32, u32) = if is_fold {
fold_pack_u32(needle, 0)
} else {
(0, 0)
};
let (c_hi, m_hi): (u32, u32) = if is_fold {
fold_pack_u32(needle, m.wrapping_sub(4))
} else {
(0, 0)
};
if starts >= 128 {
let limit128: u64 = starts.wrapping_sub(128);
while at <= limit128 {
let h0: M8x32 = if is_fold {
(U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at as usize).eq(vc1) & U8x32::load(b, at as usize).eq(vc2)
};
let h1: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(32) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(32) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(32) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(32) as usize).eq(vc2)
};
let h2: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(64) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(64) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(64) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(64) as usize).eq(vc2)
};
let h3: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(96) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(96) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(96) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(96) as usize).eq(vc2)
};
if ((h0 | h1) | (h2 | h3)).any() || borrow != 0 {
let c0: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if c0 != 0 {
count = count.wrapping_add(if is_u64 {
accum_cand64_u64(s0, d_hi, data, at, c0, vnl, n_lo64, n_hi64, &mut borrow)
} else if is_fold {
accum_cand64_fold_u32(s0, d_hi, data, at, c0, vnl, c_lo, m_lo, c_hi, m_hi, &mut borrow)
} else {
accum_cand64_u32(s0, d_hi, data, at, c0, vnl, n_lo32, n_hi32, &mut borrow)
});
} else if borrow != 0 {
borrow = clear_borrow_nl64(s0, at, vnl);
}
let c1m: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
if c1m != 0 {
count = count.wrapping_add(if is_u64 {
accum_cand64_u64(s0, d_hi, data, at.wrapping_add(64), c1m, vnl, n_lo64, n_hi64, &mut borrow)
} else if is_fold {
accum_cand64_fold_u32(s0, d_hi, data, at.wrapping_add(64), c1m, vnl, c_lo, m_lo, c_hi, m_hi, &mut borrow)
} else {
accum_cand64_u32(s0, d_hi, data, at.wrapping_add(64), c1m, vnl, n_lo32, n_hi32, &mut borrow)
});
} else if borrow != 0 {
borrow = clear_borrow_nl64(s0, at.wrapping_add(64), vnl);
}
}
at = at.wrapping_add(128);
}
}
let limit64: u64 = starts.wrapping_sub(64);
while at <= limit64 {
let h0: M8x32 = if is_fold {
(U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at as usize).eq(vc1) & U8x32::load(b, at as usize).eq(vc2)
};
let h1: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(32) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(32) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(32) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(32) as usize).eq(vc2)
};
if (h0 | h1).any() {
let cand: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
count = count.wrapping_add(if is_u64 {
accum_cand64_u64(s0, d_hi, data, at, cand, vnl, n_lo64, n_hi64, &mut borrow)
} else if is_fold {
accum_cand64_fold_u32(s0, d_hi, data, at, cand, vnl, c_lo, m_lo, c_hi, m_hi, &mut borrow)
} else {
accum_cand64_u32(s0, d_hi, data, at, cand, vnl, n_lo32, n_hi32, &mut borrow)
});
} else if borrow != 0 {
borrow = clear_borrow_nl64(s0, at, vnl);
}
at = at.wrapping_add(64);
}
}
count.wrapping_add(if is_fold {
count_lit_fold_tail(data, needle, at, starts, borrow)
} else {
count_lit_tail(data, needle, at, starts, borrow)
})
}

pub(crate) fn count_lit_pair_u32(data: &[u8], needle: &[u8], k1: u64, k2: u64) -> u64 {
count_lit_pair_word(data, needle, k1, k2, PairWordMode::U32)
}

pub(crate) fn count_lit_pair_u64(data: &[u8], needle: &[u8], k1: u64, k2: u64) -> u64 {
count_lit_pair_word(data, needle, k1, k2, PairWordMode::U64)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PairScanMode {
Long,
Fold { c1: u8, m1: u8, c2: u8, m2: u8 },
}

/// Shared 128/64-byte SIMD pair-probe literal line counter across `count_lit_pair_long`
/// and `count_lit_fold_pair_gen`. Inlined so `mode` folds away.
#[inline(always)]
pub(crate) fn count_lit_pair_scan(data: &[u8], needle: &[u8], k1: u64, k2: u64, mode: PairScanMode) -> u64 {
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
let is_fold: bool = matches!(mode, PairScanMode::Fold { .. });
let min_m: u64 = if is_fold {
1
} else {
8
};
if m < min_m || n < m || k1 >= m || k2 >= m {
return 0;
}
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
let mut at: u64 = 0;
let mut count: u64 = 0;
let mut borrow: u64 = 0;
let s0 = &data[..starts as usize];
let a = &data[k1 as usize..k1.wrapping_add(starts) as usize];
let b = &data[k2 as usize..k2.wrapping_add(starts) as usize];
if starts >= 64 && s0.len() as u64 == starts && a.len() as u64 == starts && b.len() as u64 == starts {
let vnl: U8x32 = U8x32::splat(NL);
let (b1, b2, m1b, m2b): (u8, u8, u8, u8) = match mode {
PairScanMode::Fold { c1, m1, c2, m2 } => (c1, c2, m1, m2),
PairScanMode::Long => (needle[k1 as usize], needle[k2 as usize], 0, 0),
};
let vc1: U8x32 = U8x32::splat(b1);
let vc2: U8x32 = U8x32::splat(b2);
let vm1: U8x32 = U8x32::splat(m1b);
let vm2: U8x32 = U8x32::splat(m2b);
if starts >= 128 {
let limit128: u64 = starts.wrapping_sub(128);
while at <= limit128 {
let mut c0: u64 = 0;
let mut c1m: u64 = 0;
while at <= limit128 {
let h0: M8x32 = if is_fold {
(U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at as usize).eq(vc1) & U8x32::load(b, at as usize).eq(vc2)
};
let h1: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(32) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(32) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(32) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(32) as usize).eq(vc2)
};
let h2: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(64) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(64) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(64) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(64) as usize).eq(vc2)
};
let h3: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(96) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(96) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(96) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(96) as usize).eq(vc2)
};
if ((h0 | h1) | (h2 | h3)).any() || borrow != 0 {
c0 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
c1m = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
break;
}
at = at.wrapping_add(128);
}
if at > limit128 {
break;
}
if (c0 | c1m) != 0 {
if c0 != 0 {
count = count.wrapping_add(if is_fold {
accum_cand64_fold_gen(s0, data, at, c0, needle, &mut borrow)
} else {
accum_cand64_long(s0, data, at, c0, needle, &mut borrow)
});
} else if borrow != 0 {
borrow = clear_borrow_nl64(s0, at, vnl);
}
if c1m != 0 {
count = count.wrapping_add(if is_fold {
accum_cand64_fold_gen(s0, data, at.wrapping_add(64), c1m, needle, &mut borrow)
} else {
accum_cand64_long(s0, data, at.wrapping_add(64), c1m, needle, &mut borrow)
});
} else if borrow != 0 {
borrow = clear_borrow_nl64(s0, at.wrapping_add(64), vnl);
}
} else if borrow != 0 {
let w11_: &[_; 128] = rt::window(s0, at);
let nl_any: M8x32 = (U8x32::load(w11_, 0).eq(vnl) | U8x32::load(w11_, 32).eq(vnl)) | (U8x32::load(w11_, 64).eq(vnl) | U8x32::load(w11_, 96).eq(vnl));
if nl_any.any() {
borrow = 0;
}
}
at = at.wrapping_add(128);
}
}
let limit64: u64 = starts.wrapping_sub(64);
while at <= limit64 {
let h0: M8x32 = if is_fold {
(U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at as usize).eq(vc1) & U8x32::load(b, at as usize).eq(vc2)
};
let h1: M8x32 = if is_fold {
(U8x32::load(a, at.wrapping_add(32) as usize) | vm1).eq(vc1) & (U8x32::load(b, at.wrapping_add(32) as usize) | vm2).eq(vc2)
} else {
U8x32::load(a, at.wrapping_add(32) as usize).eq(vc1) & U8x32::load(b, at.wrapping_add(32) as usize).eq(vc2)
};
if (h0 | h1).any() {
let cand: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
count = count.wrapping_add(if is_fold {
accum_cand64_fold_gen(s0, data, at, cand, needle, &mut borrow)
} else {
accum_cand64_long(s0, data, at, cand, needle, &mut borrow)
});
} else if borrow != 0 {
borrow = clear_borrow_nl64(s0, at, vnl);
}
at = at.wrapping_add(64);
}
}
count.wrapping_add(if is_fold {
count_lit_fold_tail(data, needle, at, starts, borrow)
} else {
count_lit_tail(data, needle, at, starts, borrow)
})
}

pub(crate) fn count_lit_pair_long(data: &[u8], needle: &[u8], k1: u64, k2: u64) -> u64 {
count_lit_pair_scan(data, needle, k1, k2, PairScanMode::Long)
}

/// 128-byte/iter (`4x u8x32`) + 64-byte/iter (`2x u8x32`) SIMD line counter for an exact,
/// case-sensitive, non-empty literal `needle` of any length containing no `\n`. Starts with
/// adaptive 256-byte/iter single-byte scanning ([[count_lit_rare_prefix]]) when the rarer probe
/// byte has `BYTE_FREQ <= 32`, then dispatches each length tier into its own compact helper to keep
/// each scan loop small and limit vector register pressure.
pub fn count_literal_lines_simd(data: &[u8], needle: &[u8], pr: LitScanProbe) -> u64 {
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 || n < m {
return 0;
}
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
let ok_pr: bool = m >= 2 && pr.has_pair && pr.k1 < m && pr.k2 < m && pr.k1 != pr.k2 && needle[pr.k1 as usize] == pr.c1 && needle[pr.k2 as usize] == pr.c2;
let k1: u64 = if ok_pr {
pr.k1
} else {
0
};
let k2: u64 = if ok_pr {
pr.k2
} else if m >= 2 {
m.wrapping_sub(1)
} else {
0
};
let mut pre_cnt: u64 = 0;
let mut off: u64 = 0;
if starts >= 256 {
let mut rk: u64 = k1;
if m >= 2 && (heme_regex::BYTE_FREQ[needle[k2 as usize] as u64 as usize] as u64) < heme_regex::BYTE_FREQ[needle[k1 as usize] as u64 as usize] as u64 {
rk = k2;
}
let rc: u8 = needle[rk as usize];
if (heme_regex::BYTE_FREQ[rc as u64 as usize] as u64) <= 32 {
let (pc, done_at) = count_lit_rare_prefix(data, needle, rk, rc);
if done_at >= starts {
return pc;
}
pre_cnt = pc;
off = done_at;
}
}
let rem = if off == 0 {
data
} else {
&data[off as usize..n as usize]
};
if (rem.len() as u64) < m {
return pre_cnt;
}
let rest: u64 = if m == 1 {
count_lit_m1(rem, needle, needle[0])
} else if m == 2 {
count_lit_m2(rem, needle)
} else if m == 3 {
count_lit_m3(rem, needle, k1, k2)
} else if m == 4 {
count_lit_m4(rem, needle, k1, k2)
} else if m <= 8 {
count_lit_pair_u32(rem, needle, k1, k2)
} else if m <= 16 {
count_lit_pair_u64(rem, needle, k1, k2)
} else {
count_lit_pair_long(rem, needle, k1, k2)
};
pre_cnt.wrapping_add(rest)
}
