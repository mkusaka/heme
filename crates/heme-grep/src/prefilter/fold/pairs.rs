//! `apps/bgrep/prefilter/fold/pairs.blood`.
use crate::*;

#[inline(always)]
pub(crate) fn sk_twin_ends_at(data: &[u8], j: u64, lo_byte: u8) -> bool {
let n: u64 = data.len() as u64;
if j >= n {
return false;
}
if lo_byte == 107 {
j >= 2 && data[j as usize] == 0xAA && data[(j - 1) as usize] == 0x84 && data[(j - 2) as usize] == 0xE2
} else if lo_byte == 115 {
j >= 1 && data[j as usize] == 0xBF && data[(j - 1) as usize] == 0xC5
} else {
false
}
}

#[inline(always)]
pub(crate) fn sk_twin_starts_at(data: &[u8], j: u64, lo_byte: u8) -> bool {
let n: u64 = data.len() as u64;
if lo_byte == 107 {
n > 2 && j < n - 2 && data[j as usize] == 0xE2 && data[(j + 1) as usize] == 0x84 && data[(j + 2) as usize] == 0xAA
} else if lo_byte == 115 {
n > 1 && j < n - 1 && data[j as usize] == 0xC5 && data[(j + 1) as usize] == 0xBF
} else {
false
}
}

/// Exact backward check for `b1 .^dots b2` ending at `p2` (already matching `dp.b2`): fast ASCII
/// check when all `dots` preceding bytes are `< 128`, else exact reverse UTF-8 scalar decoding
/// so both invalid UTF-8 and wrong scalar counts return `false`.
#[inline(always)]
pub(crate) fn dot_pair_ok_back(data: &[u8], p2: u64, dp: DotPair) -> bool {
if dp.dots == 0 || dp.dots > 8 || p2 >= data.len() as u64 {
return false;
}
let gap: u64 = dp.dots + 1;
if p2 < gap {
return false;
}
let mut has_hi: bool = false;
let mut k: u64 = p2 - dp.dots;
while k < p2 {
let ch: u8 = data[k as usize];
if ch == NL {
return false;
}
if ch >= 128 {
has_hi = true;
break;
}
k += 1;
}
if !has_hi {
let prev: u8 = data[(p2 - gap) as usize];
if (prev | dp.m1) == dp.b1 {
return true;
}
return dp.b1_sk && prev >= 128 && sk_twin_ends_at(data, p2 - gap, dp.b1);
}
let mut cur: u64 = p2;
let mut rem: u64 = dp.dots;
while rem > 0 {
let dec: DecodedScalar = decode_utf8_before(data, cur);
if dec.width == 0 || dec.scalar == 10 {
return false;
}
cur -= dec.width;
rem -= 1;
}
if cur == 0 {
return false;
}
let prev: u8 = data[(cur - 1) as usize];
if (prev | dp.m1) == dp.b1 {
return true;
}
dp.b1_sk && prev >= 128 && sk_twin_ends_at(data, cur - 1, dp.b1)
}

/// Symmetric exact forward check from `p1` (already matching `dp.b1`) when `b1` is the rarer anchor.
#[inline(always)]
pub(crate) fn dot_pair_ok_fwd(data: &[u8], p1: u64, dp: DotPair) -> bool {
if dp.dots == 0 || dp.dots > 8 {
return false;
}
let gap: u64 = dp.dots + 1;
let n: u64 = data.len() as u64;
if gap >= n || p1 >= n - gap {
return false;
}
let mut has_hi: bool = false;
let mut k: u64 = p1 + 1;
let end: u64 = p1 + gap;
while k < end {
let ch: u8 = data[k as usize];
if ch == NL {
return false;
}
if ch >= 128 {
has_hi = true;
break;
}
k += 1;
}
if !has_hi {
let nxt: u8 = data[(p1 + gap) as usize];
if (nxt | dp.m2) == dp.b2 {
return true;
}
return dp.b2_sk && nxt >= 128 && sk_twin_starts_at(data, p1 + gap, dp.b2);
}
let mut cur: u64 = p1 + 1;
let mut rem: u64 = dp.dots;
while rem > 0 {
if cur >= n {
return false;
}
let dec: DecodedScalar = decode_utf8_at(data, cur);
if dec.width == 0 || dec.scalar == 10 {
return false;
}
cur += dec.width;
rem -= 1;
}
if cur >= n {
return false;
}
let nxt: u8 = data[cur as usize];
if (nxt | dp.m2) == dp.b2 {
return true;
}
dp.b2_sk && nxt >= 128 && sk_twin_starts_at(data, cur, dp.b2)
}

/// Call-free, anchor-first 128B skip / 64B confirm AVX2 (`u8x32`) finder for exact `b1 .^dots b2`.
/// Skips 128B whenever the rarer anchor byte `c2` is absent from `b[at..at+128]` (4 loads, 0 spills),
/// and on anchor hits checks each 64B half for either an exact `(c1, c2)` pair or a byte `>= 128`.
/// Returns the first candidate 64B offset `<= n - 64`, or `at` (start of the `< 64`-byte tail).
#[derive(Clone, Copy, Debug)]
pub(crate) struct AnchorBlkSpec {
pub(crate) bc: u8,
pub(crate) bm: u8,
pub(crate) p1: u8,
pub(crate) p2: u8,
pub(crate) is_range: bool,
}

#[inline(always)]
pub(crate) fn confirm_anchor_blk64(anc: &[u8], adj: &[u8], off: u64, e0: M8x32, e1: M8x32, spec: AnchorBlkSpec) -> bool {
if spec.is_range {
let vlo: U8x32 = U8x32::splat(spec.p1);
let vspan: U8x32 = U8x32::splat(spec.p2);
let vz: U8x32 = U8x32::splat(0);
let r0: M8x32 = (U8x32::load(adj, off as usize) - vlo).sat_sub(vspan).eq(vz);
let r1: M8x32 = (U8x32::load(adj, off.wrapping_add(32) as usize) - vlo).sat_sub(vspan).eq(vz);
return ((e0 & r0) | (e1 & r1)).any();
}
let vc1: U8x32 = U8x32::splat(spec.p1);
let vm1: U8x32 = U8x32::splat(spec.p2);
let v80: U8x32 = U8x32::splat(128);
let w0_: &[_; 64] = rt::window(adj, off);
let a0: U8x32 = U8x32::load(w0_, 0);
let a1: U8x32 = U8x32::load(w0_, 32);
let w1_: &[_; 64] = rt::window(anc, off);
let hi: U8x32 = (a0 | a1) | (U8x32::load(w1_, 0) | U8x32::load(w1_, 32));
let pa: M8x32 = if spec.p2 != 0 {
((a0 | vm1).eq(vc1) & e0) | ((a1 | vm1).eq(vc1) & e1)
} else {
(a0.eq(vc1) & e0) | (a1.eq(vc1) & e1)
};
(pa | (hi & v80).eq(v80)).any()
}

#[inline(always)]
pub(crate) fn next_blk_anchor(anc: &[u8], adj: &[u8], from: u64, spec: AnchorBlkSpec) -> u64 {
let n: u64 = anc.len() as u64;
if adj.len() as u64 != n || n < 64 || from > n.wrapping_sub(64) {
return from;
}
let folded: bool = spec.bm != 0;
let vbc: U8x32 = U8x32::splat(spec.bc);
let vbm: U8x32 = U8x32::splat(spec.bm);
let mut at: u64 = from;
if n >= 128 {
let limit128: u64 = n.wrapping_sub(128);
while at <= limit128 {
let e0: M8x32 = if folded {
(U8x32::load(anc, at as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at as usize).eq(vbc)
};
let e1: M8x32 = if folded {
(U8x32::load(anc, at.wrapping_add(32) as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at.wrapping_add(32) as usize).eq(vbc)
};
let e2: M8x32 = if folded {
(U8x32::load(anc, at.wrapping_add(64) as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at.wrapping_add(64) as usize).eq(vbc)
};
let e3: M8x32 = if folded {
(U8x32::load(anc, at.wrapping_add(96) as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at.wrapping_add(96) as usize).eq(vbc)
};
let e_lo: M8x32 = e0 | e1;
let e_hi: M8x32 = e2 | e3;
if (e_lo | e_hi).any() {
if e_lo.any() && confirm_anchor_blk64(anc, adj, at, e0, e1, spec) {
return at;
}
if e_hi.any() && confirm_anchor_blk64(anc, adj, at.wrapping_add(64), e2, e3, spec) {
return at.wrapping_add(64);
}
}
at = at.wrapping_add(128);
}
}
if at <= n.wrapping_sub(64) {
let e0: M8x32 = if folded {
(U8x32::load(anc, at as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at as usize).eq(vbc)
};
let e1: M8x32 = if folded {
(U8x32::load(anc, at.wrapping_add(32) as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at.wrapping_add(32) as usize).eq(vbc)
};
if (e0 | e1).any() && confirm_anchor_blk64(anc, adj, at, e0, e1, spec) {
return at;
}
at = at.wrapping_add(64);
}
at
}

pub(crate) fn next_dot_blk_exact_b2(a: &[u8], b: &[u8], from: u64, c1: u8, c2: u8) -> u64 {
next_blk_anchor(b, a, from, AnchorBlkSpec { bc: c2, bm: 0, p1: c1, p2: 0, is_range: false })
}

pub(crate) fn next_dot_blk_fold_b2(a: &[u8], b: &[u8], from: u64, c1: u8, m1: u8, c2: u8, m2: u8) -> u64 {
next_blk_anchor(b, a, from, AnchorBlkSpec { bc: c2, bm: m2, p1: c1, p2: m1, is_range: false })
}

/// Drains one flagged 64B block `[at, at + 64)` in ascending offset order. When the entire
/// `[at, at + 64 + gap)` window is ASCII (`hi & 0x80 == 0`), iterates only exact/folded `(b1, b2)`
/// pair hits and checks for intervening newlines directly, avoiding non-matching anchor bytes.
pub(crate) fn drain_dot_blk64(data: &[u8], a: &[u8], b: &[u8], at: u64, dp: DotPair, folded: bool) -> u64 {
let n: u64 = data.len() as u64;
if dp.dots == 0 || dp.dots > 8 {
return n;
}
let gap: u64 = dp.dots.wrapping_add(1);
if a.len() != b.len() || at > a.len() as u64 || (a.len() as u64).wrapping_sub(at) < 64 || n < gap || a.len() as u64 > n.wrapping_sub(gap) {
return n;
}
let w2_: &[_; 64] = rt::window(a, at);
let a0: U8x32 = U8x32::load(w2_, 0);
let a1: U8x32 = U8x32::load(w2_, 32);
let w3_: &[_; 64] = rt::window(b, at);
let b0: U8x32 = U8x32::load(w3_, 0);
let b1: U8x32 = U8x32::load(w3_, 32);
let hi: U8x32 = (a0 | a1) | (b0 | b1);
let v80: U8x32 = U8x32::splat(128);
let vc1: U8x32 = U8x32::splat(dp.b1);
let vc2: U8x32 = U8x32::splat(dp.b2);
let vm1: U8x32 = U8x32::splat(dp.m1);
let vm2: U8x32 = U8x32::splat(dp.m2);
let anchor_second: bool = dp.anchor_second;
if !(hi & v80).eq(v80).any() {
let p0: u32 = if folded {
((a0 | vm1).eq(vc1) & (b0 | vm2).eq(vc2)).bitmask()
} else {
(a0.eq(vc1) & b0.eq(vc2)).bitmask()
};
let p1: u32 = if folded {
((a1 | vm1).eq(vc1) & (b1 | vm2).eq(vc2)).bitmask()
} else {
(a1.eq(vc1) & b1.eq(vc2)).bitmask()
};
let mut pmask: u64 = p0 as u64 | ((p1 as u64) << 32u64);
while pmask != 0 {
let off: u64 = at.wrapping_add(pmask.trailing_zeros() as u64);
let mut k: u64 = off.wrapping_add(1);
let end_k: u64 = off.wrapping_add(gap);
let mut ok_nl: bool = true;
while k < end_k {
if data[k as usize] == NL {
ok_nl = false;
break;
}
k = k.wrapping_add(1);
}
if ok_nl {
return if anchor_second {
end_k
} else {
off
};
}
pmask = pmask & pmask.wrapping_sub(1);
}
return n;
}
let m0: u32 = if anchor_second {
if folded {
(b0 | vm2).eq(vc2).bitmask()
} else {
b0.eq(vc2).bitmask()
}
} else if folded {
(a0 | vm1).eq(vc1).bitmask()
} else {
a0.eq(vc1).bitmask()
};
let m1: u32 = if anchor_second {
if folded {
(b1 | vm2).eq(vc2).bitmask()
} else {
b1.eq(vc2).bitmask()
}
} else if folded {
(a1 | vm1).eq(vc1).bitmask()
} else {
a1.eq(vc1).bitmask()
};
let mut mask: u64 = m0 as u64 | ((m1 as u64) << 32u64);
while mask != 0 {
let off: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
if anchor_second {
let p2: u64 = off.wrapping_add(gap);
if dot_pair_ok_back(data, p2, dp) {
return p2;
}
} else if dot_pair_ok_fwd(data, off, dp) {
return off;
}
mask = mask & mask.wrapping_sub(1);
}
n
}

pub(crate) fn scan_dot_pair_hit(data: &[u8], from: u64, dp: DotPair) -> u64 {
let n: u64 = data.len() as u64;
if dp.dots == 0 || dp.dots > 8 {
return n;
}
let gap: u64 = dp.dots.wrapping_add(1);
if n <= gap || from >= n.wrapping_sub(gap) {
return n;
}
let starts: u64 = n.wrapping_sub(gap);
let a = &data[..starts as usize];
let b = &data[gap as usize..n as usize];
let folded: bool = dp.m1 != 0 || dp.m2 != 0;
let mut at: u64 = from;
if a.len() as u64 == starts && b.len() as u64 == starts && starts >= 64 {
let limit64: u64 = starts.wrapping_sub(64);
while at <= limit64 {
// Swapping (a, b) and (b1, b2) reuses the same anchor-second block scanners.
let blk: u64 = if !folded {
if dp.anchor_second {
next_dot_blk_exact_b2(a, b, at, dp.b1, dp.b2)
} else {
next_dot_blk_exact_b2(b, a, at, dp.b2, dp.b1)
}
} else if dp.anchor_second {
next_dot_blk_fold_b2(a, b, at, dp.b1, dp.m1, dp.b2, dp.m2)
} else {
next_dot_blk_fold_b2(b, a, at, dp.b2, dp.m2, dp.b1, dp.m1)
};
if blk > limit64 {
at = blk;
break;
}
let hit: u64 = drain_dot_blk64(data, a, b, blk, dp, folded);
if hit < n {
return hit;
}
at = blk.wrapping_add(64);
}
}
while at < starts {
if dp.anchor_second {
let p2: u64 = at.wrapping_add(gap);
if (data[p2 as usize] | dp.m2) == dp.b2 && dot_pair_ok_back(data, p2, dp) {
return p2;
}
} else {
if (data[at as usize] | dp.m1) == dp.b1 && dot_pair_ok_fwd(data, at, dp) {
return at;
}
}
at = at.wrapping_add(1);
}
n
}

#[inline(always)]
pub(crate) fn cp_allows_byte(cp: ClassPair, ch: u8) -> bool {
if cp.has_range {
ch.wrapping_sub(cp.cls_lo) <= cp.cls_span
} else {
cp.cls.allows(ch)
}
}

/// Exact backward check for `b1 <class>{min_rep,} b2` ending at `p2` (already matching `cp.b2`),
/// stopping once `j <= floor` (after testing `j == floor`) for monotonic cross-hit rejection.
#[inline(always)]
pub(crate) fn class_pair_ok_back(data: &[u8], p2: u64, floor: u64, cp: ClassPair) -> bool {
if cp.cls.wide || p2 >= data.len() as u64 {
return false;
}
let min_r: u64 = cp.min_rep as u64;
if p2 <= min_r {
return false;
}
let mut steps: u64 = 0;
let mut j: u64 = p2;
while j > 0 {
j -= 1;
let ch: u8 = data[j as usize];
if steps >= min_r {
if (ch | cp.m1) == cp.b1 {
return true;
}
if cp.b1_sk && ch >= 128 && sk_twin_ends_at(data, j, cp.b1) {
return true;
}
if j <= floor {
return false;
}
}
if !cp_allows_byte(cp, ch) {
return false;
}
steps += 1;
}
false
}

/// Symmetric exact forward check from `p1` (already matching `cp.b1`). On mismatch, returns the
/// first index `fail_j` (`> p1`) leaving `cp.cls` (or `data.len()`) so callers may skip
/// `(p1, fail_j)` while still re-checking `fail_j` itself as a potential new `b1` anchor.
#[inline(always)]
pub(crate) fn class_pair_ok_fwd(data: &[u8], p1: u64, cp: ClassPair) -> (bool, u64) {
let n: u64 = data.len() as u64;
if cp.cls.wide {
return (false, n);
}
let min_r: u64 = cp.min_rep as u64;
if n <= min_r || p1 >= n - min_r - 1 {
return (false, n);
}
let mut steps: u64 = 0;
let mut j: u64 = p1 + 1;
while j < n {
let ch: u8 = data[j as usize];
if steps >= min_r {
if (ch | cp.m2) == cp.b2 {
return (true, p1);
}
if cp.b2_sk && ch >= 128 && sk_twin_starts_at(data, j, cp.b2) {
return (true, p1);
}
}
if !cp_allows_byte(cp, ch) {
return (false, j);
}
steps += 1;
j += 1;
}
(false, n)
}

/// Call-free, anchor-first 128B AVX2 (`u8x32`) scanner for `b1 [cls_lo..=cls_hi]+ b2`.
/// Skips 128B with 4 anchor loads when absent; on hit, filters with the adjacent range byte
/// before returning the first candidate 64B offset `<= n - 64` (or the tail start `at`).
pub(crate) fn next_cp_blk_range(anc: &[u8], adj: &[u8], from: u64, bc: u8, bm: u8, cls_lo: u8, cls_span: u8) -> u64 {
next_blk_anchor(anc, adj, from, AnchorBlkSpec { bc, bm, p1: cls_lo, p2: cls_span, is_range: true })
}

pub(crate) fn drain_cp_blk64_range(data: &[u8], anc: &[u8], adj: &[u8], at: u64, anc_base: u64, state_in: u64, cp: ClassPair) -> (u64, u64) {
let n: u64 = data.len() as u64;
if anc.len() != adj.len() || at > anc.len() as u64 || (anc.len() as u64).wrapping_sub(at) < 64 || anc_base > n || n.wrapping_sub(anc_base) < at.wrapping_add(64) {
return (n, state_in);
}
let bc: u8 = if cp.anchor_second {
cp.b2
} else {
cp.b1
};
let bm: u8 = if cp.anchor_second {
cp.m2
} else {
cp.m1
};
let folded: bool = bm != 0;
let vbc: U8x32 = U8x32::splat(bc);
let vbm: U8x32 = U8x32::splat(bm);
let vlo: U8x32 = U8x32::splat(cp.cls_lo);
let vspan: U8x32 = U8x32::splat(cp.cls_span);
let vz: U8x32 = U8x32::splat(0);
let e0: M8x32 = if folded {
(U8x32::load(anc, at as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at as usize).eq(vbc)
};
let e1: M8x32 = if folded {
(U8x32::load(anc, at.wrapping_add(32) as usize) | vbm).eq(vbc)
} else {
U8x32::load(anc, at.wrapping_add(32) as usize).eq(vbc)
};
let r0: M8x32 = (U8x32::load(adj, at as usize) - vlo).sat_sub(vspan).eq(vz);
let r1: M8x32 = (U8x32::load(adj, at.wrapping_add(32) as usize) - vlo).sat_sub(vspan).eq(vz);
let mut mask: u64 = (e0 & r0).bitmask() as u64 | (((e1 & r1).bitmask() as u64) << 32u64);
let min_r: u64 = cp.min_rep as u64;
let blk_start: u64 = anc_base.wrapping_add(at);
let blk_end: u64 = blk_start.wrapping_add(64);
let mut state: u64 = state_in;
while mask != 0 {
let pos: u64 = blk_start.wrapping_add(mask.trailing_zeros() as u64);
if cp.anchor_second {
if class_pair_ok_back(data, pos, state, cp) {
return (pos, state);
}
if pos > min_r {
let nf: u64 = pos.wrapping_sub(min_r);
if nf > state {
state = nf;
}
}
mask = mask & mask.wrapping_sub(1);
} else {
let (ok, fail_j) = class_pair_ok_fwd(data, pos, cp);
if ok {
return (pos, state);
}
if fail_j >= blk_end {
return (n, fail_j);
}
if fail_j > pos.wrapping_add(1) {
let skip_bit: u64 = fail_j.wrapping_sub(blk_start);
mask = mask & u64::MAX.wrapping_shl(skip_bit as u32);
} else {
mask = mask & mask.wrapping_sub(1);
}
}
}
(n, if cp.anchor_second {
state
} else {
at.wrapping_add(64)
})
}

/// Scans `data` from `from` for the first exact [[ClassPair]] anchor byte offset, or `data.len()`.
/// Assumes `from` is `0` or immediately after `\n`; safe on any `from` (never traps).
pub(crate) fn scan_class_pair_hit(data: &[u8], from: u64, cp: ClassPair) -> u64 {
let n: u64 = data.len() as u64;
if cp.cls.wide || cp.min_rep > 1 {
return n;
}
let min_r: u64 = cp.min_rep as u64;
let need: u64 = min_r.wrapping_add(1);
if n <= need || from >= n.wrapping_sub(need) {
return n;
}
let bc: u8 = if cp.anchor_second {
cp.b2
} else {
cp.b1
};
let bm: u8 = if cp.anchor_second {
cp.m2
} else {
cp.m1
};
let folded: bool = bm != 0;
if cp.anchor_second {
let mut floor: u64 = 0;
let mut at: u64 = from.wrapping_add(min_r);
let anc = &data[1..n as usize];
let adj = &data[..n.wrapping_sub(1) as usize];
let span_n: u64 = n.wrapping_sub(1);
if cp.has_range && min_r >= 1 && anc.len() as u64 == span_n && adj.len() as u64 == span_n && span_n >= 64 {
let limit64: u64 = span_n.wrapping_sub(64);
while at <= limit64 {
let blk: u64 = next_cp_blk_range(anc, adj, at, bc, bm, cp.cls_lo, cp.cls_span);
if blk > limit64 {
at = blk;
break;
}
let (hit, next_floor) = drain_cp_blk64_range(data, anc, adj, blk, 1, floor, cp);
if hit < n {
return hit;
}
floor = next_floor;
at = blk.wrapping_add(64);
}
}
let mut p: u64 = at.wrapping_add(1);
while p < n {
let q: u64 = if folded {
rt::bytes::find_byte2(data, p, n, bc, bc ^ bm)
} else {
rt::bytes::find_byte(data, p, n, bc)
};
if q >= n {
return n;
}
if class_pair_ok_back(data, q, floor, cp) {
return q;
}
if q > min_r {
let nf: u64 = q.wrapping_sub(min_r);
if nf > floor {
floor = nf;
}
}
p = q.wrapping_add(1);
}
return n;
}
let end_ex: u64 = n.wrapping_sub(need);
let mut at: u64 = from;
let anc = &data[..end_ex as usize];
let adj = &data[1..end_ex.wrapping_add(1) as usize];
if cp.has_range && min_r >= 1 && anc.len() as u64 == end_ex && adj.len() as u64 == end_ex && end_ex >= 64 {
let limit64: u64 = end_ex.wrapping_sub(64);
while at <= limit64 {
let blk: u64 = next_cp_blk_range(anc, adj, at, bc, bm, cp.cls_lo, cp.cls_span);
if blk > limit64 {
at = blk;
break;
}
let (hit, next_at) = drain_cp_blk64_range(data, anc, adj, blk, 0, 0, cp);
if hit < n {
return hit;
}
at = if next_at > blk.wrapping_add(64) {
next_at
} else {
blk.wrapping_add(64)
};
}
}
let mut p: u64 = at;
while p < end_ex {
let q: u64 = if folded {
rt::bytes::find_byte2(data, p, end_ex, bc, bc ^ bm)
} else {
rt::bytes::find_byte(data, p, end_ex, bc)
};
if q >= end_ex {
return n;
}
let (ok, fail_j) = class_pair_ok_fwd(data, q, cp);
if ok {
return q;
}
p = if fail_j > q.wrapping_add(1) {
fail_j
} else {
q.wrapping_add(1)
};
}
n
}
