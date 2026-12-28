//! `apps/bgrep/prefilter/uni_fold.blood`.
use crate::*;

#[inline]
pub(crate) fn masked_holds(data: &[u8], at: u64, vals: &[u8], masks: &[u8]) -> bool {
for i in 0..vals.len() as u64 {
if (data[at.wrapping_add(i) as usize] | masks[i as usize]) != vals[i as usize] {
return false;
}
}
true
}

#[inline]
pub(crate) fn first_masked_pair(data: &[u8], base: u64, last: u64, to: u64, mask: u64, vals: &[u8], masks: &[u8]) -> u64 {
let mut m: u64 = mask;
while m != 0 {
let start: u64 = base + m.trailing_zeros() as u64;
if start > last {
return to;
}
if masked_holds(data, start, vals, masks) {
return start;
}
m = m & (m - 1);
}
to
}

pub(crate) fn find_masked_pair(data: &[u8], from: u64, to: u64, vals: &[u8], masks: &[u8], p1: u64, p2: u64) -> u64 {
let m: u64 = vals.len() as u64;
if m == 0 || from >= to || to > data.len() as u64 || to.wrapping_sub(from) < m {
return to;
}
let c1: u8 = vals[p1 as usize];
let m1: u8 = masks[p1 as usize];
let c2: u8 = vals[p2 as usize];
let m2: u8 = masks[p2 as usize];
let starts: u64 = to.wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
let last: u64 = to.wrapping_sub(m);
let a = &data[from.wrapping_add(p1) as usize..from.wrapping_add(p1).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(p2) as usize..from.wrapping_add(p2).wrapping_add(starts) as usize];
let mut at: u64 = 0;
if a.len() as u64 == starts && b.len() as u64 == starts {
if starts >= 128 {
let limit128: u64 = starts.wrapping_sub(128);
while at <= limit128 {
let w0_: &[_; 128] = rt::window(a, at);
let w1_: &[_; 128] = rt::window(b, at);
let h0: M8x32 = (U8x32::load(w0_, 0) | U8x32::splat(m1)).eq(U8x32::splat(c1)) & (U8x32::load(w1_, 0) | U8x32::splat(m2)).eq(U8x32::splat(c2));
let h1: M8x32 = (U8x32::load(w0_, 32) | U8x32::splat(m1)).eq(U8x32::splat(c1)) & (U8x32::load(w1_, 32) | U8x32::splat(m2)).eq(U8x32::splat(c2));
let h2: M8x32 = (U8x32::load(w0_, 64) | U8x32::splat(m1)).eq(U8x32::splat(c1)) & (U8x32::load(w1_, 64) | U8x32::splat(m2)).eq(U8x32::splat(c2));
let h3: M8x32 = (U8x32::load(w0_, 96) | U8x32::splat(m1)).eq(U8x32::splat(c1)) & (U8x32::load(w1_, 96) | U8x32::splat(m2)).eq(U8x32::splat(c2));
if ((h0 | h1) | (h2 | h3)).any() {
let base: u64 = from.wrapping_add(at);
let lo: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
let hit_lo: u64 = first_masked_pair(data, base, last, to, lo, vals, masks);
if hit_lo < to {
return hit_lo;
}
let hi: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32);
let hit_hi: u64 = first_masked_pair(data, base.wrapping_add(64), last, to, hi, vals, masks);
if hit_hi < to {
return hit_hi;
}
}
at = at.wrapping_add(128);
}
}
while starts.wrapping_sub(at) >= 32 {
let pm: u64 = ((U8x32::load(a, at as usize) | U8x32::splat(m1)).eq(U8x32::splat(c1)) & (U8x32::load(b, at as usize) | U8x32::splat(m2)).eq(U8x32::splat(c2))).bitmask() as u64;
let hit: u64 = first_masked_pair(data, from.wrapping_add(at), last, to, pm, vals, masks);
if hit < to {
return hit;
}
at = at.wrapping_add(32);
}
while at < starts {
if (a[at as usize] | m1) == c1 && (b[at as usize] | m2) == c2 && masked_holds(data, from.wrapping_add(at), vals, masks) {
return from.wrapping_add(at);
}
at = at.wrapping_add(1);
}
}
to
}

/// Whether `fn_.scalars` matches `data[at..to]` under simple Unicode folding; returns exclusive end
/// byte on hit, or `NO_POS` on miss. (Matched byte width can differ from the needle's byte width,
/// e.g. `s` matches 2-byte `ſ`, `k` matches 3-byte `K`, `ß` matches 3-byte `ẞ`.)
#[inline]
pub(crate) fn uni_fold_end_at(data: &[u8], at: u64, to: u64, scalars: &[u32]) -> u64 {
let mut p: u64 = at;
for k in 0..scalars.len() as u64 {
if p >= to {
return NO_POS;
}
let dec: DecodedScalar = decode_utf8_at(data, p);
if dec.width == 0 || p + dec.width > to {
return NO_POS;
}
if fold_u32(dec.scalar) != scalars[k as usize] {
return NO_POS;
}
p = p + dec.width;
}
p
}

/// First simple-Unicode-folded match of `fn_` in `data[from..to]`. Dispatches pure-ASCII `s`/`k`
/// needles around `ſ`/`K` twins, exact single-bit-masked UTF-8 needles directly via SIMD byte
/// anchors with zero UTF-8 decoding or line rewinding, and variable-width needles via bounded
/// `[anchor_min_off..=anchor_max_off]` local verification (`O(N)` strict).
pub fn find_uni_fold(data: &[u8], from: u64, to: u64, fn_: &FoldNeedle) -> Option<Submatch> {
let scalars = &fn_.scalars[..];
if from >= to || scalars.is_empty() {
return None;
}
if !fn_.ascii.is_empty() {
let raw = &fn_.ascii[..];
if !needs_uni_fold(raw) {
let asc: u64 = find_fold(data, from, to, raw);
return if asc < to {
Some(Submatch { start: asc, end: asc + raw.len() as u64 })
} else {
None
};
}
let mut cur: u64 = from;
while cur < to {
let hit: u64 = next_ascii_fold_twin(data, cur, to);
let scan_from: u64 = if hit >= to {
to
} else {
cur + line_begin(&data[cur as usize..to as usize], hit - cur)
};
if scan_from > cur {
let asc: u64 = find_fold(data, cur, scan_from, raw);
if asc < scan_from {
return Some(Submatch { start: asc, end: asc + raw.len() as u64 });
}
}
if hit >= to {
return None;
}
let le: u64 = rt::bytes::find_byte(data, hit, to, NL);
let mut p: u64 = scan_from;
while p < le {
let end: u64 = uni_fold_end_at(data, p, le, scalars);
if end != NO_POS {
return Some(Submatch { start: p, end });
}
let dec: DecodedScalar = decode_utf8_at(data, p);
p = p + (if dec.width > 0 {
dec.width
} else {
1
});
}
if le >= to {
return None;
}
cur = le + 1;
}
return None;
}
if fn_.has_anchor {
let vals = &fn_.exact_val[..];
let single: bool = fn_.anchor_b0 == fn_.anchor_b1;
if !vals.is_empty() {
let masks = &fn_.exact_mask[..];
if to - from < vals.len() as u64 {
return None;
}
if fn_.has_pair {
let hit: u64 = find_masked_pair(data, from, to, vals, masks, fn_.pair_first, fn_.pair_second);
return if hit < to {
Some(Submatch { start: hit, end: hit + vals.len() as u64 })
} else {
None
};
}
let off: u64 = fn_.anchor_min_off;
let limit: u64 = to - (vals.len() as u64 - off - 1);
let mut cur: u64 = from + off;
while cur < limit {
let hit: u64 = if single {
rt::bytes::find_byte(data, cur, limit, fn_.anchor_b0)
} else {
rt::bytes::find_byte2(data, cur, limit, fn_.anchor_b0, fn_.anchor_b1)
};
if hit >= limit {
return None;
}
let cand: u64 = hit - off;
if masked_holds(data, cand, vals, masks) {
return Some(Submatch { start: cand, end: cand + vals.len() as u64 });
}
cur = hit + 1;
}
return None;
}
let min_off: u64 = fn_.anchor_min_off;
let max_off: u64 = fn_.anchor_max_off;
if to - from < fn_.min_len || to - from <= min_off {
return None;
}
if fn_.has_sec && min_off == max_off {
let starts: u64 = to - from - fn_.min_len + 1;
let a = &data[(from + min_off) as usize..(from + min_off + starts) as usize];
let b = &data[(from + fn_.sec_off) as usize..(from + fn_.sec_off + starts) as usize];
let mut at: u64 = 0;
let ab0: u8 = fn_.anchor_b0;
let ab1: u8 = fn_.anchor_b1;
let sb0: u8 = fn_.sec_b0;
let sb1: u8 = fn_.sec_b1;
if a.len() as u64 == starts && b.len() as u64 == starts {
while starts - at >= 64 {
let h0: M8x32 = eq_pair32(U8x32::load(a, at as usize), ab0, ab1) & eq_pair32(U8x32::load(b, at as usize), sb0, sb1);
let h1: M8x32 = eq_pair32(U8x32::load(a, (at + 32) as usize), ab0, ab1) & eq_pair32(U8x32::load(b, (at + 32) as usize), sb0, sb1);
if (h0 | h1).any() {
let mut m: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
while m != 0 {
let cand: u64 = from + at + m.trailing_zeros() as u64;
let end: u64 = uni_fold_end_at(data, cand, to, scalars);
if end != NO_POS {
return Some(Submatch { start: cand, end });
}
m = m & (m - 1);
}
}
at += 64;
}
while at < starts {
if (a[at as usize] == ab0 || a[at as usize] == ab1) && (b[at as usize] == sb0 || b[at as usize] == sb1) {
let end: u64 = uni_fold_end_at(data, from + at, to, scalars);
if end != NO_POS {
return Some(Submatch { start: from + at, end });
}
}
at += 1;
}
}
return None;
}
let mut cur: u64 = from + min_off;
let mut tested_to: u64 = from;
while cur < to {
let hit: u64 = if single {
rt::bytes::find_byte(data, cur, to, fn_.anchor_b0)
} else {
rt::bytes::find_byte2(data, cur, to, fn_.anchor_b0, fn_.anchor_b1)
};
if hit >= to {
return None;
}
let hi: u64 = hit - min_off;
let raw_lo: u64 = if hit > max_off {
hit - max_off
} else {
0
};
let mut p: u64 = if raw_lo > tested_to {
raw_lo
} else {
tested_to
};
while p <= hi {
if p + fn_.min_len <= to {
let end: u64 = uni_fold_end_at(data, p, to, scalars);
if end != NO_POS {
return Some(Submatch { start: p, end });
}
}
p = p + 1;
}
if hi + 1 > tested_to {
tested_to = hi + 1;
}
cur = hit + 1;
}
return None;
}
let mut p: u64 = from;
while p < to {
let end: u64 = uni_fold_end_at(data, p, to, scalars);
if end != NO_POS {
return Some(Submatch { start: p, end });
}
let dec: DecodedScalar = decode_utf8_at(data, p);
p = p + (if dec.width > 0 {
dec.width
} else {
1
});
}
None
}

#[inline]
pub(crate) fn eq_pair32(v: U8x32, b0: u8, b1: u8) -> M8x32 {
if b0 == b1 {
v.eq(U8x32::splat(b0))
} else {
let diff: u8 = b0 ^ b1;
if (diff & diff.wrapping_sub(1)) == 0 {
(v | U8x32::splat(diff)).eq(U8x32::splat((b0 | diff)))
} else {
v.eq(U8x32::splat(b0)) | v.eq(U8x32::splat(b1))
}
}
}

#[inline]
pub(crate) fn verify_fold_at_hit(data: &[u8], min_start: u64, to: u64, hit: u64, fn_: &FoldNeedle, word: bool) -> Option<Submatch> {
if hit < fn_.anchor_min_off {
return None;
}
let vals = &fn_.exact_val[..];
if !vals.is_empty() {
let cand: u64 = hit - fn_.anchor_min_off;
if cand < min_start || cand + vals.len() as u64 > to {
return None;
}
if masked_holds(data, cand, vals, &fn_.exact_mask) && (!word || word_ok(data, cand, cand + vals.len() as u64)) {
return Some(Submatch { start: cand, end: cand + vals.len() as u64 });
}
return None;
}
if fn_.has_sec && fn_.anchor_min_off == fn_.anchor_max_off {
let cand: u64 = hit - fn_.anchor_min_off;
if cand < min_start || cand + fn_.min_len > to {
return None;
}
let sb: u8 = data[(cand + fn_.sec_off) as usize];
if sb != fn_.sec_b0 && sb != fn_.sec_b1 {
return None;
}
let end: u64 = uni_fold_end_at(data, cand, to, &fn_.scalars);
if end != NO_POS && (!word || word_ok(data, cand, end)) {
return Some(Submatch { start: cand, end });
}
return None;
}
let hi: u64 = hit - fn_.anchor_min_off;
if hi < min_start {
return None;
}
let raw_lo: u64 = if hit > fn_.anchor_max_off {
hit - fn_.anchor_max_off
} else {
0
};
let mut p: u64 = if raw_lo > min_start {
raw_lo
} else {
min_start
};
let scalars = &fn_.scalars[..];
while p <= hi {
if p + fn_.min_len <= to {
let end: u64 = uni_fold_end_at(data, p, to, scalars);
if end != NO_POS && (!word || word_ok(data, p, end)) {
return Some(Submatch { start: p, end });
}
}
p += 1;
}
None
}

pub(crate) fn refine_fold_leftmost(data: &[u8], min_start: u64, to: u64, fns: &[FoldNeedle], word: bool, init_start: u64, init_end: u64, init_idx: u64, checked_to: u64) -> Submatch {
let mut best_start: u64 = init_start;
let mut best_end: u64 = init_end;
let mut best_idx: u64 = init_idx;
for k in 0..fns.len() as u64 {
let fn_ = &fns[k as usize];
let lim: u64 = if best_start + fn_.anchor_max_off + 1 < to {
best_start + fn_.anchor_max_off + 1
} else {
to
};
let lo_h: u64 = if checked_to > min_start + fn_.anchor_min_off {
checked_to
} else {
min_start + fn_.anchor_min_off
};
let ab0: u8 = fn_.anchor_b0;
let ab1: u8 = fn_.anchor_b1;
let mut h: u64 = lo_h;
while h < lim {
let b: u8 = data[h as usize];
if b == ab0 || b == ab1 {
if let Some(sm) = verify_fold_at_hit(data, min_start, to, h, fn_, word) {
if sm.start < best_start || (sm.start == best_start && k < best_idx) {
best_start = sm.start;
best_end = sm.end;
best_idx = k;
}
}
}
h += 1;
}
}
Submatch { start: best_start, end: best_end }
}

pub(crate) fn check_fold_scalar_range(data: &[u8], min_start: u64, to: u64, h_from: u64, h_to: u64, fns: &[FoldNeedle], word: bool) -> Option<Submatch> {
let mut best_start: u64 = to;
let mut best_end: u64 = 0;
let mut best_idx: u64 = fns.len() as u64;
let mut h: u64 = h_from;
while h < h_to {
let b: u8 = data[h as usize];
for k in 0..fns.len() as u64 {
let fn_ = &fns[k as usize];
if b == fn_.anchor_b0 || b == fn_.anchor_b1 {
if let Some(sm) = verify_fold_at_hit(data, min_start, to, h, fn_, word) {
if sm.start < best_start || (sm.start == best_start && k < best_idx) {
best_start = sm.start;
best_end = sm.end;
best_idx = k;
}
}
}
}
if best_start < to {
return Some(refine_fold_leftmost(data, min_start, to, fns, word, best_start, best_end, best_idx, h + 1));
}
h += 1;
}
None
}

/// Single-pass AVX2 search for 2..=4 Unicode-folded literals where every needle carries a
/// 1- or 2-byte anchor (fusing fixed-offset secondary byte probes directly into the vector loop
/// for 2-needle queries such as `café|straße` and `αθήνα|μόσχα`). Preserves leftmost-first order.
pub fn find_uni_fold_small(data: &[u8], from: u64, to: u64, fns: &[FoldNeedle], word: bool) -> Option<Submatch> {
if from >= to || fns.len() < 2 || fns.len() > 4 {
return None;
}
let mut min_off: u64 = u64::MAX;
let mut back_pad: u64 = 0;
let mut fwd_pad: u64 = 0;
for k in 0..fns.len() as u64 {
let f = &fns[k as usize];
if f.anchor_min_off < min_off {
min_off = f.anchor_min_off;
}
if f.has_sec {
if f.sec_off < f.anchor_min_off {
let d: u64 = f.anchor_min_off.wrapping_sub(f.sec_off);
if d > back_pad {
back_pad = d;
}
} else {
let d: u64 = f.sec_off.wrapping_sub(f.anchor_min_off);
if d > fwd_pad {
fwd_pad = d;
}
}
}
}
if to.wrapping_sub(from) <= min_off {
return None;
}
let scan_lo: u64 = from.wrapping_add(min_off);
let mut loop_lo: u64 = scan_lo;
if loop_lo < back_pad {
loop_lo = back_pad;
}
if loop_lo > to {
loop_lo = to;
}
if loop_lo > scan_lo {
if let Some(sm) = check_fold_scalar_range(data, from, to, scan_lo, loop_lo, fns, word) {
return Some(sm);
}
}
let loop_hi: u64 = if to > fwd_pad {
to.wrapping_sub(fwd_pad)
} else {
0
};
let mut at: u64 = loop_lo;
if fns.len() == 2 && loop_hi >= loop_lo.wrapping_add(64) {
let f0 = &fns[0];
let f1 = &fns[1];
let a00: u8 = f0.anchor_b0;
let a01: u8 = f0.anchor_b1;
let a10: u8 = f1.anchor_b0;
let a11: u8 = f1.anchor_b1;
let d0: u8 = a00 ^ a01;
let d1: u8 = a10 ^ a11;
let ok_mask: bool = (d0 & d0.wrapping_sub(1)) == 0 && (d1 & d1.wrapping_sub(1)) == 0;
let hs0: bool = f0.has_sec && f0.anchor_min_off == f0.anchor_max_off;
let hs1: bool = f1.has_sec && f1.anchor_min_off == f1.anchor_max_off;
let s00: u8 = f0.sec_b0;
let s01: u8 = f0.sec_b1;
let s10: u8 = f1.sec_b0;
let s11: u8 = f1.sec_b1;
let neg0: bool = hs0 && f0.sec_off < f0.anchor_min_off;
let off0: u64 = if !hs0 {
0
} else if neg0 {
f0.anchor_min_off.wrapping_sub(f0.sec_off)
} else {
f0.sec_off.wrapping_sub(f0.anchor_min_off)
};
let neg1: bool = hs1 && f1.sec_off < f1.anchor_min_off;
let off1: u64 = if !hs1 {
0
} else if neg1 {
f1.anchor_min_off.wrapping_sub(f1.sec_off)
} else {
f1.sec_off.wrapping_sub(f1.anchor_min_off)
};
if ok_mask && loop_hi >= loop_lo.wrapping_add(128) {
// Fast 128-byte unrolled single-load anchor scan; secondary bytes load ONLY when an
// anchor byte matches inside the 128-byte chunk (cuts loads by 3x on normal text).
let m0: U8x32 = U8x32::splat(d0);
let c0: U8x32 = U8x32::splat(a00 | d0);
let m1: U8x32 = U8x32::splat(d1);
let c1: U8x32 = U8x32::splat(a10 | d1);
let lim128: u64 = loop_hi.wrapping_sub(128);
while at <= lim128 {
let w2_: &[_; 128] = rt::window(data, at);
let v0: U8x32 = U8x32::load(w2_, 0);
let v1: U8x32 = U8x32::load(w2_, 32);
let v2: U8x32 = U8x32::load(w2_, 64);
let v3: U8x32 = U8x32::load(w2_, 96);
let h0a: M8x32 = (v0 | m0).eq(c0) | (v0 | m1).eq(c1);
let h1a: M8x32 = (v1 | m0).eq(c0) | (v1 | m1).eq(c1);
let h2a: M8x32 = (v2 | m0).eq(c0) | (v2 | m1).eq(c1);
let h3a: M8x32 = (v3 | m0).eq(c0) | (v3 | m1).eq(c1);
if ((h0a | h1a) | (h2a | h3a)).any() {
let mut best_start: u64 = to;
let mut best_end: u64 = 0;
let mut best_idx: u64 = 2;
let mut lo: u64 = h0a.bitmask() as u64 | ((h1a.bitmask() as u64) << 32);
while lo != 0 {
let h: u64 = at.wrapping_add(lo.trailing_zeros() as u64);
let b: u8 = data[h as usize];
if (b | d0) == (a00 | d0) {
if let Some(sm) = verify_fold_at_hit(data, from, to, h, f0, word) {
if sm.start < best_start {
best_start = sm.start;
best_end = sm.end;
best_idx = 0;
}
}
}
if (b | d1) == (a10 | d1) {
if let Some(sm) = verify_fold_at_hit(data, from, to, h, f1, word) {
if sm.start < best_start || (sm.start == best_start && 1 < best_idx) {
best_start = sm.start;
best_end = sm.end;
best_idx = 1;
}
}
}
lo = lo & lo.wrapping_sub(1);
}
if best_start < to {
return Some(refine_fold_leftmost(data, from, to, fns, word, best_start, best_end, best_idx, at.wrapping_add(64)));
}
let mut hi: u64 = h2a.bitmask() as u64 | ((h3a.bitmask() as u64) << 32);
while hi != 0 {
let h: u64 = at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
let b: u8 = data[h as usize];
if (b | d0) == (a00 | d0) {
if let Some(sm) = verify_fold_at_hit(data, from, to, h, f0, word) {
if sm.start < best_start {
best_start = sm.start;
best_end = sm.end;
best_idx = 0;
}
}
}
if (b | d1) == (a10 | d1) {
if let Some(sm) = verify_fold_at_hit(data, from, to, h, f1, word) {
if sm.start < best_start || (sm.start == best_start && 1 < best_idx) {
best_start = sm.start;
best_end = sm.end;
best_idx = 1;
}
}
}
hi = hi & hi.wrapping_sub(1);
}
if best_start < to {
return Some(refine_fold_leftmost(data, from, to, fns, word, best_start, best_end, best_idx, at.wrapping_add(128)));
}
}
at = at.wrapping_add(128);
}
}
let lim64: u64 = loop_hi.wrapping_sub(64);
while at <= lim64 {
let w3_: &[_; 64] = rt::window(data, at);
let va: U8x32 = U8x32::load(w3_, 0);
let vb: U8x32 = U8x32::load(w3_, 32);
let mut m0a: M8x32 = eq_pair32(va, a00, a01);
let mut m0b: M8x32 = eq_pair32(vb, a00, a01);
if hs0 {
let p0: u64 = if neg0 {
at.wrapping_sub(off0)
} else {
at.wrapping_add(off0)
};
m0a = m0a & eq_pair32(U8x32::load(data, p0 as usize), s00, s01);
m0b = m0b & eq_pair32(U8x32::load(data, p0.wrapping_add(32) as usize), s00, s01);
}
let mut m1a: M8x32 = eq_pair32(va, a10, a11);
let mut m1b: M8x32 = eq_pair32(vb, a10, a11);
if hs1 {
let p1: u64 = if neg1 {
at.wrapping_sub(off1)
} else {
at.wrapping_add(off1)
};
m1a = m1a & eq_pair32(U8x32::load(data, p1 as usize), s10, s11);
m1b = m1b & eq_pair32(U8x32::load(data, p1.wrapping_add(32) as usize), s10, s11);
}
if ((m0a | m1a) | (m0b | m1b)).any() {
let mut best_start: u64 = to;
let mut best_end: u64 = 0;
let mut best_idx: u64 = 2;
let mut mk0: u64 = m0a.bitmask() as u64 | ((m0b.bitmask() as u64) << 32);
while mk0 != 0 {
let h: u64 = at.wrapping_add(mk0.trailing_zeros() as u64);
if let Some(sm) = verify_fold_at_hit(data, from, to, h, f0, word) {
if sm.start < best_start {
best_start = sm.start;
best_end = sm.end;
best_idx = 0;
}
break;
}
mk0 = mk0 & mk0.wrapping_sub(1);
}
let mut mk1: u64 = m1a.bitmask() as u64 | ((m1b.bitmask() as u64) << 32);
while mk1 != 0 {
let h: u64 = at.wrapping_add(mk1.trailing_zeros() as u64);
if let Some(sm) = verify_fold_at_hit(data, from, to, h, f1, word) {
if sm.start < best_start {
best_start = sm.start;
best_end = sm.end;
best_idx = 1;
}
break;
}
mk1 = mk1 & mk1.wrapping_sub(1);
}
if best_start < to {
return Some(refine_fold_leftmost(data, from, to, fns, word, best_start, best_end, best_idx, at.wrapping_add(64)));
}
}
at = at.wrapping_add(64);
}
} else if fns.len() >= 3 && to.wrapping_sub(at) >= 64 {
let lim64: u64 = to.wrapping_sub(64);
let n_fn: u64 = fns.len() as u64;
let f0 = &fns[0];
let f1 = &fns[1];
let f2 = &fns[2];
let f3: &FoldNeedle = if n_fn == 4 {
&fns[3]
} else {
&fns[2]
};
while at <= lim64 {
let w4_: &[_; 64] = rt::window(data, at);
let va: U8x32 = U8x32::load(w4_, 0);
let vb: U8x32 = U8x32::load(w4_, 32);
let mut ha: M8x32 = eq_pair32(va, f0.anchor_b0, f0.anchor_b1) | eq_pair32(va, f1.anchor_b0, f1.anchor_b1) | eq_pair32(va, f2.anchor_b0, f2.anchor_b1);
let mut hb: M8x32 = eq_pair32(vb, f0.anchor_b0, f0.anchor_b1) | eq_pair32(vb, f1.anchor_b0, f1.anchor_b1) | eq_pair32(vb, f2.anchor_b0, f2.anchor_b1);
if n_fn == 4 {
ha = ha | eq_pair32(va, f3.anchor_b0, f3.anchor_b1);
hb = hb | eq_pair32(vb, f3.anchor_b0, f3.anchor_b1);
}
if (ha | hb).any() {
let mut m: u64 = ha.bitmask() as u64 | ((hb.bitmask() as u64) << 32);
let mut best_start: u64 = to;
let mut best_end: u64 = 0;
let mut best_idx: u64 = n_fn;
while m != 0 {
let h: u64 = at.wrapping_add(m.trailing_zeros() as u64);
let b: u8 = data[h as usize];
for k in 0..n_fn {
let fk = &fns[k as usize];
if b == fk.anchor_b0 || b == fk.anchor_b1 {
if let Some(sm) = verify_fold_at_hit(data, from, to, h, fk, word) {
if sm.start < best_start || (sm.start == best_start && k < best_idx) {
best_start = sm.start;
best_end = sm.end;
best_idx = k;
}
}
}
}
m = m & m.wrapping_sub(1);
}
if best_start < to {
return Some(refine_fold_leftmost(data, from, to, fns, word, best_start, best_end, best_idx, at.wrapping_add(64)));
}
}
at = at.wrapping_add(64);
}
}
check_fold_scalar_range(data, from, to, at, to, fns, word)
}
