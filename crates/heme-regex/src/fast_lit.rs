//! `pkg/regex/fast_lit.blood`.
use crate::*;

/// Upper bound on a single output spare-buffer reservation so pathological expansion stays on
/// incremental growth instead of over-reserving.
pub const FAST_SPARE_LIMIT: u64 = 4_194_304;

/// Precomputed two-byte SIMD filter metadata for an exact literal needle (48 bytes).
#[derive(Clone, Copy, Debug)]
pub struct FastLitPair {
/// Offset of the primary (rarest) filter byte inside the needle.
pub k1: u64,
/// Offset of the secondary filter byte inside the needle.
pub k2: u64,
/// First overlapped word (`u32` LE zero-extended for `4..=8`, `u64` LE for `9..=16`).
pub q0: u64,
/// Trailing overlapped word at `tail` (`u32` LE zero-extended for `4..=8`, `u64` LE for `9..=16`).
pub q1: u64,
/// Needle byte length.
pub m: u64,
/// Remaining third-byte offset when `m == 3` (`3` if `(k1, k2)` is invalid).
pub k3: u8,
/// Byte offset of `q1` (`m - 4` for `4..=8`, `m - 8` for `9..=16`).
pub tail: u8,
/// Needle byte at `k1` (or byte 0 when `m == 1`).
pub c1: u8,
/// Needle byte at `k2`.
pub c2: u8,
/// Needle byte at `k3` when `m == 3`.
pub c3: u8,
}

/// Pre-loaded replacement bytes for equal-length in-place writes (`m >= 2`, 32 bytes).
#[derive(Clone, Copy, Debug)]
pub struct FastLitRepl {
/// First overlapped word (`u32` LE zero-extended for `4..=8`, `u64` LE for `9..=16`).
pub rq0: u64,
/// Trailing overlapped word at `tail` (`u32` LE zero-extended for `4..=8`, `u64` LE for `9..=16`).
pub rq1: u64,
/// Byte offset of `rq1` (`m - 4` for `4..=8`, `m - 8` for `9..=16`).
pub tail: u64,
/// First two bytes LE for `m == 2` and `m == 3`.
pub r01: u16,
/// Third byte for `m == 3`.
pub r2: u8,
}

/// Precomputed two-byte SIMD filter metadata for ASCII case-insensitive literal search (64 bytes).
/// Non-ASCII bytes and non-letter ASCII bytes keep fold mask `0` and compare exactly.
#[derive(Clone, Copy, Debug)]
pub struct FastIcasePair {
/// Offset of the primary filter byte inside the needle.
pub k1: u64,
/// Offset of the secondary filter byte inside the needle.
pub k2: u64,
/// First overlapped folded word (`u32` LE zero-extended for `4..=8`, `u64` LE for `9..=16`).
pub q0: u64,
/// Trailing overlapped folded word at `tail`.
pub q1: u64,
/// Per-byte ASCII fold mask (`0x20` for letters, `0x00` otherwise) aligned with `q0`.
pub fm0: u64,
/// Per-byte ASCII fold mask aligned with `q1`.
pub fm1: u64,
/// Needle byte length.
pub m: u64,
/// Remaining third-byte offset when `m == 3` (`3` if `(k1, k2)` is invalid).
pub k3: u8,
/// Byte offset of `q1` (`m - 4` for `4..=8`, `m - 8` for `9..=16`).
pub tail: u8,
/// Folded byte at `k1` (or byte 0 when `m == 1`).
pub c1: u8,
/// Fold mask (`0x20` or `0x00`) at `k1`.
pub m1: u8,
/// Folded byte at `k2`.
pub c2: u8,
/// Fold mask (`0x20` or `0x00`) at `k2`.
pub m2: u8,
/// Folded byte at `k3` when `m == 3`.
pub c3: u8,
/// Fold mask (`0x20` or `0x00`) at `k3`.
pub m3: u8,
}

/// Builds a `FastLitPair` from preselected filter offsets `(k1, k2)` and bytes `(c1, c2)`.
#[inline(always)]
pub fn fast_lit_pair_from(needle: &[u8], k1: u64, k2: u64, c1: u8, c2: u8) -> FastLitPair {
let m: u64 = needle.len() as u64;
if m == 0 {
return FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 };
}
if m == 1 {
return FastLitPair { m: 1, c1, k1: 0, k2: 0, q0: 0, q1: 0, k3: 0, tail: 0, c2: 0, c3: 0 };
}
let valid3: bool = m == 3 && k1 < 3 && k2 < 3 && k1 != k2;
let k3: u8 = if valid3 {
3u64.wrapping_sub(k1).wrapping_sub(k2) as u8
} else if m == 3 {
3
} else {
0
};
let c3: u8 = if valid3 {
needle[k3 as u64 as usize]
} else {
0
};
let tail: u64 = if m >= 4 && m <= 8 {
m.wrapping_sub(4)
} else if m >= 9 && m <= 16 {
m.wrapping_sub(8)
} else {
0
};
let q0: u64 = if m >= 4 && m <= 8 {
load_u32_le(needle, 0) as u64
} else if m >= 9 && m <= 16 {
load_u64_le(needle, 0)
} else {
0
};
let q1: u64 = if m >= 4 && m <= 8 {
load_u32_le(needle, tail) as u64
} else if m >= 9 && m <= 16 {
load_u64_le(needle, tail)
} else {
0
};
FastLitPair { k1, k2, q0, q1, m, k3, tail: tail as u8, c1, c2, c3 }
}

/// Builds a `FastLitPair` by choosing rare filter offsets via `std.bytes.find_pair_offsets`.
#[inline]
pub fn fast_lit_pair_new(needle: &[u8]) -> FastLitPair {
let m: u64 = needle.len() as u64;
if m == 0 {
return FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 };
}
if m == 1 {
return FastLitPair { m: 1, c1: needle[0], k1: 0, k2: 0, q0: 0, q1: 0, k3: 0, tail: 0, c2: 0, c3: 0 };
}
let (k1, k2) = rt::bytes::find_pair_offsets(needle);
fast_lit_pair_from(needle, k1, k2, needle[k1 as usize], needle[k2 as usize])
}

#[cold]
pub(crate) fn fast_lit_eq_slow(src: &[u8], cand: u64, needle: &[u8], m: u64) -> bool {
cand <= src.len() as u64 && (src.len() as u64).wrapping_sub(cand) >= m && rt::bytes::eq(&src[cand as usize..cand.wrapping_add(m) as usize], needle)
}

/// Verifies a full `needle` match at `cand` after `lp.c1`/`lp.c2` already matched at `lp.k1`/`lp.k2`.
/// Callers must pass a `lp` constructed for `needle` (with distinct `k1, k2 < m` for `m >= 2`).
#[inline(always)]
pub fn fast_lit_verify(src: &[u8], cand: u64, needle: &[u8], lp: FastLitPair) -> bool {
let m: u64 = needle.len() as u64;
if m == 2 {
true
} else if m == 3 {
let k3: u64 = lp.k3 as u64;
k3 < 3 && cand <= src.len() as u64 && (src.len() as u64).wrapping_sub(cand) > k3 && src[cand.wrapping_add(k3) as usize] == lp.c3
} else if m >= 4 && m <= 8 {
cand <= src.len() as u64 && (src.len() as u64).wrapping_sub(cand) >= m && ((load_u32_le(src, cand) as u64 ^ lp.q0) | (load_u32_le(src, cand.wrapping_add(lp.tail as u64)) as u64 ^ lp.q1)) == 0
} else if m >= 9 && m <= 16 {
cand <= src.len() as u64 && (src.len() as u64).wrapping_sub(cand) >= m && ((load_u64_le(src, cand) ^ lp.q0) | (load_u64_le(src, cand.wrapping_add(lp.tail as u64)) ^ lp.q1)) == 0
} else {
fast_lit_eq_slow(src, cand, needle, m)
}
}

#[cold]
pub(crate) fn fast_lit_store_slow(dst: &mut [u8], cand: u64, repl: &[u8], m: u64) {
let mut j: u64 = 0;
while j.wrapping_add(8) <= m {
store_u64_le(dst, cand.wrapping_add(j), load_u64_le(repl, j));
j = j.wrapping_add(8);
}
while j < m {
dst[cand.wrapping_add(j) as usize] = repl[j as usize];
j = j.wrapping_add(1);
}
}

/// Pre-loads the first and trailing overlapped words of `repl` for in-place writes.
/// Traps with `requires_violation` when `repl.len < m`.
#[inline(always)]
pub fn fast_lit_repl_from(repl: &[u8], m: u64) -> FastLitRepl {
assert!(repl.len() as u64 >= m);
let r01: u16 = if m >= 2 {
load_u16_le(repl, 0)
} else {
0
};
let r2: u8 = if m == 3 {
repl[2]
} else {
0
};
let tail: u64 = if m >= 4 && m <= 8 {
m.wrapping_sub(4)
} else if m >= 9 && m <= 16 {
m.wrapping_sub(8)
} else {
0
};
let rq0: u64 = if m >= 4 && m <= 8 {
load_u32_le(repl, 0) as u64
} else if m >= 9 && m <= 16 {
load_u64_le(repl, 0)
} else {
0
};
let rq1: u64 = if m >= 4 && m <= 8 {
load_u32_le(repl, tail) as u64
} else if m >= 9 && m <= 16 {
load_u64_le(repl, tail)
} else {
0
};
FastLitRepl { rq0, rq1, tail, r01, r2 }
}

/// Overwrites `dst[cand..cand + m]` with `repl` (`m >= 2`, `repl.len >= m`, `cand + m <= dst.len`).
#[inline(always)]
pub fn fast_lit_store_repl(dst: &mut [u8], cand: u64, repl: &[u8], m: u64, lr: FastLitRepl) {
if m == 2 {
store_u16_le(dst, cand, lr.r01);
} else if m == 3 {
store_u16_le(dst, cand, lr.r01);
dst[cand.wrapping_add(2) as usize] = lr.r2;
} else if m >= 4 && m <= 8 {
store_u32_le(dst, cand, lr.rq0 as u32);
store_u32_le(dst, cand.wrapping_add(lr.tail), lr.rq1 as u32);
} else if m >= 9 && m <= 16 {
store_u64_le(dst, cand, lr.rq0);
store_u64_le(dst, cand.wrapping_add(lr.tail), lr.rq1);
} else {
fast_lit_store_slow(dst, cand, repl, m);
}
}

/// Rarest-byte-first 4x `u8x32` masked pair check over `a[at..at + 128]` and `b[at..at + 128]`.
/// Loads `b` only when `v1` hits and extracts bitmasks only when the AND hits; passing
/// `vm1 = vm2 = 0` folds away to exact comparison. Returns `(any_hit, lo64, hi64)`.
#[inline(always)]
pub fn fast_pair_mask128_m(a: &[u8], b: &[u8], at: u64, v1: U8x32, vm1: U8x32, v2: U8x32, vm2: U8x32) -> (bool, u64, u64) {
let wa = &a[at as usize..at.wrapping_add(128) as usize];
let w0_: &[_; 128] = rt::window(wa, 0);
let e0: M8x32 = (U8x32::load(w0_, 0) | vm1).eq(v1);
let e1: M8x32 = (U8x32::load(w0_, 32) | vm1).eq(v1);
let e2: M8x32 = (U8x32::load(w0_, 64) | vm1).eq(v1);
let e3: M8x32 = (U8x32::load(w0_, 96) | vm1).eq(v1);
if !((e0 | e1) | (e2 | e3)).any() {
return (false, 0, 0);
}
let wb = &b[at as usize..at.wrapping_add(128) as usize];
let w1_: &[_; 128] = rt::window(wb, 0);
let h0: M8x32 = e0 & (U8x32::load(w1_, 0) | vm2).eq(v2);
let h1: M8x32 = e1 & (U8x32::load(w1_, 32) | vm2).eq(v2);
let h2: M8x32 = e2 & (U8x32::load(w1_, 64) | vm2).eq(v2);
let h3: M8x32 = e3 & (U8x32::load(w1_, 96) | vm2).eq(v2);
if !((h0 | h1) | (h2 | h3)).any() {
return (false, 0, 0);
}
(true, h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64), h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64))
}

/// Exact-byte specialization of `fast_pair_mask128_m` (`vm1 = vm2 = 0`).
#[inline(always)]
pub fn fast_pair_mask128(a: &[u8], b: &[u8], at: u64, v1: U8x32, v2: U8x32) -> (bool, u64, u64) {
let z: U8x32 = U8x32::splat(0);
fast_pair_mask128_m(a, b, at, v1, z, v2, z)
}

/// Finds the first exact occurrence of `needle` starting in `from..starts` inside `src` using
/// precomputed `lp` (with rarest-byte-first 128B scan and 256B skip loop). Returns `starts` when
/// absent or when `needle` is empty / `starts` exceeds valid start positions.
pub fn fast_lit_find_from(src: &[u8], from: u64, starts: u64, needle: &[u8], lp: FastLitPair) -> u64 {
let m: u64 = needle.len() as u64;
if from >= starts || m == 0 || starts > src.len() as u64 || m.wrapping_sub(1) > (src.len() as u64).wrapping_sub(starts) {
return starts;
}
if m == 1 {
return rt::bytes::find_byte(src, from, starts, lp.c1);
}
if lp.k1 >= m || lp.k2 >= m || lp.k1 == lp.k2 {
return starts;
}
let a = &src[lp.k1 as usize..lp.k1.wrapping_add(starts) as usize];
let b = &src[lp.k2 as usize..lp.k2.wrapping_add(starts) as usize];
let c1: u8 = lp.c1;
let c2: u8 = lp.c2;
let v1: U8x32 = U8x32::splat(c1);
let v2: U8x32 = U8x32::splat(c2);
let mut at: u64 = from;
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
let has256: bool = starts >= 256;
let lim256: u64 = if has256 {
starts.wrapping_sub(256)
} else {
0
};
while at <= lim128 {
let wa = &a[at as usize..at.wrapping_add(128) as usize];
let w2_: &[_; 128] = rt::window(wa, 0);
let e0: M8x32 = U8x32::load(w2_, 0).eq(v1);
let e1: M8x32 = U8x32::load(w2_, 32).eq(v1);
let e2: M8x32 = U8x32::load(w2_, 64).eq(v1);
let e3: M8x32 = U8x32::load(w2_, 96).eq(v1);
if !((e0 | e1) | (e2 | e3)).any() {
at = at.wrapping_add(128);
if has256 {
while at <= lim256 {
let w2 = &a[at as usize..at.wrapping_add(256) as usize];
let w3_: &[_; 256] = rt::window(w2, 0);
let lo128: M8x32 = (U8x32::load(w3_, 0).eq(v1) | U8x32::load(w3_, 32).eq(v1)) | (U8x32::load(w3_, 64).eq(v1) | U8x32::load(w3_, 96).eq(v1));
let hi128: M8x32 = (U8x32::load(w3_, 128).eq(v1) | U8x32::load(w3_, 160).eq(v1)) | (U8x32::load(w3_, 192).eq(v1) | U8x32::load(w3_, 224).eq(v1));
if (lo128 | hi128).any() {
if !lo128.any() {
at = at.wrapping_add(128);
}
break;
}
at = at.wrapping_add(256);
}
}
continue;
}
let wb = &b[at as usize..at.wrapping_add(128) as usize];
let w4_: &[_; 128] = rt::window(wb, 0);
let h0: M8x32 = e0 & U8x32::load(w4_, 0).eq(v2);
let h1: M8x32 = e1 & U8x32::load(w4_, 32).eq(v2);
let h2: M8x32 = e2 & U8x32::load(w4_, 64).eq(v2);
let h3: M8x32 = e3 & U8x32::load(w4_, 96).eq(v2);
if ((h0 | h1) | (h2 | h3)).any() {
let mut lo: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
while lo != 0 {
let c: u64 = at.wrapping_add(lo.trailing_zeros() as u64);
lo = rt::u64_::clear_lowest(lo);
if fast_lit_verify(src, c, needle, lp) {
return c;
}
}
let mut hi: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
while hi != 0 {
let c: u64 = at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
hi = rt::u64_::clear_lowest(hi);
if fast_lit_verify(src, c, needle, lp) {
return c;
}
}
}
at = at.wrapping_add(128);
}
}
if starts >= 32 {
let lim32: u64 = starts.wrapping_sub(32);
while at <= lim32 {
let mut mask: u64 = (U8x32::load(a, at as usize).eq(v1) & U8x32::load(b, at as usize).eq(v2)).bitmask() as u64;
while mask != 0 {
let c: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if fast_lit_verify(src, c, needle, lp) {
return c;
}
}
at = at.wrapping_add(32);
}
}
while at < starts {
if a[at as usize] == c1 && b[at as usize] == c2 && fast_lit_verify(src, at, needle, lp) {
return at;
}
at = at.wrapping_add(1);
}
starts
}

/// Adaptive output spare-buffer cap for an `n`-byte input: `8 * n + 65536` bytes, clamped at
/// `FAST_SPARE_LIMIT` (4 MiB), without overflowing for any `n`.
#[inline]
pub fn fast_lit_spare_cap_lim(n: u64) -> u64 {
if n < FAST_SPARE_LIMIT / 8 {
let scaled: u64 = n.wrapping_mul(8).wrapping_add(65536);
if scaled < FAST_SPARE_LIMIT {
scaled
} else {
FAST_SPARE_LIMIT
}
} else {
FAST_SPARE_LIMIT
}
}

/// Safe upper bound on output bytes for replacing non-overlapping `m`-byte matches starting in
/// `hit..starts` with `repl_len`-byte text in an `n`-byte buffer, capped at `FAST_SPARE_LIMIT`.
#[inline]
pub fn fast_lit_spare_max(n: u64, starts: u64, hit: u64, m: u64, repl_len: u64) -> Option<u64> {
if n == 0 {
return Some(0);
}
if repl_len <= m {
return if n <= FAST_SPARE_LIMIT {
Some(n)
} else {
None
};
}
let cap_lim: u64 = fast_lit_spare_cap_lim(n);
if n >= cap_lim || m == 0 || hit >= starts || starts > n {
return None;
}
let max_hits: u64 = (starts.wrapping_sub(1).wrapping_sub(hit) / m).wrapping_add(1);
let extra: u64 = repl_len.wrapping_sub(m);
if extra > cap_lim.wrapping_sub(n) / max_hits {
None
} else {
Some(n.wrapping_add(max_hits.wrapping_mul(extra)))
}
}

/// Equal-length non-overlapping literal replacement in place for matches starting before `starts`
/// (`m >= 2`, `repl.len == m`, first match already located at `hit`). Returns `(count, last_end)`,
/// or `(0, 0)` without mutating `dst` when preconditions fail.
pub fn fast_lit_replace_inplace(dst: &mut [u8], starts: u64, hit: u64, needle: &[u8], repl: &[u8], lp: FastLitPair) -> (u64, u64) {
let m: u64 = needle.len() as u64;
let n: u64 = dst.len() as u64;
if m < 2 || repl.len() as u64 != m || starts == 0 || starts > n || n.wrapping_sub(starts) < m.wrapping_sub(1) || hit >= starts || lp.k1 >= m || lp.k2 >= m || lp.k1 == lp.k2 || (m == 3 && lp.k3 >= 3) {
return (0, 0);
}
let lr: FastLitRepl = fast_lit_repl_from(repl, m);
fast_lit_store_repl(dst, hit, repl, m, lr);
let mut cnt: u64 = 1;
let mut pos: u64 = hit.wrapping_add(m);
if pos >= starts {
return (cnt, pos);
}
let k1: u64 = lp.k1;
let k2: u64 = lp.k2;
let c1: u8 = lp.c1;
let c2: u8 = lp.c2;
let v1: U8x32 = U8x32::splat(c1);
let v2: U8x32 = U8x32::splat(c2);
let mut at: u64 = pos;
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let (any_hit, lo_i, hi_i) = fast_pair_mask128(&dst[k1 as usize..k1.wrapping_add(starts) as usize], &dst[k2 as usize..k2.wrapping_add(starts) as usize], at, v1, v2);
if any_hit {
let mut lo: u64 = lo_i;
while lo != 0 {
let c: u64 = at.wrapping_add(lo.trailing_zeros() as u64);
lo = rt::u64_::clear_lowest(lo);
if c >= pos && fast_lit_verify(dst, c, needle, lp) {
fast_lit_store_repl(dst, c, repl, m, lr);
pos = c.wrapping_add(m);
cnt = cnt.wrapping_add(1);
}
}
let mut hi: u64 = hi_i;
while hi != 0 {
let c: u64 = at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
hi = rt::u64_::clear_lowest(hi);
if c >= pos && fast_lit_verify(dst, c, needle, lp) {
fast_lit_store_repl(dst, c, repl, m, lr);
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
let mut mask: u64 = (U8x32::load(dst, at.wrapping_add(k1) as usize).eq(v1) & U8x32::load(dst, at.wrapping_add(k2) as usize).eq(v2)).bitmask() as u64;
while mask != 0 {
let cand: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if cand >= pos && cand < starts && fast_lit_verify(dst, cand, needle, lp) {
fast_lit_store_repl(dst, cand, repl, m, lr);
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
if at >= pos && dst[at.wrapping_add(k1) as usize] == c1 && dst[at.wrapping_add(k2) as usize] == c2 && fast_lit_verify(dst, at, needle, lp) {
fast_lit_store_repl(dst, at, repl, m, lr);
pos = at.wrapping_add(m);
cnt = cnt.wrapping_add(1);
at = pos;
} else {
at = at.wrapping_add(1);
}
}
(cnt, pos)
}

#[inline(always)]
pub(crate) fn fast_icase_mask(b: u8) -> u8 {
if (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z') {
32
} else {
0
}
}

#[inline(always)]
pub(crate) fn fast_icase_word8(needle: &[u8], off: u64, len: u64) -> (u64, u64) {
let mut w: u64 = 0;
let mut fm: u64 = 0;
let mut i: u64 = 0;
while i < len {
let b: u8 = needle[off.wrapping_add(i) as usize];
let mk: u8 = fast_icase_mask(b);
let sh: u64 = i.wrapping_mul(8);
w = w | ((b | mk) as u64).wrapping_shl(sh as u32);
fm = fm | (mk as u64).wrapping_shl(sh as u32);
i = i.wrapping_add(1);
}
(w, fm)
}

/// Builds a `FastIcasePair` from preselected filter offsets `(k1, k2)`, folded bytes `(c1, c2)`,
/// and ASCII fold masks `(m1, m2)`. Accepts both lowercase and mixed-case `needle` bytes.
#[inline(always)]
pub fn fast_icase_pair_from(needle: &[u8], k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8) -> FastIcasePair {
let m: u64 = needle.len() as u64;
if m == 0 {
return FastIcasePair { k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, m: 0, k3: 0, tail: 0, c1: 0, m1: 0, c2: 0, m2: 0, c3: 0, m3: 0 };
}
if m == 1 {
return FastIcasePair { m: 1, c1, m1, k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, k3: 0, tail: 0, c2: 0, m2: 0, c3: 0, m3: 0 };
}
let valid3: bool = m == 3 && k1 < 3 && k2 < 3 && k1 != k2;
let k3: u8 = if valid3 {
3u64.wrapping_sub(k1).wrapping_sub(k2) as u8
} else if m == 3 {
3
} else {
0
};
let m3: u8 = if valid3 {
fast_icase_mask(needle[k3 as u64 as usize])
} else {
0
};
let c3: u8 = if valid3 {
needle[k3 as u64 as usize] | m3
} else {
0
};
let tail: u64 = if m >= 4 && m <= 8 {
m.wrapping_sub(4)
} else if m >= 9 && m <= 16 {
m.wrapping_sub(8)
} else {
0
};
let wl: u64 = if m <= 8 {
4
} else {
8
};
let (q0, fm0) = if m >= 4 && m <= 16 {
fast_icase_word8(needle, 0, wl)
} else {
(0, 0)
};
let (q1, fm1) = if m >= 4 && m <= 16 {
fast_icase_word8(needle, tail, wl)
} else {
(0, 0)
};
FastIcasePair { k1, k2, q0, q1, fm0, fm1, m, k3, tail: tail as u8, c1, m1, c2, m2, c3, m3 }
}

/// Builds a `FastIcasePair` by choosing rare filter offsets over `needle` (lowercased up to 64B).
#[inline]
pub fn fast_icase_pair_new(needle: &[u8]) -> FastIcasePair {
let m: u64 = needle.len() as u64;
if m == 0 {
return FastIcasePair { k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, m: 0, k3: 0, tail: 0, c1: 0, m1: 0, c2: 0, m2: 0, c3: 0, m3: 0 };
}
if m == 1 {
let b: u8 = needle[0];
let mk: u8 = fast_icase_mask(b);
return FastIcasePair { m: 1, c1: b | mk, m1: mk, k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, k3: 0, tail: 0, c2: 0, m2: 0, c3: 0, m3: 0 };
}
let mut lo_buf: [u8; 64] = [0u8; 64];
let (k1, k2) = if m <= 64 {
let mut i: u64 = 0;
while i < m {
lo_buf[i as usize] = needle[i as usize].to_ascii_lowercase();
i = i.wrapping_add(1);
}
rt::bytes::find_pair_offsets(&lo_buf[..m as usize])
} else {
rt::bytes::find_pair_offsets(needle)
};
let m1: u8 = fast_icase_mask(needle[k1 as usize]);
let m2: u8 = fast_icase_mask(needle[k2 as usize]);
fast_icase_pair_from(needle, k1, k2, needle[k1 as usize] | m1, m1, needle[k2 as usize] | m2, m2)
}

#[cold]
pub(crate) fn fast_icase_eq_slow(src: &[u8], cand: u64, needle: &[u8], m: u64) -> bool {
if cand > src.len() as u64 || m > (src.len() as u64).wrapping_sub(cand) || (needle.len() as u64) < m {
return false;
}
let sub = &src[cand as usize..cand.wrapping_add(m) as usize];
let mut i: u64 = 0;
if m >= 64 {
let lim64: u64 = m.wrapping_sub(64);
while i <= lim64 {
let w5_: &[_; 64] = rt::window(sub, i);
let a0: U8x32 = U8x32::load(w5_, 0).to_ascii_lower();
let w6_: &[_; 64] = rt::window(needle, i);
let b0: U8x32 = U8x32::load(w6_, 0).to_ascii_lower();
let a1: U8x32 = U8x32::load(w5_, 32).to_ascii_lower();
let b1: U8x32 = U8x32::load(w6_, 32).to_ascii_lower();
if ((!a0.eq(b0)) | (!a1.eq(b1))).any() {
return false;
}
i = i.wrapping_add(64);
}
}
if m.wrapping_sub(i) >= 32 {
let a: U8x32 = U8x32::load(sub, i as usize).to_ascii_lower();
let b: U8x32 = U8x32::load(needle, i as usize).to_ascii_lower();
if (!a.eq(b)).any() {
return false;
}
i = i.wrapping_add(32);
}
if m.wrapping_sub(i) >= 16 {
let a: U8x16 = U8x16::load(sub, i as usize).to_ascii_lower();
let b: U8x16 = U8x16::load(needle, i as usize).to_ascii_lower();
if (!a.eq(b)).any() {
return false;
}
i = i.wrapping_add(16);
}
while i < m {
if sub[i as usize].to_ascii_lowercase() != needle[i as usize].to_ascii_lowercase() {
return false;
}
i = i.wrapping_add(1);
}
true
}

/// Verifies a full ASCII case-insensitive `needle` match at `cand` after the filtered pair bytes
/// `(ip.c1, ip.c2)` already matched at `(ip.k1, ip.k2)`.
#[inline(always)]
pub fn fast_icase_verify(src: &[u8], cand: u64, needle: &[u8], ip: FastIcasePair) -> bool {
let m: u64 = needle.len() as u64;
if m == 2 {
true
} else if m == 3 {
let k3: u64 = ip.k3 as u64;
k3 < 3 && cand <= src.len() as u64 && (src.len() as u64).wrapping_sub(cand) > k3 && (src[cand.wrapping_add(k3) as usize] | ip.m3) == ip.c3
} else if m >= 4 && m <= 8 {
cand <= src.len() as u64 && (src.len() as u64).wrapping_sub(cand) >= m && (((load_u32_le(src, cand) as u64 | ip.fm0) ^ ip.q0) | ((load_u32_le(src, cand.wrapping_add(ip.tail as u64)) as u64 | ip.fm1) ^ ip.q1)) == 0
} else if m >= 9 && m <= 16 {
cand <= src.len() as u64 && (src.len() as u64).wrapping_sub(cand) >= m && (((load_u64_le(src, cand) | ip.fm0) ^ ip.q0) | ((load_u64_le(src, cand.wrapping_add(ip.tail as u64)) | ip.fm1) ^ ip.q1)) == 0
} else {
fast_icase_eq_slow(src, cand, needle, m)
}
}

/// Finds the first ASCII case-insensitive occurrence of `needle` starting in `from..starts` inside
/// `src` using precomputed `ip`. Returns `starts` when absent or when inputs are out of range.
pub fn fast_icase_find_from(src: &[u8], from: u64, starts: u64, needle: &[u8], ip: FastIcasePair) -> u64 {
let m: u64 = needle.len() as u64;
if from >= starts || m == 0 || starts > src.len() as u64 || m.wrapping_sub(1) > (src.len() as u64).wrapping_sub(starts) {
return starts;
}
if m == 1 {
return if ip.m1 == 0 {
rt::bytes::find_byte(src, from, starts, ip.c1)
} else {
rt::bytes::find_byte2(src, from, starts, ip.c1, ip.c1 ^ ip.m1)
};
}
if ip.k1 >= m || ip.k2 >= m || ip.k1 == ip.k2 {
return starts;
}
let a = &src[ip.k1 as usize..ip.k1.wrapping_add(starts) as usize];
let b = &src[ip.k2 as usize..ip.k2.wrapping_add(starts) as usize];
let c1: u8 = ip.c1;
let c2: u8 = ip.c2;
let m1: u8 = ip.m1;
let m2: u8 = ip.m2;
let v1: U8x32 = U8x32::splat(c1);
let v2: U8x32 = U8x32::splat(c2);
let vm1: U8x32 = U8x32::splat(m1);
let vm2: U8x32 = U8x32::splat(m2);
let mut at: u64 = from;
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let (any_hit, lo_i, hi_i) = fast_pair_mask128_m(a, b, at, v1, vm1, v2, vm2);
if any_hit {
let mut lo: u64 = lo_i;
while lo != 0 {
let c: u64 = at.wrapping_add(lo.trailing_zeros() as u64);
lo = rt::u64_::clear_lowest(lo);
if fast_icase_verify(src, c, needle, ip) {
return c;
}
}
let mut hi: u64 = hi_i;
while hi != 0 {
let c: u64 = at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
hi = rt::u64_::clear_lowest(hi);
if fast_icase_verify(src, c, needle, ip) {
return c;
}
}
}
at = at.wrapping_add(128);
}
}
if starts >= 32 {
let lim32: u64 = starts.wrapping_sub(32);
while at <= lim32 {
let mut pm: u64 = ((U8x32::load(a, at as usize) | vm1).eq(v1) & (U8x32::load(b, at as usize) | vm2).eq(v2)).bitmask() as u64;
while pm != 0 {
let c: u64 = at.wrapping_add(pm.trailing_zeros() as u64);
pm = rt::u64_::clear_lowest(pm);
if fast_icase_verify(src, c, needle, ip) {
return c;
}
}
at = at.wrapping_add(32);
}
}
while at < starts {
if (a[at as usize] | m1) == c1 && (b[at as usize] | m2) == c2 && fast_icase_verify(src, at, needle, ip) {
return at;
}
at = at.wrapping_add(1);
}
starts
}
