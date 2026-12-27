//! `apps/bsort/radix/repack.blood`.
use crate::*;

#[inline]
pub(crate) fn rdx_line(data: &[u8], r: LineRec) -> &[u8] {
let off = r.off as u64;
&data[off as usize..(off + r.len as u64) as usize]
}

/// Avoid sorting an equal run again. All scatters and insertion leaves are
/// stable; ties only need the full comparator if their order could change.
pub(crate) fn rdx_ordered(data: &[u8], rows: &[LineRec], plan: Primary, opts: &Options) -> bool {
if plan.plain {
for i in 1..rows.len() as u64 {
if !cmp_lines_eq(data, rows[0], rows[i as usize]) {
return false;
}
}
} else {
for i in 1..rows.len() as u64 {
if matches!(cmp_lines_from(data, rows[(i - 1) as usize], rows[i as usize], opts, plan.index), Ordering::Greater) {
return false;
}
}
}
true
}

/// Matching words are not enough to advance to another field: byte keys
/// can share a prefix and numeric keys can differ past the packed precision.
/// Prove equality once for the bucket, including differently spelled equals.
pub(crate) fn rdx_uniform(data: &[u8], rows: &[LineRec], plan: Primary) -> bool {
let first = rdx_span(rdx_line(data, rows[0]), plan);
for i in 1..rows.len() as u64 {
let s = rdx_span(rdx_line(data, rows[i as usize]), plan);
if !rt::bytes::eq(first, s) && !matches!(cmp_single_key_slices(first, s, plan.spec.flags, plan.seed), Ordering::Equal) {
return false;
}
}
true
}

/// Cold fallback for `rdx_eq_range` outside `32..=64` bytes.
#[cold]
pub(crate) fn rdx_eq_range_slow(data: &[u8], off_a: u64, off_b: u64, len: u64) -> bool {
rt::bytes::eq(&data[off_a as usize..off_a.wrapping_add(len) as usize], &data[off_b as usize..off_b.wrapping_add(len) as usize])
}

/// Guarded inline byte-slice equality supporting short `0..7` prefixes alongside `rdx_eq_range`.
#[inline(always)]
pub(crate) fn rdx_eq_anchor(data: &[u8], off_a: u64, off_b: u64, len: u64) -> bool {
let dn: u64 = data.len() as u64;
if off_a > dn || off_b > dn || len > dn.wrapping_sub(off_a) || len > dn.wrapping_sub(off_b) {
return false;
}
if len == 0 {
return true;
}
if len < 8 {
if len >= 4 {
let a0: u32 = load_u32_le(data, off_a);
let b0: u32 = load_u32_le(data, off_b);
let a1: u32 = load_u32_le(data, off_a.wrapping_add(len).wrapping_sub(4));
let b1: u32 = load_u32_le(data, off_b.wrapping_add(len).wrapping_sub(4));
return ((a0 ^ b0) | (a1 ^ b1)) == 0;
}
if data[off_a as usize] != data[off_b as usize] {
return false;
}
if len == 1 {
return true;
}
if data[off_a.wrapping_add(1) as usize] != data[off_b.wrapping_add(1) as usize] {
return false;
}
return len == 2 || data[off_a.wrapping_add(2) as usize] == data[off_b.wrapping_add(2) as usize];
}
rdx_eq_range(data, off_a, off_b, len)
}

/// Always-inline byte-slice equality for two `len`-byte ranges inside `data`, avoiding
/// out-of-line `std.common_prefix_len_long` calls for 32..64 byte records.
#[inline(always)]
pub(crate) fn rdx_eq_range(data: &[u8], off_a: u64, off_b: u64, len: u64) -> bool {
if len >= 32 && len <= 64 {
let a0: U8x32 = U8x32::load(data, off_a as usize);
let b0: U8x32 = U8x32::load(data, off_b as usize);
let a1: U8x32 = U8x32::load(data, off_a.wrapping_add(len).wrapping_sub(32) as usize);
let b1: U8x32 = U8x32::load(data, off_b.wrapping_add(len).wrapping_sub(32) as usize);
return !((!a0.eq(b0)) | (!a1.eq(b1))).any();
}
if len >= 16 && len < 32 {
let a0: U8x16 = U8x16::load(data, off_a as usize);
let b0: U8x16 = U8x16::load(data, off_b as usize);
let a1: U8x16 = U8x16::load(data, off_a.wrapping_add(len).wrapping_sub(16) as usize);
let b1: U8x16 = U8x16::load(data, off_b.wrapping_add(len).wrapping_sub(16) as usize);
return !((!a0.eq(b0)) | (!a1.eq(b1))).any();
}
if len >= 8 && len < 16 {
let a0: u64 = load_u64_le(data, off_a);
let b0: u64 = load_u64_le(data, off_b);
let a1: u64 = load_u64_le(data, off_a.wrapping_add(len).wrapping_sub(8));
let b1: u64 = load_u64_le(data, off_b.wrapping_add(len).wrapping_sub(8));
return ((a0 ^ b0) | (a1 ^ b1)) == 0;
}
rdx_eq_range_slow(data, off_a, off_b, len)
}

/// Inline byte-equality for two plain records that already matched every 8-byte chunk in `0..skip`.
/// When lengths match, earlier zero-padding masks also matched, so checking `skip..len` is exact
/// even when records contain NUL bytes.
#[inline]
pub(crate) fn rdx_eq_plain_from(data: &[u8], a: LineRec, b: LineRec, skip: u64) -> bool {
if a.len != b.len {
return false;
}
let len: u64 = a.len as u64;
if len <= skip {
return true;
}
rdx_eq_range(data, (a.off as u64).wrapping_add(skip), (b.off as u64).wrapping_add(skip), len.wrapping_sub(skip))
}

/// Cold fallback for `rdx_cmp_plain_from` when the leading 8-byte words match or either tail < 8 B.
#[cold]
pub(crate) fn rdx_cmp_plain_slow(data: &[u8], oa: u64, la: u64, ob: u64, lb: u64, start: u64, reverse: bool) -> Ordering {
let common: u64 = if la < lb {
la
} else {
lb
};
let rem: u64 = common.wrapping_sub(start);
let sa: u64 = oa.wrapping_add(start);
let sb: u64 = ob.wrapping_add(start);
if rem <= 64 && rem >= 8 {
let mut k: u64 = 0;
while k.wrapping_add(8) <= rem {
let wa: u64 = load_u64_le(data, sa.wrapping_add(k));
let wb: u64 = load_u64_le(data, sb.wrapping_add(k));
if wa != wb {
let r: Ordering = if wa.swap_bytes() < wb.swap_bytes() {
Ordering::Less
} else {
Ordering::Greater
};
return if reverse {
r.reverse()
} else {
r
};
}
k = k.wrapping_add(8);
}
if k < rem {
let t: u64 = rem.wrapping_sub(8);
let wa: u64 = load_u64_le(data, sa.wrapping_add(t));
let wb: u64 = load_u64_le(data, sb.wrapping_add(t));
if wa != wb {
let r: Ordering = if wa.swap_bytes() < wb.swap_bytes() {
Ordering::Less
} else {
Ordering::Greater
};
return if reverse {
r.reverse()
} else {
r
};
}
}
let lr: Ordering = la.cmp(&lb);
return if reverse {
lr.reverse()
} else {
lr
};
}
let ord: Ordering = cmp_bytes_fast(&data[sa as usize..oa.wrapping_add(la) as usize], &data[sb as usize..ob.wrapping_add(lb) as usize]);
if reverse {
ord.reverse()
} else {
ord
}
}

/// Always-inline first-word comparison of two records that already matched `0..skip`.
#[inline(always)]
pub(crate) fn rdx_cmp_plain_from(data: &[u8], a: LineRec, b: LineRec, skip: u64, reverse: bool) -> Ordering {
let la: u64 = a.len as u64;
let lb: u64 = b.len as u64;
let oa: u64 = a.off as u64;
let ob: u64 = b.off as u64;
if skip <= u64::MAX.wrapping_sub(16) && la >= skip.wrapping_add(8) && lb >= skip.wrapping_add(8) {
let wa: u64 = load_u64_le(data, oa.wrapping_add(skip));
let wb: u64 = load_u64_le(data, ob.wrapping_add(skip));
if wa != wb {
let r: Ordering = if wa.swap_bytes() < wb.swap_bytes() {
Ordering::Less
} else {
Ordering::Greater
};
return if reverse {
r.reverse()
} else {
r
};
}
let next: u64 = skip.wrapping_add(8);
if la >= next.wrapping_add(8) && lb >= next.wrapping_add(8) {
let wa2: u64 = load_u64_le(data, oa.wrapping_add(next));
let wb2: u64 = load_u64_le(data, ob.wrapping_add(next));
if wa2 != wb2 {
let r: Ordering = if wa2.swap_bytes() < wb2.swap_bytes() {
Ordering::Less
} else {
Ordering::Greater
};
return if reverse {
r.reverse()
} else {
r
};
}
}
if la == lb && rdx_eq_range(data, oa.wrapping_add(skip), ob.wrapping_add(skip), la.wrapping_sub(skip)) {
return Ordering::Equal;
}
return rdx_cmp_plain_slow(data, oa, la, ob, lb, next, reverse);
}
let start: u64 = if la >= skip && lb >= skip {
skip
} else if la == lb {
return Ordering::Equal;
} else {
0
};
let common: u64 = if la < lb {
la
} else {
lb
};
let rem: u64 = common.wrapping_sub(start);
let sa: u64 = oa.wrapping_add(start);
let sb: u64 = ob.wrapping_add(start);
let dn: u64 = data.len() as u64;
if rem == 0 {
let lr: Ordering = la.cmp(&lb);
return if reverse {
lr.reverse()
} else {
lr
};
}
if rem < 8 && dn >= 8 && sa <= dn.wrapping_sub(8) && sb <= dn.wrapping_sub(8) {
let m: u64 = u64::MAX.wrapping_shl(8u64.wrapping_sub(rem).wrapping_mul(8) as u32);
let wa: u64 = load_u64_be(data, sa) & m;
let wb: u64 = load_u64_be(data, sb) & m;
if wa != wb {
let r: Ordering = if wa < wb {
Ordering::Less
} else {
Ordering::Greater
};
return if reverse {
r.reverse()
} else {
r
};
}
let lr: Ordering = la.cmp(&lb);
return if reverse {
lr.reverse()
} else {
lr
};
}
rdx_cmp_plain_slow(data, oa, la, ob, lb, start, reverse)
}

/// Returns whether all plain records in `rows` are byte-for-byte identical, skipping `0..skip`.
#[inline]
pub(crate) fn rdx_plain_all_eq(data: &[u8], rows: &[LineRec], skip: u64) -> bool {
let rn: u64 = rows.len() as u64;
if rn <= 1 {
return true;
}
let first: LineRec = rows[0];
let flen32: u32 = first.len;
let flen: u64 = flen32 as u64;
if flen <= skip {
for i in 1u64..rn {
if rows[i as usize].len != flen32 {
return false;
}
}
return true;
}
let dn: u64 = data.len() as u64;
let foff: u64 = first.off as u64;
if flen > dn || foff > dn.wrapping_sub(flen) {
return false;
}
let rem: u64 = flen.wrapping_sub(skip);
if rem >= 32 && rem <= 64 && rn >= 4 {
let tail_rel: u64 = flen.wrapping_sub(32);
let d0 = &data[skip as usize..dn as usize];
let d1 = &data[tail_rel as usize..dn as usize];
let n0: u64 = d0.len() as u64;
let n1: u64 = d1.len() as u64;
if n0 < 32 || n1 < 32 || n1 > n0 {
return false;
}
let safe: u64 = n1.wrapping_sub(32);
if foff > safe {
return false;
}
let fa0: U8x32 = U8x32::load(d0, foff as usize);
let fa1: U8x32 = U8x32::load(d1, foff as usize);
let zero: U8x32 = U8x32::splat(0);
let mut base: u64 = 1;
while base < rn {
let te: u64 = rdx_min(rn, base.wrapping_add(64));
let mut acc: U8x32 = zero;
for i in base..te {
let r: LineRec = rows[i as usize];
let ro: u64 = r.off as u64;
if r.len != flen32 || ro > safe {
return false;
}
let a0: U8x32 = U8x32::load(d0, ro as usize);
let a1: U8x32 = U8x32::load(d1, ro as usize);
acc = acc | ((a0 ^ fa0) | (a1 ^ fa1));
}
if (!acc.eq(zero)).any() {
return false;
}
base = te;
}
return true;
}
if rem >= 16 && rem < 32 && rn >= 4 {
let tail_rel: u64 = flen.wrapping_sub(16);
let d0 = &data[skip as usize..dn as usize];
let d1 = &data[tail_rel as usize..dn as usize];
let n0: u64 = d0.len() as u64;
let n1: u64 = d1.len() as u64;
if n0 < 16 || n1 < 16 || n1 > n0 {
return false;
}
let safe: u64 = n1.wrapping_sub(16);
if foff > safe {
return false;
}
let fa0: U8x16 = U8x16::load(d0, foff as usize);
let fa1: U8x16 = U8x16::load(d1, foff as usize);
let zero: U8x16 = U8x16::splat(0);
let mut base: u64 = 1;
while base < rn {
let te: u64 = rdx_min(rn, base.wrapping_add(64));
let mut acc: U8x16 = zero;
for i in base..te {
let r: LineRec = rows[i as usize];
let ro: u64 = r.off as u64;
if r.len != flen32 || ro > safe {
return false;
}
let a0: U8x16 = U8x16::load(d0, ro as usize);
let a1: U8x16 = U8x16::load(d1, ro as usize);
acc = acc | ((a0 ^ fa0) | (a1 ^ fa1));
}
if (!acc.eq(zero)).any() {
return false;
}
base = te;
}
return true;
}
if rem >= 8 && rem < 16 && rn >= 4 {
let tail_rel: u64 = flen.wrapping_sub(8);
let d0 = &data[skip as usize..dn as usize];
let d1 = &data[tail_rel as usize..dn as usize];
let n0: u64 = d0.len() as u64;
let n1: u64 = d1.len() as u64;
if n0 < 8 || n1 < 8 || n1 > n0 {
return false;
}
let safe: u64 = n1.wrapping_sub(8);
if foff > safe {
return false;
}
let fa0: u64 = load_u64_le(d0, foff);
let fa1: u64 = load_u64_le(d1, foff);
let mut base: u64 = 1;
while base < rn {
let te: u64 = rdx_min(rn, base.wrapping_add(64));
let mut diff: u64 = 0;
for i in base..te {
let r: LineRec = rows[i as usize];
let ro: u64 = r.off as u64;
if r.len != flen32 || ro > safe {
return false;
}
let a0: u64 = load_u64_le(d0, ro);
let a1: u64 = load_u64_le(d1, ro);
diff |= (a0 ^ fa0) | (a1 ^ fa1);
}
if diff != 0 {
return false;
}
base = te;
}
return true;
}
for i in 1u64..rn {
if !rdx_eq_plain_from(data, first, rows[i as usize], skip) {
return false;
}
}
true
}

/// Stable inline insertion sort for small plain-byte buckets.
#[inline(always)]
pub(crate) fn rdx_insertion_plain(data: &[u8], rows: &mut [LineRec], skip: u64, reverse: bool) {
for i in 1..rows.len() as u64 {
let r = rows[i as usize];
let mut j = i;
while j > 0 && matches!(rdx_cmp_plain_from(data, rows[j.wrapping_sub(1) as usize], r, skip, reverse), Ordering::Greater) {
rows[j as usize] = rows[j.wrapping_sub(1) as usize];
j = j.wrapping_sub(1);
}
rows[j as usize] = r;
}
}

/// Configuration flags for `rdx_refine_plain` (replaces multiple boolean parameters).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlainRefineCfg {
pub(crate) reverse: bool,
pub(crate) no_nul: bool,
pub(crate) check_eq: bool,
}

/// Summary statistics returned by outlined leaf key-repacking helpers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RepackStats {
pub(crate) min_k: u64,
pub(crate) max_k: u64,
pub(crate) min_len: u64,
pub(crate) max_len: u64,
pub(crate) sorted_k: bool,
}

/// Cold single-record fallback for `rdx_repack_plain_word` when fewer than 8 bytes remain.
#[cold]
pub(crate) fn rdx_repack_plain_one(data: &[u8], off: u64, len: u64, offset: u64) -> u64 {
let dn: u64 = data.len() as u64;
if offset >= len || off > dn || offset > dn.wrapping_sub(off) {
return 0;
}
let at: u64 = off.wrapping_add(offset);
let rem: u64 = len.wrapping_sub(offset);
let avail: u64 = dn.wrapping_sub(at);
rdx_bytes_in(data, at, if rem < avail {
rem
} else {
avail
})
}

/// Outlined tight leaf repacking `rows[i].key` with the 8-byte plain slice at `offset`.
/// Keeping the short/tail load out-of-line keeps `data`, `rows`, `safe8`, and `need` in
/// registers during random-access DRAM loads.
pub(crate) fn rdx_repack_plain_word(data: &[u8], rows: &mut [LineRec], offset: u64, rev_mask: u64) -> RepackStats {
let n: u64 = rows.len() as u64;
if n == 0 {
return RepackStats { min_k: u64::MAX, max_k: 0, min_len: u64::MAX, max_len: 0, sorted_k: true };
}
let dn: u64 = data.len() as u64;
let mut min_k: u64 = u64::MAX;
let mut max_k: u64 = 0;
let mut min_len: u64 = u64::MAX;
let mut max_len: u64 = 0;
let mut sorted_k: bool = true;
let mut prev_k: u64 = 0;
if dn < 8 || offset > u64::MAX.wrapping_sub(8) {
for i in 0u64..n {
let r: LineRec = rows[i as usize];
let len: u64 = r.len as u64;
if len < min_len {
min_len = len;
}
if len > max_len {
max_len = len;
}
let k: u64 = rdx_repack_plain_one(data, r.off as u64, len, offset) ^ rev_mask;
rows[i as usize].key = k;
if k < min_k {
min_k = k;
}
if k > max_k {
max_k = k;
}
if i > 0 && k < prev_k {
sorted_k = false;
}
prev_k = k;
}
return RepackStats { min_k, max_k, min_len, max_len, sorted_k };
}
let safe8: u64 = dn.wrapping_sub(8);
let need: u64 = offset.wrapping_add(8);
let mut tile_base: u64 = 0;
while tile_base < n {
let tile_end: u64 = rdx_min(n, tile_base.wrapping_add(256));
for i in tile_base..tile_end {
let r: LineRec = rows[i as usize];
let len: u64 = r.len as u64;
let off: u64 = r.off as u64;
let at: u64 = off.wrapping_add(offset);
let raw: u64 = if at >= off && at <= safe8 {
if len >= need {
load_u64_be(data, at)
} else if len > offset {
load_u64_be(data, at) & u64::MAX.wrapping_shl(need.wrapping_sub(len).wrapping_mul(8) as u32)
} else {
0
}
} else {
rdx_repack_plain_one(data, off, len, offset)
};
rows[i as usize].key = raw ^ rev_mask;
}
for i in tile_base..tile_end {
let r: LineRec = rows[i as usize];
let len: u64 = r.len as u64;
let k: u64 = r.key;
if len < min_len {
min_len = len;
}
if len > max_len {
max_len = len;
}
if k < min_k {
min_k = k;
}
if k > max_k {
max_k = k;
}
if i > 0 && k < prev_k {
sorted_k = false;
}
prev_k = k;
}
tile_base = tile_end;
}
RepackStats { min_k, max_k, min_len, max_len, sorted_k }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RdxFieldRepack {
BlankByte { field: u64, skip_blanks: bool },
SepByte { field: u64, sep: u8 },
SepNum { field: u64, sep: u8 },
BlankLead(bool),
Fold,
}

/// Shared direct/128-row L1-tiled 32-byte-mask field repack for `rdx_repack_blank_byte`,
/// `rdx_repack_blank_lead`, `rdx_repack_fold`, `rdx_repack_sep_num`, and `rdx_repack_sep_byte`.
/// Inlined at each wrapper so `mode` folds away.
#[inline(always)]
pub(crate) fn rdx_repack_field(data: &[u8], rows: &mut [LineRec], mode: RdxFieldRepack, offset: u64, rev_mask: u64) -> RepackStats {
let n: u64 = rows.len() as u64;
let dn: u64 = data.len() as u64;
let mut min_k: u64 = u64::MAX;
let mut max_k: u64 = 0;
let is_num: bool = matches!(mode, RdxFieldRepack::SepNum { .. });
let mut min_len: u64 = if is_num {
0
} else {
u64::MAX
};
let mut max_len: u64 = 0;
let mut sorted_k: bool = true;
let mut prev_k: u64 = 0;
let small_cap: u64 = match mode {
RdxFieldRepack::BlankByte { .. } | RdxFieldRepack::BlankLead(..) => 2,
_ => 16,
};
let has32: bool = dn >= 32;
let safe32: u64 = if has32 {
dn.wrapping_sub(32)
} else {
0
};
let use_tile: bool = has32 && n > small_cap && !matches!(mode, RdxFieldRepack::Fold);
let mut tile_base: u64 = 0;
while tile_base < n {
let tile_end: u64 = if use_tile {
rdx_min(n, tile_base.wrapping_add(128))
} else {
n
};
let tiled: bool = use_tile && (match mode {
RdxFieldRepack::BlankLead(..) => tile_end.wrapping_sub(tile_base) > 2,
_ => true,
});
if tiled {
for i in tile_base..tile_end {
let off: u64 = rows[i as usize].off as u64;
rows[i as usize].key = if off <= safe32 {
let v: U8x32 = U8x32::load(data, off as usize);
let mask: u64 = match mode {
RdxFieldRepack::BlankByte { .. } | RdxFieldRepack::BlankLead(..) => (v.eq(U8x32::splat(b' ')) | v.eq(U8x32::splat(b'\t')) | v.eq(U8x32::splat(b'\n'))).bitmask() as u64,
RdxFieldRepack::SepByte { sep, .. } | RdxFieldRepack::SepNum { sep, .. } => v.eq(U8x32::splat(sep)).bitmask() as u64,
RdxFieldRepack::Fold => 0,
};
mask | 0x1_0000_0000
} else {
0
};
}
}
for i in tile_base..tile_end {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
let raw: u64 = if off <= dn && len <= dn.wrapping_sub(off) {
let sp: Span = match mode {
RdxFieldRepack::BlankByte { field, skip_blanks } => if tiled {
key_blank_from_mask(data, off, len, field, skip_blanks, r.key)
} else {
key_extract_blank_field(data, off, len, field, skip_blanks)
},
RdxFieldRepack::SepByte { field, sep } | RdxFieldRepack::SepNum { field, sep } => if tiled {
key_sep_from_mask(data, off, len, field, sep, r.key)
} else {
key_extract_sep_field(data, off, len, field, sep)
},
RdxFieldRepack::BlankLead(..) => {
let eol: u64 = off.wrapping_add(len);
let s: u64 = if tiled && (r.key & 0x1_0000_0000) != 0 {
let lead: u64 = (r.key as u32 ^ 0xFFFF_FFFF).trailing_zeros() as u32 as u64;
if lead < 32 {
if lead < len {
off.wrapping_add(lead)
} else {
eol
}
} else {
let mut p: u64 = off.wrapping_add((if len < 32 {
len
} else {
32
}));
while p < eol && key_is_blank(data[p as usize]) {
p = p.wrapping_add(1);
}
p
}
} else {
let mut p: u64 = off;
while p < eol && key_is_blank(data[p as usize]) {
p = p.wrapping_add(1);
}
p
};
Span { lo: s, hi: eol }
},
RdxFieldRepack::Fold => Span { lo: off, hi: off.wrapping_add(len) },
};
if is_num {
rdx_number_fast_at(data, sp.lo, sp.hi)
} else {
let slen: u64 = sp.hi.wrapping_sub(sp.lo);
if slen < min_len {
min_len = slen;
}
if slen > max_len {
max_len = slen;
}
if offset < slen {
let w: u64 = rdx_bytes_in(data, sp.lo.wrapping_add(offset), slen.wrapping_sub(offset));
let do_fold: bool = match mode {
RdxFieldRepack::Fold => true,
RdxFieldRepack::BlankLead(fold) => fold,
_ => false,
};
if do_fold {
rdx_fold_u64(w)
} else {
w
}
} else {
0
}
}
} else if is_num {
RDX_SIGN
} else {
0
};
let k: u64 = raw ^ rev_mask;
rows[i as usize].key = k;
if k < min_k {
min_k = k;
}
if k > max_k {
max_k = k;
}
if i > 0 && k < prev_k {
sorted_k = false;
}
prev_k = k;
}
tile_base = tile_end;
}
RepackStats { min_k, max_k, min_len, max_len, sorted_k }
}

/// Outlined repack for a single blank-separated plain byte field using full `data` bounds
/// so records shorter than 32 bytes still hit `key_extract_blank_field`'s 32-byte SIMD path.
pub(crate) fn rdx_repack_blank_byte(data: &[u8], rows: &mut [LineRec], field: u64, skip_blanks: bool, offset: u64, rev_mask: u64) -> RepackStats {
rdx_repack_field(data, rows, RdxFieldRepack::BlankByte { field, skip_blanks }, offset, rev_mask)
}

/// Outlined repack for whole-line byte sorting ignoring leading blanks (`-b`, optional `-f`).
pub(crate) fn rdx_repack_blank_lead(data: &[u8], rows: &mut [LineRec], offset: u64, rev_mask: u64, fold: bool) -> RepackStats {
rdx_repack_field(data, rows, RdxFieldRepack::BlankLead(fold), offset, rev_mask)
}

/// Outlined repack for whole-line ASCII case-folded sorting (`-f` without `-b`/`-d`/`-i`).
pub(crate) fn rdx_repack_fold(data: &[u8], rows: &mut [LineRec], offset: u64, rev_mask: u64) -> RepackStats {
rdx_repack_field(data, rows, RdxFieldRepack::Fold, offset, rev_mask)
}

/// Outlined 256-row L1-tiled 32-byte separator-mask + numeric repack for `rdx_refine_after_key`.
/// Uses a direct single pass when `n <= 64` to avoid two-pass mask tiling overhead on tiny buckets.
pub(crate) fn rdx_repack_sep_num(data: &[u8], rows: &mut [LineRec], field: u64, sep: u8, rev_mask: u64) -> RepackStats {
rdx_repack_field(data, rows, RdxFieldRepack::SepNum { field, sep }, 0, rev_mask)
}

/// Outlined 256-row L1-tiled 32-byte separator-mask + plain-byte repack at `offset` for
/// `rdx_refine_after_key` and `rdx_refine`. Uses a direct single pass when `n <= 64`.
pub(crate) fn rdx_repack_sep_byte(data: &[u8], rows: &mut [LineRec], field: u64, sep: u8, offset: u64, rev_mask: u64) -> RepackStats {
rdx_repack_field(data, rows, RdxFieldRepack::SepByte { field, sep }, offset, rev_mask)
}

/// Call-free order check for the common case of a single last-key separator plain byte field
/// with ascending key order and `skip == 8` (or any `skip`) where every record has >= 32 bytes
/// remaining in `data` and field length `<= skip`. Returns `1` ordered, `0` disordered, `2`
/// to fall through to the general checker.
pub(crate) fn rdx_ordered_sep_last_fast(data: &[u8], rows: &[LineRec], field: u64, sep: u8, skip: u64, tie_mode: u8) -> u8 {
let n: u64 = rows.len() as u64;
if n < 2 {
return 1;
}
let dn: u64 = data.len() as u64;
if dn < 32 || field < 1 || field > 4 || tie_mode > 2 {
return 2;
}
let safe32: u64 = dn.wrapping_sub(32);
let r0: LineRec = rows[0];
let o0: u64 = r0.off as u64;
let l0: u64 = r0.len as u64;
if o0 > safe32 || l0 > dn.wrapping_sub(o0) {
return 2;
}
let m0: u32 = U8x32::load(data, o0 as usize).eq(U8x32::splat(sep)).bitmask();
let Some(sp0) = key_sep_mask_decode(o0, l0, field, m0) else {
return 2;
};
let mut prev_slen: u64 = sp0.hi.wrapping_sub(sp0.lo);
if prev_slen > skip {
return 2;
}
let mut prev_off: u64 = o0;
let mut prev_w0: u64 = if l0 >= 8 {
load_u64_be(data, o0)
} else {
0
};
let mut prev_w1: u64 = if l0 >= 16 {
load_u64_be(data, o0.wrapping_add(8))
} else {
0
};
let mut prev_has16: bool = l0 >= 16;
for i in 1u64..n {
let rc: LineRec = rows[i as usize];
let oc: u64 = rc.off as u64;
let lc: u64 = rc.len as u64;
if oc > safe32 || lc > dn.wrapping_sub(oc) {
return 2;
}
let mc: u32 = U8x32::load(data, oc as usize).eq(U8x32::splat(sep)).bitmask();
let Some(spc) = key_sep_mask_decode(oc, lc, field, mc) else {
return 2;
};
let cur_slen: u64 = spc.hi.wrapping_sub(spc.lo);
if cur_slen > skip {
return 2;
}
let cur_has16: bool = lc >= 16;
let cur_w0: u64 = if lc >= 8 {
load_u64_be(data, oc)
} else {
0
};
let cur_w1: u64 = if cur_has16 {
load_u64_be(data, oc.wrapping_add(8))
} else {
0
};
if prev_slen != cur_slen {
if prev_slen > cur_slen {
return 0;
}
} else if tie_mode == 1 {
if prev_off > oc {
return 0;
}
} else if prev_has16 && cur_has16 {
let rev: bool = tie_mode == 2;
if prev_w0 != cur_w0 {
if rev {
if prev_w0 < cur_w0 {
return 0;
}
} else {
if prev_w0 > cur_w0 {
return 0;
}
}
} else if prev_w1 != cur_w1 {
if rev {
if prev_w1 < cur_w1 {
return 0;
}
} else {
if prev_w1 > cur_w1 {
return 0;
}
}
} else {
return 2;
}
} else {
return 2;
}
prev_slen = cur_slen;
prev_off = oc;
prev_w0 = cur_w0;
prev_w1 = cur_w1;
prev_has16 = cur_has16;
}
1
}

/// Shared non-allocating order check for a tied bucket whose current key is a single plain byte
/// field already proven equal on all words in `0..skip`. `mode < 256` selects separator `mode`;
/// `256` and `257` select blank-separated extraction with `skip_blanks` false and true.
#[inline(always)]
pub(crate) fn rdx_ordered_field_byte(data: &[u8], rows: &[LineRec], plan: Primary, opts: &Options, skip: u64, mode: u16) -> bool {
let n: u64 = rows.len() as u64;
if n < 2 {
return true;
}
let dn: u64 = data.len() as u64;
let field: u64 = plan.spec.start_field;
let key_rev: bool = plan.spec.flags.reverse;
let last_key: bool = plan.whole || plan.index >= opts.keys.len() as u64 || plan.index.wrapping_add(1) >= opts.keys.len() as u64;
let keep_order: bool = opts.stable || opts.unique;
let glob_rev: bool = opts.global.reverse;
let use_sep: bool = mode < 256;
let sep: u8 = mode as u8;
let skip_blanks: bool = mode == 257;
let r0: LineRec = rows[0];
let o0: u64 = r0.off as u64;
let l0: u64 = r0.len as u64;
if o0 > dn || l0 > dn.wrapping_sub(o0) {
return false;
}
let mut prev_r: LineRec = r0;
let mut prev_sp: Span = if use_sep {
key_extract_sep_field(data, o0, l0, field, sep)
} else {
key_extract_blank_field(data, o0, l0, field, skip_blanks)
};
let mut prev_slen: u64 = prev_sp.hi.wrapping_sub(prev_sp.lo);
for i in 1u64..n {
let cur_r: LineRec = rows[i as usize];
let oc: u64 = cur_r.off as u64;
let lc: u64 = cur_r.len as u64;
if oc > dn || lc > dn.wrapping_sub(oc) {
return false;
}
let cur_sp: Span = if use_sep {
key_extract_sep_field(data, oc, lc, field, sep)
} else {
key_extract_blank_field(data, oc, lc, field, skip_blanks)
};
let cur_slen: u64 = cur_sp.hi.wrapping_sub(cur_sp.lo);
let raw_ord: Ordering = if prev_slen <= skip || cur_slen <= skip {
prev_slen.cmp(&cur_slen)
} else {
let p_rem: u64 = prev_slen.wrapping_sub(skip);
let c_rem: u64 = cur_slen.wrapping_sub(skip);
if p_rem == c_rem && rdx_eq_range(data, prev_sp.lo.wrapping_add(skip), cur_sp.lo.wrapping_add(skip), p_rem) {
Ordering::Equal
} else {
cmp_bytes_fast(&data[prev_sp.lo.wrapping_add(skip) as usize..prev_sp.hi as usize], &data[cur_sp.lo.wrapping_add(skip) as usize..cur_sp.hi as usize])
}
};
let k_ord: Ordering = if key_rev {
raw_ord.reverse()
} else {
raw_ord
};
if matches!(k_ord, Ordering::Greater) {
return false;
}
if matches!(k_ord, Ordering::Equal) {
let tie_bad: bool = if !last_key {
matches!(cmp_lines_from(data, prev_r, cur_r, opts, plan.index.wrapping_add(1)), Ordering::Greater)
} else if keep_order {
prev_r.off > cur_r.off
} else {
matches!(rdx_cmp_plain_from(data, prev_r, cur_r, 0, glob_rev), Ordering::Greater)
};
if tie_bad {
return false;
}
}
prev_r = cur_r;
prev_sp = cur_sp;
prev_slen = cur_slen;
}
true
}

/// Fast non-allocating order check for a tied bucket whose current key is a single
/// blank-separated plain byte field already proven equal on all 8-byte words in `0..skip`.
/// Uses full `data` bounds so short records stay on `key_extract_blank_field`'s SIMD path.
pub(crate) fn rdx_ordered_blank_byte(data: &[u8], rows: &[LineRec], plan: Primary, opts: &Options, skip: u64) -> bool {
let mode: u16 = if plan.spec.flags.ignore_blanks_start {
257
} else {
256
};
rdx_ordered_field_byte(data, rows, plan, opts, skip, mode)
}

/// Fast non-allocating order check for a tied bucket whose current key is a single
/// separator-delimited plain byte field already proven equal on all zero-padded 8-byte words
/// in `0..skip`. Avoids out-of-line `cmp_lines_from` / `key_extract` calls per pair.
pub(crate) fn rdx_ordered_sep_byte(data: &[u8], rows: &[LineRec], plan: Primary, opts: &Options, skip: u64, sep: u8) -> bool {
let n: u64 = rows.len() as u64;
if n < 2 {
return true;
}
let last_key: bool = plan.whole || plan.index >= opts.keys.len() as u64 || plan.index.wrapping_add(1) >= opts.keys.len() as u64;
if last_key && !plan.spec.flags.reverse {
let tie_mode: u8 = if opts.stable || opts.unique {
1
} else if opts.global.reverse {
2
} else {
0
};
let fast: u8 = rdx_ordered_sep_last_fast(data, rows, plan.spec.start_field, sep, skip, tie_mode);
if fast != 2 {
return fast == 1;
}
}
rdx_ordered_field_byte(data, rows, plan, opts, skip, sep as u16)
}
