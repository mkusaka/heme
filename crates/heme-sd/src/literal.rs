//! `apps/blood-sd/literal.blood`.
use crate::*;

/// Whether `\b` sees a word character just before `pos`. Like `Engine.Regex` and the Rust `regex`
/// crate behind `sd`, it decodes from the nearest lead byte at most four bytes back, so up to three
/// stray continuation bytes count with the character before them: `foo` in `abc\x80foo` starts no word.
pub fn is_word_at_prev(d: &[u8], pos: u64) -> bool {
if pos == 0 {
return false;
}
let b: u8 = d[(pos - 1) as usize];
if b < 128 {
return is_ident(b);
}
let mut lo: u64 = pos - 1;
while lo > 0 && pos - lo < 4 && (d[lo as usize] & 192) == 128 {
lo = lo - 1;
}
let step: u64 = match rt::bytes::utf8_step(d, lo) { Ok(v) => v, Err(Malformed { .. }) => 0, };
if step == 0 || lo + step > pos {
return false;
}
let sv: Str = match bytes_to_str(&d[lo as usize..(lo + step) as usize]) { Ok(v) => v, Err(Malformed { .. }) => return false, };
heme_regex::is_word_scalar(rt::text::scalar_at(&sv, 0))
}

#[cold]
pub(crate) fn is_word_at_next(d: &[u8], pos: u64) -> bool {
if pos >= d.len() as u64 {
return false;
}
let b: u8 = d[pos as usize];
if b < 128 {
return is_ident(b);
}
let step: u64 = match rt::bytes::utf8_step(d, pos) { Ok(v) => v, Err(Malformed { .. }) => 0, };
if step == 0 || pos + step > d.len() as u64 {
return false;
}
let sv: Str = match bytes_to_str(&d[pos as usize..(pos + step) as usize]) { Ok(v) => v, Err(Malformed { .. }) => return false, };
heme_regex::is_word_scalar(rt::text::scalar_at(&sv, 0))
}

#[cold]
pub(crate) fn is_word_at_prev_non_ascii(d: &[u8], pos: u64) -> bool {
is_word_at_prev(d, pos)
}

#[inline(always)]
pub(crate) fn fast_word_bound_ok(d: &[u8], hit: u64, end: u64, prev_word: bool) -> bool {
let left: bool = if hit == 0 {
prev_word
} else {
let lb: u8 = d[hit.wrapping_sub(1) as usize];
if lb < 128 {
is_ident(lb)
} else {
is_word_at_prev_non_ascii(d, hit)
}
};
if left {
return false;
}
if end >= d.len() as u64 {
return true;
}
let rb: u8 = d[end as usize];
if rb < 128 {
!is_ident(rb)
} else {
!is_word_at_next(d, end)
}
}

#[inline(always)]
pub(crate) fn word_ok(d: &[u8], hit: u64, end: u64, edge: WordEdge) -> bool {
match edge {
WordEdge::Any => true,
WordEdge::Boundary(prev_word) => fast_word_bound_ok(d, hit, end, prev_word),
}
}

pub(crate) fn make_fixed(needle: Str, repl: Str, whole_word: bool) -> Engine {
if needle.len() >= 2 {
let (k1, k2) = rt::bytes::find_pair_offsets(needle.as_bytes());
let c1: u8 = needle.as_bytes()[k1 as usize];
let c2: u8 = needle.as_bytes()[k2 as usize];
Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 }
} else {
let c1: u8 = if needle.len() == 1 {
needle.as_bytes()[0]
} else {
0
};
Engine::Fixed { needle, repl, whole_word, k1: 0, k2: 0, c1, c2: c1 }
}
}

/// Branchless 2x `u8x32` in-place 1-byte replacement over `dst[0..n]` (`mask == 0` exact, `32` CI).
pub(crate) fn fast_byte_replace_inplace(dst: &mut [u8], pat: u8, mask: u8, rep: u8) -> u64 {
let n: u64 = dst.len() as u64;
let first: u64 = if mask == 0 {
rt::bytes::find_byte(dst, 0, n, pat)
} else {
rt::bytes::find_byte2(dst, 0, n, pat, pat ^ mask)
};
if first >= n {
return 0;
}
if mask == 0 && pat == rep {
return rt::bytes::count_byte(&dst[first as usize..n as usize], pat);
}
let rep_v: U8x32 = U8x32::splat(rep);
let vp: U8x32 = U8x32::splat(pat);
let vm: U8x32 = U8x32::splat(mask);
let mut cnt: u64 = 0;
let mut at: u64 = first;
while n.wrapping_sub(at) >= 64 {
let part = &mut dst[at as usize..][..64];
let v0: U8x32 = U8x32::load(part, 0);
let v1: U8x32 = U8x32::load(part, 32);
let eq0: M8x32 = if mask == 0 {
v0.eq(vp)
} else {
(v0 | vm).eq(vp)
};
let eq1: M8x32 = if mask == 0 {
v1.eq(vp)
} else {
(v1 | vm).eq(vp)
};
let m: u64 = eq0.bitmask() as u64 | ((eq1.bitmask() as u64) << 32u64);
cnt = cnt.wrapping_add(m.count_ones() as u64);
eq0.select(rep_v, v0).store(part, 0);
eq1.select(rep_v, v1).store(part, 32);
at = at.wrapping_add(64);
}
while at < n {
if (dst[at as usize] | mask) == pat {
dst[at as usize] = rep;
cnt = cnt.wrapping_add(1);
}
at = at.wrapping_add(1);
}
cnt
}

pub(crate) fn apply_hits_inplace(input: &mut Bytes, n: u64, hits: &Vec<u64>, m: u64, repl: &str) {
let cnt: u64 = hits.len() as u64;
let dst = &mut input[..n as usize];
if m == 1 {
let rb: u8 = repl.as_bytes()[0];
for i in 0..cnt {
dst[hits[i as usize] as usize] = rb;
}
} else {
let lr: heme_regex::FastLitRepl = heme_regex::fast_lit_repl_from(repl.as_bytes(), m);
for i in 0..cnt {
heme_regex::fast_lit_store_repl(dst, hits[i as usize], repl.as_bytes(), m, lr);
}
}
}

/// Equal-length fixed-string in-place replacement; returns `(ChunkStep, last_match_end)`.
pub(crate) fn patch_fixed_chunk_in_place(input: &mut Bytes, starts: u64, flush_min: u64, needle: &str, k1: u64, k2: u64, c1: u8, c2: u8, repl: &str, edge: WordEdge, max_repl: u64) -> (ChunkStep, u64) {
let m: u64 = needle.len() as u64;
let n: u64 = input.len() as u64;
if starts == 0 || m == 0 || repl.len() as u64 != m || m > n || starts.wrapping_sub(1) > n.wrapping_sub(m) {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
if matches!(edge, WordEdge::Any) && max_repl == 0 {
if m == 1 {
let dst = &mut input[..starts as usize];
let cnt: u64 = fast_byte_replace_inplace(dst, c1, 0, repl.as_bytes()[0]);
return (ChunkStep { count: cnt, emitted_to: flush_min }, if cnt > 0 {
starts
} else {
0
});
}
let lp: heme_regex::FastLitPair = heme_regex::fast_lit_pair_from(needle.as_bytes(), k1, k2, c1, c2);
let hit: u64 = heme_regex::fast_lit_find_from(input, 0, starts, needle.as_bytes(), lp);
if hit >= starts {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
let dst = &mut input[..n as usize];
let (cnt, last_end) = heme_regex::fast_lit_replace_inplace(dst, starts, hit, needle.as_bytes(), repl.as_bytes(), lp);
return (ChunkStep { count: cnt, emitted_to: if last_end > flush_min {
last_end
} else {
flush_min
} }, last_end);
}
let mut hits: Vec<u64> = Vec::new();
collect_fixed_hits_into(input, starts, needle, k1, k2, c1, c2, edge, max_repl, &mut hits);
let cnt: u64 = hits.len() as u64;
if cnt == 0 {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
apply_hits_inplace(input, n, &hits, m, repl);
let last_end: u64 = hits[cnt.wrapping_sub(1) as usize].wrapping_add(m);
(ChunkStep { count: cnt, emitted_to: if last_end > flush_min {
last_end
} else {
flush_min
} }, last_end)
}

pub(crate) const DEL_LUT: [u8; 2056] = {
let mut t: [u8; 2056] = [0u8; 2056];
let mut m: u64 = 0;
while m < 256 {
let mut k: u64 = 0;
let mut b: u64 = 0;
while b < 8 {
if ((m >> b) & 1) != 0 {
t[(m * 8 + k) as usize] = b as u8;
k = k + 1;
}
b = b + 1;
}
m = m + 1;
}
t
};

#[inline(always)]
pub(crate) fn del_lane16(ws: &[u8], off: u64, m16: u32, lut: &[u8], eight: U8x16, dst: &mut [u8], cur: u64) -> u64 {
let sv: U8x16 = U8x16::load(ws, off as usize);
if m16 == 0 {
sv.store(dst, cur as usize);
return cur.wrapping_add(16);
}
let keep: u64 = (!(m16 as u64)) & 0xFFFF;
let lo: u64 = keep & 255;
let hi: u64 = keep >> 8u64;
let r: u64 = if lo == 255 {
sv.store(dst, cur as usize);
cur.wrapping_add(8)
} else {
sv.swizzle(U8x16::load(lut, lo.wrapping_mul(8) as usize)).store(dst, cur as usize);
cur.wrapping_add(lo.count_ones() as u64)
};
if hi == 255 {
store_u64_le(dst, r, load_u64_le(ws, off.wrapping_add(8)));
return r.wrapping_add(8);
}
sv.swizzle(U8x16::load(lut, hi.wrapping_mul(8) as usize) + eight).store(dst, r as usize);
r.wrapping_add(hi.count_ones() as u64)
}

/// Direct `vpshufb` LUT deletion of single byte `pat` into `out` (with 96B slack), avoiding stack
/// staging STLF stalls and skipping untouched 32/16/8-byte lanes.
pub(crate) fn fast_byte_delete_out(src: &[u8], starts: u64, hit: u64, pat: u8, out: &mut Bytes) -> (ChunkStep, u64) {
let dst = &mut out[..];
copy_slice_exact(dst, 0, src, 0, hit);
let mut wp: u64 = hit;
let mut cnt: u64 = 1;
let mut at: u64 = hit.wrapping_add(1);
let lut: &[u8] = &DEL_LUT;
let vp32: U8x32 = U8x32::splat(pat);
let eight: U8x16 = U8x16::splat(8);
if starts >= 64 && dst.len() as u64 >= starts.wrapping_add(64) && starts <= src.len() as u64 {
let lim64: u64 = starts.wrapping_sub(64);
while at <= lim64 && wp <= at {
let ws = &src[at as usize..at.wrapping_add(64) as usize];
let w1_: &[_; 64] = rt::window(ws, 0);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
let m0: u32 = v0.eq(vp32).bitmask();
let m1: u32 = v1.eq(vp32).bitmask();
if (m0 | m1) == 0 {
v0.store(dst, wp as usize);
v1.store(dst, wp.wrapping_add(32) as usize);
wp = wp.wrapping_add(64);
at = at.wrapping_add(64);
continue;
}
let mut cur: u64 = if m0 == 0 {
v0.store(dst, wp as usize);
wp.wrapping_add(32)
} else {
let r1: u64 = del_lane16(ws, 0, m0 & 0xFFFF, lut, eight, dst, wp);
del_lane16(ws, 16, m0 >> 16u32, lut, eight, dst, r1)
};
cur = if m1 == 0 {
v1.store(dst, cur as usize);
cur.wrapping_add(32)
} else {
let r2: u64 = del_lane16(ws, 32, m1 & 0xFFFF, lut, eight, dst, cur);
del_lane16(ws, 48, m1 >> 16u32, lut, eight, dst, r2)
};
cnt = cnt.wrapping_add(64u64.wrapping_sub(cur.wrapping_sub(wp)));
wp = cur;
at = at.wrapping_add(64);
}
}
while at < starts {
let b: u8 = src[at as usize];
if b == pat {
cnt = cnt.wrapping_add(1);
} else {
dst[wp as usize] = b;
wp = wp.wrapping_add(1);
}
at = at.wrapping_add(1);
}
(ChunkStep { count: cnt, emitted_to: starts }, wp)
}

pub(crate) fn fast_lit_replace_dst(src: &[u8], starts: u64, flush_min: u64, hit: u64, needle: &str, lp: heme_regex::FastLitPair, rv: U8x32, rlen: u64, dst: &mut [u8]) -> (ChunkStep, u64) {
let m: u64 = needle.len() as u64;
let mut wp: u64 = write_gap_and_repl32(dst, 0, src, 0, hit, rv, rlen);
let mut cnt: u64 = 1;
let mut pos: u64 = hit.wrapping_add(m);
if m == 1 {
let pat: u8 = lp.c1;
let mut at: u64 = pos;
if starts >= 64 {
let lim64: u64 = starts.wrapping_sub(64);
while at <= lim64 {
let mut mask: u64 = rt::bytes::mask64(src, at, pat);
while mask != 0 {
let cand: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
wp = write_gap_and_repl32(dst, wp, src, pos, cand.wrapping_sub(pos), rv, rlen);
pos = cand.wrapping_add(1);
cnt = cnt.wrapping_add(1);
}
at = at.wrapping_add(64);
}
}
if starts >= 32 {
let lim32: u64 = starts.wrapping_sub(32);
while at <= lim32 {
let mut mask: u64 = U8x32::load(src, at as usize).eq(U8x32::splat(pat)).bitmask() as u64;
while mask != 0 {
let cand: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
wp = write_gap_and_repl32(dst, wp, src, pos, cand.wrapping_sub(pos), rv, rlen);
pos = cand.wrapping_add(1);
cnt = cnt.wrapping_add(1);
}
at = at.wrapping_add(32);
}
}
while at < starts {
if src[at as usize] == pat {
wp = write_gap_and_repl32(dst, wp, src, pos, at.wrapping_sub(pos), rv, rlen);
pos = at.wrapping_add(1);
cnt = cnt.wrapping_add(1);
}
at = at.wrapping_add(1);
}
let emit_end: u64 = if pos > flush_min {
pos
} else {
flush_min
};
wp = write_slice32(dst, wp, src, pos, emit_end.wrapping_sub(pos));
return (ChunkStep { count: cnt, emitted_to: emit_end }, wp);
}
if pos < starts {
let a = &src[lp.k1 as usize..lp.k1.wrapping_add(starts) as usize];
let b = &src[lp.k2 as usize..lp.k2.wrapping_add(starts) as usize];
let c1: u8 = lp.c1;
let c2: u8 = lp.c2;
let v1: U8x32 = U8x32::splat(c1);
let v2: U8x32 = U8x32::splat(c2);
let mut at: u64 = pos;
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let (any_hit, lo_i, hi_i) = heme_regex::fast_pair_mask128(a, b, at, v1, v2);
if any_hit {
let mut lo: u64 = lo_i;
while lo != 0 {
let c: u64 = at.wrapping_add(lo.trailing_zeros() as u64);
lo = rt::u64_::clear_lowest(lo);
if c >= pos && heme_regex::fast_lit_verify(src, c, needle.as_bytes(), lp) {
wp = write_gap_and_repl32(dst, wp, src, pos, c.wrapping_sub(pos), rv, rlen);
pos = c.wrapping_add(m);
cnt = cnt.wrapping_add(1);
}
}
let mut hi: u64 = hi_i;
while hi != 0 {
let c: u64 = at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
hi = rt::u64_::clear_lowest(hi);
if c >= pos && heme_regex::fast_lit_verify(src, c, needle.as_bytes(), lp) {
wp = write_gap_and_repl32(dst, wp, src, pos, c.wrapping_sub(pos), rv, rlen);
pos = c.wrapping_add(m);
cnt = cnt.wrapping_add(1);
}
}
}
at = at.wrapping_add(128);
if pos > at {
at = pos;
}
}
}
if starts >= 32 {
let lim32: u64 = starts.wrapping_sub(32);
while at <= lim32 {
let mut mask: u64 = (U8x32::load(a, at as usize).eq(U8x32::splat(c1)) & U8x32::load(b, at as usize).eq(U8x32::splat(c2))).bitmask() as u64;
while mask != 0 {
let cand: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if cand >= pos && heme_regex::fast_lit_verify(src, cand, needle.as_bytes(), lp) {
wp = write_gap_and_repl32(dst, wp, src, pos, cand.wrapping_sub(pos), rv, rlen);
pos = cand.wrapping_add(m);
cnt = cnt.wrapping_add(1);
}
}
at = at.wrapping_add(32);
if pos > at {
at = pos;
}
}
}
while at < starts {
if at >= pos && a[at as usize] == c1 && b[at as usize] == c2 && heme_regex::fast_lit_verify(src, at, needle.as_bytes(), lp) {
wp = write_gap_and_repl32(dst, wp, src, pos, at.wrapping_sub(pos), rv, rlen);
pos = at.wrapping_add(m);
cnt = cnt.wrapping_add(1);
at = pos;
} else {
at = at.wrapping_add(1);
}
}
}
let emit_end: u64 = if pos > flush_min {
pos
} else {
flush_min
};
wp = write_slice32(dst, wp, src, pos, emit_end.wrapping_sub(pos));
(ChunkStep { count: cnt, emitted_to: emit_end }, wp)
}

#[cold]
pub(crate) fn scan_pair_hits_tail(input: &[u8], pos_in: u64, starts: u64, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, m: u64, min_in: u64, max_repl: u64, hits: &mut Vec<u64>, mut accept: impl FnMut(u64) -> bool) {
let mut pos: u64 = pos_in;
let mut min_next: u64 = min_in;
if m == 1 {
while pos < starts && (max_repl == 0 || (hits.len() as u64) < max_repl) {
let h: u64 = if m1 != 0 {
rt::bytes::find_byte2(input, pos, starts, c1, c1 ^ m1)
} else {
rt::bytes::find_byte(input, pos, starts, c1)
};
if h >= starts {
break;
}
if accept(h) {
hits.push(h);
}
pos = h.wrapping_add(1);
}
return;
}
while pos < starts {
if pos >= min_next && (input[pos.wrapping_add(k1) as usize] | m1) == c1 && (input[pos.wrapping_add(k2) as usize] | m2) == c2 && accept(pos) {
hits.push(pos);
min_next = pos.wrapping_add(m);
if max_repl > 0 && hits.len() as u64 >= max_repl {
return;
}
pos = min_next;
} else {
pos = pos.wrapping_add(1);
}
}
}

/// Shared 128B SIMD collector for non-overlapping fixed, CI, and line-anchored hits.
#[inline(always)]
pub(crate) fn scan_pair_hits_128(input: &[u8], starts: u64, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, m: u64, max_repl: u64, hits: &mut Vec<u64>, mut accept: impl FnMut(u64) -> bool) -> (u64, u64) {
let mut min_next: u64 = 0;
let mut pos: u64 = 0;
if starts >= 128 {
let a = &input[k1 as usize..k1.wrapping_add(starts) as usize];
let b = &input[k2 as usize..k2.wrapping_add(starts) as usize];
if a.len() as u64 != starts || b.len() as u64 != starts {
return (starts, 0);
}
let v1: U8x32 = U8x32::splat(c1);
let vm1: U8x32 = U8x32::splat(m1);
let v2: U8x32 = U8x32::splat(c2);
let vm2: U8x32 = U8x32::splat(m2);
let lim128: u64 = starts.wrapping_sub(128);
while pos <= lim128 {
let (ok, lo_i, hi_i) = heme_regex::fast_pair_mask128_m(a, b, pos, v1, vm1, v2, vm2);
if ok {
let mut half: u64 = 0;
let mut bm: u64 = lo_i;
while half < 2 {
let base: u64 = pos.wrapping_add((half << 6u64));
while bm != 0 {
let c: u64 = base.wrapping_add(bm.trailing_zeros() as u64);
bm = rt::u64_::clear_lowest(bm);
if c >= min_next && accept(c) {
hits.push(c);
min_next = c.wrapping_add(m);
if max_repl > 0 && hits.len() as u64 >= max_repl {
return (starts, min_next);
}
}
}
bm = hi_i;
half = half.wrapping_add(1);
}
pos = pos.wrapping_add(128);
if min_next > pos {
pos = min_next;
}
} else {
pos = pos.wrapping_add(128);
}
}
}
(pos, min_next)
}

pub(crate) fn collect_fixed_hits_into(input: &[u8], starts: u64, needle: &str, k1: u64, k2: u64, c1: u8, c2: u8, edge: WordEdge, max_repl: u64, hits: &mut Vec<u64>) {
hits.clear();
let m: u64 = needle.len() as u64;
if starts == 0 || m == 0 || starts.wrapping_add(m).wrapping_sub(1) > input.len() as u64 {
return;
}
if m == 1 {
scan_pair_hits_tail(input, 0, starts, 0, 0, c1, 0, c1, 0, 1, 0, max_repl, hits, |c| word_ok(input, c, c.wrapping_add(1), edge));
return;
}
let lp: heme_regex::FastLitPair = heme_regex::fast_lit_pair_from(needle.as_bytes(), k1, k2, c1, c2);
let (pos, mn) = scan_pair_hits_128(input, starts, k1, k2, c1, 0, c2, 0, m, max_repl, hits, |c| heme_regex::fast_lit_verify(input, c, needle.as_bytes(), lp) && word_ok(input, c, c.wrapping_add(m), edge));
if pos < starts {
scan_pair_hits_tail(input, pos, starts, k1, k2, c1, 0, c2, 0, m, mn, max_repl, hits, |c| heme_regex::fast_lit_verify(input, c, needle.as_bytes(), lp) && word_ok(input, c, c.wrapping_add(m), edge));
}
}

pub(crate) fn emit_fixed_hits_into(input: &[u8], emit_end: u64, m: u64, repl: &str, hits: &Vec<u64>, n: u64, out: &mut Bytes) {
let rlen: u64 = repl.len() as u64;
let need_len: u64 = emit_end - n * m + n * rlen;
if need_len <= heme_regex::FAST_SPARE_LIMIT && rlen <= 32 {
ensure_out_buf(out, need_len);
let dst = &mut out[..];
let rv: U8x32 = U8x32::load_tail(repl.as_bytes(), 0, 0);
let mut at: u64 = 0;
let mut wp: u64 = 0;
for i in 0..n {
let hit: u64 = hits[i as usize];
wp = write_gap_and_repl32(dst, wp, input, at, hit - at, rv, rlen);
at = hit + m;
}
let _ = write_slice32(dst, wp, input, at, emit_end - at);
out.truncate(need_len as usize);
return;
}
out.clear();
let _ = write_spare(out, need_len, |w: &mut SpareWriter| {
let mut at: u64 = 0;
let rlen: u64 = repl.len() as u64;
for i in 0..n {
let hit: u64 = hits[i as usize];
if hit > at {
w.push_bytes(&input[at as usize..hit as usize]);
}
if rlen > 0 {
w.push_bytes(repl.as_bytes());
}
at = hit + m;
}
if emit_end > at {
w.push_bytes(&input[at as usize..emit_end as usize]);
}
});
}

/// Replaces fixed-string hits into `out` without truncating when the reusable scratch fast path
/// applies (`edge is Any`, `max_repl == 0`, `repl.len <= 32`). Returns `(ChunkStep, written_len)`.
pub(crate) fn replace_fixed_chunk_buf(input: &[u8], starts: u64, flush_min: u64, needle: &str, k1: u64, k2: u64, c1: u8, c2: u8, repl: &str, edge: WordEdge, max_repl: u64, hits: &mut Vec<u64>, out: &mut Bytes) -> (ChunkStep, u64) {
let m: u64 = needle.len() as u64;
if starts == 0 || m == 0 || starts + m - 1 > input.len() as u64 {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
if matches!(edge, WordEdge::Any) && max_repl == 0 && repl.len() <= 32 {
let lp: heme_regex::FastLitPair = heme_regex::fast_lit_pair_from(needle.as_bytes(), k1, k2, c1, c2);
let hit: u64 = heme_regex::fast_lit_find_from(input, 0, starts, needle.as_bytes(), lp);
if hit >= starts {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
if let Some(max_add) = heme_regex::fast_lit_spare_max(input.len() as u64, starts, hit, m, repl.len() as u64) {
ensure_out_buf(out, max_add);
if m == 1 && repl.is_empty() && starts == flush_min {
return fast_byte_delete_out(input, starts, hit, c1, out);
}
let dst = &mut out[..];
let rv: U8x32 = U8x32::load_tail(repl.as_bytes(), 0, 0);
return fast_lit_replace_dst(input, starts, flush_min, hit, needle, lp, rv, repl.len() as u64, dst);
}
}
let step: ChunkStep = replace_fixed_chunk_into(input, starts, flush_min, needle, k1, k2, c1, c2, repl, edge, max_repl, hits, out);
(step, if step.count > 0 {
out.len() as u64
} else {
0
})
}

/// Replaces fixed-string hits starting before `starts` into `out` (cleared only when `count > 0`,
/// so zero-hit chunks avoid any copy). Emits through `max(flush_min, last_hit_end)`.
pub fn replace_fixed_chunk_into(input: &[u8], starts: u64, flush_min: u64, needle: &str, k1: u64, k2: u64, c1: u8, c2: u8, repl: &str, edge: WordEdge, max_repl: u64, hits: &mut Vec<u64>, out: &mut Bytes) -> ChunkStep {
collect_fixed_hits_into(input, starts, needle, k1, k2, c1, c2, edge, max_repl, hits);
let n: u64 = hits.len() as u64;
if n == 0 {
return ChunkStep { count: 0, emitted_to: flush_min };
}
let m: u64 = needle.len() as u64;
let last_end: u64 = hits[(n - 1) as usize] + m;
let emit_end: u64 = if last_end > flush_min {
last_end
} else {
flush_min
};
emit_fixed_hits_into(input, emit_end, m, repl, hits, n, out);
ChunkStep { count: n, emitted_to: emit_end }
}

/// Patches same-length fixed-string matches directly in `input`, avoiding a second full-file buffer.
pub fn patch_fixed_in_place(input: &mut Bytes, needle: &str, k1: u64, k2: u64, c1: u8, c2: u8, repl: &str, whole_word: bool, max_repl: u64) -> u64 {
let m: u64 = needle.len() as u64;
let n: u64 = input.len() as u64;
if m == 0 || repl.len() as u64 != m || n < m {
return 0;
}
let edge: WordEdge = if whole_word {
WordEdge::Boundary(false)
} else {
WordEdge::Any
};
let (step, _) = patch_fixed_chunk_in_place(input, n - m + 1, n, needle, k1, k2, c1, c2, repl, edge, max_repl);
step.count
}

#[cold]
pub(crate) fn replace_empty_needle(input: &[u8], repl: &str, max_repl: u64, apply: bool) -> ReplaceOut {
let mut spans: Vec<heme_regex::Span> = Vec::new();
let n: u64 = input.len() as u64;
let rlen: u64 = repl.len() as u64;
let mut out: Bytes = if apply {
let max_ins: u64 = if max_repl > 0 && max_repl <= n {
max_repl
} else {
n + 1
};
let cap: u64 = if rlen <= 32 {
n + max_ins * rlen
} else {
n + rlen * 4
};
Bytes::with_capacity(cap as usize)
} else {
Bytes::new()
};
let mut at: u64 = 0;
let mut count: u64 = 0;
if apply && max_repl == 0 && rlen == 0 {
rt::push_bytes(&mut out, input);
loop {
count = count + 1;
if at >= n {
break;
}
let b: u8 = input[at as usize];
if b < 128 {
at = at + 1;
} else {
let step: u64 = match rt::bytes::utf8_step(input, at) { Ok(v) => v, Err(Malformed { .. }) => 1, };
at = if at + step <= n {
at + step
} else {
n
};
}
}
return ReplaceOut { bytes: out, spans, caps: Vec::new(), count };
}
if apply && max_repl == 0 && rlen <= 32 && n <= 1048576 {
let max_add: u64 = n + (n + 1) * rlen;
ensure_out_buf(&mut out, max_add);
let dst = &mut out[..];
let rv: U8x32 = U8x32::load_tail(repl.as_bytes(), 0, 0);
let mut wp: u64 = 0;
loop {
rv.store(dst, wp as usize);
wp = wp + rlen;
count = count + 1;
if at >= n {
break;
}
let b: u8 = input[at as usize];
if b < 128 {
dst[wp as usize] = b;
wp = wp + 1;
at = at + 1;
} else {
let step: u64 = match rt::bytes::utf8_step(input, at) { Ok(v) => v, Err(Malformed { .. }) => 1, };
let next: u64 = if at + step <= n {
at + step
} else {
n
};
copy_slice_exact(dst, wp, input, at, next - at);
wp = wp + (next - at);
at = next;
}
}
out.truncate(wp as usize);
return ReplaceOut { bytes: out, spans, caps: Vec::new(), count };
}
loop {
if max_repl > 0 && count >= max_repl {
if apply {
rt::push_bytes(&mut out, &input[at as usize..n as usize]);
}
break;
}
if apply {
rt::push_bytes(&mut out, repl.as_bytes());
} else {
spans.push(heme_regex::Span { lo: at, hi: at });
}
count = count + 1;
if at >= n {
break;
}
let b: u8 = input[at as usize];
let next: u64 = if b < 128 {
at + 1
} else {
let step: u64 = match rt::bytes::utf8_step(input, at) { Ok(v) => v, Err(Malformed { .. }) => 1, };
if at + step <= n {
at + step
} else {
n
}
};
if apply {
rt::push_bytes(&mut out, &input[at as usize..next as usize]);
}
at = next;
}
ReplaceOut { bytes: out, spans, caps: Vec::new(), count }
}

pub(crate) fn collect_fixed_spans(input: &[u8], needle: &str, k1: u64, k2: u64, c1: u8, c2: u8, whole_word: bool, max_repl: u64) -> Vec<heme_regex::Span> {
let m: u64 = needle.len() as u64;
if (input.len() as u64) < m {
return Vec::new();
}
let mut hits: Vec<u64> = Vec::new();
let edge: WordEdge = if whole_word {
WordEdge::Boundary(false)
} else {
WordEdge::Any
};
collect_fixed_hits_into(input, input.len() as u64 - m + 1, needle, k1, k2, c1, c2, edge, max_repl, &mut hits);
hits_to_spans(&hits, m)
}

pub(crate) fn replace_fixed_into(input: &[u8], needle: &str, k1: u64, k2: u64, c1: u8, c2: u8, repl: &str, whole_word: bool, max_repl: u64, out: &mut Bytes) -> u64 {
let m: u64 = needle.len() as u64;
if (input.len() as u64) < m {
return 0;
}
let mut hits: Vec<u64> = Vec::new();
let edge: WordEdge = if whole_word {
WordEdge::Boundary(false)
} else {
WordEdge::Any
};
let (step, written) = replace_fixed_chunk_buf(input, input.len() as u64 - m + 1, input.len() as u64, needle, k1, k2, c1, c2, repl, edge, max_repl, &mut hits, out);
if step.count > 0 {
out.truncate(written as usize);
}
step.count
}

pub(crate) fn step_fixed_chunk(in_buf: &mut Bytes, eof: bool, rem: u64, prev_word: &mut bool, needle: &str, repl: &str, whole_word: bool, k1: u64, k2: u64, c1: u8, c2: u8, hits_buf: &mut Vec<u64>, out_buf: &mut Bytes) -> StreamRes {
let n: u64 = in_buf.len() as u64;
let m: u64 = needle.len() as u64;
if m == 0 {
return StreamRes { count: 0, consumed: if eof {
n
} else {
0
}, out_len: 0, used_out: false, set_pending_eof: false };
}
if n == 0 {
return empty_stream_res();
}
let (starts, flush_min) = fixed_chunk_bounds(in_buf, eof, m, whole_word);
if !eof && flush_min == 0 {
return empty_stream_res();
}
let edge: WordEdge = if whole_word {
WordEdge::Boundary(*prev_word)
} else {
WordEdge::Any
};
if repl.len() as u64 == m {
let orig_fw: bool = if whole_word && !eof {
is_word_at_prev(in_buf, flush_min)
} else {
false
};
let (step, last_end) = patch_fixed_chunk_in_place(in_buf, starts, flush_min, needle, k1, k2, c1, c2, repl, edge, rem);
let mut consumed: u64 = if step.emitted_to <= n {
step.emitted_to
} else {
n
};
if whole_word && !eof {
if step.count > 0 && consumed > flush_min {
consumed = skip_trailing_cont(in_buf, consumed, n);
}
*prev_word = if step.count > 0 && last_end >= flush_min {
is_ident(needle.as_bytes()[(m - 1) as usize])
} else {
orig_fw
};
}
return StreamRes { count: step.count, consumed, out_len: 0, used_out: false, set_pending_eof: false };
}
let d = &*in_buf;
let (step, written) = replace_fixed_chunk_buf(d, starts, flush_min, needle, k1, k2, c1, c2, repl, edge, rem, hits_buf, out_buf);
let mut consumed: u64 = if step.emitted_to <= n {
step.emitted_to
} else {
n
};
let mut out_len: u64 = written;
if whole_word && !eof {
if step.count > 0 && consumed > flush_min {
let next_c: u64 = skip_trailing_cont(d, consumed, n);
if next_c > consumed {
rt::push_bytes(out_buf, &d[consumed as usize..next_c as usize]);
out_len += next_c - consumed;
consumed = next_c;
}
}
*prev_word = is_word_at_prev(d, consumed);
}
StreamRes { count: step.count, consumed, out_len, used_out: step.count > 0, set_pending_eof: false }
}

pub(crate) fn skip_trailing_cont(d: &[u8], pos: u64, n: u64) -> u64 {
let mut p: u64 = pos;
let mut c: u64 = 0;
while c < 3 && p < n && (d[p as usize] & 192) == 128 {
p += 1;
c += 1;
}
p
}

pub(crate) fn fixed_chunk_bounds(d: &[u8], eof: bool, m: u64, whole_word: bool) -> (u64, u64) {
let n: u64 = d.len() as u64;
let tail: u64 = if whole_word {
if m <= u64::MAX - 3 {
m + 3
} else {
u64::MAX
}
} else {
m - 1
};
if !eof && n <= tail {
return (0, 0);
}
let mut flush_min: u64 = if eof {
n
} else {
n - tail
};
if whole_word && !eof {
let mut back: u64 = 0;
while flush_min > 0 && back < 3 && (d[flush_min as usize] & 192) == 128 {
flush_min = flush_min - 1;
back = back + 1;
}
if flush_min == 0 {
return (0, 0);
}
}
(if eof {
if n >= m {
n - m + 1
} else {
0
}
} else {
flush_min
}, flush_min)
}

/// True when `d` contains UTF-8 `U+017F` (`C5 BF`) or `U+212A` (`E2 84 AA`), the only non-ASCII
/// code points in Unicode simple case folding that fold to ASCII `a-z`.
pub(crate) fn has_ks_utf8(d: &[u8]) -> bool {
let n: u64 = d.len() as u64;
let mut at: u64 = 0;
while at < n {
let p: u64 = rt::bytes::find_byte2(d, at, n, 0xC5, 0xE2);
if p >= n {
return false;
}
if d[p as usize] == 0xC5 {
if p.wrapping_add(1) < n && d[p.wrapping_add(1) as usize] == 0xBF {
return true;
}
} else if p.wrapping_add(2) < n && d[p.wrapping_add(1) as usize] == 0x84 && d[p.wrapping_add(2) as usize] == 0xAA {
return true;
}
at = p.wrapping_add(1);
}
false
}

pub(crate) fn collect_ci_hits_into(input: &[u8], starts: u64, needle_lo: &str, cp: heme_regex::FastIcasePair, edge: WordEdge, max_repl: u64, hits: &mut Vec<u64>) {
hits.clear();
let m: u64 = needle_lo.len() as u64;
if starts == 0 || m == 0 || starts.wrapping_add(m).wrapping_sub(1) > input.len() as u64 {
return;
}
if m == 1 {
scan_pair_hits_tail(input, 0, starts, 0, 0, cp.c1, cp.m1, cp.c1, cp.m1, 1, 0, max_repl, hits, |c| word_ok(input, c, c.wrapping_add(1), edge));
return;
}
let (pos, mn) = scan_pair_hits_128(input, starts, cp.k1, cp.k2, cp.c1, cp.m1, cp.c2, cp.m2, m, max_repl, hits, |c| heme_regex::fast_icase_verify(input, c, needle_lo.as_bytes(), cp) && word_ok(input, c, c.wrapping_add(m), edge));
if pos < starts {
scan_pair_hits_tail(input, pos, starts, cp.k1, cp.k2, cp.c1, cp.m1, cp.c2, cp.m2, m, mn, max_repl, hits, |c| heme_regex::fast_icase_verify(input, c, needle_lo.as_bytes(), cp) && word_ok(input, c, c.wrapping_add(m), edge));
}
}

pub(crate) fn hits_to_spans(hits: &Vec<u64>, m: u64) -> Vec<heme_regex::Span> {
let mut spans: Vec<heme_regex::Span> = Vec::new();
for i in 0..hits.len() as u64 {
let h: u64 = hits[i as usize];
spans.push(heme_regex::Span { lo: h, hi: h + m });
}
spans
}

pub(crate) fn collect_fixed_ci_spans(input: &[u8], needle_lo: &str, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, whole_word: bool, max_repl: u64) -> Vec<heme_regex::Span> {
let m: u64 = needle_lo.len() as u64;
let mut hits: Vec<u64> = Vec::new();
if m == 0 || (input.len() as u64) < m {
return Vec::new();
}
let cp: heme_regex::FastIcasePair = heme_regex::fast_icase_pair_from(needle_lo.as_bytes(), k1, k2, c1, m1, c2, m2);
collect_ci_hits_into(input, input.len() as u64 - m + 1, needle_lo, cp, if whole_word {
WordEdge::Boundary(false)
} else {
WordEdge::Any
}, max_repl, &mut hits);
hits_to_spans(&hits, m)
}

pub(crate) fn patch_fixed_ci_chunk(input: &mut Bytes, starts: u64, flush_min: u64, needle_lo: &str, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, repl: &str, edge: WordEdge, max_repl: u64) -> (ChunkStep, u64) {
let m: u64 = needle_lo.len() as u64;
let n: u64 = input.len() as u64;
if starts == 0 || m == 0 || repl.len() as u64 != m || m > n || starts.wrapping_sub(1) > n.wrapping_sub(m) {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
if max_repl == 0 && m == 1 && matches!(edge, WordEdge::Any) {
let dst = &mut input[..starts as usize];
let cnt: u64 = fast_byte_replace_inplace(dst, c1, m1, repl.as_bytes()[0]);
return (ChunkStep { count: cnt, emitted_to: flush_min }, if cnt > 0 {
starts
} else {
0
});
}
let mut hits: Vec<u64> = Vec::new();
collect_ci_hits_into(input, starts, needle_lo, heme_regex::fast_icase_pair_from(needle_lo.as_bytes(), k1, k2, c1, m1, c2, m2), edge, max_repl, &mut hits);
let cnt: u64 = hits.len() as u64;
if cnt == 0 {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
apply_hits_inplace(input, n, &hits, m, repl);
let last_end: u64 = hits[cnt.wrapping_sub(1) as usize].wrapping_add(m);
(ChunkStep { count: cnt, emitted_to: if last_end > flush_min {
last_end
} else {
flush_min
} }, last_end)
}

pub(crate) fn replace_fixed_ci_chunk_buf(input: &[u8], starts: u64, flush_min: u64, needle_lo: &str, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, repl: &str, edge: WordEdge, max_repl: u64, hits: &mut Vec<u64>, out: &mut Bytes) -> (ChunkStep, u64) {
let m: u64 = needle_lo.len() as u64;
if starts == 0 || m == 0 || starts + m - 1 > input.len() as u64 {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
collect_ci_hits_into(input, starts, needle_lo, heme_regex::fast_icase_pair_from(needle_lo.as_bytes(), k1, k2, c1, m1, c2, m2), edge, max_repl, hits);
let n: u64 = hits.len() as u64;
if n == 0 {
return (ChunkStep { count: 0, emitted_to: flush_min }, 0);
}
let emit_end: u64 = if hits[(n - 1) as usize] + m > flush_min {
hits[(n - 1) as usize] + m
} else {
flush_min
};
emit_fixed_hits_into(input, emit_end, m, repl, hits, n, out);
(ChunkStep { count: n, emitted_to: emit_end }, out.len() as u64)
}

#[inline(always)]
pub(crate) fn line_lit_ok(d: &[u8], n: u64, c: u64, m: u64, start: bool, end: bool) -> bool {
(!start || c == 0 || d[c.wrapping_sub(1) as usize] == NL) && (!end || c.wrapping_add(m) == n || d[c.wrapping_add(m) as usize] == NL)
}

pub(crate) fn collect_line_lit_hits(d: &[u8], n: u64, needle: &str, start: bool, end: bool, k1: u64, k2: u64, c1: u8, c2: u8, max_repl: u64, hits: &mut Vec<u64>) {
let m: u64 = needle.len() as u64;
if m == 0 || n < m || n > d.len() as u64 {
hits.clear();
return;
}
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
hits.clear();
if m == 1 {
scan_pair_hits_tail(d, 0, starts, 0, 0, c1, 0, c1, 0, 1, 0, max_repl, hits, |c| line_lit_ok(d, n, c, 1, start, end));
return;
}
let lp: heme_regex::FastLitPair = heme_regex::fast_lit_pair_from(needle.as_bytes(), k1, k2, c1, c2);
let (pos, mn) = scan_pair_hits_128(d, starts, k1, k2, c1, 0, c2, 0, m, max_repl, hits, |c| line_lit_ok(d, n, c, m, start, end) && heme_regex::fast_lit_verify(d, c, needle.as_bytes(), lp));
if pos < starts {
scan_pair_hits_tail(d, pos, starts, k1, k2, c1, 0, c2, 0, m, mn, max_repl, hits, |c| line_lit_ok(d, n, c, m, start, end) && heme_regex::fast_lit_verify(d, c, needle.as_bytes(), lp));
}
}

pub(crate) fn patch_line_lit_in_place(input: &mut Bytes, n: u64, needle: &str, start: bool, end: bool, k1: u64, k2: u64, c1: u8, c2: u8, repl: &str, max_repl: u64) -> u64 {
let mut hits: Vec<u64> = Vec::new();
collect_line_lit_hits(input, n, needle, start, end, k1, k2, c1, c2, max_repl, &mut hits);
let cnt: u64 = hits.len() as u64;
if cnt > 0 {
apply_hits_inplace(input, n, &hits, needle.len() as u64, repl);
}
cnt
}

pub(crate) fn replace_line_lit_into(d: &[u8], needle: &str, start: bool, end: bool, k1: u64, k2: u64, c1: u8, c2: u8, repl: &str, max_repl: u64, hits: &mut Vec<u64>, out: &mut Bytes) -> u64 {
collect_line_lit_hits(d, d.len() as u64, needle, start, end, k1, k2, c1, c2, max_repl, hits);
let cnt: u64 = hits.len() as u64;
if cnt > 0 {
emit_fixed_hits_into(d, d.len() as u64, needle.len() as u64, repl, hits, cnt, out);
}
cnt
}

pub(crate) fn collect_line_lit_spans(d: &[u8], needle: &str, start: bool, end: bool, k1: u64, k2: u64, c1: u8, c2: u8, max_repl: u64) -> Vec<heme_regex::Span> {
let mut hits: Vec<u64> = Vec::new();
collect_line_lit_hits(d, d.len() as u64, needle, start, end, k1, k2, c1, c2, max_repl, &mut hits);
hits_to_spans(&hits, needle.len() as u64)
}

pub(crate) fn step_fixed_ci_chunk(in_buf: &mut Bytes, eof: bool, rem: u64, prev_word: &mut bool, needle_lo: &str, repl: &str, whole_word: bool, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, hits_buf: &mut Vec<u64>, out_buf: &mut Bytes) -> StreamRes {
let n: u64 = in_buf.len() as u64;
let m: u64 = needle_lo.len() as u64;
if n == 0 || m == 0 {
return empty_stream_res();
}
let (starts, flush_min) = fixed_chunk_bounds(in_buf, eof, m, whole_word);
if !eof && flush_min == 0 {
return empty_stream_res();
}
let edge: WordEdge = if whole_word {
WordEdge::Boundary(*prev_word)
} else {
WordEdge::Any
};
if repl.len() as u64 == m {
let orig_fw: bool = if whole_word && !eof {
is_word_at_prev(in_buf, flush_min)
} else {
false
};
let (step, last_end) = patch_fixed_ci_chunk(in_buf, starts, flush_min, needle_lo, k1, k2, c1, m1, c2, m2, repl, edge, rem);
let mut consumed: u64 = if step.emitted_to <= n {
step.emitted_to
} else {
n
};
if whole_word && !eof {
if step.count > 0 && consumed > flush_min {
consumed = skip_trailing_cont(in_buf, consumed, n);
}
*prev_word = if step.count > 0 && last_end >= flush_min {
is_ident(needle_lo.as_bytes()[(m - 1) as usize])
} else {
orig_fw
};
}
return StreamRes { count: step.count, consumed, out_len: 0, used_out: false, set_pending_eof: false };
}
let d = &*in_buf;
let (step, written) = replace_fixed_ci_chunk_buf(d, starts, flush_min, needle_lo, k1, k2, c1, m1, c2, m2, repl, edge, rem, hits_buf, out_buf);
let mut consumed: u64 = if step.emitted_to <= n {
step.emitted_to
} else {
n
};
let mut out_len: u64 = written;
if whole_word && !eof {
if step.count > 0 && consumed > flush_min {
let next_c: u64 = skip_trailing_cont(d, consumed, n);
if next_c > consumed {
rt::push_bytes(out_buf, &d[consumed as usize..next_c as usize]);
out_len += next_c - consumed;
consumed = next_c;
}
}
*prev_word = is_word_at_prev(d, consumed);
}
StreamRes { count: step.count, consumed, out_len, used_out: step.count > 0, set_pending_eof: false }
}
