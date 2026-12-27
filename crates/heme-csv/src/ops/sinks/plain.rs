//! `apps/bcsv/ops/sinks/plain.blood`.
use crate::*;

#[inline(always)]
pub(crate) fn nth_set_bit(mask_in: u64, k1: u64) -> u64 {
let mut m = mask_in;
let mut r = k1.wrapping_sub(1);
while r > 0 {
m = m & m.wrapping_sub(1);
r = r.wrapping_sub(1);
}
m.trailing_zeros() as u64 & 63
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SlicePlainSpan {
pub(crate) copy_from: u64,
pub(crate) copy_to: u64,
pub(crate) rows: u64,
}

/// Locate the byte span `[copy_from..copy_to]` covering rows `[skip..skip + take)` inside a
/// quote-free LF-terminated prefix `data[0..end]`; returns `rows: 0u64` on the `end_row == skip` early exit.
pub(crate) fn scan_slice_plain_lf(data: &[u8], end: u64, skip: u64, take: Option<u64>) -> SlicePlainSpan {
let has_cap: bool = matches!(take, Some(_));
let end_row: u64 = match take {
None => u64::MAX,
Some(n) => if n > u64::MAX.wrapping_sub(skip) {
u64::MAX
} else {
skip.wrapping_add(n)
},
};
if has_cap && end_row == skip {
return SlicePlainSpan { copy_from: 0, copy_to: 0, rows: 0 };
}
let mut copy_from: u64 = if skip == 0 {
0
} else {
end
};
let mut copy_to: u64 = end;
let mut rows: u64 = 0;
let mut at: u64 = 0;
let vnl = U8x32::splat(10);
while end.wrapping_sub(at) >= 64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let m0 = U8x32::load(w0_, 0).eq(vnl).bitmask() as u64;
let m1 = U8x32::load(w0_, 32).eq(vnl).bitmask() as u64;
let nl = m0 | (m1 << 32u64);
let cnt = nl.count_ones() as u64;
if cnt > 0 {
if skip > rows && skip <= rows.wrapping_add(cnt) {
copy_from = at.wrapping_add(nth_set_bit(nl, skip.wrapping_sub(rows))).wrapping_add(1);
}
if has_cap && end_row > rows && end_row <= rows.wrapping_add(cnt) {
copy_to = at.wrapping_add(nth_set_bit(nl, end_row.wrapping_sub(rows))).wrapping_add(1);
}
rows = rows.wrapping_add(cnt);
}
at = at.wrapping_add(64);
}
while at < end {
if data[at as usize] == 10 {
rows = rows.wrapping_add(1);
if rows == skip {
copy_from = at.wrapping_add(1);
}
if has_cap && rows == end_row {
copy_to = at.wrapping_add(1);
}
}
at = at.wrapping_add(1);
}
SlicePlainSpan { copy_from, copy_to, rows }
}

/// Verify every CR bit in `cr0`/`cr1` immediately precedes an LF in `lf` (or `data[next]`).
#[inline(always)]
pub(crate) fn crlf_mask_ok(data: &[u8], end: u64, next: u64, cr0: u32, cr1: u32, lf: u64) -> bool {
let cr_m = cr0 as u64 | ((cr1 as u64) << 32u64);
if ((cr_m & 0x7fff_ffff_ffff_ffff) & !(lf >> 1u64)) != 0 {
return false;
}
(cr_m >> 63u64) == 0 || (next < end && data[next as usize] == 10)
}

/// Append `data[from..to]` (guaranteed CRLF-only by caller) into `out`, stripping every CR
/// and replacing `delim` with `rep` when `delim != rep`.
pub(crate) fn append_plain_crlf_mapped(out: &mut Out, data: &[u8], from: u64, to: u64, delim: u8, rep: u8) {
if to <= from || to > data.len() as u64 {
return;
}
let n: u64 = to.wrapping_sub(from);
let base_out: u64 = out.len;
out.ensure(n);
let dst = &mut out.b[base_out as usize..base_out.wrapping_add(n) as usize];
let mut wp: u64 = 0;
let mut at: u64 = from;
let map_d: bool = delim != rep;
let vd = U8x32::splat(delim);
let vr = U8x32::splat(rep);
let vcr = U8x32::splat(13);
while to.wrapping_sub(at) >= 64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w1_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w1_, 0);
let v1 = U8x32::load(w1_, 32);
let cr = v0.eq(vcr).bitmask() as u64 | ((v1.eq(vcr).bitmask() as u64) << 32u64);
let o0 = if map_d {
v0.eq(vd).select(vr, v0)
} else {
v0
};
let o1 = if map_d {
v1.eq(vd).select(vr, v1)
} else {
v1
};
o0.store(dst, wp as usize);
o1.store(dst, wp.wrapping_add(32) as usize);
if cr == 0 {
wp = wp.wrapping_add(64);
} else {
let r = cr.trailing_zeros() as u64 & 63;
if (cr & cr.wrapping_sub(1)) == 0 {
let tail = 63u64.wrapping_sub(r);
if tail >= 32 {
let a = U8x32::load(dst, wp.wrapping_add(r).wrapping_add(1) as usize);
a.store(dst, wp.wrapping_add(r) as usize);
o1.store(dst, wp.wrapping_add(31) as usize);
} else if tail >= 16 {
let a = U8x16::load(dst, wp.wrapping_add(r).wrapping_add(1) as usize);
let b = U8x16::load(dst, wp.wrapping_add(48) as usize);
a.store(dst, wp.wrapping_add(r) as usize);
b.store(dst, wp.wrapping_add(47) as usize);
} else if tail >= 8 {
let a = load_u64_le(dst, wp.wrapping_add(r).wrapping_add(1));
let b = load_u64_le(dst, wp.wrapping_add(56));
store_u64_le(dst, wp.wrapping_add(r), a);
store_u64_le(dst, wp.wrapping_add(55), b);
} else {
let mut j = r;
while j < 63 {
dst[wp.wrapping_add(j) as usize] = dst[wp.wrapping_add(j).wrapping_add(1) as usize];
j = j.wrapping_add(1);
}
}
wp = wp.wrapping_add(63);
} else {
let mut out_p = wp.wrapping_add(r);
let mut j = r.wrapping_add(1);
while j < 64 {
let b = dst[wp.wrapping_add(j) as usize];
if b != 13 {
dst[out_p as usize] = b;
out_p = out_p.wrapping_add(1);
}
j = j.wrapping_add(1);
}
wp = out_p;
}
}
at = at.wrapping_add(64);
}
while at < to {
let b = data[at as usize];
if b != 13 {
dst[wp as usize] = if map_d && b == delim {
rep
} else {
b
};
wp = wp.wrapping_add(1);
}
at = at.wrapping_add(1);
}
out.len = base_out.wrapping_add(wp);
}

/// Advance `(col, fstart)` past `d` and capture target column `target` if it ends in `d`.
/// Returns `fend + 1` (so `0` means target did not fall in `d`), updating `col`, `fstart`, and `hit_start`.
#[inline(always)]
pub(crate) fn scan_target_delims(base: u64, d: u64, target: u64, col: &mut u64, fstart: &mut u64, hit_start: &mut u64) -> u64 {
let d_cnt = d.count_ones() as u64;
let end_col = (*col).wrapping_add(d_cnt);
let mut res: u64 = 0;
if target >= *col && target < end_col {
let mut rem_s = target.wrapping_sub(*col);
let mut dd = d;
let mut hs = *fstart;
while rem_s > 0 {
hs = base.wrapping_add((dd.trailing_zeros() as u64 & 63)).wrapping_add(1);
dd = dd & dd.wrapping_sub(1);
rem_s = rem_s.wrapping_sub(1);
}
*hit_start = hs;
res = base.wrapping_add((dd.trailing_zeros() as u64 & 63)).wrapping_add(1);
}
*col = end_col;
*fstart = base.wrapping_add(64).wrapping_sub(d.leading_zeros() as u64);
res
}

#[inline(always)]
pub(crate) fn select_plain_delims(reordered: bool, data: &[u8], base: u64, d: u64, delim: u8, cols: &[u64], ncols: u64, slots: &mut Vec<heme_csv_lib::FieldSpan>, dst: &mut [u8], pos: &mut u64, dlim: u64, dlim64: u64, col: &mut u64, fstart: &mut u64, emitted: &mut u64, want: &mut u64, first_empty: &mut bool) -> bool {
let end_col = (*col).wrapping_add(d.count_ones() as u64);
if *emitted < ncols && *want < end_col {
let mut dd = d;
while dd != 0 {
let stop = base.wrapping_add((dd.trailing_zeros() as u64 & 63));
dd = dd & dd.wrapping_sub(1);
if *col == *want {
if !reordered {
let Some(np) = select_plain_emit_field(dst, *pos, dlim, dlim64, data, *fstart, stop.wrapping_sub(*fstart), delim, *emitted, ncols, first_empty) else {
return false;
};
*pos = np;
} else {
slots[*emitted as usize] = heme_csv_lib::FieldSpan { start: *fstart, end: stop, quoting: heme_csv_lib::Quoting::Plain };
}
*emitted = (*emitted).wrapping_add(1);
*col = (*col).wrapping_add(1);
*fstart = stop.wrapping_add(1);
if *emitted >= ncols {
break;
}
*want = cols[*emitted as usize];
if *want >= end_col {
break;
}
} else {
*col = (*col).wrapping_add(1);
*fstart = stop.wrapping_add(1);
}
}
if dd != 0 {
*fstart = base.wrapping_add(64).wrapping_sub(dd.leading_zeros() as u64);
}
*col = end_col;
} else {
*col = end_col;
*fstart = base.wrapping_add(64).wrapping_sub(d.leading_zeros() as u64);
}
true
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SelectPlainStep {
pub(crate) next: u64,
pub(crate) rows: u64,
pub(crate) pos: u64,
}

#[cold]
pub(crate) fn select_plain_emit_field_slow(dst: &mut [u8], pos_in: u64, dlim: u64, data: &[u8], fstart: u64, flen: u64, delim: u8, emitted: u64, ncols: u64, first_empty: &mut bool) -> Option<u64> {
let mut pos = pos_in;
let pfx: u64 = if emitted > 0 {
1
} else {
0
};
let room = dlim.wrapping_sub(pos);
if pfx > room || flen > room.wrapping_sub(pfx) {
return None;
}
if emitted > 0 {
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
}
if ncols == 1 && flen == 0 {
*first_empty = true;
}
if flen > 0 {
pos = copy_into(dst, pos, data, fstart, flen);
}
Some(pos)
}

#[inline(always)]
pub(crate) fn select_plain_emit_field(dst: &mut [u8], pos_in: u64, dlim: u64, dlim64: u64, data: &[u8], fstart: u64, flen: u64, delim: u8, emitted: u64, ncols: u64, first_empty: &mut bool) -> Option<u64> {
if flen <= 32 && pos_in <= dlim64 {
let mut pos = pos_in;
if emitted > 0 {
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
}
if ncols == 1 && flen == 0 {
*first_empty = true;
}
json_copy_wild32(dst, pos, data, fstart);
return Some(pos.wrapping_add(flen));
}
select_plain_emit_field_slow(dst, pos_in, dlim, data, fstart, flen, delim, emitted, ncols, first_empty)
}

#[cold]
pub(crate) fn select_plain_finish_row_slow(dst: &mut [u8], pos_in: u64, dlim: u64, delim: u8, q: u8, emitted: u64, ncols: u64, first_empty: bool) -> Option<u64> {
if ncols == 1 {
if (emitted != 0 && !first_empty) || dlim.wrapping_sub(pos_in) < 3 {
return None;
}
dst[pos_in as usize] = q;
dst[pos_in.wrapping_add(1) as usize] = q;
dst[pos_in.wrapping_add(2) as usize] = 10;
return Some(pos_in.wrapping_add(3));
}
let pad: u64 = if emitted == 0 {
ncols.wrapping_sub(1)
} else {
ncols.wrapping_sub(emitted)
};
if dlim.wrapping_sub(pos_in) < pad.wrapping_add(1) {
return None;
}
let mut p: u64 = 0;
while p < pad {
dst[pos_in.wrapping_add(p) as usize] = delim;
p = p.wrapping_add(1);
}
dst[pos_in.wrapping_add(pad) as usize] = 10;
Some(pos_in.wrapping_add(pad).wrapping_add(1))
}

#[inline(always)]
pub(crate) fn select_plain_finish_row(dst: &mut [u8], pos_in: u64, dlim: u64, delim: u8, q: u8, emitted: u64, ncols: u64, first_empty: bool) -> Option<u64> {
if emitted == ncols && !first_empty && pos_in < dlim {
dst[pos_in as usize] = 10;
return Some(pos_in.wrapping_add(1));
}
select_plain_finish_row_slow(dst, pos_in, dlim, delim, q, emitted, ncols, first_empty)
}

#[inline]
pub(crate) fn select_reordered_emit_row(data: &[u8], delim: u8, remap: &[u64], slots: &Vec<heme_csv_lib::FieldSpan>, next_ui: u64, fast32: bool, dst: &mut [u8], pos_in: u64, dlim: u64, dlim64: u64) -> Option<u64> {
let mut pos = pos_in;
for i in 0..remap.len() as u64 {
let sl = remap[i as usize];
if sl < next_ui {
let sp = slots[sl as usize];
let flen = sp.end.wrapping_sub(sp.start);
if fast32 && flen <= 32 && pos <= dlim64 {
if i > 0 {
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
}
json_copy_wild32(dst, pos, data, sp.start);
pos = pos.wrapping_add(flen);
} else {
let pfx: u64 = if i > 0 {
1
} else {
0
};
let room = dlim.wrapping_sub(pos);
if pfx > room || flen > room.wrapping_sub(pfx) {
return None;
}
if i > 0 {
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
}
if flen > 0 {
pos = copy_into(dst, pos, data, sp.start, flen);
}
}
} else if i > 0 {
if pos >= dlim {
return None;
}
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
}
}
if pos >= dlim {
return None;
}
dst[pos as usize] = 10;
Some(pos.wrapping_add(1))
}

#[inline]
pub(crate) fn select_plain_flush_row(reordered: bool, fast32: bool, data: &[u8], row_start: u64, nl_pos: u64, fstart: u64, delim: u8, q: u8, strip_cr: bool, target_len: u64, remap: &[u64], slots: &mut Vec<heme_csv_lib::FieldSpan>, col: u64, emitted_in: u64, want: u64, first_empty_in: bool, dst: &mut [u8], pos_in: u64, dlim: u64, dlim64: u64) -> Option<u64> {
let mut pos = pos_in;
let mut emitted = emitted_in;
let mut first_empty = first_empty_in;
let rstop = if strip_cr && nl_pos > row_start && data[nl_pos.wrapping_sub(1) as usize] == 13 {
nl_pos.wrapping_sub(1)
} else {
nl_pos
};
if !reordered {
if row_start < rstop && emitted < target_len && col == want {
let flen = rstop.wrapping_sub(fstart);
let np_opt = if fast32 {
select_plain_emit_field(dst, pos, dlim, dlim64, data, fstart, flen, delim, emitted, target_len, &mut first_empty)
} else {
select_plain_emit_field_slow(dst, pos, dlim, data, fstart, flen, delim, emitted, target_len, &mut first_empty)
};
let Some(np) = np_opt else {
return None;
};
pos = np;
emitted = emitted.wrapping_add(1);
}
select_plain_finish_row(dst, pos, dlim, delim, q, emitted, target_len, first_empty)
} else {
if row_start < rstop && emitted < target_len && col == want {
slots[emitted as usize] = heme_csv_lib::FieldSpan { start: fstart, end: rstop, quoting: heme_csv_lib::Quoting::Plain };
emitted = emitted.wrapping_add(1);
}
select_reordered_emit_row(data, delim, remap, slots, emitted, fast32, dst, pos, dlim, dlim64)
}
}

pub(crate) fn emit_select_plain_core(reordered: bool, data: &[u8], from: u64, end: u64, delim: u8, q: u8, strip_cr: bool, cols: &[u64], remap: &[u64], slots: &mut Vec<heme_csv_lib::FieldSpan>, out: &mut Out) -> SelectPlainStep {
let target_len: u64 = cols.len() as u64;
let dlim: u64 = out.b.len() as u64;
let dst = &mut out.b[..dlim as usize];
let mut pos: u64 = out.len;
if target_len == 0 || (reordered && remap.is_empty()) {
return SelectPlainStep { next: from, rows: 0, pos };
}
let dlim64: u64 = if dlim >= 64 {
dlim.wrapping_sub(64)
} else {
0
};
let end96: u64 = if end >= 96 {
end.wrapping_sub(96)
} else {
0
};
let mut row_start: u64 = from;
let mut row_out_start: u64 = pos;
let mut fstart: u64 = from;
let mut col: u64 = 0;
let mut emitted: u64 = 0;
let mut first_empty: bool = false;
let mut want: u64 = cols[0];
let mut rows: u64 = 0;
let mut base: u64 = from;
let vd = U8x32::splat(delim);
let vnl = U8x32::splat(10);
if end >= 96 && dlim >= 64 {
while base <= end96 {
let w = &data[base as usize..base.wrapping_add(64) as usize];
let w2_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w2_, 0);
let v1 = U8x32::load(w2_, 32);
let mut nl = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
let mut d_all = v0.eq(vd).bitmask() as u64 | ((v1.eq(vd).bitmask() as u64) << 32u64);
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = nl & nl.wrapping_sub(1);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let d = d_all & before;
d_all = d_all & !before;
if d != 0 {
if !select_plain_delims(reordered, data, base, d, delim, cols, target_len, slots, dst, &mut pos, dlim, dlim64, &mut col, &mut fstart, &mut emitted, &mut want, &mut first_empty) {
return SelectPlainStep { next: row_start, rows, pos: row_out_start };
}
}
let nl_pos = base.wrapping_add(ebit);
let Some(np) = select_plain_flush_row(reordered, true, data, row_start, nl_pos, fstart, delim, q, strip_cr, target_len, remap, slots, col, emitted, want, first_empty, dst, pos, dlim, dlim64) else {
return SelectPlainStep { next: row_start, rows, pos: row_out_start };
};
pos = np;
rows = rows.wrapping_add(1);
row_start = nl_pos.wrapping_add(1);
row_out_start = pos;
fstart = row_start;
col = 0;
emitted = 0;
first_empty = false;
want = cols[0];
}
if d_all != 0 {
if !select_plain_delims(reordered, data, base, d_all, delim, cols, target_len, slots, dst, &mut pos, dlim, dlim64, &mut col, &mut fstart, &mut emitted, &mut want, &mut first_empty) {
return SelectPlainStep { next: row_start, rows, pos: row_out_start };
}
}
base = base.wrapping_add(64);
}
}
while base < end {
let b = data[base as usize];
if b == delim {
if emitted < target_len && col == want {
if !reordered {
let Some(np) = select_plain_emit_field_slow(dst, pos, dlim, data, fstart, base.wrapping_sub(fstart), delim, emitted, target_len, &mut first_empty) else {
return SelectPlainStep { next: row_start, rows, pos: row_out_start };
};
pos = np;
} else {
slots[emitted as usize] = heme_csv_lib::FieldSpan { start: fstart, end: base, quoting: heme_csv_lib::Quoting::Plain };
}
emitted = emitted.wrapping_add(1);
if emitted < target_len {
want = cols[emitted as usize];
}
}
col = col.wrapping_add(1);
fstart = base.wrapping_add(1);
} else if b == 10 {
let Some(np) = select_plain_flush_row(reordered, false, data, row_start, base, fstart, delim, q, strip_cr, target_len, remap, slots, col, emitted, want, first_empty, dst, pos, dlim, dlim64) else {
return SelectPlainStep { next: row_start, rows, pos: row_out_start };
};
pos = np;
rows = rows.wrapping_add(1);
row_start = base.wrapping_add(1);
row_out_start = pos;
fstart = row_start;
col = 0;
emitted = 0;
first_empty = false;
want = cols[0];
}
base = base.wrapping_add(1);
}
SelectPlainStep { next: row_start, rows, pos: row_out_start }
}

/// Direct 64-byte `2x u8x32` projection for strictly-increasing `cols` over a plain (quote-free,
/// LF or CRLF-only) prefix `data[from..end]`, writing straight into `out` with branchless 32-byte
/// overlapping copies when `flen <= 32` and 64 bytes of spare tail remain.
pub(crate) fn emit_select_plain_ordered_into(data: &[u8], from: u64, end: u64, delim: u8, q: u8, strip_cr: bool, cols: &[u64], out: &mut Out) -> SelectPlainStep {
let mut empty_slots: Vec<heme_csv_lib::FieldSpan> = Vec::new();
emit_select_plain_core(false, data, from, end, delim, q, strip_cr, cols, &[], &mut empty_slots, out)
}

/// Direct 64-byte `2x u8x32` projection for reordered/repeated `remap` over a plain (quote-free,
/// LF or CRLF-only) prefix `data[from..end]`, writing straight into `out`.
pub(crate) fn emit_select_plain_reordered_into(data: &[u8], from: u64, end: u64, delim: u8, strip_cr: bool, uniq: &[u64], remap: &[u64], slots: &mut Vec<heme_csv_lib::FieldSpan>, out: &mut Out) -> SelectPlainStep {
emit_select_plain_core(true, data, from, end, delim, 0, strip_cr, uniq, remap, slots, out)
}
