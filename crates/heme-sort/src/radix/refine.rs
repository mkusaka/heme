//! `apps/bsort/radix/refine.blood`.
use crate::*;

/// Refines a tied plain-byte bucket (either whole-line plain sort or last-resort tie-break)
/// inline without calling `rdx_pack`/`rdx_text`. Loops over shared interior 8-byte words
/// directly and stops immediately when all rows match length and are exhausted.
pub(crate) fn rdx_refine_plain(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], skip: u64, cfg: PlainRefineCfg) {
let n = rows.len() as u64;
if n < 2 {
return;
}
let reverse: bool = cfg.reverse;
if n == 2 {
if matches!(rdx_cmp_plain_from(data, rows[0], rows[1], skip, reverse), Ordering::Greater) {
let t = rows[0];
rows[0] = rows[1];
rows[1] = t;
}
return;
}
if n <= 3 {
rdx_insertion_plain(data, rows, skip, reverse);
return;
}
if cfg.check_eq && rdx_plain_all_eq(data, rows, skip) {
return;
}
let rev_mask: u64 = if reverse {
u64::MAX
} else {
0
};
let no_nul: bool = cfg.no_nul;
let child_cfg = PlainRefineCfg { reverse, no_nul, check_eq: true };
let mut offset: u64 = skip;
while offset < 96 {
let st: RepackStats = rdx_repack_plain_word(data, rows, offset, rev_mask);
if st.min_k == st.max_k {
if st.max_len <= offset.wrapping_add(8) {
if st.min_len == st.max_len {
return;
}
break;
}
offset = offset.wrapping_add(8);
continue;
}
if !st.sorted_k {
if n <= RDX_LEAF {
rdx_insertion(rows);
} else {
rdx_msd_minmax(rows, tmp, st.min_k, st.max_k);
}
}
let next_skip: u64 = offset.wrapping_add(8);
if n >= 16 && next_skip < 96 {
let mut g_lo: [u64; 128] = [0u64; 128];
let mut g_hi: [u64; 128] = [0u64; 128];
let mut gn: u64 = 0;
let mut g_rows: u64 = 0;
let mut i: u64 = 1;
while i < n {
if rows[i as usize].key != rows[i.wrapping_sub(1) as usize].key {
i = i.wrapping_add(1);
continue;
}
let lo: u64 = i.wrapping_sub(1);
let key: u64 = rows[i as usize].key;
i = i.wrapping_add(1);
while i < n && rows[i as usize].key == key {
i = i.wrapping_add(1);
}
let raw: u64 = key ^ rev_mask;
if !(no_nul && (raw & 0xFF) == 0) {
let cnt: u64 = i.wrapping_sub(lo);
if cnt <= 64 {
if gn == 128 || g_rows.wrapping_add(cnt) > 256 {
rdx_ties_flush_plain(data, rows, tmp, next_skip, child_cfg, &g_lo, &g_hi, gn);
gn = 0;
g_rows = 0;
}
g_lo[gn as usize] = lo;
g_hi[gn as usize] = i;
gn = gn.wrapping_add(1);
g_rows = g_rows.wrapping_add(cnt);
} else {
rdx_refine_plain(data, &mut rows[lo as usize..i as usize], &mut tmp[lo as usize..i as usize], next_skip, child_cfg);
}
}
i = i.wrapping_add(1);
}
if gn > 0 {
rdx_ties_flush_plain(data, rows, tmp, next_skip, child_cfg, &g_lo, &g_hi, gn);
}
return;
}
let mut i: u64 = 1;
while i < n {
if rows[i as usize].key != rows[i.wrapping_sub(1) as usize].key {
i = i.wrapping_add(1);
continue;
}
let lo: u64 = i.wrapping_sub(1);
let key: u64 = rows[i as usize].key;
i = i.wrapping_add(1);
while i < n && rows[i as usize].key == key {
i = i.wrapping_add(1);
}
let raw: u64 = key ^ rev_mask;
if !(no_nul && (raw & 0xFF) == 0) {
rdx_refine_plain(data, &mut rows[lo as usize..i as usize], &mut tmp[lo as usize..i as usize], next_skip, child_cfg);
}
i = i.wrapping_add(1);
}
return;
}
rt::sure(rt::slice::sort_unstable_by(rows, |&a, &b| -> Result<_, std::convert::Infallible> {
let ord: Ordering = rdx_cmp_plain_from(data, a, b, offset, reverse);
if matches!(ord, Ordering::Equal) {
Ok(a.off.cmp(&b.off))
} else {
Ok(ord)
}
}));
}

/// Resolves a bucket whose current key `plan` is already proven equal across all rows in `rows`.
/// Advances straight to the next `-k` key, returns immediately when `-s`/`-u` preserves input order,
/// or falls through to whole-line last-resort radix sorting without re-extracting any key.
pub(crate) fn rdx_refine_after_key(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], plan: Primary, opts: &Options, filter_buf: &mut Bytes) {
let n = rows.len() as u64;
if n < 2 {
return;
}
if !plan.whole && plan.index.wrapping_add(1) < opts.keys.len() as u64 {
let next_idx: u64 = plan.index.wrapping_add(1);
if n < 4 || plan.index >= 7 {
if n == 2 {
if matches!(cmp_lines_from(data, rows[0], rows[1], opts, next_idx), Ordering::Greater) {
let t = rows[0];
rows[0] = rows[1];
rows[1] = t;
}
return;
}
rt::sure(rt::slice::sort_unstable_by(rows, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_lines_from(data, a, b, opts, next_idx)) }));
return;
}
let next_peek = rdx_plan(opts, next_idx);
let next_fast: bool = (matches!(next_peek.sep, Some(_)) && next_peek.sep_field && (matches!(next_peek.spec.flags.mode, SortMode::Numeric) || (matches!(next_peek.spec.flags.mode, SortMode::Byte) && !types_has_text_mods(next_peek.spec.flags)))) || (key_simple_blank_field(next_peek.spec, next_peek.sep) && matches!(next_peek.spec.flags.mode, SortMode::Byte) && !types_has_text_mods(next_peek.spec.flags));
if n <= RDX_LEAF && !next_fast {
rt::sure(rt::slice::sort_unstable_by(rows, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_lines_from(data, a, b, opts, next_idx)) }));
return;
}
let mut next = rdx_plan(opts, next_idx);
next.no_nul = plan.no_nul;
let rev_mask: u64 = if next.spec.flags.reverse {
u64::MAX
} else {
0
};
let (sep_field, sep): (bool, u8) = match next.sep {
Some(s) => (next.sep_field, s),
None => (false, 0),
};
let sep_num: bool = sep_field && matches!(next.spec.flags.mode, SortMode::Numeric);
let sep_byte: bool = sep_field && matches!(next.spec.flags.mode, SortMode::Byte) && !types_has_text_mods(next.spec.flags);
let field: u64 = next.spec.start_field;
let mut min_k: u64 = u64::MAX;
let mut max_k: u64 = 0;
let mut sorted_k: bool = true;
let mut prev_k: u64 = 0;
if sep_num {
let st: RepackStats = rdx_repack_sep_num(data, rows, field, sep, rev_mask);
min_k = st.min_k;
max_k = st.max_k;
sorted_k = st.sorted_k;
} else if sep_byte {
let st: RepackStats = rdx_repack_sep_byte(data, rows, field, sep, 0, rev_mask);
min_k = st.min_k;
max_k = st.max_k;
sorted_k = st.sorted_k;
} else {
for i in 0..n {
let r = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
let s = rdx_span(&data[off as usize..off.wrapping_add(len) as usize], next);
let k: u64 = rdx_pack(s, next.spec.flags, next.seed, 0, filter_buf);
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
}
if min_k == max_k {
if rdx_key_exact(min_k, next) {
rdx_refine_after_key(data, rows, tmp, next, opts, filter_buf);
} else {
rdx_refine(data, rows, tmp, next, opts, 8, filter_buf);
}
return;
}
if !sorted_k {
rdx_msd_minmax(rows, tmp, min_k, max_k);
}
rdx_ties(data, rows, tmp, next, opts, 8, filter_buf);
return;
}
if opts.stable || opts.unique || plan.plain {
return;
}
let lr_skip: u64 = if plan.tie_month && plan.no_nul {
7
} else {
0
};
rdx_refine_plain(data, rows, tmp, lr_skip, PlainRefineCfg { reverse: opts.global.reverse, no_nul: plan.no_nul, check_eq: true });
}

/// Outlined anchored whole-line `-V` repack at `offset` (keeps `rdx_refine` register pressure
/// and stack spills out of the hot version loop, caches `<= 8`-byte anchor word once, and tiles
/// 128-row prefetch loads when `n > 4`). Returns `(stats, any_more)`.
pub(crate) fn rdx_repack_version_raw(data: &[u8], rows: &mut [LineRec], offset: u64, rev_mask: u64) -> (RepackStats, bool) {
let n: u64 = rows.len() as u64;
let dn: u64 = data.len() as u64;
let empty_st = RepackStats { min_k: u64::MAX, max_k: 0, min_len: 0, max_len: 0, sorted_k: true };
if n == 0 {
return (empty_st, false);
}
let r0: LineRec = rows[0];
let o0: u64 = r0.off as u64;
let l0: u64 = r0.len as u64;
if o0 > dn || l0 > dn.wrapping_sub(o0) {
return (empty_st, false);
}
let (anc_i, anc_pos): (u64, u64) = if n >= 3 {
rdx_version_anchor(&data[o0 as usize..o0.wrapping_add(l0) as usize], offset)
} else {
(0, 0)
};
let anc_last: u8 = if anc_i > 0 {
data[o0.wrapping_add(anc_i).wrapping_sub(1) as usize]
} else {
0
};
let anc_dot: bool = anc_i > 0 && anc_last == b'.';
let anc_dig: bool = anc_i > 0 && key_is_digit(anc_last);
let has8: bool = dn >= 8;
let safe8: u64 = if has8 {
dn.wrapping_sub(8)
} else {
0
};
let fast_anc: bool = anc_i > 0 && anc_i <= 8 && has8 && o0 <= safe8;
let anc_mask: u64 = if anc_i == 8 {
u64::MAX
} else if anc_i > 0 && anc_i < 8 {
1u64.wrapping_shl(anc_i.wrapping_mul(8) as u32).wrapping_sub(1)
} else {
0
};
let anc_w0: u64 = if fast_anc {
load_u64_le(data, o0) & anc_mask
} else {
0
};
let fast_anc16: bool = anc_i > 8 && anc_i <= 16 && dn >= 16 && o0 <= dn.wrapping_sub(16);
let anc_tail: u64 = if fast_anc16 {
anc_i.wrapping_sub(8)
} else {
0
};
let anc16_a: u64 = if fast_anc16 {
load_u64_le(data, o0)
} else {
0
};
let anc16_b: u64 = if fast_anc16 {
load_u64_le(data, o0.wrapping_add(anc_tail))
} else {
0
};
let mut min_k: u64 = u64::MAX;
let mut max_k: u64 = 0;
let mut any_more: bool = false;
let mut sorted_k: bool = true;
let mut prev_k: u64 = 0;
let mut tile_base: u64 = 0;
while tile_base < n {
let tile_end: u64 = rdx_min(n, tile_base.wrapping_add(128));
if n > 4 {
for i in tile_base..tile_end {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
rows[i as usize].key = if r.len > 0 && off < dn {
data[off as usize] as u64
} else {
0
};
}
}
for i in tile_base..tile_end {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let rlen: u64 = r.len as u64;
if off > dn || rlen > dn.wrapping_sub(off) {
continue;
}
let eq_anc: bool = if anc_i == 0 || rlen < anc_i {
false
} else if fast_anc && off <= safe8 {
(load_u64_le(data, off) & anc_mask) == anc_w0
} else if fast_anc16 && off <= dn.wrapping_sub(16) {
load_u64_le(data, off) == anc16_a && load_u64_le(data, off.wrapping_add(anc_tail)) == anc16_b
} else {
rdx_eq_anchor(data, o0, off, anc_i)
};
let use_anc: bool = eq_anc && (!anc_dot || rlen == anc_i || RDX_VER_CODE[data[off.wrapping_add(anc_i) as usize] as u64 as usize] == 0 || RDX_VER_CODE[data[off.wrapping_add(anc_i) as usize] as u64 as usize] >= 128) && (!anc_dig || rlen == anc_i || !key_is_digit(data[off.wrapping_add(anc_i) as usize]));
let (raw, more) = if use_anc {
rdx_version_ext_from(&data[off as usize..off.wrapping_add(rlen) as usize], offset, anc_i, anc_pos)
} else {
rdx_version_ext(&data[off as usize..off.wrapping_add(rlen) as usize], offset)
};
if more {
any_more = true;
}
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
(RepackStats { min_k, max_k, min_len: 0, max_len: 0, sorted_k }, any_more)
}

pub(crate) fn rdx_repack_step(data: &[u8], rows: &mut [LineRec], plan: Primary, offset: u64, filter_buf: &mut Bytes) -> (RepackStats, bool) {
let flags = plan.spec.flags;
let has_mods: bool = types_has_text_mods(flags);
let plain_byte: bool = matches!(flags.mode, SortMode::Byte) && !has_mods;
let is_ver: bool = matches!(flags.mode, SortMode::Version);
let rev_mask: u64 = if flags.reverse {
u64::MAX
} else {
0
};
let is_blank_plain: bool = key_simple_blank_field(plan.spec, plan.sep) && plain_byte;
let is_whole_blank: bool = plan.whole && matches!(flags.mode, SortMode::Byte) && flags.ignore_blanks_start && !flags.dictionary && !flags.ignore_nonprinting;
let is_whole_fold: bool = plan.whole && matches!(flags.mode, SortMode::Byte) && !flags.ignore_blanks_start && flags.ignore_case && !flags.dictionary && !flags.ignore_nonprinting;
if plain_byte {
if let Some(sep) = plan.sep && plan.sep_field {
return (rdx_repack_sep_byte(data, rows, plan.spec.start_field, sep, offset, rev_mask), false);
}
if is_blank_plain {
return (rdx_repack_blank_byte(data, rows, plan.spec.start_field, flags.ignore_blanks_start, offset, rev_mask), false);
}
if is_whole_blank {
return (rdx_repack_blank_lead(data, rows, offset, rev_mask, false), false);
}
} else if !is_ver {
if is_whole_fold {
return (rdx_repack_fold(data, rows, offset, rev_mask), false);
}
if is_whole_blank {
return (rdx_repack_blank_lead(data, rows, offset, rev_mask, true), false);
}
} else if plan.whole && !flags.ignore_blanks_start && !has_mods {
return rdx_repack_version_raw(data, rows, offset, rev_mask);
}
let mut min_k: u64 = u64::MAX;
let mut max_k: u64 = 0;
let mut min_len: u64 = u64::MAX;
let mut max_len: u64 = 0;
let mut sorted_k: bool = true;
let mut any_more: bool = false;
let mut prev_k: u64 = 0;
for i in 0..rows.len() as u64 {
let raw: u64 = if plain_byte {
let r = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
let s = rdx_span(&data[off as usize..(off + len) as usize], plan);
let slen: u64 = s.len() as u64;
if slen < min_len {
min_len = slen;
}
if slen > max_len {
max_len = slen;
}
if offset < slen {
rdx_bytes(&s[offset as usize..slen as usize])
} else {
0
}
} else {
let s = rdx_span(rdx_line(data, rows[i as usize]), plan);
if is_ver {
let (vr, more) = if has_mods {
let _ = cmp_transform_into(s, flags, filter_buf);
rdx_version_ext(filter_buf, offset)
} else {
rdx_version_ext(s, offset)
};
if more {
any_more = true;
}
vr
} else {
if s.len() as u64 > max_len {
max_len = s.len() as u64;
}
rdx_text(s, flags, offset)
}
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
(RepackStats { min_k, max_k, min_len, max_len, sorted_k }, any_more)
}

/// Revisit only actual collisions. Repack long byte or version prefixes
/// within the tied interval; the exact comparator settles short runs,
/// arbitrarily long common prefixes, secondary keys, and stability.
pub(crate) fn rdx_refine(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], plan: Primary, opts: &Options, skip: u64, filter_buf: &mut Bytes) {
if plan.plain {
rdx_refine_plain(data, rows, tmp, skip, PlainRefineCfg { reverse: plan.spec.flags.reverse, no_nul: plan.no_nul, check_eq: true });
return;
}
let n = rows.len() as u64;
if n < 2 {
return;
}
let flags = plan.spec.flags;
let is_sep_plain: bool = matches!(plan.sep, Some(_)) && plan.sep_field && matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags);
let is_blank_plain: bool = key_simple_blank_field(plan.spec, plan.sep) && matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags);
let is_whole_blank: bool = plan.whole && matches!(flags.mode, SortMode::Byte) && flags.ignore_blanks_start && !flags.dictionary && !flags.ignore_nonprinting;
let is_whole_fold: bool = plan.whole && matches!(flags.mode, SortMode::Byte) && !flags.ignore_blanks_start && flags.ignore_case && !flags.dictionary && !flags.ignore_nonprinting;
let rev_mask0: u64 = if flags.reverse {
u64::MAX
} else {
0
};
if n <= 3 && (is_sep_plain || is_blank_plain || is_whole_blank || is_whole_fold) {
let st2: RepackStats = if let Some(sep2) = plan.sep && is_sep_plain {
rdx_repack_sep_byte(data, rows, plan.spec.start_field, sep2, skip, rev_mask0)
} else if is_blank_plain {
rdx_repack_blank_byte(data, rows, plan.spec.start_field, flags.ignore_blanks_start, skip, rev_mask0)
} else if is_whole_blank {
rdx_repack_blank_lead(data, rows, skip, rev_mask0, flags.ignore_case)
} else {
rdx_repack_fold(data, rows, skip, rev_mask0)
};
if st2.min_k < st2.max_k {
if !st2.sorted_k {
if n == 2 {
let t = rows[0];
rows[0] = rows[1];
rows[1] = t;
} else {
{ let r0_in = rows[0]; let r1_in = rows[1]; let r2_in = rows[2]; rdx_sort3_into(r0_in, r1_in, r2_in, rows, 0) };
}
}
if n == 2 {
return;
}
if rows[0].key == rows[1].key {
if matches!(cmp_lines_from(data, rows[0], rows[1], opts, plan.index), Ordering::Greater) {
let t = rows[0];
rows[0] = rows[1];
rows[1] = t;
}
} else if rows[1].key == rows[2].key {
if matches!(cmp_lines_from(data, rows[1], rows[2], opts, plan.index), Ordering::Greater) {
let t = rows[1];
rows[1] = rows[2];
rows[2] = t;
}
}
return;
}
}
if n == 2 {
if matches!(cmp_lines_from(data, rows[0], rows[1], opts, plan.index), Ordering::Greater) {
let t = rows[0];
rows[0] = rows[1];
rows[1] = t;
}
return;
}
let can_fast_repack: bool = is_sep_plain || is_blank_plain || is_whole_blank || is_whole_fold || matches!(flags.mode, SortMode::Version);
if n > RDX_LEAF || !can_fast_repack {
if let Some(sep0) = plan.sep && is_sep_plain {
if rdx_ordered_sep_byte(data, rows, plan, opts, skip, sep0) {
return;
}
} else if is_blank_plain {
if rdx_ordered_blank_byte(data, rows, plan, opts, skip) {
return;
}
} else if rdx_ordered(data, rows, plan, opts) {
return;
}
}
if n >= 4 && (n > RDX_LEAF || can_fast_repack) {
if !is_sep_plain && !is_blank_plain && !plan.whole && plan.index < 7 && plan.index + 1 < opts.keys.len() as u64 && rdx_uniform(data, rows, plan) {
rdx_refine_after_key(data, rows, tmp, plan, opts, filter_buf);
return;
}
let plain_byte: bool = matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags);
let is_ver: bool = matches!(flags.mode, SortMode::Version);
if matches!(flags.mode, SortMode::Byte) || is_ver {
let mut offset: u64 = skip;
while offset < 96 {
let (st, any_more) = rdx_repack_step(data, rows, plan, offset, filter_buf);
if st.min_k == st.max_k {
if plain_byte {
if st.max_len <= offset + 8 {
if st.min_len == st.max_len {
rdx_refine_after_key(data, rows, tmp, plan, opts, filter_buf);
return;
}
break;
}
} else if !is_ver {
if rdx_key_exact(st.min_k, plan) {
rdx_refine_after_key(data, rows, tmp, plan, opts, filter_buf);
return;
}
if st.max_len <= offset + 8 {
break;
}
} else if !any_more {
break;
}
offset += 8;
continue;
}
if !st.sorted_k {
if n <= RDX_KEY_LEAF {
rdx_insertion(rows);
} else {
rdx_msd_minmax(rows, tmp, st.min_k, st.max_k);
}
}
rdx_ties(data, rows, tmp, plan, opts, offset + 8, filter_buf);
return;
}
}
}
rt::sure(rt::slice::sort_unstable_by(rows, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_lines_from(data, a, b, opts, plan.index)) }));
}
