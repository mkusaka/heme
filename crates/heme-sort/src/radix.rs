//! `apps/bsort/radix.blood`.
use crate::*;

pub(crate) const RDX_PAR_MIN: u64 = 32_768;

/// Minimum input bytes per parallel radix lane; two lanes are required to fork.
pub(crate) const RDX_PAR_LANE_BYTES: u64 = RDX_PAR_MIN * 4;

pub(crate) const RDX_LEAF: u64 = 32;

/// Slightly larger leaf threshold for pure `u64`-key insertion sort inside `rdx_msd` /
/// `rdx_level`, avoiding an extra 1 KiB histogram pass on 33..48-element numeric buckets
/// while keeping `RDX_LEAF = 32` for slice-comparator refinement.
pub(crate) const RDX_KEY_LEAF: u64 = 24;

pub(crate) const RDX_KEY_RADIX16: u64 = 64;

pub(crate) const RDX_KEY_RADIX64: u64 = 256;

pub(crate) const RDX_KEY_RADIX2048: u64 = 4096;

pub(crate) const RDX_KEY_WIDE: u64 = 12_288;

pub(crate) const RDX_WIDE_BITS: u64 = 15;

pub(crate) const RDX_POW10_4: [u64; 5] = [10_000, 1_000, 100, 10, 1];

pub(crate) const RDX_HUM_MID: u64 = 0x0400_0000_0000_0000;

pub(crate) const RDX_SIGN: u64 = 0x8000_0000_0000_0000;

#[inline]
pub(crate) fn rdx_blank() -> LineRec {
LineRec { key: 0, off: 0, len: 0 }
}

#[inline]
pub(crate) fn rdx_min(a: u64, b: u64) -> u64 {
if a < b {
a
} else {
b
}
}

/// A resolved radix key. The whole-line case skips even the field scanner, and a
/// `-t, -k2,2` field needs just two delimiter searches.
/// `no_nul` is true only after every indexed record is proved free of `0x00` bytes
/// (always true in `-z` mode), making zero-padded byte prefixes injective whenever
/// the low byte of the un-reversed word is `0x00`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Primary {
pub(crate) index: u64,
pub(crate) spec: KeySpec,
pub(crate) whole: bool,
pub(crate) sep: Option<u8>,
pub(crate) sep_field: bool,
pub(crate) plain: bool,
pub(crate) no_nul: bool,
pub(crate) all_le8: bool,
pub(crate) tie_month: bool,
pub(crate) seed: u64,
}

pub(crate) fn rdx_primary(opts: &Options) -> Primary {
rdx_plan(opts, 0)
}

pub(crate) fn rdx_plan(opts: &Options, index: u64) -> Primary {
let whole = opts.keys.is_empty();
let spec = if whole {
KeySpec { start_field: 1, start_char: 0, end_field: 0, end_char: 0, flags: opts.global }
} else {
opts.keys[index as usize]
};
Primary { index, spec, whole, sep: opts.sep, sep_field: key_simple_sep_field(spec, opts.sep), plain: whole && types_is_plain_byte(spec.flags), no_nul: false, seed: opts.random_seed, all_le8: false, tie_month: false }
}

/// A validated input needs no radix sort. Keep that proof explicit so emission
/// can stream directly or walk records in reverse without building an index.
#[derive(Debug)]
pub(crate) enum SortedRun {
Input,
Reversed(u64),
Indexed(Vec<Stripe>),
}

/// Probes four sample rows to jump past a shared 16- or 24-byte prefix in one pass,
/// verifying intermediate 8-byte words against `rows[0]` while extracting the word at `target`.
/// Returns `(skip, 0, 0)` on any mismatch or boundary limit (leaving `min_k == max_k` for fallback).
pub(crate) fn rdx_repack_plain_jump(data: &[u8], rows: &mut [LineRec], skip: u64, rev_mask: u64) -> (u64, u64, u64) {
let n: u64 = rows.len() as u64;
let dn: u64 = data.len() as u64;
if n < 4096 || skip != 8 || dn < 32 {
return (skip, 0, 0);
}
let r0: LineRec = rows[0];
let o0: u64 = r0.off as u64;
let l0: u64 = r0.len as u64;
let safe16: u64 = dn.wrapping_sub(16);
if l0 < 16 || o0 > safe16 {
return (skip, 0, 0);
}
let ref1: u64 = load_u64_le(data, o0.wrapping_add(8));
let idxs: [u64; 3] = [n >> 2u64, n >> 1u64, n.wrapping_sub(1)];
for s in 0u64..3 {
let rs: LineRec = rows[idxs[s as usize] as usize];
let os: u64 = rs.off as u64;
if (rs.len as u64) < 16 || os > safe16 || load_u64_le(data, os.wrapping_add(8)) != ref1 {
return (skip, 0, 0);
}
}
let safe24: u64 = dn.wrapping_sub(24);
let safe32: u64 = dn.wrapping_sub(32);
let mut target: u64 = 16;
let mut ref2: u64 = 0;
if l0 >= 24 && o0 <= safe24 {
ref2 = load_u64_le(data, o0.wrapping_add(16));
let ok2: bool = 'find_2: { for s in 0u64..3 {
let rs: LineRec = rows[idxs[s as usize] as usize];
let os: u64 = rs.off as u64;
if (rs.len as u64) < 24 || os > safe24 || load_u64_le(data, os.wrapping_add(16)) != ref2 {
break 'find_2 false;
}
}
true
 };
if ok2 {
target = 24;
}
}
let mut min_k: u64 = u64::MAX;
let mut max_k: u64 = 0;
let safe_next: u64 = if target == 24 {
safe32
} else {
safe24
};
let need_full: u64 = target.wrapping_add(8);
for i in 0u64..n {
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
if len < target || off > safe16 || load_u64_le(data, off.wrapping_add(8)) != ref1 {
return (skip, 0, 0);
}
if target == 24 && (off > safe24 || load_u64_le(data, off.wrapping_add(16)) != ref2) {
return (skip, 0, 0);
}
let raw: u64 = if off <= safe_next {
if len >= need_full {
load_u64_be(data, off.wrapping_add(target))
} else if len > target {
load_u64_be(data, off.wrapping_add(target)) & u64::MAX.wrapping_shl(need_full.wrapping_sub(len).wrapping_mul(8) as u32)
} else {
0
}
} else {
rdx_repack_plain_one(data, off, len, target)
};
let k: u64 = raw ^ rev_mask;
rows[i as usize].key = k;
if k < min_k {
min_k = k;
}
if k > max_k {
max_k = k;
}
}
(need_full, min_k, max_k)
}

/// Returns `true` iff every record in `rows` has `len <= 8` (rejects immediately when `rows[0..16]` contains a longer record).
pub(crate) fn rdx_all_le8(rows: &[LineRec]) -> bool {
let n: u64 = rows.len() as u64;
let probe: u64 = if n < 16 {
n
} else {
16
};
for i in 0u64..probe {
if rows[i as usize].len > 8 {
return false;
}
}
for i in probe..n {
if rows[i as usize].len > 8 {
return false;
}
}
true
}

pub(crate) fn rdx_single(data: &[u8], plan: Primary, opts: &Options, mut single: Stripe) -> SortedRun {
let mut eff = plan;
eff.no_nul = !single.has_nul;
let intact_le8: bool = eff.plain && eff.no_nul && single.rows.len() >= 256 && rdx_all_le8(&single.rows);
eff.all_le8 = intact_le8;
single.all_le8 = false;
let n: u64 = single.rows.len() as u64;
single.ends = vec![0, n];
if n >= 2 {
let unstable: bool = !opts.stable && (!opts.unique || eff.plain);
let mut skip: u64 = 8;
let mut min_k: u64 = single.min;
let mut max_k: u64 = single.max;
if unstable && eff.plain && !intact_le8 && min_k == max_k && !rdx_key_exact(min_k, eff) && n >= 4096 {
let rev_mask: u64 = if eff.spec.flags.reverse {
u64::MAX
} else {
0
};
let (jumped, jmin, jmax) = rdx_repack_plain_jump(data, &mut single.rows, skip, rev_mask);
if jumped > skip {
skip = jumped;
min_k = jmin;
max_k = jmax;
}
while skip < 64 && min_k == max_k && !rdx_key_exact(min_k, eff) {
let st: RepackStats = rdx_repack_plain_word(data, &mut single.rows, skip, rev_mask);
min_k = st.min_k;
max_k = st.max_k;
skip += 8;
}
}
if unstable && min_k < max_k && n >= 4096 && n < u32::MAX as u64 {
let mut ends: [u64; 257] = [0u64; 257];
let shift: u64 = rdx_shift(min_k, max_k);
if rdx_inplace_part_u32(&mut single.rows, &mut ends, min_k, shift) {
rdx_buckets(data, eff, opts, skip, &ends, &mut single.rows);
single.ends = vec![0, single.rows.len() as u64];
single.all_le8 = intact_le8 && skip == 8;
return SortedRun::Indexed(vec![single]);
}
}
// SAFETY: `LineRec` has only numbers and `bool`s, and all of them are zero.
let mut scratch = unsafe { rt::zeroed(rdx_blank(), n as usize) };
let mut filter_buf: Bytes = Bytes::new();
{
let rows = &mut single.rows[..n as usize];
let tmp = &mut scratch[..n as usize];
if min_k <= max_k {
rdx_msd_minmax(rows, tmp, min_k, max_k);
} else {
rdx_msd(rows, tmp, false);
}
if !opts.unique && !(intact_le8 && skip == 8) {
rdx_ties(data, rows, tmp, eff, opts, skip, &mut filter_buf);
}
}
if opts.unique {
let kept: u64 = rdx_unique(data, &mut single.rows, &mut scratch, eff, opts, skip, &mut filter_buf);
single.rows.truncate(kept as usize);
single.ends = vec![0, kept];
}
}
single.all_le8 = intact_le8;
SortedRun::Indexed(vec![single])
}

/// Returns `true` when `rdx_sort_bounded` may replace exact pre-counting with
/// `rdx_estimate_lines`: only under the default buffer budget (`opts.buffer_size == 0`)
/// when `data_len` itself fits both `max_rows` and `work_cap / 33`, so worst-case
/// row count cannot exceed `max_rows` and index allocation stays inside the active run window.
#[inline]
pub(crate) fn rdx_can_skip_count(data_len: u64, opts: &Options, max_rows: u64, work_cap: u64) -> bool {
opts.buffer_size == 0 && data_len <= max_rows && data_len <= work_cap / 33
}

/// Sorts `data` unless indexing would exceed `max_rows`, returning `None` before
/// allocating the index. Exact pre-counting is skipped only when `rdx_can_skip_count`
/// holds. Plain byte runs already in target or opposite order skip indexing and radix
/// sorting completely.
pub(crate) fn rdx_sort_bounded(data: &[u8], opts: &Options, workers: u64, max_rows: u64, work_cap: u64) -> Option<SortedRun> {
if data.is_empty() {
return Some(SortedRun::Input);
}
let mut plan = rdx_primary(opts);
if plan.whole && matches!(plan.spec.flags.mode, SortMode::Month) && !opts.stable && !opts.unique {
plan.tie_month = true;
}
let delim = types_delim(opts);
let w = rdx_min(workers, data.len() as u64 / RDX_PAR_LANE_BYTES);
let first = if w > 1 {
rdx_find_byte_par(data, delim, w)
} else {
rt::bytes::find_byte(data, 0, data.len() as u64, delim)
};
if first >= data.len() as u64 - 1 {
return if opts.buffer_size != 0 && 1 > max_rows {
None
} else {
Some(SortedRun::Input)
};
}
let rev = opts.global.reverse;
let skip_count: bool = rdx_can_skip_count(data.len() as u64, opts, max_rows, work_cap);
if w <= 1 {
if plan.plain {
let one: [u64; 2] = [0, data.len() as u64];
let (ord, n_ord) = rdx_check_plain_all(data, &one, delim, first, rev, opts.unique);
if ord {
return if opts.buffer_size != 0 && n_ord > max_rows {
None
} else {
Some(SortedRun::Input)
};
}
let (inv, n_inv) = rdx_check_plain_all(data, &one, delim, first, !rev, opts.unique);
if inv {
return if opts.buffer_size != 0 && n_inv > max_rows {
None
} else {
Some(SortedRun::Reversed(1))
};
}
}
let n: u64 = if skip_count {
rdx_estimate_lines(data, delim)
} else {
let exact: u64 = rdx_count(data, delim);
if exact > max_rows {
return None;
}
exact
};
let single = rdx_index_counted(data, 0, data.len() as u64, delim, plan, n);
return Some(rdx_single(data, plan, opts, single));
}
let cuts = rdx_split(data, delim, w, first);
if plan.plain {
let (ord, n_ord) = rdx_check_plain_all(data, &cuts, delim, first, rev, opts.unique);
if ord {
return if opts.buffer_size != 0 && n_ord > max_rows {
None
} else {
Some(SortedRun::Input)
};
}
let (inv, n_inv) = rdx_check_plain_all(data, &cuts, delim, first, !rev, opts.unique);
if inv {
return if opts.buffer_size != 0 && n_inv > max_rows {
None
} else {
Some(SortedRun::Reversed(w))
};
}
}
let mut parts: Vec<Stripe> = rdx_empty_stripes(w);
if !skip_count {
let mut counts: Vec<u64> = vec![0; w as usize];
rt::tasks::par_for_chunks_mut::<u64>(&mut counts, 1, |i, slot| {
slot[0] = rdx_count(&data[cuts[i as usize] as usize..cuts[(i + 1) as usize] as usize], delim);
});
let mut total: u64 = 0;
for i in 0..w {
total += counts[i as usize];
}
if total > max_rows {
return None;
}
rt::tasks::par_for_chunks_mut::<Stripe>(&mut parts, 1, |i, tile| {
tile[0] = rdx_index_counted(data, cuts[i as usize], cuts[(i + 1) as usize], delim, plan, counts[i as usize]);
});
} else {
rt::tasks::par_for_chunks_mut::<Stripe>(&mut parts, 1, |i, tile| {
tile[0] = rdx_index_counted(data, cuts[i as usize], cuts[(i + 1) as usize], delim, plan, rdx_estimate_lines(&data[cuts[i as usize] as usize..cuts[(i + 1) as usize] as usize], delim));
});
}
let all_no_nul: bool = 'find_9: { for i in 0..w {
if parts[i as usize].has_nul {
break 'find_9 false;
}
}
true
 };
plan.no_nul = all_no_nul;
if plan.plain && all_no_nul {
let ok: bool = 'find_11: { for i in 0..w {
if !rdx_all_le8(&parts[i as usize].rows) {
break 'find_11 false;
}
}
true
 };
plan.all_le8 = ok;
}
let skip = rdx_common(data, plan, &mut parts);
if skip != 8 {
plan.all_le8 = false;
}
let par_unstable: bool = !opts.stable && (!opts.unique || plan.plain);
let mut stripes = rdx_transpose_balance(rdx_transpose(parts, par_unstable), w);
let keep_le8: bool = plan.all_le8;
rt::tasks::par_for_chunks_mut::<Stripe>(&mut stripes, 1, |_i, tile| {
rdx_finish(data, plan, opts, skip, &mut tile[0]);
tile[0].all_le8 = keep_le8;
});
Some(SortedRun::Indexed(stripes))
}

pub(crate) fn rdx_sort(data: &[u8], opts: &Options, workers: u64, work_cap: u64) -> SortedRun {
match rdx_sort_bounded(data, opts, workers, u64::MAX, work_cap) {
Some(run) => run,
None => SortedRun::Indexed(Vec::new()),
}
}
