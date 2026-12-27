//! `apps/bsort/radix/index_fields.blood`.
use crate::*;

/// Decodes an ASCII 3-letter month prefix packed in the low 24 bits of `top3` (case-insensitive
/// via `& 0xDF_DF_DF`, exact because every target byte is `'A'..='Z'` with bit 5 clear).
#[inline(always)]
pub(crate) fn rdx_month_from_top3(top3: u64) -> u64 {
match top3 & 0xDF_DF_DF {
0x4A_41_4E => 1,
0x46_45_42 => 2,
0x4D_41_52 => 3,
0x41_50_52 => 4,
0x4D_41_59 => 5,
0x4A_55_4E => 6,
0x4A_55_4C => 7,
0x41_55_47 => 8,
0x53_45_50 => 9,
0x4F_43_54 => 10,
0x4E_4F_56 => 11,
0x44_45_43 => 12,
_ => 0,
}
}

/// Specialized indexer for whole-line month sorting (`-M` without `-k`).
pub(crate) fn rdx_index_month(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::Month, &[])
}

/// Packs a 4-bit month rank and exact order-preserving tie-break prefix into a single `u64`.
/// For non-blank known months (`m != 0`, leading byte `> 32`), encodes bit 59 = 1, the 3-bit ASCII
/// case pattern of bytes `0..3` in bits `56..58`, and zero-padded bytes `3..10` in bits `0..55`
/// (covering 10 full raw bytes). Blank-prefixed known months use bit 59 = 0 and `raw >> 5`
/// (since leading blank bytes are `<= 32 < 'A'`); unknown months (`m == 0`) use `raw >> 4`.
#[inline(always)]
pub(crate) fn rdx_pack_month_tie(data: &[u8], start: u64, len: u64, m: u64, raw: u64) -> u64 {
if m == 0 {
return raw >> 4u64;
}
let b0: u64 = raw >> 56u64;
if len >= 3 && b0 > 32 {
let case3: u64 = (((raw >> 61u64) & 1) << 2u64) | (((raw >> 53u64) & 1) << 1u64) | ((raw >> 45u64) & 1);
let tail7: u64 = if len > 3 && start <= u64::MAX.wrapping_sub(3) {
rdx_bytes_in(data, start.wrapping_add(3), len.wrapping_sub(3)) >> 8u64
} else {
0
};
return (m << 60u64) | 0x0800_0000_0000_0000 | (case3 << 56u64) | tail7;
}
(m << 60u64) | (raw >> 5u64)
}

/// Whole-line month indexer (`-M` without `-s`/`-u`) packing the 4-bit month rank and up to
/// 10 bytes of last-resort bytewise tie-break into the primary radix key.
pub(crate) fn rdx_index_month_tie(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 76, RdxKeyKind::MonthTie, &[])
}

/// Decodes 1-based field `field` (1..=4) for line `[start, hit)` from the already-loaded
/// 64-byte SIMD separator masks of the current and previous blocks.
#[inline(always)]
pub(crate) fn rdx_sep_field_mask(at: u64, start: u64, hit: u64, field: u64, prev_sm: u64, cur_sm: u64, has_prev: bool) -> Option<Span> {
if field == 0 || field > 4 || hit < start {
return None;
}
let len: u64 = hit.wrapping_sub(start);
if len == 0 {
return Some(Span { lo: start, hi: start });
}
if len >= 64 {
return None;
}
let raw: u64 = if start >= at {
let rel: u64 = start.wrapping_sub(at);
if rel >= 64 {
return None;
}
cur_sm.wrapping_shr(rel as u32)
} else if has_prev && at.wrapping_sub(start) < 64 {
let back: u64 = at.wrapping_sub(start);
prev_sm.wrapping_shr(64u64.wrapping_sub(back) as u32) | cur_sm.wrapping_shl(back as u32)
} else {
return None;
};
let m: u64 = raw & 1u64.wrapping_shl(len as u32).wrapping_sub(1);
if field == 1 {
return Some(Span { lo: start, hi: if m != 0 {
start.wrapping_add(m.trailing_zeros() as u64)
} else {
hit
} });
}
if field == 2 {
if m == 0 {
return Some(Span { lo: hit, hi: hit });
}
let lo: u64 = start.wrapping_add(m.trailing_zeros() as u64).wrapping_add(1);
let m2: u64 = m & m.wrapping_sub(1);
return Some(Span { lo, hi: if m2 != 0 {
start.wrapping_add(m2.trailing_zeros() as u64)
} else {
hit
} });
}
let m1: u64 = m & m.wrapping_sub(1);
if field == 3 {
if m1 == 0 {
return Some(Span { lo: hit, hi: hit });
}
let lo: u64 = start.wrapping_add(m1.trailing_zeros() as u64).wrapping_add(1);
let m2: u64 = m1 & m1.wrapping_sub(1);
return Some(Span { lo, hi: if m2 != 0 {
start.wrapping_add(m2.trailing_zeros() as u64)
} else {
hit
} });
}
let m2: u64 = m1 & m1.wrapping_sub(1);
if m2 == 0 {
return Some(Span { lo: hit, hi: hit });
}
let lo: u64 = start.wrapping_add(m2.trailing_zeros() as u64).wrapping_add(1);
let m3: u64 = m2 & m2.wrapping_sub(1);
Some(Span { lo, hi: if m3 != 0 {
start.wrapping_add(m3.trailing_zeros() as u64)
} else {
hit
} })
}

/// Specialized indexer for a single separator-delimited plain byte field (`-t, -kF,F`)
/// with stack-staged flush and inline 8-byte prefix loads.
pub(crate) fn rdx_index_sep_byte(data: &[u8], lo: u64, hi: u64, delim: u8, field: u64, sep: u8, rev_mask: u64, n: u64) -> Stripe {
if lo > hi || hi > u32::MAX as u64 || hi > data.len() as u64 {
return rdx_empty();
}
let cap: u64 = if n > hi.wrapping_sub(lo) {
hi.wrapping_sub(lo)
} else {
n
};
let mut rows = Vec::with_capacity(cap as usize);
let mut stage: [LineRec; 128] = [LineRec { key: 0, off: 0, len: 0 }; 128];
let mut sn: u64 = 0;
let mut out_pos: u64 = 0;
let mut nul_min: U8x32 = U8x32::splat(255);
let mut min: u64 = u64::MAX;
let mut max: u64 = 0;
let mut start: u64 = lo;
let mut at: u64 = lo;
if hi >= 72 {
let simd_end: u64 = hi.wrapping_sub(72);
if field == 1 {
let sep_splat: u64 = (sep as u64).wrapping_mul(0x0101_0101_0101_0101);
while at <= simd_end {
let w0_: &[_; 64] = rt::window(data, at);
let v0: U8x32 = U8x32::load(w0_, 0);
let v1: U8x32 = U8x32::load(w0_, 32);
nul_min = nul_min.min(v0.min(v1));
let mut mask: u64 = v0.eq(U8x32::splat(delim)).bitmask() as u64 | ((v1.eq(U8x32::splat(delim)).bitmask() as u64) << 32u64);
while mask != 0 {
let hit: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
let len: u64 = hit.wrapping_sub(start);
let w_le: u64 = load_u64_le(data, start);
let xs: u64 = w_le ^ sep_splat;
let sm: u64 = xs.wrapping_sub(0x0101_0101_0101_0101) & (xs ^ u64::MAX) & 0x8080_8080_8080_8080;
let raw: u64 = if sm != 0 {
let sp: u64 = sm.trailing_zeros() as u64 >> 3u64;
let slen: u64 = if sp < len {
sp
} else {
len
};
if slen == 0 {
0
} else {
w_le.swap_bytes() & u64::MAX.wrapping_shl(8u64.wrapping_sub(slen).wrapping_mul(8) as u32)
}
} else if len >= 8 {
w_le.swap_bytes()
} else if len == 0 {
0
} else {
w_le.swap_bytes() & u64::MAX.wrapping_shl(8u64.wrapping_sub(len).wrapping_mul(8) as u32)
};
let key: u64 = raw ^ rev_mask;
stage[sn as usize] = LineRec { key, off: start as u32, len: len as u32 };
sn = sn.wrapping_add(1);
if key < min {
min = key;
}
if key > max {
max = key;
}
start = hit.wrapping_add(1);
mask &= mask.wrapping_sub(1);
}
if sn >= 64 {
out_pos = rdx_index_flush(&mut rows, &stage, sn, out_pos, cap);
sn = 0;
}
at = at.wrapping_add(64);
}
} else {
let mut prev_sm: u64 = 0;
let mut has_prev: bool = false;
while at <= simd_end {
let w1_: &[_; 64] = rt::window(data, at);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
nul_min = nul_min.min(v0.min(v1));
let mut mask: u64 = v0.eq(U8x32::splat(delim)).bitmask() as u64 | ((v1.eq(U8x32::splat(delim)).bitmask() as u64) << 32u64);
let cur_sm: u64 = v0.eq(U8x32::splat(sep)).bitmask() as u64 | ((v1.eq(U8x32::splat(sep)).bitmask() as u64) << 32u64);
while mask != 0 {
let hit: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
let len: u64 = hit.wrapping_sub(start);
let sp = match rdx_sep_field_mask(at, start, hit, field, prev_sm, cur_sm, has_prev) {
Some(found) => found,
None => key_extract_sep_field(data, start, len, field, sep),
};
let slen: u64 = sp.hi.wrapping_sub(sp.lo);
let raw: u64 = if slen == 0 {
0
} else {
let w: u64 = load_u64_be(data, sp.lo);
if slen >= 8 {
w
} else {
w & u64::MAX.wrapping_shl(8u64.wrapping_sub(slen).wrapping_mul(8) as u32)
}
};
let key: u64 = raw ^ rev_mask;
stage[sn as usize] = LineRec { key, off: start as u32, len: len as u32 };
sn = sn.wrapping_add(1);
if key < min {
min = key;
}
if key > max {
max = key;
}
start = hit.wrapping_add(1);
mask &= mask.wrapping_sub(1);
}
if sn >= 64 {
out_pos = rdx_index_flush(&mut rows, &stage, sn, out_pos, cap);
sn = 0;
}
prev_sm = cur_sm;
has_prev = true;
at = at.wrapping_add(64);
}
}
}
if sn > 0 {
let _ = rdx_index_flush(&mut rows, &stage, sn, out_pos, cap);
}
let has_nul: bool = delim != 0 && (nul_min.eq(U8x32::splat(0u8)).any() || (at < hi && rt::bytes::find_byte(data, at, hi, 0) < hi));
let mut scan: u64 = if at > start {
at
} else {
start
};
while start < hi {
let hit: u64 = rt::bytes::find_byte(data, scan, hi, delim);
let len: u64 = hit.wrapping_sub(start);
let sp = key_extract_sep_field(data, start, len, field, sep);
let key: u64 = rdx_bytes_in(data, sp.lo, sp.hi.wrapping_sub(sp.lo)) ^ rev_mask;
rows.push(LineRec { key, off: start as u32, len: len as u32 });
if key < min {
min = key;
}
if key > max {
max = key;
}
start = hit.wrapping_add(1);
scan = start;
}
Stripe { rows, ends: Vec::new(), min, max, has_nul, all_le8: false }
}

/// Specialized indexer for a single separator-delimited numeric field (`-t, -kF,Fn`)
/// with stack-staged cold flush.
pub(crate) fn rdx_index_sep_num(data: &[u8], lo: u64, hi: u64, delim: u8, field: u64, sep: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::SepNum { field, sep }, &[])
}

/// Specialized indexer for a single blank-separated plain byte field (`-kF,F` without `-t`).
pub(crate) fn rdx_index_blank_byte(data: &[u8], lo: u64, hi: u64, delim: u8, field: u64, skip_blanks: bool, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::BlankByte { field, skip_blanks }, &[])
}

/// Fuse indexing and key extraction using a precomputed record count so the
/// caller never counts a stripe twice.
pub(crate) fn rdx_index_counted(data: &[u8], lo: u64, hi: u64, delim: u8, plan: Primary, n: u64) -> Stripe {
if lo > hi || hi > data.len() as u64 {
return rdx_empty();
}
let flags: KeyFlags = plan.spec.flags;
let rev_mask: u64 = if flags.reverse {
u64::MAX
} else {
0
};
if plan.plain {
return rdx_index_plain(data, lo, hi, delim, rev_mask, n);
}
if plan.whole {
if matches!(flags.mode, SortMode::Numeric) {
return rdx_index_num(data, lo, hi, delim, rev_mask, n);
}
if matches!(flags.mode, SortMode::GeneralNumeric) {
return rdx_index_general(data, lo, hi, delim, rev_mask, n);
}
if matches!(flags.mode, SortMode::HumanNumeric) {
return rdx_index_human(data, lo, hi, delim, rev_mask, flags.ignore_case, n);
}
if matches!(flags.mode, SortMode::Month) {
if plan.tie_month {
return rdx_index_month_tie(data, lo, hi, delim, rev_mask, n);
}
return rdx_index_month(data, lo, hi, delim, rev_mask, n);
}
if matches!(flags.mode, SortMode::Version) && !flags.ignore_blanks_start && !types_has_text_mods(flags) {
return rdx_index_version(data, lo, hi, delim, rev_mask, n);
}
if matches!(flags.mode, SortMode::Byte) && flags.ignore_blanks_start && !flags.dictionary && !flags.ignore_nonprinting {
return rdx_index_blank_lead(data, lo, hi, delim, rev_mask, flags.ignore_case, n);
}
if matches!(flags.mode, SortMode::Byte) && !flags.ignore_blanks_start {
if !flags.dictionary && !flags.ignore_nonprinting {
return rdx_index_fold(data, lo, hi, delim, rev_mask, n);
}
if flags.dictionary {
return rdx_index_dict(data, lo, hi, delim, rev_mask, flags.ignore_case, n);
}
return rdx_index_print(data, lo, hi, delim, rev_mask, flags.ignore_case, n);
}
}
if let Some(sep) = plan.sep && plan.sep_field {
if matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags) {
return rdx_index_sep_byte(data, lo, hi, delim, plan.spec.start_field, sep, rev_mask, n);
}
if matches!(flags.mode, SortMode::Numeric) {
return rdx_index_sep_num(data, lo, hi, delim, plan.spec.start_field, sep, rev_mask, n);
}
}
if key_simple_blank_field(plan.spec, plan.sep) && matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags) {
return rdx_index_blank_byte(data, lo, hi, delim, plan.spec.start_field, flags.ignore_blanks_start, rev_mask, n);
}
let mut rows = Vec::with_capacity(n as usize);
let mut filter_buf: Bytes = Bytes::new();
let mut nul_min: U8x32 = U8x32::splat(255);
let mut min: u64 = u64::MAX;
let mut max: u64 = 0;
let mut start: u64 = lo;
let mut at: u64 = lo;
while hi.wrapping_sub(at) >= 64 {
let w2_: &[_; 64] = rt::window(data, at);
let v0: U8x32 = U8x32::load(w2_, 0);
let v1: U8x32 = U8x32::load(w2_, 32);
nul_min = nul_min.min(v0.min(v1));
let mut mask: u64 = v0.eq(U8x32::splat(delim)).bitmask() as u64 | ((v1.eq(U8x32::splat(delim)).bitmask() as u64) << 32u64);
while mask != 0 {
let hit = at.wrapping_add(mask.trailing_zeros() as u64);
let r = rdx_record(data, start, hit, plan, &mut filter_buf);
rows.push(r);
if r.key < min {
min = r.key;
}
if r.key > max {
max = r.key;
}
start = hit.wrapping_add(1);
mask &= mask.wrapping_sub(1);
}
at = at.wrapping_add(64);
}
let has_nul: bool = delim != 0 && (nul_min.eq(U8x32::splat(0u8)).any() || (at < hi && rt::bytes::find_byte(data, at, hi, 0) < hi));
let mut scan = if at > start {
at
} else {
start
};
while start < hi {
let hit = rt::bytes::find_byte(data, scan, hi, delim);
let r = rdx_record(data, start, hit, plan, &mut filter_buf);
rows.push(r);
if r.key < min {
min = r.key;
}
if r.key > max {
max = r.key;
}
start = hit.wrapping_add(1);
scan = start;
}
Stripe { rows, ends: Vec::new(), min, max, has_nul, all_le8: false }
}

/// Normalize to the actual range, so e.g. signed numbers straddling zero do
/// not split into just two giant buckets on their sign bit.
#[inline(always)]
pub(crate) fn rdx_shift(min: u64, max: u64) -> u64 {
let zeroes = max.wrapping_sub(min).leading_zeros() as u64;
if zeroes < 56 {
56u64.wrapping_sub(zeroes)
} else {
0
}
}

/// One stable MSD digit. `ends[b]..ends[b+1]` is the output for bucket b.
/// Count into the next slot, turn counts into starts, then advance those
/// starts as the scatter runs, leaving the boundaries ready for the caller.
pub(crate) fn rdx_distribute(src: &[LineRec], dst: &mut [LineRec], ends: &mut [u64], base: u64, shift: u64) {
assert!(ends.len() >= 257 && dst.len() >= src.len());
for i in 0..src.len() as u64 {
let b = src[i as usize].key.wrapping_sub(base).wrapping_shr(shift as u32) & 255;
ends[b.wrapping_add(1) as usize] = ends[b.wrapping_add(1) as usize].wrapping_add(1);
}
let mut at: u64 = 0;
for i in 1u64..257 {
let n = ends[i as usize];
ends[i as usize] = at;
at = at.wrapping_add(n);
}
for i in 0..src.len() as u64 {
let r = src[i as usize];
let b = 1u64.wrapping_add((r.key.wrapping_sub(base).wrapping_shr(shift as u32) & 255));
let pos = ends[b as usize];
ends[b as usize] = pos.wrapping_add(1);
dst[pos as usize] = r;
}
}
