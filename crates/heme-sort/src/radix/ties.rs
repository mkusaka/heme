//! `apps/bsort/radix/ties.blood`.
use crate::*;

/// Flushes up to 128 queued small tie groups (`2..=64` rows each, `<= 256` total rows) after
/// prefetching all 32-byte SIMD field masks across group boundaries in one tight loop for MLP.
/// `kind`: 0 = separator-delimited plain byte field, 1 = blank-delimited plain byte field,
/// 2 = whole-line leading-blank byte skip (`-b`, optional `-f`).
/// Assumes `rows[lo..hi]` hold valid `LineRec` spans within `data` (matching `rdx_refine`).
pub(crate) fn rdx_ties_flush_field(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], plan: Primary, opts: &Options, skip: u64, kind: u8, sep: u8, g_lo: &[u64], g_hi: &[u64], gn: u64, filter_buf: &mut Bytes) {
let rn: u64 = rows.len() as u64;
let dn: u64 = data.len() as u64;
if gn == 0 || gn > g_lo.len() as u64 || gn > g_hi.len() as u64 || (tmp.len() as u64) < rn || skip > u64::MAX.wrapping_sub(16) {
return;
}
let has32: bool = dn >= 32;
let safe32: u64 = if has32 {
dn.wrapping_sub(32)
} else {
0
};
let flags: KeyFlags = plan.spec.flags;
let field: u64 = plan.spec.start_field;
let skip_blanks: bool = flags.ignore_blanks_start;
let rev_mask: u64 = if flags.reverse {
u64::MAX
} else {
0
};
if has32 {
if kind == 0 {
for g in 0u64..gn {
let lo: u64 = g_lo[g as usize];
let hi: u64 = g_hi[g as usize];
if lo >= hi || hi > rn {
continue;
}
for i in lo..hi {
let off: u64 = rows[i as usize].off as u64;
rows[i as usize].key = if off <= safe32 {
U8x32::load(data, off as usize).eq(U8x32::splat(sep)).bitmask() as u64 | 0x1_0000_0000
} else {
0
};
}
}
} else {
for g in 0u64..gn {
let lo: u64 = g_lo[g as usize];
let hi: u64 = g_hi[g as usize];
if lo >= hi || hi > rn {
continue;
}
for i in lo..hi {
let off: u64 = rows[i as usize].off as u64;
rows[i as usize].key = if off <= safe32 {
let v: U8x32 = U8x32::load(data, off as usize);
(v.eq(U8x32::splat(b' ')) | v.eq(U8x32::splat(b'\t')) | v.eq(U8x32::splat(b'\n'))).bitmask() as u64 | 0x1_0000_0000
} else {
0
};
}
}
}
} else {
for g in 0u64..gn {
let lo: u64 = g_lo[g as usize];
let hi: u64 = g_hi[g as usize];
if lo < hi && hi <= rn {
for i in lo..hi {
rows[i as usize].key = 0;
}
}
}
}
let inline_lr: bool = !opts.stable && !opts.unique && (plan.whole || plan.index.wrapping_add(1) == opts.keys.len() as u64);
let g_rev: bool = opts.global.reverse;
for g in 0u64..gn {
let lo: u64 = g_lo[g as usize];
let hi: u64 = g_hi[g as usize];
if lo >= hi || hi > rn || hi.wrapping_sub(lo) < 2 {
continue;
}
let cnt: u64 = hi.wrapping_sub(lo);
let mut min_k: u64 = u64::MAX;
let mut max_k: u64 = 0;
let mut min_len: u64 = u64::MAX;
let mut max_len: u64 = 0;
let mut sorted_k: bool = true;
let mut prev_k: u64 = 0;
if kind == 0 {
for i in lo..hi {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
let raw: u64 = if off <= dn && len <= dn.wrapping_sub(off) {
let sp: Span = key_sep_from_mask(data, off, len, field, sep, r.key);
let slen: u64 = sp.hi.wrapping_sub(sp.lo);
if slen < min_len {
min_len = slen;
}
if slen > max_len {
max_len = slen;
}
if skip < slen {
rdx_bytes_in(data, sp.lo.wrapping_add(skip), slen.wrapping_sub(skip))
} else {
0
}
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
if i > lo && k < prev_k {
sorted_k = false;
}
prev_k = k;
}
} else if kind == 1 {
for i in lo..hi {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
let raw: u64 = if off <= dn && len <= dn.wrapping_sub(off) {
let sp: Span = key_blank_from_mask(data, off, len, field, skip_blanks, r.key);
let slen: u64 = sp.hi.wrapping_sub(sp.lo);
if slen < min_len {
min_len = slen;
}
if slen > max_len {
max_len = slen;
}
if skip < slen {
rdx_bytes_in(data, sp.lo.wrapping_add(skip), slen.wrapping_sub(skip))
} else {
0
}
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
if i > lo && k < prev_k {
sorted_k = false;
}
prev_k = k;
}
} else {
let fold: bool = flags.ignore_case;
for i in lo..hi {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
let raw: u64 = if off <= dn && len <= dn.wrapping_sub(off) {
let eol: u64 = off.wrapping_add(len);
let s: u64 = if r.key != 0 {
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
let slen: u64 = eol.wrapping_sub(s);
if slen < min_len {
min_len = slen;
}
if slen > max_len {
max_len = slen;
}
if skip < slen {
let w: u64 = rdx_bytes_in(data, s.wrapping_add(skip), slen.wrapping_sub(skip));
if fold {
rdx_fold_u64(w)
} else {
w
}
} else {
0
}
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
if i > lo && k < prev_k {
sorted_k = false;
}
prev_k = k;
}
}
if min_k == max_k {
if max_len <= skip.wrapping_add(8) && min_len == max_len {
if inline_lr && cnt == 2 {
if matches!(rdx_cmp_plain_from(data, rows[lo as usize], rows[lo.wrapping_add(1) as usize], 0, g_rev), Ordering::Greater) {
let t: LineRec = rows[lo as usize];
rows[lo as usize] = rows[lo.wrapping_add(1) as usize];
rows[lo.wrapping_add(1) as usize] = t;
}
} else {
rdx_refine_after_key(data, &mut rows[lo as usize..hi as usize], &mut tmp[lo as usize..hi as usize], plan, opts, filter_buf);
}
} else if skip.wrapping_add(8) < 96 {
rdx_refine(data, &mut rows[lo as usize..hi as usize], &mut tmp[lo as usize..hi as usize], plan, opts, skip.wrapping_add(8), filter_buf);
} else {
rt::sure(rt::slice::sort_unstable_by(&mut rows[lo as usize..hi as usize], |&a, &b| -> Result<_, std::convert::Infallible> { Ok(cmp_lines_from(data, a, b, opts, plan.index)) }));
}
continue;
}
if !sorted_k {
if cnt == 2 {
let t: LineRec = rows[lo as usize];
rows[lo as usize] = rows[lo.wrapping_add(1) as usize];
rows[lo.wrapping_add(1) as usize] = t;
} else if cnt == 3 {
{ let r0_in = rows[lo as usize]; let r1_in = rows[lo.wrapping_add(1) as usize]; let r2_in = rows[lo.wrapping_add(2) as usize]; rdx_sort3_into(r0_in, r1_in, r2_in, rows, lo) };
} else if cnt == 4 {
{ let r0_in = rows[lo as usize]; let r1_in = rows[lo.wrapping_add(1) as usize]; let r2_in = rows[lo.wrapping_add(2) as usize]; let r3_in = rows[lo.wrapping_add(3) as usize]; rdx_sort4_into(r0_in, r1_in, r2_in, r3_in, rows, lo) };
} else if cnt <= RDX_KEY_LEAF {
rdx_insertion(&mut rows[lo as usize..hi as usize]);
} else {
rdx_msd_minmax(&mut rows[lo as usize..hi as usize], &mut tmp[lo as usize..hi as usize], min_k, max_k);
}
}
if cnt > 2 {
let next_skip: u64 = skip.wrapping_add(8);
let mut j: u64 = lo.wrapping_add(1);
while j < hi {
if rows[j as usize].key != rows[j.wrapping_sub(1) as usize].key {
j = j.wrapping_add(1);
continue;
}
let slo: u64 = j.wrapping_sub(1);
let sk: u64 = rows[j as usize].key;
j = j.wrapping_add(1);
while j < hi && rows[j as usize].key == sk {
j = j.wrapping_add(1);
}
if rdx_key_exact(sk, plan) {
if inline_lr && j.wrapping_sub(slo) == 2 {
if matches!(rdx_cmp_plain_from(data, rows[slo as usize], rows[slo.wrapping_add(1) as usize], 0, g_rev), Ordering::Greater) {
let t: LineRec = rows[slo as usize];
rows[slo as usize] = rows[slo.wrapping_add(1) as usize];
rows[slo.wrapping_add(1) as usize] = t;
}
} else {
rdx_refine_after_key(data, &mut rows[slo as usize..j as usize], &mut tmp[slo as usize..j as usize], plan, opts, filter_buf);
}
} else {
rdx_refine(data, &mut rows[slo as usize..j as usize], &mut tmp[slo as usize..j as usize], plan, opts, next_skip, filter_buf);
}
j = j.wrapping_add(1);
}
}
}
}

/// Flushes queued small plain-byte or last-resort tie pairs/groups (`2..=64` rows each) by
/// loading their next 8-byte words across all queued groups in one tight loop for MLP.
/// Assumes `rows[lo..hi]` hold valid `LineRec` spans within `data` (matching `rdx_cmp_plain_from`).
pub(crate) fn rdx_ties_flush_plain(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], skip: u64, cfg: PlainRefineCfg, g_lo: &[u64], g_hi: &[u64], gn: u64) {
let rn: u64 = rows.len() as u64;
let dn: u64 = data.len() as u64;
if gn == 0 || gn > g_lo.len() as u64 || gn > g_hi.len() as u64 || (tmp.len() as u64) < rn || skip > u64::MAX.wrapping_sub(16) {
return;
}
let has8: bool = dn >= 8;
let safe8: u64 = if has8 {
dn.wrapping_sub(8)
} else {
0
};
let need: u64 = skip.wrapping_add(8);
let rev_mask: u64 = if cfg.reverse {
u64::MAX
} else {
0
};
for g in 0u64..gn {
let lo: u64 = g_lo[g as usize];
let hi: u64 = g_hi[g as usize];
if lo >= hi || hi > rn {
continue;
}
for i in lo..hi {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
let at: u64 = off.wrapping_add(skip);
rows[i as usize].key = if has8 && at >= off && at <= safe8 {
if len >= need {
load_u64_be(data, at) ^ rev_mask
} else if len > skip {
(load_u64_be(data, at) & u64::MAX.wrapping_shl(need.wrapping_sub(len).wrapping_mul(8) as u32)) ^ rev_mask
} else {
rev_mask
}
} else {
rdx_repack_plain_one(data, off, len, skip) ^ rev_mask
};
}
}
let next_skip: u64 = skip.wrapping_add(8);
for g in 0u64..gn {
let lo: u64 = g_lo[g as usize];
let hi: u64 = g_hi[g as usize];
if lo >= hi || hi > rn || hi.wrapping_sub(lo) < 2 {
continue;
}
let cnt: u64 = hi.wrapping_sub(lo);
if cnt == 2 {
let k0: u64 = rows[lo as usize].key;
let k1: u64 = rows[lo.wrapping_add(1) as usize].key;
if k0 > k1 {
let t: LineRec = rows[lo as usize];
rows[lo as usize] = rows[lo.wrapping_add(1) as usize];
rows[lo.wrapping_add(1) as usize] = t;
} else if k0 == k1 {
let raw: u64 = k0 ^ rev_mask;
if !(cfg.no_nul && (raw & 0xFF) == 0) {
if matches!(rdx_cmp_plain_from(data, rows[lo as usize], rows[lo.wrapping_add(1) as usize], next_skip, cfg.reverse), Ordering::Greater) {
let t: LineRec = rows[lo as usize];
rows[lo as usize] = rows[lo.wrapping_add(1) as usize];
rows[lo.wrapping_add(1) as usize] = t;
}
}
}
continue;
}
let mut min_k: u64 = rows[lo as usize].key;
let mut max_k: u64 = min_k;
let mut sorted_k: bool = true;
let mut prev_k: u64 = min_k;
for i in lo.wrapping_add(1)..hi {
let k: u64 = rows[i as usize].key;
if k < min_k {
min_k = k;
}
if k > max_k {
max_k = k;
}
if k < prev_k {
sorted_k = false;
}
prev_k = k;
}
if min_k == max_k {
let raw: u64 = min_k ^ rev_mask;
if !(cfg.no_nul && (raw & 0xFF) == 0) {
rdx_refine_plain(data, &mut rows[lo as usize..hi as usize], &mut tmp[lo as usize..hi as usize], next_skip, cfg);
}
continue;
}
if !sorted_k {
if cnt == 3 {
{ let r0_in = rows[lo as usize]; let r1_in = rows[lo.wrapping_add(1) as usize]; let r2_in = rows[lo.wrapping_add(2) as usize]; rdx_sort3_into(r0_in, r1_in, r2_in, rows, lo) };
} else if cnt == 4 {
{ let r0_in = rows[lo as usize]; let r1_in = rows[lo.wrapping_add(1) as usize]; let r2_in = rows[lo.wrapping_add(2) as usize]; let r3_in = rows[lo.wrapping_add(3) as usize]; rdx_sort4_into(r0_in, r1_in, r2_in, r3_in, rows, lo) };
} else if cnt <= RDX_KEY_LEAF {
rdx_insertion(&mut rows[lo as usize..hi as usize]);
} else {
rdx_msd_minmax(&mut rows[lo as usize..hi as usize], &mut tmp[lo as usize..hi as usize], min_k, max_k);
}
}
let mut j: u64 = lo.wrapping_add(1);
while j < hi {
if rows[j as usize].key != rows[j.wrapping_sub(1) as usize].key {
j = j.wrapping_add(1);
continue;
}
let slo: u64 = j.wrapping_sub(1);
let sk: u64 = rows[j as usize].key;
j = j.wrapping_add(1);
while j < hi && rows[j as usize].key == sk {
j = j.wrapping_add(1);
}
let raw: u64 = sk ^ rev_mask;
if !(cfg.no_nul && (raw & 0xFF) == 0) {
rdx_refine_plain(data, &mut rows[slo as usize..j as usize], &mut tmp[slo as usize..j as usize], next_skip, cfg);
}
j = j.wrapping_add(1);
}
}
}

/// Outlined batched tie resolver invoked only after `rdx_ties` detects at least one tie at
/// `first_tie`, avoiding 4 KiB stack-queue zeroing on tie-free buckets.
pub(crate) fn rdx_ties_batched(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], plan: Primary, opts: &Options, skip: u64, first_tie: u64, mode_bits: u8, f_kind: u8, f_sep: u8, filter_buf: &mut Bytes) {
let rn: u64 = rows.len() as u64;
if rn < 2 || first_tie == 0 || first_tie >= rn || (tmp.len() as u64) < rn {
return;
}
let batch_field: bool = (mode_bits & 1) != 0;
let batch_plain: bool = (mode_bits & 2) != 0;
let batch_lr: bool = (mode_bits & 4) != 0;
let last_key: bool = (mode_bits & 8) != 0;
let lr_skip: u64 = if plan.tie_month && plan.no_nul {
7
} else {
0
};
let p_cfg = PlainRefineCfg { reverse: if batch_plain {
plan.spec.flags.reverse
} else {
opts.global.reverse
}, no_nul: plan.no_nul, check_eq: true };
let mut g_lo: [u64; 128] = [0u64; 128];
let mut g_hi: [u64; 128] = [0u64; 128];
let mut gn: u64 = 0;
let mut g_rows: u64 = 0;
let mut lr_lo: [u64; 128] = [0u64; 128];
let mut lr_hi: [u64; 128] = [0u64; 128];
let mut lr_n: u64 = 0;
let mut lr_rows: u64 = 0;
let mut i: u64 = first_tie;
while i < rn {
if rows[i as usize].key != rows[i.wrapping_sub(1) as usize].key {
i = i.wrapping_add(1);
continue;
}
let lo: u64 = i.wrapping_sub(1);
let key: u64 = rows[i as usize].key;
i = i.wrapping_add(1);
while i < rn && rows[i as usize].key == key {
i = i.wrapping_add(1);
}
let cnt: u64 = i.wrapping_sub(lo);
if rdx_key_exact(key, plan) {
if batch_lr {
if cnt <= 64 {
if lr_n == 128 || lr_rows.wrapping_add(cnt) > 256 {
rdx_ties_flush_plain(data, rows, tmp, lr_skip, p_cfg, &lr_lo, &lr_hi, lr_n);
lr_n = 0;
lr_rows = 0;
}
lr_lo[lr_n as usize] = lo;
lr_hi[lr_n as usize] = i;
lr_n = lr_n.wrapping_add(1);
lr_rows = lr_rows.wrapping_add(cnt);
} else {
rdx_refine_after_key(data, &mut rows[lo as usize..i as usize], &mut tmp[lo as usize..i as usize], plan, opts, filter_buf);
}
} else if !plan.plain && !(last_key && (opts.stable || opts.unique)) {
rdx_refine_after_key(data, &mut rows[lo as usize..i as usize], &mut tmp[lo as usize..i as usize], plan, opts, filter_buf);
}
} else if cnt <= 64 && batch_field {
if gn == 128 || g_rows.wrapping_add(cnt) > 256 {
rdx_ties_flush_field(data, rows, tmp, plan, opts, skip, f_kind, f_sep, &g_lo, &g_hi, gn, filter_buf);
gn = 0;
g_rows = 0;
}
g_lo[gn as usize] = lo;
g_hi[gn as usize] = i;
gn = gn.wrapping_add(1);
g_rows = g_rows.wrapping_add(cnt);
} else if cnt <= 64 && batch_plain {
if gn == 128 || g_rows.wrapping_add(cnt) > 256 {
rdx_ties_flush_plain(data, rows, tmp, skip, p_cfg, &g_lo, &g_hi, gn);
gn = 0;
g_rows = 0;
}
g_lo[gn as usize] = lo;
g_hi[gn as usize] = i;
gn = gn.wrapping_add(1);
g_rows = g_rows.wrapping_add(cnt);
} else {
rdx_refine(data, &mut rows[lo as usize..i as usize], &mut tmp[lo as usize..i as usize], plan, opts, skip, filter_buf);
}
i = i.wrapping_add(1);
}
if gn > 0 {
if batch_field {
rdx_ties_flush_field(data, rows, tmp, plan, opts, skip, f_kind, f_sep, &g_lo, &g_hi, gn, filter_buf);
} else {
rdx_ties_flush_plain(data, rows, tmp, skip, p_cfg, &g_lo, &g_hi, gn);
}
}
if lr_n > 0 {
rdx_ties_flush_plain(data, rows, tmp, lr_skip, p_cfg, &lr_lo, &lr_hi, lr_n);
}
}

pub(crate) fn rdx_ties(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], plan: Primary, opts: &Options, skip: u64, filter_buf: &mut Bytes) {
let rn: u64 = rows.len() as u64;
if rn < 2 {
return;
}
let flags: KeyFlags = plan.spec.flags;
let last_key: bool = plan.whole || plan.index.wrapping_add(1) == opts.keys.len() as u64;
let is_whole_blank: bool = plan.whole && matches!(flags.mode, SortMode::Byte) && flags.ignore_blanks_start && !flags.dictionary && !flags.ignore_nonprinting;
let (batch_field, f_kind, f_sep): (bool, u8, u8) = if is_whole_blank {
(true, 2, 0)
} else {
match plan.sep {
Some(s) if plan.sep_field && matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags) => (true, 0, s),
None if key_simple_blank_field(plan.spec, plan.sep) && matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags) => (true, 1, 0),
_ => (false, 0, 0),
}
};
let batch_plain: bool = plan.plain;
let batch_lr: bool = !plan.plain && last_key && !opts.stable && !opts.unique;
if rn >= 64 && !(opts.stable && last_key) && (batch_field || batch_plain || batch_lr) && skip < 96 {
let mut first_tie: u64 = 1;
while first_tie < rn && rows[first_tie as usize].key != rows[first_tie.wrapping_sub(1) as usize].key {
first_tie = first_tie.wrapping_add(1);
}
if first_tie >= rn {
return;
}
let mode_bits: u8 = (if batch_field {
1
} else {
0
}) | (if batch_plain {
2
} else {
0
}) | (if batch_lr {
4
} else {
0
}) | (if last_key {
8
} else {
0
});
rdx_ties_batched(data, rows, tmp, plan, opts, skip, first_tie, mode_bits, f_kind, f_sep, filter_buf);
return;
}
let mut i: u64 = 1;
while i < rn {
if rows[i as usize].key != rows[i.wrapping_sub(1) as usize].key {
i = i.wrapping_add(1);
continue;
}
let lo: u64 = i.wrapping_sub(1);
let key: u64 = rows[i as usize].key;
i = i.wrapping_add(1);
while i < rn && rows[i as usize].key == key {
i = i.wrapping_add(1);
}
if rdx_key_exact(key, plan) {
if !plan.plain && !(last_key && (opts.stable || opts.unique)) {
if last_key && i.wrapping_sub(lo) == 2 {
let lr_skip: u64 = if plan.tie_month && plan.no_nul {
7
} else {
0
};
if matches!(rdx_cmp_plain_from(data, rows[lo as usize], rows[lo.wrapping_add(1) as usize], lr_skip, opts.global.reverse), Ordering::Greater) {
let t: LineRec = rows[lo as usize];
rows[lo as usize] = rows[lo.wrapping_add(1) as usize];
rows[lo.wrapping_add(1) as usize] = t;
}
} else {
rdx_refine_after_key(data, &mut rows[lo as usize..i as usize], &mut tmp[lo as usize..i as usize], plan, opts, filter_buf);
}
}
} else {
rdx_refine(data, &mut rows[lo as usize..i as usize], &mut tmp[lo as usize..i as usize], plan, opts, skip, filter_buf);
}
i = i.wrapping_add(1);
}
}

/// Resolve collisions and compact unique runs in the same pass. For a
/// bucket containing one repeated key the stable scatter has already put
/// its first occurrence first; test once and discard the entire tail.
pub(crate) fn rdx_unique(data: &[u8], rows: &mut [LineRec], tmp: &mut [LineRec], plan: Primary, opts: &Options, skip: u64, filter_buf: &mut Bytes) -> u64 {
let mut kept: u64 = 0;
let mut start: u64 = 0;
let last_key: bool = plan.whole || plan.index.wrapping_add(1) == opts.keys.len() as u64;
let plain: bool = plan.plain;
while start < rows.len() as u64 {
let first = rows[start as usize];
let mut end = start.wrapping_add(1);
while end < rows.len() as u64 && rows[end as usize].key == first.key {
end = end.wrapping_add(1);
}
if end == start.wrapping_add(1) || (last_key && rdx_key_exact(first.key, plan)) {
rows[kept as usize] = first;
kept = kept.wrapping_add(1);
start = end;
continue;
}
let all_eq: bool = if plain {
rdx_plain_all_eq(data, &rows[start as usize..end as usize], skip)
} else {
let mut hit = start.wrapping_add(1);
while hit < end && matches!(cmp_lines_keys_only(data, first, rows[hit as usize], opts), Ordering::Equal) {
hit = hit.wrapping_add(1);
}
hit == end
};
if all_eq {
rows[kept as usize] = first;
kept = kept.wrapping_add(1);
} else if plain {
rdx_refine_plain(data, &mut rows[start as usize..end as usize], &mut tmp[..end.wrapping_sub(start) as usize], skip, PlainRefineCfg { reverse: plan.spec.flags.reverse, no_nul: plan.no_nul, check_eq: false });
for i in start..end {
let r = rows[i as usize];
if i == start || !rdx_eq_plain_from(data, rows[kept.wrapping_sub(1) as usize], r, skip) {
rows[kept as usize] = r;
kept = kept.wrapping_add(1);
}
}
} else {
rdx_refine(data, &mut rows[start as usize..end as usize], &mut tmp[..end.wrapping_sub(start) as usize], plan, opts, skip, filter_buf);
for i in start..end {
let r = rows[i as usize];
if i == start || !matches!(cmp_lines_keys_only(data, rows[kept.wrapping_sub(1) as usize], r, opts), Ordering::Equal) {
rows[kept as usize] = r;
kept = kept.wrapping_add(1);
}
}
}
start = end;
}
kept
}

/// Look through a common prefix before assigning buckets to workers.
/// With timestamped logs or one package name, the first eight bytes may
/// agree for millions of records. Repack those stripes in parallel, rather
/// than handing the entire input to one worker for tie resolution.
pub(crate) fn rdx_common(data: &[u8], plan: Primary, parts: &mut [Stripe]) -> u64 {
let flags = plan.spec.flags;
let mut skip: u64 = 8;
if !matches!(flags.mode, SortMode::Byte | SortMode::Version) {
return skip;
}
while skip < 64 {
let mut min = u64::MAX;
let mut max: u64 = 0;
for part in parts.iter() {
if part.min < min {
min = part.min;
}
if part.max > max {
max = part.max;
}
}
if min != max || rdx_key_exact(min, plan) {
break;
}
let offset = skip;
rt::tasks::par_for_chunks_mut::<Stripe>(parts, 1, |_i, tile| rdx_repack(data, plan, offset, &mut tile[0]));
skip += 8;
}
skip
}

pub(crate) fn rdx_repack(data: &[u8], plan: Primary, skip: u64, part: &mut Stripe) {
let rows = &mut part.rows;
let flags: KeyFlags = plan.spec.flags;
let rev_mask: u64 = if flags.reverse {
u64::MAX
} else {
0
};
if plan.plain {
let st: RepackStats = rdx_repack_plain_word(data, rows, skip, rev_mask);
part.min = st.min_k;
part.max = st.max_k;
return;
}
if plan.whole && matches!(flags.mode, SortMode::Byte) && !flags.dictionary && !flags.ignore_nonprinting {
let st: RepackStats = if flags.ignore_blanks_start {
rdx_repack_blank_lead(data, rows, skip, rev_mask, flags.ignore_case)
} else {
rdx_repack_fold(data, rows, skip, rev_mask)
};
part.min = st.min_k;
part.max = st.max_k;
return;
}
if let Some(sep) = plan.sep && plan.sep_field && matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags) {
let st: RepackStats = rdx_repack_sep_byte(data, rows, plan.spec.start_field, sep, skip, rev_mask);
part.min = st.min_k;
part.max = st.max_k;
return;
}
if key_simple_blank_field(plan.spec, plan.sep) && matches!(flags.mode, SortMode::Byte) && !types_has_text_mods(flags) {
let st: RepackStats = rdx_repack_blank_byte(data, rows, plan.spec.start_field, flags.ignore_blanks_start, skip, rev_mask);
part.min = st.min_k;
part.max = st.max_k;
return;
}
let mut min = u64::MAX;
let mut max: u64 = 0;
let mut filter_buf: Bytes = Bytes::new();
for row in rows.iter_mut() {
let s = rdx_span(rdx_line(data, *row), plan);
let key = rdx_pack(s, flags, plan.seed, skip, &mut filter_buf);
row.key = key;
if key < min {
min = key;
}
if key > max {
max = key;
}
}
part.min = min;
part.max = max;
}

pub(crate) fn rdx_finish(data: &[u8], plan: Primary, opts: &Options, skip: u64, stripe: &mut Stripe) {
rdx_buckets(data, plan, opts, skip, &stripe.ends, &mut stripe.rows);
if opts.unique {
stripe.ends = vec![0, stripe.rows.len() as u64];
}
}

pub(crate) fn rdx_buckets(data: &[u8], plan: Primary, opts: &Options, skip: u64, ends: &[u64], records: &mut Vec<LineRec>) {
let mut max: u64 = 0;
for i in 1..ends.len() as u64 {
let n = ends[i as usize] - ends[(i - 1) as usize];
if n > max {
max = n;
}
}
if max < 2 {
return;
}
// SAFETY: `LineRec` has only numbers and `bool`s, and all of them are zero.
let mut scratch = unsafe { rt::zeroed(rdx_blank(), max as usize) };
let mut filter_buf: Bytes = Bytes::new();
let mut kept: u64 = 0;
let unique: bool = opts.unique;
{
let rows = &mut *records;
let tmp = &mut scratch[..max as usize];
for i in 1..ends.len() as u64 {
let lo = ends[(i - 1) as usize];
let hi = ends[i as usize];
let cnt = hi - lo;
if cnt == 0 {
continue;
}
if cnt > 1 {
rdx_msd(&mut rows[lo as usize..hi as usize], &mut tmp[..cnt as usize], false);
if !unique && !(plan.all_le8 && plan.plain && skip == 8) {
rdx_ties(data, &mut rows[lo as usize..hi as usize], &mut tmp[..cnt as usize], plan, opts, skip, &mut filter_buf);
}
}
if unique {
let bk: u64 = if cnt > 1 {
rdx_unique(data, &mut rows[lo as usize..hi as usize], &mut tmp[..cnt as usize], plan, opts, skip, &mut filter_buf)
} else {
1
};
if kept < lo {
for j in 0u64..bk {
rows[(kept + j) as usize] = rows[(lo + j) as usize];
}
}
kept += bk;
}
}
}
if unique {
records.truncate(kept as usize);
}
}
