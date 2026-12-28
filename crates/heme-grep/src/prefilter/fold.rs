//! `apps/bgrep/prefilter/fold.blood`.
use crate::*;

/// Call-free 256-byte/iter AVX2 ASCII-folded single-byte finder (`(x | m) == c`).
pub(crate) fn next_fold_byte_hit256(a: &[u8], from: u64, c: u8, m: u8) -> u64 {
if m == 0 {
return next_byte_hit256(a, from, c);
}
let n: u64 = a.len() as u64;
if from >= n {
return n;
}
let mut at: u64 = from;
let vc: U8x32 = U8x32::splat(c);
let vm: U8x32 = U8x32::splat(m);
if n >= 256 && at <= n.wrapping_sub(256) {
let limit256: u64 = n.wrapping_sub(256);
while at <= limit256 {
let w0_: &[_; 256] = rt::window(a, at);
let h0: M8x32 = (U8x32::load(w0_, 0) | vm).eq(vc);
let h1: M8x32 = (U8x32::load(w0_, 32) | vm).eq(vc);
let h2: M8x32 = (U8x32::load(w0_, 64) | vm).eq(vc);
let h3: M8x32 = (U8x32::load(w0_, 96) | vm).eq(vc);
let h4: M8x32 = (U8x32::load(w0_, 128) | vm).eq(vc);
let h5: M8x32 = (U8x32::load(w0_, 160) | vm).eq(vc);
let h6: M8x32 = (U8x32::load(w0_, 192) | vm).eq(vc);
let h7: M8x32 = (U8x32::load(w0_, 224) | vm).eq(vc);
if (((h0 | h1) | (h2 | h3)) | ((h4 | h5) | (h6 | h7))).any() {
let lo0: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if lo0 != 0 {
return at.wrapping_add(lo0.trailing_zeros() as u64);
}
let lo1: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
if lo1 != 0 {
return at.wrapping_add(64).wrapping_add(lo1.trailing_zeros() as u64);
}
let hi0: u64 = h4.bitmask() as u64 | ((h5.bitmask() as u64) << 32u64);
if hi0 != 0 {
return at.wrapping_add(128).wrapping_add(hi0.trailing_zeros() as u64);
}
let hi1: u64 = h6.bitmask() as u64 | ((h7.bitmask() as u64) << 32u64);
return at.wrapping_add(192).wrapping_add(hi1.trailing_zeros() as u64);
}
at = at.wrapping_add(256);
}
}
while n.wrapping_sub(at) >= 32 {
let pm: u32 = (U8x32::load(a, at as usize) | vm).eq(vc).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < n {
if (a[at as usize] | m) == c {
return at;
}
at = at.wrapping_add(1);
}
n
}

/// Call-free 128-byte/iter AVX2 ASCII-folded 2-byte pair finder.
pub(crate) fn next_fold_pair_hit128(a: &[u8], b: &[u8], from: u64, c1: u8, m1: u8, c2: u8, m2: u8) -> u64 {
let n: u64 = a.len() as u64;
if b.len() as u64 != n || from >= n {
return n;
}
let mut at: u64 = from;
let vc1: U8x32 = U8x32::splat(c1);
let vm1: U8x32 = U8x32::splat(m1);
let vc2: U8x32 = U8x32::splat(c2);
let vm2: U8x32 = U8x32::splat(m2);
if n >= 128 && at <= n.wrapping_sub(128) {
let limit128: u64 = n.wrapping_sub(128);
while at <= limit128 {
let w1_: &[_; 128] = rt::window(a, at);
let w2_: &[_; 128] = rt::window(b, at);
let h0: M8x32 = (U8x32::load(w1_, 0) | vm1).eq(vc1) & (U8x32::load(w2_, 0) | vm2).eq(vc2);
let h1: M8x32 = (U8x32::load(w1_, 32) | vm1).eq(vc1) & (U8x32::load(w2_, 32) | vm2).eq(vc2);
let h2: M8x32 = (U8x32::load(w1_, 64) | vm1).eq(vc1) & (U8x32::load(w2_, 64) | vm2).eq(vc2);
let h3: M8x32 = (U8x32::load(w1_, 96) | vm1).eq(vc1) & (U8x32::load(w2_, 96) | vm2).eq(vc2);
if ((h0 | h1) | (h2 | h3)).any() {
let lo: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if lo != 0 {
return at.wrapping_add(lo.trailing_zeros() as u64);
}
let hi: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
return at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
}
at = at.wrapping_add(128);
}
}
while n.wrapping_sub(at) >= 32 {
let pm: u32 = ((U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < n {
if (a[at as usize] | m1) == c1 && (b[at as usize] | m2) == c2 {
return at;
}
at = at.wrapping_add(1);
}
n
}

#[inline]
pub(crate) fn fold_pack_u32(needle: &[u8], off: u64) -> (u32, u32) {
let mut lo: u32 = 0;
let mut mk: u32 = 0;
let mut i: u64 = 0;
while i < 4 {
let c: u8 = needle[off.wrapping_add(i) as usize].to_ascii_lowercase();
let m: u8 = fold_mask(c);
let sh: u32 = i.wrapping_mul(8) as u32;
lo = lo | (c as u32).wrapping_shl(sh);
mk = mk | (m as u32).wrapping_shl(sh);
i = i.wrapping_add(1);
}
(lo, mk)
}

#[inline(always)]
pub(crate) fn accum_cand64_fold_u32(s0: &[u8], d_hi: &[u8], data: &[u8], at: u64, cand: u64, vnl: U8x32, c_lo: u32, m_lo: u32, c_hi: u32, m_hi: u32, borrow: &mut u64) -> u64 {
assert!(at <= s0.len() as u64 && (s0.len() as u64).wrapping_sub(at) >= 64 && at <= data.len() as u64 && (data.len() as u64).wrapping_sub(at) >= 67 && at <= d_hi.len() as u64 && (d_hi.len() as u64).wrapping_sub(at) >= 67);
let nl_m: u64 = nl_mask64_32(s0, at, vnl);
let mut rem: u64 = begin_cand_borrow(cand, nl_m, borrow);
let mut hits: u64 = 0;
while rem != 0 {
let bit: u64 = rem.trailing_zeros() as u64;
let pos: u64 = at.wrapping_add(bit);
if (load_u32_le(data, pos) | m_lo) == c_lo && (load_u32_le(d_hi, pos) | m_hi) == c_hi {
hits = hits.wrapping_add(1);
rem = advance_after_match(rem, bit, nl_m, borrow);
} else {
rem = rem & rem.wrapping_sub(1);
}
}
hits
}

pub(crate) fn accum_cand64_fold_gen(s0: &[u8], data: &[u8], at: u64, cand: u64, needle: &[u8], borrow: &mut u64) -> u64 {
assert!(at <= s0.len() as u64 && (s0.len() as u64).wrapping_sub(at) >= 64);
let vnl: U8x32 = U8x32::splat(NL);
let nl_m: u64 = nl_mask64_32(s0, at, vnl);
let mut rem: u64 = begin_cand_borrow(cand, nl_m, borrow);
let mut hits: u64 = 0;
while rem != 0 {
let bit: u64 = rem.trailing_zeros() as u64;
if fold_holds(data, at.wrapping_add(bit), needle) {
hits = hits.wrapping_add(1);
rem = advance_after_match(rem, bit, nl_m, borrow);
} else {
rem = rem & rem.wrapping_sub(1);
}
}
hits
}

pub(crate) fn count_lit_fold_tail(data: &[u8], needle: &[u8], at_in: u64, starts: u64, borrow_in: u64) -> u64 {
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
} else if borrow == 0 && fold_holds(data, at, needle) {
count = count.wrapping_add(1);
borrow = 1;
}
at = at.wrapping_add(1);
}
count
}

pub(crate) fn count_lit_fold_rare_prefix(data: &[u8], needle: &[u8], k1: u64, c1: u8, m1: u8) -> (u64, u64) {
count_lit_rare_prefix_inner(data, needle, k1, c1, m1, true)
}

pub(crate) fn count_lit_fold_pair_u32(data: &[u8], needle: &[u8], k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8) -> u64 {
count_lit_pair_word(data, needle, k1, k2, PairWordMode::FoldU32 { c1, m1, c2, m2 })
}

pub(crate) fn count_lit_fold_pair_gen(data: &[u8], needle: &[u8], k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8) -> u64 {
count_lit_pair_scan(data, needle, k1, k2, PairScanMode::Fold { c1, m1, c2, m2 })
}

/// SIMD line counter for an ASCII case-folded, non-empty literal `needle` containing no `\n`.
pub fn count_lit_fold_lines_simd(data: &[u8], needle: &[u8], pr: LitScanProbe) -> u64 {
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 || n < m {
return 0;
}
let ok_pr: bool = m >= 2 && pr.has_pair && pr.k1 < m && pr.k2 < m && pr.k1 != pr.k2 && needle[pr.k1 as usize].to_ascii_lowercase() == pr.c1 && fold_mask(pr.c1) == pr.m1 && needle[pr.k2 as usize].to_ascii_lowercase() == pr.c2 && fold_mask(pr.c2) == pr.m2;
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
let c1: u8 = if ok_pr {
pr.c1
} else {
needle[k1 as usize].to_ascii_lowercase()
};
let m1: u8 = if ok_pr {
pr.m1
} else {
fold_mask(c1)
};
let c2: u8 = if ok_pr {
pr.c2
} else {
needle[k2 as usize].to_ascii_lowercase()
};
let m2: u8 = if ok_pr {
pr.m2
} else {
fold_mask(c2)
};
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
let mut pre_cnt: u64 = 0;
let mut off: u64 = 0;
if starts >= 256 {
let pick2: bool = m >= 2 && freq_fold(c2) < freq_fold(c1);
let rk: u64 = if pick2 {
k2
} else {
k1
};
let rc: u8 = if pick2 {
c2
} else {
c1
};
let rm: u8 = if pick2 {
m2
} else {
m1
};
if freq_fold(rc) <= 100 {
let (pc, done_at) = count_lit_fold_rare_prefix(data, needle, rk, rc, rm);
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
let rest: u64 = if m >= 4 && m <= 8 {
count_lit_fold_pair_u32(rem, needle, k1, k2, c1, m1, c2, m2)
} else {
count_lit_fold_pair_gen(rem, needle, k1, k2, c1, m1, c2, m2)
};
pre_cnt.wrapping_add(rest)
}

/// First ASCII case-folded `needle` in `data[from..to]` using precomputed `LitScanProbe` with
/// spill-free call-free AVX2 helpers (256B/iter rare-byte adaptive prefix, 128B/iter pair scan).
pub(crate) fn find_fold_with_probe(data: &[u8], from: u64, to: u64, needle: &[u8], pr: LitScanProbe) -> u64 {
let m: u64 = needle.len() as u64;
if m == 0 || from >= to || to > data.len() as u64 || to.wrapping_sub(from) < m {
return to;
}
if !pr.has_pair {
let lim_s = &data[..to as usize];
let mut p: u64 = from;
let c0: u8 = needle[0].to_ascii_lowercase();
let m0: u8 = fold_mask(c0);
while p.wrapping_add(m) <= to {
let at: u64 = next_fold_byte_hit256(lim_s, p, c0, m0);
if at.wrapping_add(m) > to {
return to;
}
if fold_holds(data, at, needle) {
return at;
}
p = at.wrapping_add(1);
}
return to;
}
let c1: u8 = pr.c1;
let m1: u8 = pr.m1;
let c2: u8 = pr.c2;
let m2: u8 = pr.m2;
let starts: u64 = to.wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
let a = &data[from.wrapping_add(pr.k1) as usize..from.wrapping_add(pr.k1).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(pr.k2) as usize..from.wrapping_add(pr.k2).wrapping_add(starts) as usize];
if a.len() as u64 == starts && b.len() as u64 == starts {
let mut at: u64 = 0;
if starts >= 256 {
let pick2: bool = freq_fold(c2) < freq_fold(c1);
let rc: u8 = if pick2 {
c2
} else {
c1
};
let rm: u8 = if pick2 {
m2
} else {
m1
};
if freq_fold(rc) <= 100 {
let mut fp: u64 = 0;
while at < starts {
let hit: u64 = if pick2 {
next_fold_byte_hit256(b, at, rc, rm)
} else {
next_fold_byte_hit256(a, at, rc, rm)
};
if hit >= starts {
return to;
}
if fold_holds(data, from.wrapping_add(hit), needle) {
return from.wrapping_add(hit);
}
fp = fp.wrapping_add(1);
at = hit.wrapping_add(1);
if (at >> 11u64) < fp {
break;
}
}
}
}
while at < starts {
let hit: u64 = next_fold_pair_hit128(a, b, at, c1, m1, c2, m2);
if hit >= starts {
return to;
}
if fold_holds(data, from.wrapping_add(hit), needle) {
return from.wrapping_add(hit);
}
at = hit.wrapping_add(1);
}
}
to
}

#[inline]
pub(crate) fn find_lit_probe(data: &[u8], from: u64, to: u64, needle: &[u8], fold: bool, pr: LitScanProbe) -> u64 {
if from >= to || to > data.len() as u64 {
if to <= data.len() as u64 {
to
} else {
data.len() as u64
}
} else if fold {
find_fold_with_probe(data, from, to, needle, pr)
} else if pr.has_pair {
let mut lp: LitScanProbe = pr;
find_exact_adaptive(data, from, to, needle, &mut lp)
} else if needle.len() == 1 {
rt::bytes::find_byte(data, from, to, pr.c1)
} else {
from
}
}

/// First ASCII case-folded `needle` at or after `from` inside `data[..to]`, probing two distinct
/// folded bytes via 128-byte AVX2 `(x | m) == c`, or `std.bytes.find_byte2` for single-byte / repeated needles.
pub fn find_fold(data: &[u8], from: u64, to: u64, needle: &[u8]) -> u64 {
if needle.is_empty() || from >= to || to - from < needle.len() as u64 {
return to;
}
find_fold_with_probe(data, from, to, needle, make_lit_probe(needle, true))
}

#[inline]
pub(crate) fn byte_ctx_ok(data: &[u8], p: u64, anchor: heme_regex::ReqByte) -> bool {
(anchor.min_before == 0 || anchor.prev.allows(data[(p - 1) as usize])) && (anchor.min_after == 0 || anchor.next.allows(data[(p + 1) as usize]))
}

#[inline]
pub(crate) fn pair_ctx_ok(data: &[u8], p: u64, first: heme_regex::ReqByte, gap: u64, min_after2: u64, prev2: heme_regex::ByteMask, next2: heme_regex::ByteMask) -> bool {
if first.min_before > 0 && !first.prev.allows(data[(p - 1) as usize]) {
return false;
}
if min_after2 > 0 && !next2.allows(data[(p + gap + 1) as usize]) {
return false;
}
gap <= 1 || (first.next.allows(data[(p + 1) as usize]) && prev2.allows(data[(p + gap - 1) as usize]))
}

#[inline]
pub(crate) fn byte_mask64(data: &[u8], at: u64, c: u8, fold: bool) -> u64 {
assert!(at <= data.len() as u64 && data.len() as u64 - at >= 64);
if fold {
mask64_fold(data, at, c, 32)
} else {
rt::bytes::mask64(data, at, c)
}
}

#[inline]
pub(crate) fn first_byte_mask(data: &[u8], base: u64, last_p: u64, mask: u64, anchor: heme_regex::ReqByte) -> u64 {
let mut m: u64 = mask;
while m != 0 {
let p: u64 = base + m.trailing_zeros() as u64;
if p > last_p {
return data.len() as u64;
}
if byte_ctx_ok(data, p, anchor) {
return p;
}
m = m & (m - 1);
}
data.len() as u64
}

/// 4-stage (eager 64B, SIMD 256B skip, 64B tail, scalar tail) single-byte prefilter scanner,
/// specialized by constant `fold` at call sites so LLVM emits zero folding ops for exact bytes.
#[inline]
pub(crate) fn scan_byte_hit(data: &[u8], from: u64, last_p: u64, anchor: heme_regex::ReqByte, fold: bool) -> u64 {
let c: u8 = anchor.b;
let fm: u8 = if fold {
32
} else {
0
};
let mut at: u64 = from;
if at <= last_p && at + 64 <= data.len() as u64 {
let hit: u64 = first_byte_mask(data, at, last_p, byte_mask64(data, at, c, fold), anchor);
if hit < data.len() as u64 {
return hit;
}
at = at + 64;
}
while at <= last_p && at + 256 <= data.len() as u64 {
let any: bool = if fold {
block_has_byte_fold(&data[at as usize..(at + 256) as usize], c, 32)
} else {
block_has_byte(&data[at as usize..(at + 256) as usize], c)
};
if any {
let mut r: u64 = at;
while r < at + 256 {
let hit: u64 = first_byte_mask(data, r, last_p, byte_mask64(data, r, c, fold), anchor);
if hit < data.len() as u64 {
return hit;
}
r = r + 64;
}
}
at = at + 256;
}
while at <= last_p && at + 64 <= data.len() as u64 {
let hit: u64 = first_byte_mask(data, at, last_p, byte_mask64(data, at, c, fold), anchor);
if hit < data.len() as u64 {
return hit;
}
at = at + 64;
}
while at <= last_p {
if (data[at as usize] | fm) == c && byte_ctx_ok(data, at, anchor) {
return at;
}
at = at + 1;
}
data.len() as u64
}

/// Next candidate offset `p` in `from..=last_p` matching `anchor` and adjacent masks, or `data.len`.
pub(crate) fn next_byte_hit(data: &[u8], from: u64, last_p: u64, anchor: heme_regex::ReqByte) -> u64 {
if anchor.fold {
scan_byte_hit(data, from, last_p, anchor, true)
} else {
scan_byte_hit(data, from, last_p, anchor, false)
}
}

#[inline]
pub(crate) fn pair_mask64(data: &[u8], at: u64, gap: u64, c1: u8, m1: u8, c2: u8, m2: u8, folded: bool) -> u64 {
assert!(at <= data.len() as u64 && gap <= (data.len() as u64).wrapping_sub(at) && (data.len() as u64).wrapping_sub(at).wrapping_sub(gap) >= 64);
// Combine lanes in SIMD before `.bitmask()` so LLVM does not SLP-unpack two `u64` masks via `vpinsrb`.
let a = &data[at as usize..at.wrapping_add(64) as usize];
let b = &data[at.wrapping_add(gap) as usize..at.wrapping_add(gap).wrapping_add(64) as usize];
let v1: U8x32 = U8x32::splat(c1);
let v2: U8x32 = U8x32::splat(c2);
if folded {
let k1: U8x32 = U8x32::splat(m1);
let k2: U8x32 = U8x32::splat(m2);
let w3_: &[_; 64] = rt::window(a, 0);
let w4_: &[_; 64] = rt::window(b, 0);
let lo: u32 = ((U8x32::load(w3_, 0) | k1).eq(v1) & (U8x32::load(w4_, 0) | k2).eq(v2)).bitmask();
let hi: u32 = ((U8x32::load(w3_, 32) | k1).eq(v1) & (U8x32::load(w4_, 32) | k2).eq(v2)).bitmask();
lo as u64 | ((hi as u64) << 32u64)
} else {
let w5_: &[_; 64] = rt::window(a, 0);
let w6_: &[_; 64] = rt::window(b, 0);
let lo: u32 = (U8x32::load(w5_, 0).eq(v1) & U8x32::load(w6_, 0).eq(v2)).bitmask();
let hi: u32 = (U8x32::load(w5_, 32).eq(v1) & U8x32::load(w6_, 32).eq(v2)).bitmask();
lo as u64 | ((hi as u64) << 32u64)
}
}

#[inline]
pub(crate) fn first_pair_mask(data: &[u8], base: u64, last_p: u64, mask: u64, first: heme_regex::ReqByte, gap: u64, min_after2: u64, prev2: heme_regex::ByteMask, next2: heme_regex::ByteMask) -> u64 {
let mut m: u64 = mask;
while m != 0 {
let p: u64 = base + m.trailing_zeros() as u64;
if p > last_p {
return data.len() as u64;
}
if pair_ctx_ok(data, p, first, gap, min_after2, prev2, next2) {
return p;
}
m = m & (m - 1);
}
data.len() as u64
}

/// 4-stage fixed-gap byte-pair prefilter scanner, specialized by constant `folded`.
#[inline]
pub(crate) fn scan_pair_hit(data: &[u8], from: u64, last_p: u64, first: heme_regex::ReqByte, b2: u8, fold2: bool, gap: u64, min_after2: u64, prev2: heme_regex::ByteMask, next2: heme_regex::ByteMask, folded: bool) -> u64 {
let c1: u8 = first.b;
let m1: u8 = if folded && first.fold {
32
} else {
0
};
let m2: u8 = if folded && fold2 {
32
} else {
0
};
let mut at: u64 = from;
if at <= last_p && at + 64 + gap <= data.len() as u64 {
let m: u64 = pair_mask64(data, at, gap, c1, m1, b2, m2, folded);
let hit: u64 = first_pair_mask(data, at, last_p, m, first, gap, min_after2, prev2, next2);
if hit < data.len() as u64 {
return hit;
}
at = at + 64;
}
while at <= last_p && at + 256 + gap <= data.len() as u64 {
let any: bool = if folded {
lit_block_pair_fold(&data[at as usize..(at + 256) as usize], &data[(at + gap) as usize..(at + gap + 256) as usize], c1, m1, b2, m2)
} else {
lit_block_pair(&data[at as usize..(at + 256) as usize], &data[(at + gap) as usize..(at + gap + 256) as usize], c1, b2)
};
if any {
let mut r: u64 = at;
while r < at + 256 {
let m: u64 = pair_mask64(data, r, gap, c1, m1, b2, m2, folded);
let hit: u64 = first_pair_mask(data, r, last_p, m, first, gap, min_after2, prev2, next2);
if hit < data.len() as u64 {
return hit;
}
r = r + 64;
}
}
at = at + 256;
}
while at <= last_p && at + 64 + gap <= data.len() as u64 {
let m: u64 = pair_mask64(data, at, gap, c1, m1, b2, m2, folded);
let hit: u64 = first_pair_mask(data, at, last_p, m, first, gap, min_after2, prev2, next2);
if hit < data.len() as u64 {
return hit;
}
at = at + 64;
}
while at <= last_p {
if (data[at as usize] | m1) == c1 && (data[(at + gap) as usize] | m2) == b2 && pair_ctx_ok(data, at, first, gap, min_after2, prev2, next2) {
return at;
}
at = at + 1;
}
data.len() as u64
}

/// Next candidate offset `p` in `from..=last_p` holding `(first.b, b2)` separated by `gap` and
/// satisfying their adjacent byte masks, or `data.len`.
pub(crate) fn next_pair_hit(data: &[u8], from: u64, last_p: u64, first: heme_regex::ReqByte, b2: u8, fold2: bool, gap: u64, min_after2: u64, prev2: heme_regex::ByteMask, next2: heme_regex::ByteMask) -> u64 {
if !first.fold && !fold2 {
scan_pair_hit(data, from, last_p, first, b2, false, gap, min_after2, prev2, next2, false)
} else {
scan_pair_hit(data, from, last_p, first, b2, fold2, gap, min_after2, prev2, next2, true)
}
}
