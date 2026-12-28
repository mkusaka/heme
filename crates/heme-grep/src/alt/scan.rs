//! `apps/bgrep/alt/scan.blood`.
use crate::*;

#[inline]
pub(crate) fn alt_holds(data: &[u8], at: u64, h: &[u8], fold: bool) -> bool {
(at + h.len() as u64) <= data.len() as u64 && (if fold {
fold_holds(data, at, h)
} else {
lit_holds(data, at, h)
})
}

#[inline]
pub(crate) fn alt_at(data: &[u8], at: u64, plan: &AltPlan, slot: &[u8], word: bool) -> Option<Submatch> {
if word && !word_left_ok(data, at) {
return None;
}
let b: u8 = data[at as usize];
let tag: u64 = slot[b as u64 as usize] as u64;
if tag == 0 {
return None;
}
if tag < 255 {
let h = &plan.needles[(tag - 1) as usize];
let end: u64 = at + h.len() as u64;
return if alt_holds(data, at, h, plan.fold) && (!word || word_right_ok(data, end)) {
Some(Submatch { start: at, end })
} else {
None
};
}
let bu: u64 = b as u64;
let lo: u64 = plan.by_first_off[bu as usize] as u64;
let hi: u64 = plan.by_first_off[(bu + 1) as usize] as u64;
for p in lo..hi {
let h = &plan.needles[plan.by_first_idx[p as usize] as u64 as usize];
if alt_holds(data, at, h, plan.fold) {
let end: u64 = at + h.len() as u64;
if !word || word_right_ok(data, end) {
return Some(Submatch { start: at, end });
}
}
}
None
}

#[inline]
pub(crate) fn alt_drain_swar(data: &[u8], base: u64, last: u64, mask: u64, plan: &AltPlan, slot: &[u8], word: bool) -> Option<Submatch> {
let mut hit: u64 = mask;
while hit != 0 {
let pos: u64 = base + (hit.trailing_zeros() as u64 >> 3);
if pos > last {
return None;
}
if slot[data[pos as usize] as u64 as usize] != 0 {
if let Some(sm) = alt_at(data, pos, plan, slot, word) {
return Some(sm);
}
}
hit = hit & (hit - 1);
}
None
}

#[inline]
pub(crate) fn alt_scan_scalar(data: &[u8], from: u64, stop: u64, plan: &AltPlan, slot: &[u8], word: bool) -> Option<Submatch> {
for at in from..stop {
if slot[data[at as usize] as u64 as usize] != 0 {
if let Some(sm) = alt_at(data, at, plan, slot, word) {
return Some(sm);
}
}
}
None
}

#[inline]
pub(crate) fn drain_alt_mask(data: &[u8], base: u64, mask: u64, plan: &AltPlan, slot: &[u8], word: bool) -> Option<Submatch> {
let mut m: u64 = mask;
while m != 0 {
let pos: u64 = base.wrapping_add(m.trailing_zeros() as u64);
if slot[data[pos as usize] as u64 as usize] != 0 {
if let Some(sm) = alt_at(data, pos, plan, slot, word) {
return Some(sm);
}
}
m = m & m.wrapping_sub(1);
}
None
}

/// Leftmost-first next hit from the wide Aho–Corasick automaton. `-w` edges are checked the
/// way the Teddy path checks them: a right-edge rejection re-asks the other arms at the same
/// start (`foo|foobar`), and a left-edge rejection skips every arm that starts there.
pub(crate) fn alt_next_wide(data: &[u8], from: u64, plan: &AltPlan, word: bool) -> Option<Submatch> {
let slot = &plan.slot[..];
let mut at: u64 = from;
if let Some(ac) = &plan.wide {
while at < data.len() as u64 {
match ac.find_bytes_at(data, at) {
None => return None,
Some(sp) => {
let lo: u64 = sp.lo;
let hi: u64 = sp.hi;
if !word {
return Some(Submatch { start: lo, end: hi });
}
if word_left_ok(data, lo) {
if word_right_ok(data, hi) {
return Some(Submatch { start: lo, end: hi });
}
if let Some(sm) = alt_at(data, lo, plan, slot, true) {
return Some(sm);
}
}
at = lo + 1;
},
}
}
return None;
}
alt_next(data, from, plan, word)
}

pub(crate) fn alt_next_teddy_word(data: &[u8], from: u64, td: &heme_regex::Teddy, plan: &AltPlan) -> Option<Submatch> {
let slot = &plan.slot[..];
let mut at: u64 = from;
while at < data.len() as u64 {
match td.find_at(data, at) {
None => return None,
Some(mm) => {
if word_left_ok(data, mm.lo) {
if word_right_ok(data, mm.hi) {
return Some(Submatch { start: mm.lo, end: mm.hi });
}
// Left edge is bounded; a later branch starting at `mm.lo` (e.g. `foo|foobar`
// or `foo-|foo`) may still satisfy the right word boundary.
if let Some(sm) = alt_at(data, mm.lo, plan, slot, true) {
return Some(sm);
}
}
at = mm.lo + 1;
},
}
}
None
}

#[inline]
pub(crate) fn alt_next_teddy(data: &[u8], from: u64, td: &heme_regex::Teddy, plan: &AltPlan, word: bool) -> Option<Submatch> {
if !word {
return match td.find_at(data, from) {
Some(mm) => Some(Submatch { start: mm.lo, end: mm.hi }),
None => None,
};
}
alt_next_teddy_word(data, from, td, plan)
}

pub(crate) fn alt_next(data: &[u8], from: u64, plan: &AltPlan, word: bool) -> Option<Submatch> {
let set = &plan.set[..];
let slot = &plan.slot[..];
let mut at: u64 = from;
while at + 64 <= data.len() as u64 {
let mut m: u64 = mask64_set(data, at, set);
while m != 0 {
match alt_at(data, at + m.trailing_zeros() as u64, plan, slot, word) {
Some(sm) => return Some(sm),
None => { m = m & (m - 1); },
}
}
at = at + 64;
}
alt_scan_scalar(data, at, data.len() as u64, plan, slot, word)
}

pub(crate) fn alt_next_range_one(data: &[u8], from: u64, r0: AltSpan, plan: &AltPlan, word: bool) -> Option<Submatch> {
if from >= data.len() as u64 {
return None;
}
let sr: SwarRange = swar_range(r0.lo, r0.span, r0.fold_mask);
let sr_exact: SwarRange = SwarRange { below: sr.below, above: sr.above, fm: 0 };
let slot = &plan.slot[..];
let last: u64 = (data.len() as u64).wrapping_sub(1);
let mut at: u64 = from;
if r0.fold_mask == 0 {
while at.wrapping_add(256) <= data.len() as u64 {
if block_range_one(&data[at as usize..at.wrapping_add(256) as usize], r0.lo, r0.span) {
let mut r: u64 = at;
while r < at.wrapping_add(256) {
let hit: u64 = swar_in_range(load_u64_le(data, r), sr_exact);
if let Some(sm) = alt_drain_swar(data, r, last, hit, plan, slot, word) {
return Some(sm);
}
r = r.wrapping_add(8);
}
}
at = at.wrapping_add(256);
}
}
while at.wrapping_add(8) <= data.len() as u64 {
let hit: u64 = swar_in_range(load_u64_le(data, at), sr);
if let Some(sm) = alt_drain_swar(data, at, last, hit, plan, slot, word) {
return Some(sm);
}
at = at.wrapping_add(8);
}
alt_scan_scalar(data, at, data.len() as u64, plan, slot, word)
}

pub(crate) fn alt_next_range_pair(data: &[u8], from: u64, r0: AltSpan, r1: AltSpan, col1: u64, plan: &AltPlan, word: bool) -> Option<Submatch> {
if (data.len() as u64) < plan.min_len || from > (data.len() as u64).wrapping_sub(plan.min_len) {
return None;
}
let last: u64 = (data.len() as u64).wrapping_sub(plan.min_len);
let sr0: SwarRange = swar_range(r0.lo, r0.span, r0.fold_mask);
let sr1: SwarRange = swar_range(r1.lo, r1.span, r1.fold_mask);
let slot = &plan.slot[..];
let mut at: u64 = from;
let mut sparse_skip: bool = true;
while at <= last && at.wrapping_add(256).wrapping_add(col1) <= data.len() as u64 {
if sparse_skip {
let any: bool = if r0.fold_mask == 0 && r1.fold_mask == 0 {
block_range_pair(&data[at as usize..at.wrapping_add(256) as usize], &data[at.wrapping_add(col1) as usize..at.wrapping_add(col1).wrapping_add(256) as usize], r0.lo, r0.span, r1.lo, r1.span)
} else {
block_range_pair_fold(&data[at as usize..at.wrapping_add(256) as usize], &data[at.wrapping_add(col1) as usize..at.wrapping_add(col1).wrapping_add(256) as usize], r0.lo, r0.span, r0.fold_mask, r1.lo, r1.span, r1.fold_mask)
};
if !any {
at = at.wrapping_add(256);
continue;
}
}
let mut r: u64 = at;
let mut had_hit: bool = false;
while r < at.wrapping_add(256) {
let hit: u64 = swar_in_range(load_u64_le(data, r), sr0) & swar_in_range(load_u64_le(data, r.wrapping_add(col1)), sr1);
if hit != 0 {
had_hit = true;
if let Some(sm) = alt_drain_swar(data, r, last, hit, plan, slot, word) {
return Some(sm);
}
}
r = r.wrapping_add(8);
}
sparse_skip = !had_hit;
at = at.wrapping_add(256);
}
while at <= last && at.wrapping_add(8).wrapping_add(col1) <= data.len() as u64 {
let hit: u64 = swar_in_range(load_u64_le(data, at), sr0) & swar_in_range(load_u64_le(data, at.wrapping_add(col1)), sr1);
if let Some(sm) = alt_drain_swar(data, at, last, hit, plan, slot, word) {
return Some(sm);
}
at = at.wrapping_add(8);
}
alt_scan_scalar(data, at, last.wrapping_add(1), plan, slot, word)
}

#[inline]
pub(crate) fn alt_drain_block(data: &[u8], at: u64, stop: u64, use_swar: bool, sr0: SwarRange, plan: &AltPlan, slot: &[u8], word: bool) -> Option<Submatch> {
let mut r: u64 = at;
if use_swar {
while r.wrapping_add(8) <= stop {
let hit: u64 = swar_in_range(load_u64_le(data, r), sr0);
if let Some(sm) = alt_drain_swar(data, r, stop.wrapping_sub(1), hit, plan, slot, word) {
return Some(sm);
}
r = r.wrapping_add(8);
}
}
alt_scan_scalar(data, r, stop, plan, slot, word)
}

#[inline]
pub(crate) fn plan_swar0(plan: &AltPlan, sr0: &mut SwarRange) -> bool {
match plan.range0 {
Some(r0) => {
*sr0 = swar_range(r0.lo, r0.span, r0.fold_mask);
true
},
None => false,
}
}

/// Adaptive 256-byte AVX2 block skip; promotes `mode` `0 -> 1 -> 2` after consecutive false hits.
pub(crate) fn alt_next_set_range(data: &[u8], from: u64, sr: SetRange, plan: &AltPlan, word: bool, mode: &mut u8, has_alt: bool, fp_streak: &mut u64) -> Option<Submatch> {
if (data.len() as u64) < plan.min_len || from > (data.len() as u64).wrapping_sub(plan.min_len) {
return None;
}
let last: u64 = (data.len() as u64).wrapping_sub(plan.min_len);
let slot = &plan.slot[..];
let mut at: u64 = from;
let mut sr0: SwarRange = SwarRange { below: 0, above: 0, fm: 0 };
let use_swar: bool = plan_swar0(plan, &mut sr0);
while at <= last && at.wrapping_add(256).wrapping_add(sr.max_col) <= data.len() as u64 {
let blk_hit: bool = if sr.has_rng2 {
block_set5_range2(&data[at.wrapping_add(sr.set_col) as usize..at.wrapping_add(sr.set_col).wrapping_add(256) as usize], &data[at.wrapping_add(sr.rng_col) as usize..at.wrapping_add(sr.rng_col).wrapping_add(256) as usize], &data[at.wrapping_add(sr.rng2_col) as usize..at.wrapping_add(sr.rng2_col).wrapping_add(256) as usize], sr.sa, sr.lo, sr.span, sr.lo2, sr.span2)
} else {
block_set5_range(&data[at.wrapping_add(sr.set_col) as usize..at.wrapping_add(sr.set_col).wrapping_add(256) as usize], &data[at.wrapping_add(sr.rng_col) as usize..at.wrapping_add(sr.rng_col).wrapping_add(256) as usize], sr.sa, sr.lo, sr.span)
};
if blk_hit {
let stop: u64 = if at.wrapping_add(256) <= last {
at.wrapping_add(256)
} else {
last.wrapping_add(1)
};
if let Some(sm) = alt_drain_block(data, at, stop, use_swar, sr0, plan, slot, word) {
*fp_streak = 0;
return Some(sm);
}
*fp_streak = (*fp_streak).wrapping_add(2);
if *fp_streak >= 8 {
*fp_streak = 0;
*mode = if *mode == 0 && has_alt {
1
} else {
2
};
return alt_next_dispatch(data, at.wrapping_add(256), plan, word, mode, fp_streak);
}
} else if *fp_streak > 0 {
*fp_streak = (*fp_streak).wrapping_sub(1);
}
at = at.wrapping_add(256);
}
alt_scan_scalar(data, at, last.wrapping_add(1), plan, slot, word)
}

pub(crate) fn alt_next_pair_set(data: &[u8], from: u64, ps: PairSet, plan: &AltPlan, word: bool, mode: &mut u8, fp_streak: &mut u64) -> Option<Submatch> {
if (data.len() as u64) < plan.min_len || from > (data.len() as u64).wrapping_sub(plan.min_len) {
return None;
}
let last: u64 = (data.len() as u64).wrapping_sub(plan.min_len);
let slot = &plan.slot[..];
let mut at: u64 = from;
let mut sr0: SwarRange = SwarRange { below: 0, above: 0, fm: 0 };
let use_swar: bool = plan_swar0(plan, &mut sr0);
let six: bool = ps.n_set <= 6;
let exact: bool = ps.fm0 == 0 && ps.fm1 == 0;
let mut alt_t: bool = false;
let mut t_fp: u64 = 0;
while at <= last && at.wrapping_add(256).wrapping_add(ps.max_col) <= data.len() as u64 {
let sa_sl = &data[at.wrapping_add(ps.c0) as usize..at.wrapping_add(ps.c0).wrapping_add(256) as usize];
let sb_sl = &data[at.wrapping_add(ps.c1) as usize..at.wrapping_add(ps.c1).wrapping_add(256) as usize];
let mut blk_hit: bool = !ps.has_fast || (if six {
block_set_range_ex(sa_sl, sb_sl, ps.sa, ps.lo, ps.span, true)
} else {
block_set_range_ex(sa_sl, sb_sl, ps.sa, ps.lo, ps.span, false)
});
if blk_hit && ps.has_trip {
let sc_sl = &data[at.wrapping_add(ps.c2) as usize..at.wrapping_add(ps.c2).wrapping_add(256) as usize];
let sd_sl = &data[at.wrapping_add(ps.c3) as usize..at.wrapping_add(ps.c3).wrapping_add(256) as usize];
let s1: bool = block_trip8(if alt_t {
sd_sl
} else {
sa_sl
}, sb_sl, sc_sl, if alt_t {
ps.pd
} else {
ps.pa
}, ps.pb, ps.pc, ps.fm0);
blk_hit = s1 && (ps.c3 == ps.c2 || block_trip8(if alt_t {
sa_sl
} else {
sd_sl
}, sb_sl, sc_sl, if alt_t {
ps.pa
} else {
ps.pd
}, ps.pb, ps.pc, ps.fm0));
if s1 && !blk_hit {
t_fp = t_fp.wrapping_add(2);
if t_fp >= 8 {
alt_t = !alt_t;
t_fp = 0;
}
} else if t_fp > 0 {
t_fp = t_fp.wrapping_sub(1);
}
} else if blk_hit && ps.has_pair {
blk_hit = if exact {
block_pair8(sa_sl, sb_sl, ps.pa, ps.pb, 0, 0, false)
} else {
block_pair8(sa_sl, sb_sl, ps.pa, ps.pb, ps.fm0, ps.fm1, true)
};
}
if blk_hit {
let stop: u64 = if at.wrapping_add(256) <= last {
at.wrapping_add(256)
} else {
last.wrapping_add(1)
};
if let Some(sm) = alt_drain_block(data, at, stop, use_swar, sr0, plan, slot, word) {
*fp_streak = 0;
return Some(sm);
}
*fp_streak = (*fp_streak).wrapping_add(2);
if *fp_streak >= 8 && (matches!(plan.range0, Some(_)) || plan.set.len() <= 6) {
*fp_streak = 0;
*mode = 2;
return alt_next_dispatch(data, at.wrapping_add(256), plan, word, mode, fp_streak);
}
} else if *fp_streak > 0 {
*fp_streak = (*fp_streak).wrapping_sub(1);
}
at = at.wrapping_add(256);
}
alt_scan_scalar(data, at, last.wrapping_add(1), plan, slot, word)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AltPairLaneSpec {
pub a0: u8,
pub b0: u8,
pub a1: u8,
pub b1: u8,
pub a2: u8,
pub b2: u8,
pub a3: u8,
pub b3: u8,
pub fm0: u8,
pub fm1: u8,
pub nbranch: u8,
}

#[inline(always)]
pub(crate) fn alt_pair_mask32(a: &[u8], b: &[u8], at: u64, sp: AltPairLaneSpec) -> M8x32 {
let raw_x: U8x32 = U8x32::load(a, at as usize);
let raw_y: U8x32 = U8x32::load(b, at as usize);
let x: U8x32 = if sp.fm0 != 0 {
raw_x | U8x32::splat(sp.fm0)
} else {
raw_x
};
let y: U8x32 = if sp.fm1 != 0 {
raw_y | U8x32::splat(sp.fm1)
} else {
raw_y
};
let m: M8x32 = (x.eq(U8x32::splat(sp.a0)) & y.eq(U8x32::splat(sp.b0))) | (x.eq(U8x32::splat(sp.a1)) & y.eq(U8x32::splat(sp.b1)));
if sp.nbranch == 3 {
m | (x.eq(U8x32::splat(sp.a2)) & y.eq(U8x32::splat(sp.b2)))
} else if sp.nbranch == 4 {
m | ((x.eq(U8x32::splat(sp.a2)) & y.eq(U8x32::splat(sp.b2))) | (x.eq(U8x32::splat(sp.a3)) & y.eq(U8x32::splat(sp.b3))))
} else {
m
}
}

/// Call-free inner skip across 64-byte (`2x u8x32`) then 32-byte (`1x u8x32`) chunks, advancing
/// `at` to the first non-zero candidate mask (or tail start when returning `0`) and setting `step`.
#[inline(always)]
pub(crate) fn alt_next_pair_hit(a: &[u8], b: &[u8], at: &mut u64, step: &mut u64, sp: AltPairLaneSpec) -> u64 {
let n: u64 = a.len() as u64;
if b.len() as u64 != n || *at >= n {
return 0;
}
if n >= 64 && *at <= n.wrapping_sub(64) {
let limit64: u64 = n.wrapping_sub(64);
while *at <= limit64 {
let ma: M8x32 = alt_pair_mask32(a, b, *at, sp);
let mb: M8x32 = alt_pair_mask32(a, b, (*at).wrapping_add(32), sp);
if (ma | mb).any() {
*step = 64;
return ma.bitmask() as u64 | ((mb.bitmask() as u64) << 32u64);
}
*at = (*at).wrapping_add(64);
}
}
while n.wrapping_sub(*at) >= 32 {
let pm: u64 = alt_pair_mask32(a, b, *at, sp).bitmask() as u64;
if pm != 0 {
*step = 32;
return pm;
}
*at = (*at).wrapping_add(32);
}
0
}

#[inline(always)]
pub(crate) fn alt_next_pair(data: &[u8], from: u64, sp: SmallPair, plan: &AltPlan, word: bool, ls: AltPairLaneSpec) -> Option<Submatch> {
if (data.len() as u64) < plan.min_len || from > (data.len() as u64).wrapping_sub(plan.min_len) {
return None;
}
let starts: u64 = (data.len() as u64).wrapping_sub(from).wrapping_sub(plan.min_len).wrapping_add(1);
let slot = &plan.slot[..];
let a = &data[from.wrapping_add(sp.c0) as usize..from.wrapping_add(sp.c0).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(sp.c1) as usize..from.wrapping_add(sp.c1).wrapping_add(starts) as usize];
let mut at: u64 = 0;
let mut step: u64 = 0;
loop {
let mask: u64 = alt_next_pair_hit(a, b, &mut at, &mut step, ls);
if mask == 0 {
break;
}
if let Some(sm) = drain_alt_mask(data, from.wrapping_add(at), mask, plan, slot, word) {
return Some(sm);
}
at = at.wrapping_add(step);
}
alt_scan_scalar(data, from.wrapping_add(at), from.wrapping_add(starts), plan, slot, word)
}

pub(crate) fn alt_next_pair2_exact(data: &[u8], from: u64, sp: SmallPair, plan: &AltPlan, word: bool) -> Option<Submatch> {
alt_next_pair(data, from, sp, plan, word, AltPairLaneSpec { a0: sp.a0, b0: sp.b0, a1: sp.a1, b1: sp.b1, a2: 0, b2: 0, a3: 0, b3: 0, fm0: 0, fm1: 0, nbranch: 2 })
}

/// Inline scalar 3rd-column verifier for [[next_trip3_hit64]]. Returns the first lane in `0..64`
/// whose bit is set in `mask` and matches all three columns of one branch in `sp`, or `64` if none.
#[inline]
pub(crate) fn trip3_c2_first_bit(a: &[u8], b: &[u8], d: &[u8], at: u64, mask: u64, sp: SmallPair) -> u64 {
let n: u64 = a.len() as u64;
if mask == 0 || b.len() as u64 != n || d.len() as u64 != n || at >= n {
return 64;
}
let mut m: u64 = mask;
while m != 0 {
let bit: u64 = m.trailing_zeros() as u64;
if bit < n.wrapping_sub(at) {
let p: u64 = at.wrapping_add(bit);
let xa: u8 = a[p as usize];
let xb: u8 = b[p as usize];
let xd: u8 = d[p as usize];
if (xa == sp.a0 && xb == sp.b0 && xd == sp.d0) || (xa == sp.a1 && xb == sp.b1 && xd == sp.d1) || (xa == sp.a2 && xb == sp.b2 && xd == sp.d2) {
return bit;
}
}
m = m & m.wrapping_sub(1);
}
64
}

/// Call-free 64-byte/iter (`2x u8x32`) 3-branch, 2-column-first exact candidate finder with lazy
/// inline scalar 3rd-column filtering ([[trip3_c2_first_bit]]). Keeps only 6 splat vectors live in
/// the 64B loop and loads column `d` only when `(ma | mb)` is non-zero.
pub(crate) fn next_trip3_hit64(a: &[u8], b: &[u8], d: &[u8], from: u64, sp: SmallPair) -> u64 {
let n: u64 = a.len() as u64;
if b.len() as u64 != n || d.len() as u64 != n || from >= n {
return n;
}
let ls = AltPairLaneSpec { a0: sp.a0, b0: sp.b0, a1: sp.a1, b1: sp.b1, a2: sp.a2, b2: sp.b2, a3: 0, b3: 0, fm0: 0, fm1: 0, nbranch: 3 };
let mut at: u64 = from;
let mut step: u64 = 0;
loop {
let mask: u64 = alt_next_pair_hit(a, b, &mut at, &mut step, ls);
if mask == 0 {
return at;
}
let off: u64 = trip3_c2_first_bit(a, b, d, at, mask, sp);
if off < 64 {
return at.wrapping_add(off);
}
at = at.wrapping_add(step);
}
}

/// Call-free 128-byte/iter (`4x u8x32`) 1-column rare-byte finder for 4 exact branches.
/// Returns the first candidate offset in `from..a.len()`, or the start of the `< 32`-byte tail.
pub(crate) fn next_quad1_hit128(a: &[u8], from: u64, sq: SmallQuad) -> u64 {
let n: u64 = a.len() as u64;
if from >= n {
return n;
}
let va0: U8x32 = U8x32::splat(sq.a0);
let va1: U8x32 = U8x32::splat(sq.a1);
let va2: U8x32 = U8x32::splat(sq.a2);
let va3: U8x32 = U8x32::splat(sq.a3);
let mut at: u64 = from;
if n >= 128 && at <= n.wrapping_sub(128) {
let limit128: u64 = n.wrapping_sub(128);
while at <= limit128 {
let w0_: &[_; 128] = rt::window(a, at);
let x0: U8x32 = U8x32::load(w0_, 0);
let m0: M8x32 = (x0.eq(va0) | x0.eq(va1)) | (x0.eq(va2) | x0.eq(va3));
let x1: U8x32 = U8x32::load(w0_, 32);
let m1: M8x32 = (x1.eq(va0) | x1.eq(va1)) | (x1.eq(va2) | x1.eq(va3));
let x2: U8x32 = U8x32::load(w0_, 64);
let m2: M8x32 = (x2.eq(va0) | x2.eq(va1)) | (x2.eq(va2) | x2.eq(va3));
let x3: U8x32 = U8x32::load(w0_, 96);
let m3: M8x32 = (x3.eq(va0) | x3.eq(va1)) | (x3.eq(va2) | x3.eq(va3));
if ((m0 | m1) | (m2 | m3)).any() {
let lo: u64 = m0.bitmask() as u64 | ((m1.bitmask() as u64) << 32u64);
if lo != 0 {
return at.wrapping_add(lo.trailing_zeros() as u64);
}
let hi: u64 = m2.bitmask() as u64 | ((m3.bitmask() as u64) << 32u64);
return at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
}
at = at.wrapping_add(128);
}
}
while n.wrapping_sub(at) >= 32 {
let x: U8x32 = U8x32::load(a, at as usize);
let pm: u32 = ((x.eq(va0) | x.eq(va1)) | (x.eq(va2) | x.eq(va3))).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
at
}

/// Inline scalar 3rd-column verifier for [[next_quad2_hit64]]. Returns the first lane in `0..64`
/// whose bit is set in `mask` and matches all three columns of one branch in `sq`, or `64` if none.
/// Uses scalar GPR loads only to avoid adding vector register pressure on the miss path.
#[inline]
pub(crate) fn quad_c2_first_bit(a: &[u8], b: &[u8], d: &[u8], at: u64, mask: u64, sq: SmallQuad) -> u64 {
let n: u64 = a.len() as u64;
if mask == 0 || !sq.has_c2 || b.len() as u64 != n || d.len() as u64 != n || at >= n {
return 64;
}
let mut m: u64 = mask;
while m != 0 {
let bit: u64 = m.trailing_zeros() as u64;
if bit < n.wrapping_sub(at) {
let p: u64 = at.wrapping_add(bit);
let xa: u8 = a[p as usize];
let xb: u8 = b[p as usize];
let xd: u8 = d[p as usize];
if (xa == sq.a0 && xb == sq.b0 && xd == sq.d0) || (xa == sq.a1 && xb == sq.b1 && xd == sq.d1) || (xa == sq.a2 && xb == sq.b2 && xd == sq.d2) || (xa == sq.a3 && xb == sq.b3 && xd == sq.d3) {
return bit;
}
}
m = m & m.wrapping_sub(1);
}
64
}

/// Call-free-on-miss 64-byte/iter (`2x u8x32`) 2-column-first exact finder for 4 branches with
/// lazy cold 3rd-column filtering ([[quad_c2_first_bit]]). Keeps only 8 splat vectors live in the
/// 64B loop to limit YMM register pressure on the miss path.
pub(crate) fn next_quad2_hit64(a: &[u8], b: &[u8], d: &[u8], from: u64, sq: SmallQuad) -> u64 {
let n: u64 = a.len() as u64;
if b.len() as u64 != n || (sq.has_c2 && d.len() as u64 != n) || from >= n {
return n;
}
let ls = AltPairLaneSpec { a0: sq.a0, b0: sq.b0, a1: sq.a1, b1: sq.b1, a2: sq.a2, b2: sq.b2, a3: sq.a3, b3: sq.b3, fm0: 0, fm1: 0, nbranch: 4 };
let mut at: u64 = from;
let mut step: u64 = 0;
loop {
let mask: u64 = alt_next_pair_hit(a, b, &mut at, &mut step, ls);
if mask == 0 {
return at;
}
if step == 32 || !sq.has_c2 {
return at.wrapping_add(mask.trailing_zeros() as u64);
}
let off: u64 = quad_c2_first_bit(a, b, d, at, mask, sq);
if off < 64 {
return at.wrapping_add(off);
}
at = at.wrapping_add(step);
}
}

#[inline]
pub(crate) fn quad_teddy_add(lo: &mut [u8; 32], hi: &mut [u8; 32], b: u8, bit: u8) {
let l: u64 = (b & 15) as u64;
let h: u64 = (b >> 4u8) as u64;
lo[l as usize] = lo[l as usize] | bit;
lo[(l + 16) as usize] = lo[(l + 16) as usize] | bit;
hi[h as usize] = hi[h as usize] | bit;
hi[(h + 16) as usize] = hi[(h + 16) as usize] | bit;
}

/// Call-free single-load 64-byte/iter 3-byte SlimTeddy scanner (`u8x32.swizzle` + `alignr`) for
/// four exact needles (one dedicated bucket bit per needle, zero nibble collisions).
/// Returns the first candidate start `s >= from` in `s_buf` matching a 3-byte window, or the
/// first unchecked start when fewer than 34 bytes remain.
pub(crate) fn next_quad_teddy3_hit64(s_buf: &[u8], from: u64, lo0: U8x32, hi0: U8x32, lo1: U8x32, hi1: U8x32, lo2: U8x32, hi2: U8x32) -> u64 {
let n: u64 = s_buf.len() as u64;
if n < 32 || from > n.wrapping_sub(32) {
return from;
}
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let zero: U8x32 = U8x32::splat(0);
let mut prev0: U8x32 = zero;
let mut prev1: U8x32 = zero;
let mut pos: u64 = from;
if n >= 64 && pos <= n.wrapping_sub(64) {
let limit64: u64 = n.wrapping_sub(64);
while pos <= limit64 {
let va: U8x32 = U8x32::load(s_buf, pos as usize);
let la: U8x32 = va & m0f;
let ha: U8x32 = va >> sh4;
let r0a: U8x32 = lo0.swizzle(la) & hi0.swizzle(ha);
let r1a: U8x32 = lo1.swizzle(la) & hi1.swizzle(ha);
let r2a: U8x32 = lo2.swizzle(la) & hi2.swizzle(ha);
let ca: U8x32 = r2a & U8x32::alignr::<31>(prev1, r1a) & U8x32::alignr::<30>(prev0, r0a);
let vb: U8x32 = U8x32::load(s_buf, pos.wrapping_add(32) as usize);
let lb: U8x32 = vb & m0f;
let hb: U8x32 = vb >> sh4;
let r0b: U8x32 = lo0.swizzle(lb) & hi0.swizzle(hb);
let r1b: U8x32 = lo1.swizzle(lb) & hi1.swizzle(hb);
let r2b: U8x32 = lo2.swizzle(lb) & hi2.swizzle(hb);
let cb: U8x32 = r2b & U8x32::alignr::<31>(r1a, r1b) & U8x32::alignr::<30>(r0a, r0b);
if (!(ca | cb).eq(zero)).any() {
let ma: u32 = (!ca.eq(zero)).bitmask();
if ma != 0 {
return pos.wrapping_add((ma as u64).trailing_zeros() as u64).wrapping_sub(2);
}
return pos.wrapping_add(32).wrapping_add(((!cb.eq(zero)).bitmask() as u64).trailing_zeros() as u64).wrapping_sub(2);
}
prev0 = r0b;
prev1 = r1b;
pos = pos.wrapping_add(64);
}
}
if n.wrapping_sub(pos) >= 32 {
let v: U8x32 = U8x32::load(s_buf, pos as usize);
let l: U8x32 = v & m0f;
let h: U8x32 = v >> sh4;
let r0: U8x32 = lo0.swizzle(l) & hi0.swizzle(h);
let r1: U8x32 = lo1.swizzle(l) & hi1.swizzle(h);
let r2: U8x32 = lo2.swizzle(l) & hi2.swizzle(h);
let cc: U8x32 = r2 & U8x32::alignr::<31>(prev1, r1) & U8x32::alignr::<30>(prev0, r0);
let mc: u32 = (!cc.eq(zero)).bitmask();
if mc != 0 {
return pos.wrapping_add((mc as u64).trailing_zeros() as u64).wrapping_sub(2);
}
pos = pos.wrapping_add(32);
}
if pos > from {
pos.wrapping_sub(2)
} else {
from
}
}

pub(crate) fn drive_quad_teddy3<S: MatchSink>(data: &[u8], plan: &AltPlan, flags: MatchFlags, limit: Option<u64>, sink: &mut S) -> bool {
let mut idx: [u64; 4] = [0u64; 4];
let mut k: u64 = 0;
for i in 0u64..plan.needles.len() as u64 {
if !plan.needles[i as usize].is_empty() {
if k >= 4 {
return false;
}
idx[k as usize] = i;
k = k.wrapping_add(1);
}
}
if k != 4 || plan.min_len < 3 {
return false;
}
if (data.len() as u64) < plan.min_len {
return true;
}
let h0 = &plan.needles[idx[0] as usize];
let h1 = &plan.needles[idx[1] as usize];
let h2 = &plan.needles[idx[2] as usize];
let h3 = &plan.needles[idx[3] as usize];
if (h0.len() as u64) < plan.min_len || (h1.len() as u64) < plan.min_len || (h2.len() as u64) < plan.min_len || (h3.len() as u64) < plan.min_len {
return false;
}
let c: u64 = best_quad_trigram_col(h0, h1, h2, h3, plan.min_len);
let mut lo0a: [u8; 32] = [0u8; 32];
let mut hi0a: [u8; 32] = [0u8; 32];
let mut lo1a: [u8; 32] = [0u8; 32];
let mut hi1a: [u8; 32] = [0u8; 32];
let mut lo2a: [u8; 32] = [0u8; 32];
let mut hi2a: [u8; 32] = [0u8; 32];
for j in 0u64..4 {
let hj = &plan.needles[idx[j as usize] as usize];
let bit: u8 = 1u64.wrapping_shl(j as u32) as u8;
quad_teddy_add(&mut lo0a, &mut hi0a, hj[c as usize], bit);
quad_teddy_add(&mut lo1a, &mut hi1a, hj[c.wrapping_add(1) as usize], bit);
quad_teddy_add(&mut lo2a, &mut hi2a, hj[c.wrapping_add(2) as usize], bit);
}
let lo0: U8x32 = U8x32::from_array(lo0a);
let hi0: U8x32 = U8x32::from_array(hi0a);
let lo1: U8x32 = U8x32::from_array(lo1a);
let hi1: U8x32 = U8x32::from_array(hi1a);
let lo2: U8x32 = U8x32::from_array(lo2a);
let hi2: U8x32 = U8x32::from_array(hi2a);
let starts: u64 = (data.len() as u64).wrapping_sub(plan.min_len).wrapping_add(1);
let s_buf = &data[c as usize..c.wrapping_add(starts).wrapping_add(2) as usize];
let slot = &plan.slot[..];
if slot.len() < 256 {
return true;
}
let mut p: u64 = 0;
while p < starts {
let hit: u64 = if (s_buf.len() as u64).wrapping_sub(p) >= 32 {
next_quad_teddy3_hit64(s_buf, p, lo0, hi0, lo1, hi1, lo2, hi2)
} else {
p
};
if hit >= starts {
return true;
}
if (s_buf.len() as u64).wrapping_sub(hit) < 34 {
match alt_scan_scalar(data, hit, starts, plan, slot, flags.word) {
None => return true,
Some(sm) => {
p = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
continue;
},
}
}
if slot[data[hit as usize] as u64 as usize] != 0 && let Some(sm) = alt_at(data, hit, plan, slot, flags.word) {
p = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
} else {
p = hit.wrapping_add(1);
}
}
true
}

/// Word-boundary mode for [[SmallQuad]] shared-pair scanning.
#[derive(Clone, Copy, Debug)]
pub(crate) enum WordMode {
Any,
Whole,
}

impl SmallQuad {
/// Whether all four branches of `sq` share the same `(c0, c1)` byte pair.
#[inline(always)]
pub(crate) fn same_pair(self) -> bool {
self.a0 == self.a1 && self.a0 == self.a2 && self.a0 == self.a3 && self.b0 == self.b1 && self.b0 == self.b2 && self.b0 == self.b3
}
}

/// Shared-pair fast path for [[alt_next_quad_exact]] when all four branches share `(c0, c1)`
/// (such as `500|501|502|503`): reuses the 64-byte/iter [[next_pair_hit128]] scanner and checks
/// the optional 3rd column before calling [[alt_at]], staying out of line so the 4-pair scanner is
/// untouched.
#[inline(never)]
pub(crate) fn alt_next_quad_same_pair(data: &[u8], from: u64, a: &[u8], b: &[u8], d: &[u8], starts: u64, sq: SmallQuad, plan: &AltPlan, slot: &[u8], word: WordMode) -> Option<Submatch> {
let check_word: bool = matches!(word, WordMode::Whole);
let mut at: u64 = 0;
while at < starts {
let hit: u64 = next_pair_hit128(a, b, at, sq.a0, sq.b0);
if hit >= starts {
return None;
}
if !sq.has_c2 || d[hit as usize] == sq.d0 || d[hit as usize] == sq.d1 || d[hit as usize] == sq.d2 || d[hit as usize] == sq.d3 {
if slot[data[from.wrapping_add(hit) as usize] as u64 as usize] != 0 {
if let Some(sm) = alt_at(data, from.wrapping_add(hit), plan, slot, check_word) {
return Some(sm);
}
}
}
at = hit.wrapping_add(1);
}
None
}

pub(crate) fn alt_next_quad_exact(data: &[u8], from: u64, sq: SmallQuad, plan: &AltPlan, word: bool) -> Option<Submatch> {
if plan.min_len < 2 || (data.len() as u64) < plan.min_len || from > (data.len() as u64).wrapping_sub(plan.min_len) {
return None;
}
if sq.c0 >= plan.min_len || sq.c1 >= plan.min_len || (sq.has_c2 && sq.c2 >= plan.min_len) {
return None;
}
let starts: u64 = (data.len() as u64).wrapping_sub(from).wrapping_sub(plan.min_len).wrapping_add(1);
let slot = &plan.slot[..];
if slot.len() < 256 {
return None;
}
if !sq.rare_c0 && let Some(td) = &plan.teddy {
return alt_next_teddy(data, from, td, plan, word);
}
let a = &data[from.wrapping_add(sq.c0) as usize..from.wrapping_add(sq.c0).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(sq.c1) as usize..from.wrapping_add(sq.c1).wrapping_add(starts) as usize];
let d = if sq.has_c2 {
&data[from.wrapping_add(sq.c2) as usize..from.wrapping_add(sq.c2).wrapping_add(starts) as usize]
} else {
a
};
if a.len() as u64 != starts || b.len() as u64 != starts || d.len() as u64 != starts {
return None;
}
if sq.same_pair() {
let wm: WordMode = if word {
WordMode::Whole
} else {
WordMode::Any
};
return alt_next_quad_same_pair(data, from, a, b, d, starts, sq, plan, slot, wm);
}
let mut at: u64 = 0;
let mut use_one: bool = sq.rare_c0 && starts >= 128;
let mut fp: u64 = 0;
while starts.wrapping_sub(at) >= 32 {
let hit: u64 = if use_one {
next_quad1_hit128(a, at, sq)
} else {
next_quad2_hit64(a, b, d, at, sq)
};
if hit >= starts {
return None;
}
if starts.wrapping_sub(hit) < 32 {
return alt_scan_scalar(data, from.wrapping_add(hit), from.wrapping_add(starts), plan, slot, word);
}
if slot[data[from.wrapping_add(hit) as usize] as u64 as usize] != 0 {
if let Some(sm) = alt_at(data, from.wrapping_add(hit), plan, slot, word) {
return Some(sm);
}
}
if use_one {
fp = fp.wrapping_add(1);
if fp >= 4 && (hit >> 10u64) < fp {
use_one = false;
}
}
at = hit.wrapping_add(1);
}
alt_scan_scalar(data, from.wrapping_add(at), from.wrapping_add(starts), plan, slot, word)
}

pub(crate) fn drive_small_quad<S: MatchSink>(data: &[u8], sq: SmallQuad, plan: &AltPlan, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if plan.min_len < 2 || flags.fold || budget_spent(limit) {
return;
}
if !sq.rare_c0 {
if plan.min_len >= 3 && data.len() as u64 >= plan.min_len.wrapping_add(32) && drive_quad_teddy3(data, plan, flags, limit, sink) {
return;
}
if let Some(td) = &plan.teddy {
let mut p: u64 = 0;
while p < data.len() as u64 {
match alt_next_teddy(data, p, td, plan, flags.word) {
None => return,
Some(sm) => { p = sink.on_span(data, sm.start, sm.end, flags.spans, limit); },
}
}
return;
}
}
let mut p: u64 = 0;
while p < data.len() as u64 {
match alt_next_quad_exact(data, p, sq, plan, flags.word) {
None => return,
Some(sm) => { p = sink.on_span(data, sm.start, sm.end, flags.spans, limit); },
}
}
}

pub(crate) fn alt_next_trip3_exact(data: &[u8], from: u64, sp: SmallPair, plan: &AltPlan, word: bool) -> Option<Submatch> {
if (data.len() as u64) < plan.min_len || from > (data.len() as u64).wrapping_sub(plan.min_len) {
return None;
}
let starts: u64 = (data.len() as u64).wrapping_sub(from).wrapping_sub(plan.min_len).wrapping_add(1);
let slot = &plan.slot[..];
let a = &data[from.wrapping_add(sp.c0) as usize..from.wrapping_add(sp.c0).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(sp.c1) as usize..from.wrapping_add(sp.c1).wrapping_add(starts) as usize];
let d = &data[from.wrapping_add(sp.c2) as usize..from.wrapping_add(sp.c2).wrapping_add(starts) as usize];
let mut at: u64 = 0;
while starts.wrapping_sub(at) >= 32 {
let hit: u64 = next_trip3_hit64(a, b, d, at, sp);
if hit >= starts {
return None;
}
if starts.wrapping_sub(hit) < 32 {
return alt_scan_scalar(data, from.wrapping_add(hit), from.wrapping_add(starts), plan, slot, word);
}
if slot[data[from.wrapping_add(hit) as usize] as u64 as usize] != 0 {
if let Some(sm) = alt_at(data, from.wrapping_add(hit), plan, slot, word) {
return Some(sm);
}
}
at = hit.wrapping_add(1);
}
alt_scan_scalar(data, from.wrapping_add(at), from.wrapping_add(starts), plan, slot, word)
}

pub(crate) fn alt_next_pair23(data: &[u8], from: u64, sp: SmallPair, plan: &AltPlan, word: bool) -> Option<Submatch> {
alt_next_pair(data, from, sp, plan, word, AltPairLaneSpec { a0: sp.a0, b0: sp.b0, a1: sp.a1, b1: sp.b1, a2: sp.a2, b2: sp.b2, a3: 0, b3: 0, fm0: sp.fm0, fm1: sp.fm1, nbranch: 3 })
}

#[inline]
pub(crate) fn alt_next_small_pair(data: &[u8], from: u64, sp: SmallPair, plan: &AltPlan, word: bool) -> Option<Submatch> {
let folded: bool = sp.fm0 != 0 || sp.fm1 != 0;
if !folded && sp.two {
alt_next_pair2_exact(data, from, sp, plan, word)
} else if !folded && sp.has_c2 {
alt_next_trip3_exact(data, from, sp, plan, word)
} else {
alt_next_pair23(data, from, sp, plan, word)
}
}

/// Scans from `at` for the next `common_pair` match in `data[from..]`, switching from
/// 256B/iter rare-byte scanning to 64B/iter pair scanning once false positives exceed 1 per 2 KiB.
#[inline]
pub(crate) fn common_pair_next(data: &[u8], from: u64, a: &[u8], b: &[u8], starts: u64, cp: AltCommonPair, plan: &AltPlan, slot: &[u8], word: bool, at: &mut u64, rare: &mut bool, fp: &mut u64, bailed: &mut bool) -> Option<Submatch> {
*bailed = false;
if *rare {
while *at < starts {
let hit: u64 = next_byte_hit256(a, *at, cp.c1);
if hit >= starts {
*at = starts;
return None;
}
if b[hit as usize] == cp.c2 {
if let Some(sm) = alt_at(data, from.wrapping_add(hit), plan, slot, word) {
return Some(sm);
}
}
*fp = (*fp).wrapping_add(1);
*at = hit.wrapping_add(1);
if *at < (*fp).wrapping_mul(2048) {
*rare = false;
break;
}
}
}
while *at < starts {
let hit: u64 = next_pair_hit128(a, b, *at, cp.c1, cp.c2);
if hit >= starts {
*at = starts;
return None;
}
if let Some(sm) = alt_at(data, from.wrapping_add(hit), plan, slot, word) {
return Some(sm);
}
*fp = (*fp).wrapping_add(1);
*at = hit.wrapping_add(1);
if *fp >= 32 && *at < starts && *at < (*fp).wrapping_mul(1024) && (matches!(plan.small_pair, Some(_)) || matches!(plan.teddy, Some(_))) {
*bailed = true;
return None;
}
}
None
}

pub(crate) fn alt_next_common_pair(data: &[u8], from: u64, cp: AltCommonPair, plan: &AltPlan, word: bool, mode: &mut u8, fp: &mut u64) -> Option<Submatch> {
if plan.min_len == 0 || (data.len() as u64) < plan.min_len || from > (data.len() as u64).wrapping_sub(plan.min_len) {
return None;
}
let starts: u64 = (data.len() as u64).wrapping_sub(from).wrapping_sub(plan.min_len).wrapping_add(1);
let slot = &plan.slot[..];
let a = &data[from.wrapping_add(cp.k1) as usize..from.wrapping_add(cp.k1).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(cp.k2) as usize..from.wrapping_add(cp.k2).wrapping_add(starts) as usize];
let mut at: u64 = 0;
let mut rare: bool = cp.c1_rare && starts >= 256;
let mut bailed: bool = false;
let res: Option<Submatch> = common_pair_next(data, from, a, b, starts, cp, plan, slot, word, &mut at, &mut rare, fp, &mut bailed);
if matches!(res, None) && bailed {
*mode = 3;
let mut m2: u8 = 3;
let mut fp2: u64 = 0;
return alt_next_dispatch(data, from.wrapping_add(at), plan, word, &mut m2, &mut fp2);
}
res
}

pub(crate) fn drive_common_pair<S: MatchSink>(data: &[u8], cp: AltCommonPair, plan: &AltPlan, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if plan.min_len == 0 || (data.len() as u64) < plan.min_len {
return;
}
let starts: u64 = (data.len() as u64).wrapping_sub(plan.min_len).wrapping_add(1);
let slot = &plan.slot[..];
let a = &data[cp.k1 as usize..cp.k1.wrapping_add(starts) as usize];
let b = &data[cp.k2 as usize..cp.k2.wrapping_add(starts) as usize];
let mut at: u64 = 0;
let mut rare: bool = cp.c1_rare && starts >= 256;
let mut fp: u64 = 0;
let mut bailed: bool = false;
while at < starts {
match common_pair_next(data, 0, a, b, starts, cp, plan, slot, flags.word, &mut at, &mut rare, &mut fp, &mut bailed) {
None => {
if bailed {
let mut mode: u8 = 3;
let mut fp2: u64 = 0;
while at < data.len() as u64 {
match alt_next_dispatch(data, at, plan, flags.word, &mut mode, &mut fp2) {
None => return,
Some(sm) => { at = sink.on_span(data, sm.start, sm.end, flags.spans, limit); },
}
}
}
return;
},
Some(sm) => { at = sink.on_span(data, sm.start, sm.end, flags.spans, limit); },
}
}
}
