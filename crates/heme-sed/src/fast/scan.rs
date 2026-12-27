//! `apps/bsed/fast/scan.blood`.
use crate::*;

/// Threshold above which 1-to-1 out-of-place loops stage through a 4 KiB stack block.
pub(crate) const FAST_BLOCK_MIN: u64 = 512;

/// Finds the first occurrence of `needle` in `src[from..src.len]` using precomputed `lp`,
/// returning `from` when `needle` is empty and `src.len` when absent.
#[inline(always)]
pub(crate) fn fast_lit_find_from(src: &[u8], from: u64, needle: &[u8], lp: heme_regex::FastLitPair) -> u64 {
let n: u64 = src.len() as u64;
let m: u64 = lp.m;
if m == 0 {
return from;
}
if from >= n || n.wrapping_sub(from) < m {
return n;
}
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
let hit = heme_regex::fast_lit_find_from(src, from, starts, needle, lp);
if hit < starts {
hit
} else {
n
}
}

/// Safe upper bound on output bytes for replacing `needle` with `repl` in `src` starting at `hit`.
#[inline]
pub(crate) fn fast_lit_spare_max(src_len: u64, hit: u64, needle_len: u64, repl_len: u64) -> Option<u64> {
if needle_len == 0 {
return if repl_len == 0 && src_len <= heme_regex::FAST_SPARE_LIMIT {
Some(src_len)
} else {
None
};
}
if repl_len <= needle_len {
return if src_len <= heme_regex::FAST_SPARE_LIMIT {
Some(src_len)
} else {
None
};
}
if src_len < needle_len || hit > src_len.wrapping_sub(needle_len) {
return if hit <= src_len && src_len < heme_regex::FAST_SPARE_LIMIT {
Some(src_len)
} else {
None
};
}
heme_regex::fast_lit_spare_max(src_len, src_len.wrapping_sub(needle_len).wrapping_add(1), hit, needle_len, repl_len)
}

/// Trailing slack reserved on the persistent output slab so wild 32/64-byte SIMD stores stay in bounds.
pub(crate) const FAST_SLAB_PAD: u64 = 64;

/// Gaps above this threshold yield out of wild-copy slice loops to `Bytes.copy_from_slice` (`memcpy`).
pub(crate) const FAST_MEMCPY_MIN: u64 = 256;

#[inline]
pub(crate) fn fast_slab_ensure(slab: &mut Bytes, need: u64) -> u64 {
if (slab.len() as u64) < need {
slab.resize(need as usize, 0);
}
slab.len() as u64
}

#[inline(always)]
pub(crate) fn fast_copy_wild(dst: &mut [u8], op: u64, src: &[u8], pos: u64, len: u64) -> u64 {
if len <= 32 && (src.len() as u64).wrapping_sub(pos) >= 32 && (dst.len() as u64).wrapping_sub(op) >= 32 {
U8x32::load(src, pos as usize).store(dst, op as usize);
return op.wrapping_add(len);
}
if len <= 64 && (src.len() as u64).wrapping_sub(pos) >= 64 && (dst.len() as u64).wrapping_sub(op) >= 64 {
U8x32::load(src, pos as usize).store(dst, op as usize);
U8x32::load(src, pos.wrapping_add(32) as usize).store(dst, op.wrapping_add(32) as usize);
return op.wrapping_add(len);
}
if len > 0 {
let _ = copy_into(&mut dst[op as usize..op.wrapping_add(len) as usize], &src[pos as usize..pos.wrapping_add(len) as usize]);
}
op.wrapping_add(len)
}

#[inline]
pub(crate) fn fast_pack_repl32(repl: &[u8]) -> U8x32 {
let mut arr: [u8; 32] = [0u8; 32];
let k: u64 = if repl.len() < 32 {
repl.len() as u64
} else {
32
};
let mut i: u64 = 0;
while i < k {
arr[i as usize] = repl[i as usize];
i += 1;
}
U8x32::from_array(arr)
}

#[inline(always)]
pub(crate) fn fast_emit_repl_wild(dst: &mut [u8], op: u64, repl: &[u8], rlen: u64, rv: U8x32) -> u64 {
if rlen == 0 {
return op;
}
if rlen <= 32 && (dst.len() as u64).wrapping_sub(op) >= 32 {
rv.store(dst, op as usize);
return op.wrapping_add(rlen);
}
let _ = copy_into(&mut dst[op as usize..op.wrapping_add(rlen) as usize], &repl[..rlen as usize]);
op.wrapping_add(rlen)
}

/// Inner pre-sliced 128-byte SIMD literal replace into `dst`; yields `(pos, op, cand)` when a gap exceeds `FAST_MEMCPY_MIN`.
pub(crate) fn fast_lit_replace_step(src: &[u8], pos_in: u64, op_in: u64, needle: &[u8], repl: &[u8], lp: heme_regex::FastLitPair, rv: U8x32, dst: &mut [u8]) -> (u64, u64, u64) {
let n: u64 = src.len() as u64;
let mlen: u64 = lp.m;
let rlen: u64 = repl.len() as u64;
let mut pos: u64 = pos_in;
let mut op: u64 = op_in;
let starts: u64 = n.wrapping_sub(mlen).wrapping_add(1);
if mlen == 1 {
let c1: u8 = lp.c1;
let mut at1: u64 = pos;
while n.wrapping_sub(at1) >= 64 {
let mut mask: u64 = rt::bytes::mask64(src, at1, c1);
while mask != 0 {
let cand: u64 = at1.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if cand.wrapping_sub(pos) > FAST_MEMCPY_MIN {
return (pos, op, cand);
}
op = fast_copy_wild(dst, op, src, pos, cand.wrapping_sub(pos));
op = fast_emit_repl_wild(dst, op, repl, rlen, rv);
pos = cand.wrapping_add(1);
}
at1 = at1.wrapping_add(64);
}
while at1 < n {
let cand: u64 = rt::bytes::find_byte(src, at1, n, c1);
if cand >= n {
break;
}
if cand.wrapping_sub(pos) > FAST_MEMCPY_MIN {
return (pos, op, cand);
}
op = fast_copy_wild(dst, op, src, pos, cand.wrapping_sub(pos));
op = fast_emit_repl_wild(dst, op, repl, rlen, rv);
pos = cand.wrapping_add(1);
at1 = pos;
}
return (pos, op, n);
}
let a = &src[lp.k1 as usize..lp.k1.wrapping_add(starts) as usize];
let b = &src[lp.k2 as usize..lp.k2.wrapping_add(starts) as usize];
let v1: U8x32 = U8x32::splat(lp.c1);
let v2: U8x32 = U8x32::splat(lp.c2);
let mut at: u64 = pos;
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let (any_hit, lo, hi) = heme_regex::fast_pair_mask128(a, b, at, v1, v2);
if any_hit {
let mut base: u64 = if lo != 0 {
at
} else {
at.wrapping_add(64)
};
let mut mask: u64 = if lo != 0 {
lo
} else {
hi
};
let mut rest: u64 = if lo != 0 {
hi
} else {
0
};
while mask != 0 {
let cand: u64 = base.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if cand >= pos && heme_regex::fast_lit_verify(src, cand, needle, lp) {
if cand.wrapping_sub(pos) > FAST_MEMCPY_MIN {
return (pos, op, cand);
}
op = fast_copy_wild(dst, op, src, pos, cand.wrapping_sub(pos));
op = fast_emit_repl_wild(dst, op, repl, rlen, rv);
pos = cand.wrapping_add(mlen);
}
if mask == 0 {
if rest == 0 {
break;
}
mask = rest;
rest = 0;
base = at.wrapping_add(64);
}
}
}
at = at.wrapping_add(128);
if pos > at {
at = pos;
}
}
}
let mut scan: u64 = if at > pos {
at
} else {
pos
};
while scan < starts {
let cand: u64 = heme_regex::fast_lit_find_from(src, scan, starts, needle, lp);
if cand >= starts {
break;
}
if cand.wrapping_sub(pos) > FAST_MEMCPY_MIN {
return (pos, op, cand);
}
op = fast_copy_wild(dst, op, src, pos, cand.wrapping_sub(pos));
op = fast_emit_repl_wild(dst, op, repl, rlen, rv);
pos = cand.wrapping_add(mlen);
scan = pos;
}
(pos, op, n)
}

/// Replaces every non-overlapping `needle` in `src` (first hit at `hit`) into `slab`, returning written bytes.
pub(crate) fn fast_lit_replace_slab(src: &[u8], hit: u64, needle: &[u8], repl: &[u8], lp: heme_regex::FastLitPair, slab: &mut Bytes, max_add: u64) -> u64 {
let slen: u64 = fast_slab_ensure(slab, max_add.wrapping_add(FAST_SLAB_PAD));
let rv: U8x32 = fast_pack_repl32(repl);
let n: u64 = src.len() as u64;
let rlen: u64 = repl.len() as u64;
if hit > 0 {
copy_bytes(slab, 0, src, 0, hit);
}
if rlen > 0 {
copy_bytes(slab, hit, repl, 0, rlen);
}
let mut pos: u64 = hit.wrapping_add(lp.m);
let mut op: u64 = hit.wrapping_add(rlen);
while pos < n {
let (np, no, cand) = {
let dst = &mut slab[..slen as usize];
fast_lit_replace_step(src, pos, op, needle, repl, lp, rv, dst)
};
if cand >= n {
if n > np {
copy_bytes(slab, no, src, np, n.wrapping_sub(np));
}
return no.wrapping_add(n.wrapping_sub(np));
}
let gap: u64 = cand.wrapping_sub(np);
copy_bytes(slab, no, src, np, gap);
if rlen > 0 {
copy_bytes(slab, no.wrapping_add(gap), repl, 0, rlen);
}
op = no.wrapping_add(gap).wrapping_add(rlen);
pos = cand.wrapping_add(lp.m);
}
op
}

/// Equal-length non-overlapping literal substitution in place (`needle.len == repl.len >= 2`,
/// first match already at `hit`). Eliminates `stage` staging and unchanged-span copying.
#[inline(always)]
pub(crate) fn fast_lit_replace_inplace(buf: &mut [u8], hit: u64, needle: &[u8], repl: &[u8], lp: heme_regex::FastLitPair) {
let m: u64 = needle.len() as u64;
if m < 2 || (buf.len() as u64) < m {
return;
}
let _ = { let starts = (buf.len() as u64).wrapping_sub(m).wrapping_add(1); heme_regex::fast_lit_replace_inplace(buf, starts, hit, needle, repl, lp) };
}

/// Incrementally replaces every non-overlapping `needle` in `src` starting at `hit` via `Bytes.push_bytes` (used on single lines, multi-stage chains, and when a spare reservation is unavailable).
#[cold]
pub(crate) fn fast_lit_replace_bytes(src: &[u8], hit: u64, needle: &[u8], repl: &[u8], lp: heme_regex::FastLitPair, dst: &mut Bytes) {
let n: u64 = src.len() as u64;
rt::push_bytes(dst, &src[..hit as usize]);
rt::push_bytes(dst, repl);
let mut pos: u64 = hit.wrapping_add(lp.m);
while pos < n {
let h: u64 = fast_lit_find_from(src, pos, needle, lp);
if h >= n {
break;
}
rt::push_bytes(dst, &src[pos as usize..h as usize]);
rt::push_bytes(dst, repl);
pos = h.wrapping_add(lp.m);
}
if pos < n {
rt::push_bytes(dst, &src[pos as usize..n as usize]);
}
}

/// Replaces the first `needle` in `src` (one line), returning `false` without touching `dst` if absent.
#[inline]
pub(crate) fn fast_literal_first_into_if_match_pre(src: &[u8], needle: &[u8], repl: &[u8], lp: heme_regex::FastLitPair, dst: &mut Bytes) -> bool {
if lp.m == 0 {
return false;
}
let hit: u64 = fast_lit_find_from(src, 0, needle, lp);
if hit >= src.len() as u64 {
return false;
}
rt::push_bytes(dst, &src[..hit as usize]);
rt::push_bytes(dst, repl);
rt::push_bytes(dst, &src[(hit + lp.m) as usize..src.len()]);
true
}

/// Like `fast_literal_into_if_match`, reusing a precomputed `regex.FastLitPair` (used on single lines).
#[inline]
pub(crate) fn fast_literal_into_if_match_pre(src: &[u8], needle: &[u8], repl: &[u8], lp: heme_regex::FastLitPair, dst: &mut Bytes) -> bool {
if lp.m == 0 {
return false;
}
let hit: u64 = fast_lit_find_from(src, 0, needle, lp);
if hit >= src.len() as u64 {
return false;
}
fast_lit_replace_bytes(src, hit, needle, repl, lp, dst);
true
}
