//! `apps/bsort/radix/index.blood`.
use crate::*;

/// Cold overflow fallback for `rdx_index_flush` when a direct caller supplied a capacity
/// hint `n` smaller than the actual record count in `data[lo..hi]`.
#[cold]
pub(crate) fn rdx_push_batch_slow(rows: &mut Vec<LineRec>, buf: &[LineRec], cnt: u64) {
let lim: u64 = if cnt < buf.len() as u64 {
cnt
} else {
buf.len() as u64
};
for k in 0u64..lim {
rows.push(buf[k as usize]);
}
}

/// Flushes `cnt` staged `LineRec` entries into `rows` via one bulk copy when pre-allocated
/// capacity suffices, keeping `buf_grow_val` out of hot SIMD indexing loops.
#[inline(always)]
pub(crate) fn rdx_index_flush(rows: &mut Vec<LineRec>, buf: &[LineRec], cnt: u64, out_pos: u64, cap: u64) -> u64 {
let used: u64 = rows.len() as u64;
if cnt == 0 || cnt > buf.len() as u64 {
return used;
}
if out_pos == used && out_pos <= cap && cnt <= cap.wrapping_sub(out_pos) && used <= u64::MAX.wrapping_sub(cnt) {
buf_reserve(rows, cnt);
rt::bytes::buf_copy(rows, used, buf, 0, cnt);
return used.wrapping_add(cnt);
}
rdx_push_batch_slow(rows, buf, cnt);
rows.len() as u64
}

/// Call-free specialized indexer for plain whole-line byte sorting with lane-min NUL tracking
/// and stack-staged bulk flush (eliminates per-line `Vec.push` / `rdx_bytes_tail` calls and YMM spills).
pub(crate) fn rdx_index_plain(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 72, RdxKeyKind::Plain, &[])
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RdxStripeRange {
pub(crate) lo: u64,
pub(crate) hi: u64,
pub(crate) delim: u8,
pub(crate) rev_mask: u64,
pub(crate) n: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RdxKeyKind {
Plain,
BlankLead(bool),
Fold,
Dict(bool),
Version,
Num,
Lut,
Print(bool),
General,
Human(bool),
Month,
MonthTie,
SepNum { field: u64, sep: u8 },
BlankByte { field: u64, skip_blanks: bool },
}

#[inline(always)]
pub(crate) fn rdx_key_of(data: &[u8], start: u64, hit: u64, kind: RdxKeyKind, lut: &[u8], is_tail: bool) -> u64 {
let len: u64 = hit.wrapping_sub(start);
match kind {
RdxKeyKind::BlankLead(fold) => {
let mut s: u64 = start;
while s < hit && key_is_blank(data[s as usize]) {
s = s.wrapping_add(1);
}
let raw: u64 = rdx_bytes_in(data, s, hit.wrapping_sub(s));
if fold {
rdx_fold_u64(raw)
} else {
raw
}
},
RdxKeyKind::Plain | RdxKeyKind::Fold => {
let raw: u64 = if is_tail {
rdx_bytes_in(data, start, len)
} else if len == 0 {
0
} else {
let w: u64 = load_u64_be(data, start);
if len >= 8 {
w
} else {
w & u64::MAX.wrapping_shl(8u64.wrapping_sub(len).wrapping_mul(8) as u32)
}
};
if matches!(kind, RdxKeyKind::Fold) {
rdx_fold_u64(raw)
} else {
raw
}
},
RdxKeyKind::Dict(fold) => if is_tail {
rdx_text_lut_0(&data[start as usize..hit as usize], lut)
} else {
let lv: U8x32 = U8x32::load(data, start as usize);
let lo_let: U8x32 = lv | U8x32::splat(32u8);
let dm_raw: u32 = (lv.in_range(b'0', b'9') | lo_let.in_range(b'a', b'z') | lv.eq(U8x32::splat(b' ')) | lv.eq(U8x32::splat(b'\t')) | lv.eq(U8x32::splat(b'\n'))).bitmask();
let lm: u32 = if len < 32 {
dm_raw & 1u32.wrapping_shl(len as u32).wrapping_sub(1)
} else {
dm_raw
};
let raw: u64 = if (lm & 0xFF) == 0xFF {
load_u64_be(data, start)
} else {
let mut kw: u64 = 0;
let mut pos: u64 = 0;
let mut mi: u32 = lm;
while mi != 0 && pos < 8 {
kw = (kw << 8u64) | data[start.wrapping_add(mi.trailing_zeros() as u32 as u64) as usize] as u64;
pos = pos.wrapping_add(1);
mi &= mi.wrapping_sub(1);
}
if pos == 8 {
kw
} else if len <= 32 {
if pos > 0 {
kw.wrapping_shl(8u64.wrapping_sub(pos).wrapping_mul(8) as u32)
} else {
0
}
} else {
rdx_text_lut_0(&data[start as usize..hit as usize], &KEY_LUT_DICT)
}
};
if fold {
rdx_fold_u64(raw)
} else {
raw
}
},
RdxKeyKind::Version => rdx_version_0(&data[start as usize..hit as usize]),
RdxKeyKind::Num => if is_tail {
rdx_number_fast(&data[start as usize..hit as usize])
} else {
rdx_number_fast_at(data, start, hit)
},
RdxKeyKind::Lut => rdx_text_lut_0(&data[start as usize..hit as usize], lut),
RdxKeyKind::Print(fold) => if !is_tail && len >= 8 {
let w: u64 = load_u64_be(data, start);
if key_is_all_print_u64(w) {
if fold {
rdx_fold_u64(w)
} else {
w
}
} else if fold {
rdx_text_lut_0(&data[start as usize..hit as usize], std::hint::black_box(&KEY_LUT_PRINT_FOLD))
} else {
rdx_text_lut_0(&data[start as usize..hit as usize], std::hint::black_box(&KEY_LUT_PRINT))
}
} else if fold {
rdx_text_lut_0(&data[start as usize..hit as usize], std::hint::black_box(&KEY_LUT_PRINT_FOLD))
} else {
rdx_text_lut_0(&data[start as usize..hit as usize], std::hint::black_box(&KEY_LUT_PRINT))
},
RdxKeyKind::General => cmp_general_key(&data[start as usize..hit as usize]).hi,
RdxKeyKind::Human(fold) => rdx_human_key(&data[start as usize..hit as usize], fold),
RdxKeyKind::Month => if !is_tail && len >= 4 && data[start as usize] > 32 {
let w32: u64 = (load_u32_le(data, start) as u64).swap_bytes() >> 40u64;
rdx_month_from_top3(w32)
} else {
cmp_month_val(&data[start as usize..hit as usize]) as u64
},
RdxKeyKind::MonthTie => if is_tail {
let m: u64 = cmp_month_val(&data[start as usize..hit as usize]) as u64;
rdx_pack_month_tie(data, start, len, m, rdx_bytes_in(data, start, len))
} else {
let w: u64 = load_u64_be(data, start);
let raw: u64 = if len >= 8 {
w
} else if len == 0 {
0
} else {
w & u64::MAX.wrapping_shl(8u64.wrapping_sub(len).wrapping_mul(8) as u32)
};
let m: u64 = if len >= 3 && ((w >> 56u64) > 32) {
rdx_month_from_top3(raw >> 40u64)
} else {
cmp_month_val(&data[start as usize..hit as usize]) as u64
};
rdx_pack_month_tie(data, start, len, m, raw)
},
RdxKeyKind::SepNum { field, sep } => {
let sp = key_extract_sep_field(data, start, len, field, sep);
if is_tail {
rdx_number_fast(&data[sp.lo as usize..sp.hi as usize])
} else {
rdx_number_fast_at(data, sp.lo, sp.hi)
}
},
RdxKeyKind::BlankByte { field, skip_blanks } => {
let sp = key_extract_blank_field(data, start, len, field, skip_blanks);
rdx_bytes_in(data, sp.lo, sp.hi.wrapping_sub(sp.lo))
},
}
}

/// Shared 64-byte SIMD delimiter scanner and 128-slot stack-staged stripe indexer across `bsort`.
#[inline(always)]
pub(crate) fn rdx_index_scan(data: &[u8], range: RdxStripeRange, pad: u64, kind: RdxKeyKind, lut: &[u8]) -> Stripe {
let lo: u64 = range.lo;
let hi: u64 = range.hi;
let delim: u8 = range.delim;
let rev_mask: u64 = range.rev_mask;
if lo > hi || hi > u32::MAX as u64 || hi > data.len() as u64 {
return rdx_empty();
}
let cap: u64 = if range.n > hi.wrapping_sub(lo) {
hi.wrapping_sub(lo)
} else {
range.n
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
if hi >= pad {
let simd_end: u64 = hi.wrapping_sub(pad);
while at <= simd_end {
let w0_: &[_; 64] = rt::window(data, at);
let v0: U8x32 = U8x32::load(w0_, 0);
let v1: U8x32 = U8x32::load(w0_, 32);
if delim != 0 {
nul_min = nul_min.min(v0.min(v1));
}
let mut mask: u64 = v0.eq(U8x32::splat(delim)).bitmask() as u64 | ((v1.eq(U8x32::splat(delim)).bitmask() as u64) << 32u64);
while mask != 0 {
let hit: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
let key: u64 = rdx_key_of(data, start, hit, kind, lut, false) ^ rev_mask;
stage[sn as usize] = LineRec { key, off: start as u32, len: hit.wrapping_sub(start) as u32 };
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
let key: u64 = rdx_key_of(data, start, hit, kind, lut, true) ^ rev_mask;
rows.push(LineRec { key, off: start as u32, len: hit.wrapping_sub(start) as u32 });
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

/// Specialized indexer for whole-line byte sorting ignoring leading blanks (`-b`, optional `-f`).
pub(crate) fn rdx_index_blank_lead(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, fold: bool, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::BlankLead(fold), &[])
}

/// Specialized indexer for whole-line ASCII case-folded byte sorting (`-f` without `-d`/`-i`/`-b`).
pub(crate) fn rdx_index_fold(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 72, RdxKeyKind::Fold, &[])
}

/// Specialized indexer for whole-line version sorting (`-V` without `-k`/`-d`/`-i`/`-b`).
pub(crate) fn rdx_index_version(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::Version, &[])
}

/// Specialized indexer for whole-line numeric sorting (`-n` without `-k`).
pub(crate) fn rdx_index_num(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::Num, &[])
}

/// Specialized indexer for whole-line filtered/folded byte sorting (`-d`/`-i` without `-b`/`-k`).
pub(crate) fn rdx_index_lut(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64, lut: &[u8]) -> Stripe {
if lut.len() < 256 {
return rdx_empty();
}
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::Lut, lut)
}

/// AVX2 dictionary-order indexer (`-d`, optional `-f`) that computes a 32-byte kept-byte bitmask
/// at each line start (no `prev_dmask` carry spills) and packs up to 8 kept bytes via `tzcnt`,
/// avoiding scalar LUT loops and `vpinsrb` auto-vectorization.
pub(crate) fn rdx_index_dict(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, fold: bool, n: u64) -> Stripe {
let lut: &[u8] = if fold {
&KEY_LUT_DICT_FOLD[..]
} else {
&KEY_LUT_DICT[..]
};
if hi < 96 || lo > hi.wrapping_sub(96) {
return rdx_index_lut(data, lo, hi, delim, rev_mask, n, lut);
}
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 96, RdxKeyKind::Dict(fold), lut)
}

/// Specialized indexer for whole-line `-i` (optional `-f`) with SWAR all-printable 8-byte fast path.
pub(crate) fn rdx_index_print(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, fold: bool, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 72, RdxKeyKind::Print(fold), &[])
}

/// Specialized indexer for whole-line general-numeric sorting (`-g` without `-k`).
pub(crate) fn rdx_index_general(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::General, &[])
}

/// Specialized indexer for whole-line human-numeric sorting (`-h` without `-k`).
pub(crate) fn rdx_index_human(data: &[u8], lo: u64, hi: u64, delim: u8, rev_mask: u64, fold: bool, n: u64) -> Stripe {
rdx_index_scan(data, RdxStripeRange { lo, hi, delim, rev_mask, n }, 64, RdxKeyKind::Human(fold), &[])
}
