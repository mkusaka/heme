//! `apps/bsort/radix/msd.blood`.
use crate::*;

/// Counts, exclusive-prefix-sums, and stably scatters `src` into `dst` using a zeroed `ends`
/// buffer of length `mask + 2` (`mask = 2^k - 1`, `nb <= mask + 1`). Returns `false` without
/// scattering when the prefix sum over `1..=nb` does not equal `src.len()`.
#[inline(always)]
pub(crate) fn rdx_distribute_masked_u32(src: &[LineRec], dst: &mut [LineRec], ends: &mut [u32], base: u64, shift: u64, nb: u64) -> bool {
let n: u64 = src.len() as u64;
let mask: u64 = (ends.len() as u64).wrapping_sub(2);
for i in 0u64..n {
let d: u64 = src[i as usize].key.wrapping_sub(base).wrapping_shr(shift as u32) & mask;
ends[d.wrapping_add(1) as usize] = ends[d.wrapping_add(1) as usize].wrapping_add(1);
}
let mut at: u32 = 0;
for d in 1u64..nb.wrapping_add(1) {
let c: u32 = ends[d as usize];
ends[d as usize] = at;
at = at.wrapping_add(c);
}
if at as u64 != n {
return false;
}
for i in 0u64..n {
let r: LineRec = src[i as usize];
let d: u64 = 1u64.wrapping_add((r.key.wrapping_sub(base).wrapping_shr(shift as u32) & mask));
let pos: u32 = ends[d as usize];
ends[d as usize] = pos.wrapping_add(1);
dst[pos as u64 as usize] = r;
}
true
}

/// Compact 32-bit-counter MSD digit scatter for buckets with `src.len() < u32::MAX`
/// (halves the histogram stack frame from 2056 B to 1028 B).
#[inline(always)]
pub(crate) fn rdx_distribute_u32(src: &[LineRec], dst: &mut [LineRec], ends: &mut [u32], base: u64, shift: u64) {
assert!(ends.len() >= 257 && dst.len() >= src.len());
for i in 0u64..257 {
ends[i as usize] = 0;
}
if src.len() as u64 >= u32::MAX as u64 {
return;
}
let _ = rdx_distribute_masked_u32(src, dst, &mut ends[..257], base, shift, 256);
}

#[inline]
pub(crate) fn rdx_insertion(rows: &mut [LineRec]) {
let n: u64 = rows.len() as u64;
if n < 2 {
return;
}
let (s0, s1) = rdx_cswap(rows[0], rows[1]);
rows[0] = s0;
rows[1] = s1;
let mut i: u64 = 2;
while n.wrapping_sub(i) >= 2 {
let (lo, hi) = rdx_cswap(rows[i as usize], rows[i.wrapping_add(1) as usize]);
let mut j: u64 = i;
while j > 0 && rows[j.wrapping_sub(1) as usize].key > hi.key {
rows[j.wrapping_add(1) as usize] = rows[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
rows[j.wrapping_add(1) as usize] = hi;
while j > 0 && rows[j.wrapping_sub(1) as usize].key > lo.key {
rows[j as usize] = rows[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
rows[j as usize] = lo;
i = i.wrapping_add(2);
}
if i < n {
let r = rows[i as usize];
let mut j = i;
while j > 0 && rows[j.wrapping_sub(1) as usize].key > r.key {
rows[j as usize] = rows[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
rows[j as usize] = r;
}
}

/// Stable pair insertion sort reading from `src` and writing directly into `dst`, eliminating the
/// follow-up `copy_from` pass when a radix leaf finishes on the wrong side of the ping-pong.
#[inline]
pub(crate) fn rdx_insertion_copy(src: &[LineRec], dst: &mut [LineRec]) {
let n: u64 = src.len() as u64;
if n == 0 || (dst.len() as u64) < n {
return;
}
if n == 1 {
dst[0] = src[0];
return;
}
let (s0, s1) = rdx_cswap(src[0], src[1]);
dst[0] = s0;
dst[1] = s1;
let mut i: u64 = 2;
while n.wrapping_sub(i) >= 2 {
let (lo, hi) = rdx_cswap(src[i as usize], src[i.wrapping_add(1) as usize]);
let mut j: u64 = i;
while j > 0 && dst[j.wrapping_sub(1) as usize].key > hi.key {
dst[j.wrapping_add(1) as usize] = dst[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
dst[j.wrapping_add(1) as usize] = hi;
while j > 0 && dst[j.wrapping_sub(1) as usize].key > lo.key {
dst[j as usize] = dst[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
dst[j as usize] = lo;
i = i.wrapping_add(2);
}
if i < n {
let r: LineRec = src[i as usize];
let mut j: u64 = i;
while j > 0 && dst[j.wrapping_sub(1) as usize].key > r.key {
dst[j as usize] = dst[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
dst[j as usize] = r;
}
}

/// Branchless stable compare-swap on two 16-byte `LineRec` values (preserves order on equal keys).
#[inline(always)]
pub(crate) fn rdx_cswap(a: LineRec, b: LineRec) -> (LineRec, LineRec) {
let gt: bool = a.key > b.key;
let k0: u64 = if gt {
b.key
} else {
a.key
};
let o0: u32 = if gt {
b.off
} else {
a.off
};
let l0: u32 = if gt {
b.len
} else {
a.len
};
let k1: u64 = if gt {
a.key
} else {
b.key
};
let o1: u32 = if gt {
a.off
} else {
b.off
};
let l1: u32 = if gt {
a.len
} else {
b.len
};
(LineRec { key: k0, off: o0, len: l0 }, LineRec { key: k1, off: o1, len: l1 })
}

/// Stable 3-element adjacent compare-swap network writing to `dst[p..p + 3]` (or in place).
#[inline(always)]
pub(crate) fn rdx_sort3_into(r0_in: LineRec, r1_in: LineRec, r2_in: LineRec, dst: &mut [LineRec], p: u64) {
if p > dst.len() as u64 || (dst.len() as u64).wrapping_sub(p) < 3 {
return;
}
let (a0, a1) = rdx_cswap(r0_in, r1_in);
let (b1, r2) = rdx_cswap(a1, r2_in);
let (r0, r1) = rdx_cswap(a0, b1);
dst[p as usize] = r0;
dst[p.wrapping_add(1) as usize] = r1;
dst[p.wrapping_add(2) as usize] = r2;
}

/// Stable 4-element odd-even transposition network writing sorted records to `dst[p..p + 4]`.
#[inline(always)]
pub(crate) fn rdx_sort4_into(r0_in: LineRec, r1_in: LineRec, r2_in: LineRec, r3_in: LineRec, dst: &mut [LineRec], p: u64) {
if p > dst.len() as u64 || (dst.len() as u64).wrapping_sub(p) < 4 {
return;
}
let (a0, a1) = rdx_cswap(r0_in, r1_in);
let (a2, a3) = rdx_cswap(r2_in, r3_in);
let (b1, b2) = rdx_cswap(a1, a2);
let (r0, c1) = rdx_cswap(a0, b1);
let (c2, r3) = rdx_cswap(b2, a3);
let (r1, r2) = rdx_cswap(c1, c2);
dst[p as usize] = r0;
dst[p.wrapping_add(1) as usize] = r1;
dst[p.wrapping_add(2) as usize] = r2;
dst[p.wrapping_add(3) as usize] = r3;
}

/// Alternate source and destination. Only a leaf on the wrong side of the
/// ping-pong needs copying. Recomputing the range also skips common interior
/// digits and finishes a uniform bucket without descending.
/// 4-bit (16-bucket) stable MSD radix pass with a single-cache-line 68-byte histogram,
/// used for medium-small buckets (`RDX_KEY_LEAF < n <= RDX_KEY_RADIX16`) to avoid both
/// `O(n^2)` insertion-sort branch mispredictions and 1 KiB 256-bucket histogram overhead.
pub(crate) fn rdx_level_16(a: &mut [LineRec], b: &mut [LineRec], start: u64, end: u64, to_b: bool) {
if start >= end || end > a.len() as u64 || end > b.len() as u64 {
return;
}
let n: u64 = end.wrapping_sub(start);
if n <= 1 {
if to_b {
b[start as usize] = a[start as usize];
}
return;
}
if n <= RDX_KEY_LEAF {
if to_b {
rdx_insertion_copy(&a[start as usize..end as usize], &mut b[start as usize..end as usize]);
} else {
rdx_insertion(&mut a[start as usize..end as usize]);
}
return;
}
let mut min: u64 = a[start as usize].key;
let mut max: u64 = min;
for i in start.wrapping_add(1)..end {
let k: u64 = a[i as usize].key;
if k < min {
min = k;
}
if k > max {
max = k;
}
}
if min == max {
if to_b {
let _ = rt::slice::copy_from(&mut b[start as usize..end as usize], &a[start as usize..end as usize]);
}
return;
}
if n >= u32::MAX as u64 {
rdx_level_minmax_u64(a, b, start, end, to_b, min, max);
return;
}
let lz: u64 = max.wrapping_sub(min).leading_zeros() as u64;
let shift: u64 = if lz < 60 {
60u64.wrapping_sub(lz)
} else {
0
};
let copy_back: bool = !to_b;
let mut ends: [u32; 17] = [0u32; 17];
let _ = rdx_distribute_masked_u32(&a[start as usize..end as usize], &mut b[start as usize..end as usize], &mut ends, min, shift, 16);
if shift == 0 {
if copy_back {
let _ = rt::slice::copy_from(&mut a[start as usize..end as usize], &b[start as usize..end as usize]);
}
return;
}
for d in 0u64..16 {
let lo: u64 = ends[d as usize] as u64;
let hi: u64 = ends[d.wrapping_add(1) as usize] as u64;
if lo < hi {
let cnt: u64 = hi.wrapping_sub(lo);
let p: u64 = start.wrapping_add(lo);
if cnt == 1 {
if copy_back {
a[p as usize] = b[p as usize];
}
} else if cnt == 2 {
let (r0, r1) = rdx_cswap(b[p as usize], b[p.wrapping_add(1) as usize]);
if copy_back {
a[p as usize] = r0;
a[p.wrapping_add(1) as usize] = r1;
} else {
b[p as usize] = r0;
b[p.wrapping_add(1) as usize] = r1;
}
} else if cnt == 3 {
if copy_back {
rdx_sort3_into(b[p as usize], b[p.wrapping_add(1) as usize], b[p.wrapping_add(2) as usize], a, p);
} else {
{ let r0_in = b[p as usize]; let r1_in = b[p.wrapping_add(1) as usize]; let r2_in = b[p.wrapping_add(2) as usize]; rdx_sort3_into(r0_in, r1_in, r2_in, b, p) };
}
} else if cnt == 4 {
if copy_back {
rdx_sort4_into(b[p as usize], b[p.wrapping_add(1) as usize], b[p.wrapping_add(2) as usize], b[p.wrapping_add(3) as usize], a, p);
} else {
{ let r0_in = b[p as usize]; let r1_in = b[p.wrapping_add(1) as usize]; let r2_in = b[p.wrapping_add(2) as usize]; let r3_in = b[p.wrapping_add(3) as usize]; rdx_sort4_into(r0_in, r1_in, r2_in, r3_in, b, p) };
}
} else if cnt <= RDX_KEY_LEAF {
if copy_back {
rdx_insertion_copy(&b[p as usize..p.wrapping_add(cnt) as usize], &mut a[p as usize..p.wrapping_add(cnt) as usize]);
} else {
rdx_insertion(&mut b[p as usize..p.wrapping_add(cnt) as usize]);
}
} else {
rdx_level_16(b, a, p, p.wrapping_add(cnt), copy_back);
}
}
}
}

pub(crate) fn rdx_msd(a: &mut [LineRec], b: &mut [LineRec], to_b: bool) {
let n = a.len() as u64;
if n > b.len() as u64 {
return;
}
if n <= RDX_KEY_LEAF {
if to_b {
rdx_insertion_copy(&a[..n as usize], &mut b[..n as usize]);
} else if n > 1 {
rdx_insertion(&mut a[..n as usize]);
}
return;
}
if n <= RDX_KEY_RADIX16 {
rdx_level_16(a, b, 0, n, to_b);
return;
}
rdx_level(a, b, 0, n, to_b);
}

/// Same as `rdx_msd` when the caller already computed `min` and `max` keys.
pub(crate) fn rdx_msd_minmax(a: &mut [LineRec], b: &mut [LineRec], min: u64, max: u64) {
let n = a.len() as u64;
if n <= 1 || min == max || n > b.len() as u64 {
return;
}
if min > max {
rdx_level(a, b, 0, n, false);
return;
}
if n <= RDX_KEY_LEAF {
rdx_insertion(&mut a[..n as usize]);
return;
}
if n <= RDX_KEY_RADIX16 {
rdx_level_16(a, b, 0, n, false);
return;
}
rdx_level_minmax(a, b, 0, n, false, min, max);
}

/// Dispatches a single radix child bucket `[p, q)` residing in `b`, writing sorted results
/// to `a` when `copy_back` is true or finishing in place in `b` otherwise.
#[inline(always)]
pub(crate) fn rdx_finish_child(a: &mut [LineRec], b: &mut [LineRec], p: u64, cnt: u64, copy_back: bool) {
assert!(p <= a.len() as u64 && cnt <= (a.len() as u64).wrapping_sub(p) && p <= b.len() as u64 && cnt <= (b.len() as u64).wrapping_sub(p));
if cnt == 0 {
return;
}
if cnt == 1 {
if copy_back {
a[p as usize] = b[p as usize];
}
} else if cnt == 2 {
let (r0, r1) = rdx_cswap(b[p as usize], b[p.wrapping_add(1) as usize]);
if copy_back {
a[p as usize] = r0;
a[p.wrapping_add(1) as usize] = r1;
} else {
b[p as usize] = r0;
b[p.wrapping_add(1) as usize] = r1;
}
} else if cnt == 3 {
let r0: LineRec = b[p as usize];
let r1: LineRec = b[p.wrapping_add(1) as usize];
let r2: LineRec = b[p.wrapping_add(2) as usize];
if copy_back {
rdx_sort3_into(r0, r1, r2, a, p);
} else {
rdx_sort3_into(r0, r1, r2, b, p);
}
} else if cnt == 4 {
let r0: LineRec = b[p as usize];
let r1: LineRec = b[p.wrapping_add(1) as usize];
let r2: LineRec = b[p.wrapping_add(2) as usize];
let r3: LineRec = b[p.wrapping_add(3) as usize];
if copy_back {
rdx_sort4_into(r0, r1, r2, r3, a, p);
} else {
rdx_sort4_into(r0, r1, r2, r3, b, p);
}
} else if cnt <= RDX_KEY_LEAF {
let q: u64 = p.wrapping_add(cnt);
if copy_back {
rdx_insertion_copy(&b[p as usize..q as usize], &mut a[p as usize..q as usize]);
} else {
rdx_insertion(&mut b[p as usize..q as usize]);
}
} else if cnt <= RDX_KEY_RADIX16 {
rdx_level_16(b, a, p, p.wrapping_add(cnt), copy_back);
} else {
rdx_level(b, a, p, p.wrapping_add(cnt), copy_back);
}
}

/// Cold 64-bit-histogram fallback for `rdx_level_minmax` when `end - start >= u32::MAX`,
/// keeping the common recursive stack frame at 1028 B instead of 3084 B.
#[cold]
pub(crate) fn rdx_level_minmax_u64(a: &mut [LineRec], b: &mut [LineRec], start: u64, end: u64, to_b: bool, min: u64, max: u64) {
if start >= end || end > a.len() as u64 || end > b.len() as u64 {
return;
}
if min >= max {
if min > max {
rdx_level(a, b, start, end, to_b);
} else if to_b {
let _ = rt::slice::copy_from(&mut b[start as usize..end as usize], &a[start as usize..end as usize]);
}
return;
}
let shift: u64 = rdx_shift(min, max);
let copy_back: bool = !to_b;
let mut ends: [u64; 257] = [0u64; 257];
rdx_distribute(&a[start as usize..end as usize], &mut b[start as usize..end as usize], &mut ends, min, shift);
if shift == 0 {
if copy_back {
let _ = rt::slice::copy_from(&mut a[start as usize..end as usize], &b[start as usize..end as usize]);
}
return;
}
for d in 0u64..256 {
let lo: u64 = ends[d as usize];
let hi: u64 = ends[d.wrapping_add(1) as usize];
if lo < hi {
rdx_finish_child(a, b, start.wrapping_add(lo), hi.wrapping_sub(lo), copy_back);
}
}
}

pub(crate) fn rdx_level_minmax(a: &mut [LineRec], b: &mut [LineRec], start: u64, end: u64, to_b: bool, min: u64, max: u64) {
assert!(start <= end && end <= a.len() as u64 && end <= b.len() as u64);
if start >= end {
return;
}
if min >= max {
if min > max {
rdx_level(a, b, start, end, to_b);
} else if to_b {
let _ = rt::slice::copy_from(&mut b[start as usize..end as usize], &a[start as usize..end as usize]);
}
return;
}
let n: u64 = end.wrapping_sub(start);
if n >= u32::MAX as u64 {
rdx_level_minmax_u64(a, b, start, end, to_b, min, max);
return;
}
if n <= RDX_KEY_RADIX64 {
rdx_level_64(a, b, start, end, to_b, min, max);
return;
}
let span: u64 = max.wrapping_sub(min);
if n >= RDX_KEY_WIDE && span >= 2048 {
rdx_level_wide(a, b, start, end, to_b, min, max);
return;
}
if n >= RDX_KEY_RADIX2048 && span >= 256 && (n < RDX_KEY_WIDE || span < 2048) {
rdx_level_2048(a, b, start, end, to_b, min, max);
return;
}
let shift: u64 = rdx_shift(min, max);
let nb_raw: u64 = (span.wrapping_shr(shift as u32) & 255).wrapping_add(1);
let copy_back: bool = !to_b;
let mut ends: [u32; 257] = [0u32; 257];
rdx_distribute_u32(&a[start as usize..end as usize], &mut b[start as usize..end as usize], &mut ends, min, shift);
if shift == 0 {
if copy_back {
let _ = rt::slice::copy_from(&mut a[start as usize..end as usize], &b[start as usize..end as usize]);
}
return;
}
let nb: u64 = if ends[nb_raw as usize] as u64 == n {
nb_raw
} else {
256
};
rdx_finish_u32_buckets(a, b, start, &ends, nb, copy_back);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RdxRange {
pub(crate) start: u64,
pub(crate) end: u64,
pub(crate) min: u64,
pub(crate) max: u64,
}

pub(crate) fn rdx_finish_u32_buckets(a: &mut [LineRec], b: &mut [LineRec], start: u64, ends: &[u32], nb: u64, copy_back: bool) {
for d in 0u64..nb {
let lo: u64 = ends[d as usize] as u64;
let hi: u64 = ends[d.wrapping_add(1) as usize] as u64;
if lo < hi {
rdx_finish_child(a, b, start.wrapping_add(lo), hi.wrapping_sub(lo), copy_back);
}
}
}

#[inline(always)]
pub(crate) fn rdx_level_ready(a: &mut [LineRec], b: &mut [LineRec], r: RdxRange, to_b: bool) -> bool {
assert!(r.start <= r.end && r.end <= a.len() as u64 && r.end <= b.len() as u64);
let n: u64 = r.end.wrapping_sub(r.start);
if n > 1 && r.min < r.max && n < u32::MAX as u64 {
return true;
}
if r.min > r.max {
rdx_level(a, b, r.start, r.end, to_b);
} else if n >= u32::MAX as u64 {
rdx_level_minmax_u64(a, b, r.start, r.end, to_b, r.min, r.max);
} else if to_b && n > 0 {
let _ = rt::slice::copy_from(&mut b[r.start as usize..r.end as usize], &a[r.start as usize..r.end as usize]);
}
false
}

#[inline(always)]
pub(crate) fn rdx_level_masked_pass(a: &mut [LineRec], b: &mut [LineRec], ends: &mut [u32], r: RdxRange, to_b: bool, bits: u64) {
assert!(r.start <= r.end && r.end <= a.len() as u64 && r.end <= b.len() as u64);
let span: u64 = r.max.wrapping_sub(r.min);
let top_cut: u64 = 64u64.wrapping_sub(bits);
let lz: u64 = span.leading_zeros() as u64;
let shift: u64 = if lz < top_cut {
top_cut.wrapping_sub(lz)
} else {
0
};
let nb: u64 = (span.wrapping_shr(shift as u32) & 1u64.wrapping_shl(bits as u32).wrapping_sub(1)).wrapping_add(1);
let copy_back: bool = !to_b;
if !rdx_distribute_masked_u32(&a[r.start as usize..r.end as usize], &mut b[r.start as usize..r.end as usize], ends, r.min, shift, nb) {
rdx_level(a, b, r.start, r.end, to_b);
return;
}
if shift == 0 {
if copy_back {
let _ = rt::slice::copy_from(&mut a[r.start as usize..r.end as usize], &b[r.start as usize..r.end as usize]);
}
return;
}
rdx_finish_u32_buckets(a, b, r.start, ends, nb, copy_back);
}

/// Stable 6-bit (64-bucket) MSD radix pass with a 260-byte stack histogram for medium buckets
/// (`RDX_KEY_RADIX16 < n <= RDX_KEY_RADIX64`), using tight `max - min` scaling.
pub(crate) fn rdx_level_64(a: &mut [LineRec], b: &mut [LineRec], start: u64, end: u64, to_b: bool, min: u64, max: u64) {
assert!(start <= end && end <= a.len() as u64 && end <= b.len() as u64);
let r = RdxRange { start, end, min, max };
if !rdx_level_ready(a, b, r, to_b) {
return;
}
let mut ends: [u32; 65] = [0u32; 65];
rdx_level_masked_pass(a, b, &mut ends, r, to_b, 6);
}

/// Stable 11-bit (2048-bucket, 8 KiB stack histogram) MSD radix pass for large L1 buckets
/// (`n >= RDX_KEY_RADIX2048`) with wide key span (`max - min >= 256`), collapsing 2-level
/// 8-bit/4-bit trees straight into tiny 1..24-row leaves.
pub(crate) fn rdx_level_2048(a: &mut [LineRec], b: &mut [LineRec], start: u64, end: u64, to_b: bool, min: u64, max: u64) {
assert!(start <= end && end <= a.len() as u64 && end <= b.len() as u64);
let r = RdxRange { start, end, min, max };
if !rdx_level_ready(a, b, r, to_b) {
return;
}
let mut ends: [u32; 2049] = [0u32; 2049];
rdx_level_masked_pass(a, b, &mut ends, r, to_b, 11);
}

/// Stable wide (up to 16-bit) MSD radix pass for large buckets (`n >= RDX_KEY_WIDE`) whose
/// span exceeds 11 bits, using a single heap histogram so multi-byte ASCII/integer spans
/// collapse directly into small leaves in one pass.
pub(crate) fn rdx_level_wide(a: &mut [LineRec], b: &mut [LineRec], start: u64, end: u64, to_b: bool, min: u64, max: u64) {
assert!(start <= end && end <= a.len() as u64 && end <= b.len() as u64);
let r = RdxRange { start, end, min, max };
if !rdx_level_ready(a, b, r, to_b) {
return;
}
let mut ends_vec: Vec<u32> = vec![0; 1u64.wrapping_shl(RDX_WIDE_BITS as u32).wrapping_add(1) as usize];
rdx_level_masked_pass(a, b, &mut ends_vec, r, to_b, RDX_WIDE_BITS);
}

pub(crate) fn rdx_level(a: &mut [LineRec], b: &mut [LineRec], start: u64, end: u64, to_b: bool) {
assert!(start <= end && end <= a.len() as u64 && end <= b.len() as u64);
let n = end.wrapping_sub(start);
if n <= RDX_KEY_LEAF {
if to_b {
rdx_insertion_copy(&a[start as usize..end as usize], &mut b[start as usize..end as usize]);
} else if n > 1 {
rdx_insertion(&mut a[start as usize..end as usize]);
}
return;
}
if n <= RDX_KEY_RADIX16 {
rdx_level_16(a, b, start, end, to_b);
return;
}
let mut min = a[start as usize].key;
let mut max = min;
for i in start.wrapping_add(1)..end {
let k = a[i as usize].key;
if k < min {
min = k;
}
if k > max {
max = k;
}
}
if min == max {
if to_b {
let _ = rt::slice::copy_from(&mut b[start as usize..end as usize], &a[start as usize..end as usize]);
}
return;
}
rdx_level_minmax(a, b, start, end, to_b, min, max);
}

/// A local partition only needs one other array. Transfer ownership of it;
/// don't copy it back. All local scatters share the global scale.
/// In-place 8-bit MSD radix partition (American Flag sort) over `rows`, writing the 257 bucket
/// boundaries into `ends[0..257]`. Used only when stability is not required (`!opts.stable` and
/// either `!opts.unique` or whole-line plain) to eliminate the full-size `Vec.filled(n)` scratch
/// buffer and cut minor page faults and RSS nearly in half. Returns `false` if `ends` is too small
/// or `rows.len() >= u32::MAX` (leaving `rows` untouched).
pub(crate) fn rdx_inplace_part_u32(rows: &mut [LineRec], ends: &mut [u64], base: u64, shift: u64) -> bool {
let n: u64 = rows.len() as u64;
if ends.len() < 257 || n >= u32::MAX as u64 {
return false;
}
if n == 0 {
for b in 0u64..257 {
ends[b as usize] = 0;
}
return true;
}
let sh: u64 = shift & 63;
let mut cur: [u32; 256] = [0u32; 256];
let mut lim: [u32; 256] = [0u32; 256];
for i in 0u64..n {
let b: u64 = rows[i as usize].key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
cur[b as usize] = cur[b as usize].wrapping_add(1);
}
ends[0] = 0;
let mut at: u32 = 0;
for b in 0u64..256 {
let c: u32 = cur[b as usize];
cur[b as usize] = at;
at = at.wrapping_add(c);
lim[b as usize] = at;
ends[b.wrapping_add(1) as usize] = at as u64;
}
for b in 0u64..255 {
let stop: u32 = lim[b as usize];
let mut cb: u32 = cur[b as usize];
if n >= 262_144 && stop > cb && stop.wrapping_sub(cb) >= 8 && (stop.wrapping_sub(cb) as u64).wrapping_mul(3) <= n.wrapping_sub(cb as u64) {
let mut h0: u64 = 0;
let mut h1: u64 = 0;
let mut r0: LineRec = rdx_blank();
let mut r1: LineRec = rdx_blank();
let mut d0: u64 = b;
let mut d1: u64 = b;
loop {
while d0 == b && cb < stop {
let p: u64 = cb as u64;
cb = cb.wrapping_add(1);
let x: LineRec = rows[p as usize];
let d: u64 = x.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
if d != b {
h0 = p;
r0 = x;
d0 = d;
}
}
while d1 == b && cb < stop {
let p: u64 = cb as u64;
cb = cb.wrapping_add(1);
let x: LineRec = rows[p as usize];
let d: u64 = x.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
if d != b {
h1 = p;
r1 = x;
d1 = d;
}
}
if d0 == b || d1 == b {
break;
}
while d0 != b && d1 != b {
let p0: u32 = cur[d0 as usize];
cur[d0 as usize] = p0.wrapping_add(1);
let p1: u32 = cur[d1 as usize];
cur[d1 as usize] = p1.wrapping_add(1);
let u0: u64 = p0 as u64;
let u1: u64 = p1 as u64;
let n0: LineRec = rows[u0 as usize];
let n1: LineRec = rows[u1 as usize];
rows[u0 as usize] = r0;
rows[u1 as usize] = r1;
r0 = n0;
r1 = n1;
d0 = r0.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
d1 = r1.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
}
if d0 == b {
rows[h0 as usize] = r0;
}
if d1 == b {
rows[h1 as usize] = r1;
}
}
while d0 != b {
let dp: u32 = cur[d0 as usize];
cur[d0 as usize] = dp.wrapping_add(1);
let dpi: u64 = dp as u64;
let nx: LineRec = rows[dpi as usize];
rows[dpi as usize] = r0;
r0 = nx;
d0 = r0.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
if d0 == b {
rows[h0 as usize] = r0;
}
}
while d1 != b {
let dp: u32 = cur[d1 as usize];
cur[d1 as usize] = dp.wrapping_add(1);
let dpi: u64 = dp as u64;
let nx: LineRec = rows[dpi as usize];
rows[dpi as usize] = r1;
r1 = nx;
d1 = r1.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
if d1 == b {
rows[h1 as usize] = r1;
}
}
}
while cb < stop {
let pos: u64 = cb as u64;
let r: LineRec = rows[pos as usize];
let mut dest: u64 = r.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
if dest != b {
let mut item: LineRec = r;
while dest != b {
let dp: u32 = cur[dest as usize];
cur[dest as usize] = dp.wrapping_add(1);
let dpi: u64 = dp as u64;
let next: LineRec = rows[dpi as usize];
rows[dpi as usize] = item;
item = next;
dest = item.key.wrapping_sub(base).wrapping_shr(sh as u32) & 255;
}
rows[pos as usize] = item;
}
cb = cb.wrapping_add(1);
}
cur[b as usize] = cb;
}
true
}

pub(crate) fn rdx_partition(part: &mut Stripe, base: u64, shift: u64, unstable: bool) {
let mut ends: Vec<u64> = vec![0; 257];
if unstable && part.rows.len() >= 4096 && (part.rows.len() as u64) < u32::MAX as u64 {
let ok: bool = rdx_inplace_part_u32(&mut part.rows, &mut ends, base, shift);
if ok {
part.ends = ends;
return;
}
}
// SAFETY: `LineRec` has only numbers and `bool`s, and all of them are zero.
let mut rows = unsafe { rt::zeroed(rdx_blank(), part.rows.len()) };
rdx_distribute(&part.rows, &mut rows, &mut ends, base, shift);
part.rows = rows;
part.ends = ends;
}

/// Pick worker boundaries between buckets, rounding each target rank to
/// the nearer edge. Empty lanes are fine; equal keys always stay together.
pub(crate) fn rdx_cuts(parts: &[Stripe], total: u64) -> Vec<u64> {
let w = parts.len() as u64;
let mut cuts: Vec<u64> = vec![0; (w + 1) as usize];
cuts[w as usize] = 256;
let mut lane: u64 = 1;
let mut before: u64 = 0;
for d in 1u64..257 {
let mut after: u64 = 0;
for p in 0..w {
after += parts[p as usize].ends[d as usize];
}
while lane < w && total * lane / w <= after {
let target = total * lane / w;
cuts[lane as usize] = if target - before < after - target {
d - 1
} else {
d
};
lane += 1;
}
before = after;
}
cuts
}

pub(crate) fn rdx_gather(parts: &[Stripe], lo: u64, hi: u64) -> Stripe {
let mut n: u64 = 0;
for p in 0..parts.len() as u64 {
n += parts[p as usize].ends[hi as usize] - parts[p as usize].ends[lo as usize];
}
let mut rows = Vec::with_capacity(n as usize);
let mut ends: Vec<u64> = Vec::with_capacity((hi - lo + 1) as usize);
let mut at: u64 = 0;
ends.push(0);
for d in lo..hi {
for p in 0..parts.len() as u64 {
let start = parts[p as usize].ends[d as usize];
let count = parts[p as usize].ends[(d + 1) as usize] - start;
if count > 0 {
rt::bytes::buf_copy(&mut rows, at, &parts[p as usize].rows, start, count);
at += count;
}
}
ends.push(at);
}
Stripe { rows, ends, min: 0, max: 0, has_nul: true, all_le8: false }
}

/// Return the sorted-by-first-digit stripes. Source stripes are consumed
/// before any worker allocates the scratch for subsequent digits.
pub(crate) fn rdx_transpose(mut parts: Vec<Stripe>, unstable: bool) -> Vec<Stripe> {
let w = parts.len() as u64;
let mut min = u64::MAX;
let mut max: u64 = 0;
let mut total: u64 = 0;
for i in 0..w {
if parts[i as usize].min < min {
min = parts[i as usize].min;
}
if parts[i as usize].max > max {
max = parts[i as usize].max;
}
total += parts[i as usize].rows.len() as u64;
}
if total == 0 {
return Vec::new();
}
let shift = rdx_shift(min, max);
rt::tasks::par_for_chunks_mut::<Stripe>(&mut parts, 1, |_idx, chunk| rdx_partition(&mut chunk[0], min, shift, unstable));
let cuts = rdx_cuts(&parts, total);
let src = &parts[..];
let mut out: Vec<Stripe> = rdx_empty_stripes(w);
rt::tasks::par_for_chunks_mut::<Stripe>(&mut out, 1, |idx, chunk| {
chunk[0] = rdx_gather(src, cuts[idx as usize], cuts[(idx + 1) as usize]);
});
out
}

/// Returns `(blo, bhi)` of a single bucket inside `stripe.ends` holding strictly more than
/// `thresh` rows, or `(0, 0)` when none exists.
pub(crate) fn rdx_heavy_bucket(ends: &[u64], row_n: u64, thresh: u64) -> (u64, u64) {
let en: u64 = ends.len() as u64;
if en < 2 || ends[0] != 0 || ends[en.wrapping_sub(1) as usize] != row_n {
return (0, 0);
}
let mut best_lo: u64 = 0;
let mut best_hi: u64 = 0;
let mut best_n: u64 = thresh;
for i in 1u64..en {
let lo: u64 = ends[i.wrapping_sub(1) as usize];
let hi: u64 = ends[i as usize];
if hi < lo || hi > row_n {
return (0, 0);
}
if hi.wrapping_sub(lo) > best_n {
best_n = hi.wrapping_sub(lo);
best_lo = lo;
best_hi = hi;
}
}
(best_lo, best_hi)
}

/// Re-partitions any single bucket carrying more than 3/8 of `total` rows across `w` workers
/// on its next differing digit while preserving relative order, avoiding 1-core skew.
pub(crate) fn rdx_transpose_balance(stripes: Vec<Stripe>, w: u64) -> Vec<Stripe> {
let workers: u64 = rdx_min(w, ENG_MAX_WORKERS);
if workers < 2 || stripes.is_empty() {
return stripes;
}
let mut total: u64 = 0;
for i in 0u64..stripes.len() as u64 {
total += stripes[i as usize].rows.len() as u64;
}
let thresh: u64 = (total / 8) * 3;
let min_split: u64 = RDX_PAR_MIN * 2;
let limit: u64 = if thresh > min_split {
thresh
} else {
min_split
};
if total <= limit {
return stripes;
}
let has_heavy: bool = 'find_39: { for i in 0u64..stripes.len() as u64 {
let rn: u64 = stripes[i as usize].rows.len() as u64;
if rn > limit {
let (blo, bhi) = rdx_heavy_bucket(&stripes[i as usize].ends, rn, limit);
if bhi > blo {
break 'find_39 true;
}
}
}
false
 };
if !has_heavy {
return stripes;
}
let mut out: Vec<Stripe> = Vec::with_capacity((stripes.len() as u64 + workers) as usize);
stripes.into_iter().for_each(|mut s: Stripe| {
let rn: u64 = s.rows.len() as u64;
let (blo, bhi) = if rn > limit {
rdx_heavy_bucket(&s.ends, rn, limit)
} else {
(0, 0)
};
let bn: u64 = if bhi > blo {
bhi - blo
} else {
0
};
let sw: u64 = rdx_min(workers, bn);
if sw < 2 {
out.push(s);
} else {
let mut parts: Vec<Stripe> = rdx_empty_stripes(sw);
let chunk_sz: u64 = (bn + sw - 1) / sw;
let has_nul = s.has_nul;
{
let sv = &s.rows[..];
rt::tasks::par_for_chunks_mut::<Stripe>(&mut parts, 1, |idx, slot| {
let c_lo: u64 = blo + idx * chunk_sz;
if c_lo < bhi {
let c_hi: u64 = if bhi - c_lo < chunk_sz {
bhi
} else {
c_lo + chunk_sz
};
let cn: u64 = c_hi - c_lo;
if cn > 0 {
let sub_rows = sv[c_lo as usize..c_hi as usize].to_vec();
let mut mn: u64 = sv[c_lo as usize].key;
let mut mx: u64 = mn;
for j in c_lo + 1..c_hi {
let k: u64 = sv[j as usize].key;
if k < mn {
mn = k;
}
if k > mx {
mx = k;
}
}
slot[0] = Stripe { rows: sub_rows, ends: Vec::new(), min: mn, max: mx, has_nul, all_le8: false };
}
}
});
}
let mut gmin: u64 = u64::MAX;
let mut gmax: u64 = 0;
for p in 0u64..sw {
if parts[p as usize].min < gmin {
gmin = parts[p as usize].min;
}
if parts[p as usize].max > gmax {
gmax = parts[p as usize].max;
}
}
if gmin >= gmax {
out.push(s);
} else {
let post_opt: Option<Stripe> = {
let sv = &s.rows[..];
if blo > 0 {
let pre = sv[..blo as usize].to_vec();
let mut pe: Vec<u64> = Vec::new();
for j in 0u64..s.ends.len() as u64 {
let ev: u64 = s.ends[j as usize];
pe.push(ev);
if ev == blo {
break;
}
}
out.push(Stripe { rows: pre, ends: pe, min: 0, max: 0, has_nul, all_le8: false });
}
if bhi < rn {
let post = sv[bhi as usize..rn as usize].to_vec();
let mut te: Vec<u64> = Vec::new();
for j in 0u64..s.ends.len() as u64 {
let ev: u64 = s.ends[j as usize];
if ev >= bhi {
te.push(ev - bhi);
}
}
Some(Stripe { rows: post, ends: te, min: 0, max: 0, has_nul, all_le8: false })
} else {
None
}
};
// Release `s` before transposing `parts` so peak index memory stays <= 2 * total rows.
s.rows = Vec::new();
s.ends = Vec::new();
let sub_stripes = rdx_transpose(parts, false);
sub_stripes.into_iter().for_each(|ss: Stripe| if !ss.rows.is_empty() {
out.push(ss);
});
if let Some(ps) = post_opt {
out.push(ps);
}
}
}
});
out
}
