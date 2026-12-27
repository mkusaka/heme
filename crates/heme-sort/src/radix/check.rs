//! `apps/bsort/radix/check.blood`.
use crate::*;

pub(crate) const RDX_FIND_PROBE: u64 = 65_536;

pub(crate) const RDX_FIND_PAR_MIN: u64 = 4_194_304;

pub(crate) const RDX_FIND_SLICE: u64 = 4_194_304;

/// Lowers `stop` monotonically to `min(stop, val)`.
#[inline]
pub(crate) fn rdx_stop_mark(stop: &Atomic<u64>, val: u64) {
let mut cur = stop.load(rt::sync::Ordering::Relaxed);
while val < cur {
let (prev, ok) = stop.compare_exchange(cur, val, rt::sync::Ordering::Relaxed, rt::sync::Ordering::Relaxed);
if ok {
return;
}
cur = prev;
}
}

/// Partition `data` into `w` delimiter-aligned slices (`cuts.len() == w + 1`),
/// given `first` (the index of the first `delim` in `data`, or `data.len`).
/// Empty slices are possible when one record spans multiple targets.
pub(crate) fn rdx_split(data: &[u8], delim: u8, w: u64, first: u64) -> Vec<u64> {
let mut cuts: Vec<u64> = Vec::with_capacity((w + 1) as usize);
cuts.push(0);
let mut at: u64 = if first < data.len() as u64 {
first + 1
} else {
data.len() as u64
};
for i in 0..w {
let target = if i + 1 == w {
data.len() as u64
} else {
data.len() as u64 / w * (i + 1)
};
if target > at {
at = rt::bytes::find_byte(data, target, data.len() as u64, delim);
if at < data.len() as u64 {
at += 1;
}
}
cuts.push(at);
}
cuts
}

/// Returns the first offset of `delim` in `data`, or `data.len` if absent.
/// Probes the leading 64 KiB on the caller so dense inputs never wake the pool;
/// larger scans split across `workers` and stop later lanes once an earlier lane hits.
pub(crate) fn rdx_find_byte_par(data: &[u8], delim: u8, workers: u64) -> u64 {
let n = data.len() as u64;
let probe = rdx_min(n, RDX_FIND_PROBE);
let head = rt::bytes::find_byte(data, 0, probe, delim);
if head < probe || probe == n {
return head;
}
let rem = n - probe;
if workers <= 1 || rem < RDX_FIND_PAR_MIN {
return rt::bytes::find_byte(data, probe, n, delim);
}
let w = rdx_min(workers, rem / (RDX_FIND_PAR_MIN / 2));
if w <= 1 {
return rt::bytes::find_byte(data, probe, n, delim);
}
let best = rt::Atomic::<u64>::new(n);
let mut slots: Vec<u64> = vec![0; w as usize];
rt::tasks::par_for_chunks_mut::<u64>(&mut slots, 1, |i, _slot| {
let lo = probe + rem / w * i;
let hi = if i + 1 == w {
n
} else {
probe + rem / w * (i + 1)
};
let mut at = lo;
while at < hi {
if best.load(rt::sync::Ordering::Relaxed) <= at {
return;
}
let end = rdx_min(hi, at + RDX_FIND_SLICE);
let hit = rt::bytes::find_byte(data, at, end, delim);
if hit < end {
rdx_stop_mark(&best, hit);
return;
}
at = end;
}
});
best.into_inner()
}

/// Start offset of the record ending at `end` (the delimiter index, or `hi` when
/// unterminated) inside the delimiter-aligned range starting at `lo`.
#[inline]
pub(crate) fn rdx_prev_line_start(data: &[u8], lo: u64, end: u64, delim: u8) -> u64 {
match rt::bytes::rfind_byte(&data[lo as usize..end as usize], delim) {
Some(pos) => lo + pos + 1,
None => lo,
}
}

/// Result of checking one delimiter-aligned stripe for ordering.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StripeCheck {
pub(crate) lines: u64,
pub(crate) bad: bool,
pub(crate) bad_lo: u64,
pub(crate) bad_hi: u64,
pub(crate) bad_line: u64,
}

#[inline]
pub(crate) fn rdx_check_empty() -> StripeCheck {
StripeCheck { lines: 0, bad: false, bad_lo: 0, bad_hi: 0, bad_line: 0 }
}

#[inline]
pub(crate) fn rdx_words_disorder(pw_le: u64, cw_le: u64, reverse: bool) -> bool {
let p = pw_le.swap_bytes();
let c = cw_le.swap_bytes();
if reverse {
p < c
} else {
p > c
}
}

/// Plain-byte disorder ordering mode (replaces paired boolean parameters).
#[derive(Clone, Copy, Debug)]
pub(crate) enum CheckOrder {
Asc,
AscUnique,
Desc,
DescUnique,
}

#[cold]
pub(crate) fn rdx_tail_disorder_slow(data: &[u8], p_lo: u64, p_len: u64, c_lo: u64, c_len: u64, ord: CheckOrder) -> bool {
let reverse: bool = matches!(ord, CheckOrder::Desc | CheckOrder::DescUnique);
let unique: bool = matches!(ord, CheckOrder::AscUnique | CheckOrder::DescUnique);
eng_plain_disorder(&data[p_lo.wrapping_add(8) as usize..p_lo.wrapping_add(p_len) as usize], &data[c_lo.wrapping_add(8) as usize..c_lo.wrapping_add(c_len) as usize], reverse, unique)
}

/// Always-inline disorder check for two records >= 8 bytes whose leading 8-byte words already matched.
/// Compares 8-byte words inline for tails up to 64 bytes (avoiding out-of-line `std.bytes.cmp`),
/// deferring longer shared prefixes to `rdx_tail_disorder_slow`.
#[inline(always)]
pub(crate) fn rdx_tail_disorder(data: &[u8], p_lo: u64, p_len: u64, c_lo: u64, c_len: u64, ord: CheckOrder) -> bool {
let reverse: bool = matches!(ord, CheckOrder::Desc | CheckOrder::DescUnique);
let unique: bool = matches!(ord, CheckOrder::AscUnique | CheckOrder::DescUnique);
let common: u64 = if p_len < c_len {
p_len
} else {
c_len
};
if common <= 72 {
let mut k: u64 = 8;
while k.wrapping_add(8) <= common {
let pw: u64 = load_u64_le(data, p_lo.wrapping_add(k));
let cw: u64 = load_u64_le(data, c_lo.wrapping_add(k));
if pw != cw {
return rdx_words_disorder(pw, cw, reverse);
}
k = k.wrapping_add(8);
}
if k < common {
let t: u64 = common.wrapping_sub(8);
let pw: u64 = load_u64_le(data, p_lo.wrapping_add(t));
let cw: u64 = load_u64_le(data, c_lo.wrapping_add(t));
if pw != cw {
return rdx_words_disorder(pw, cw, reverse);
}
}
if p_len == c_len {
return unique;
}
return if reverse {
p_len < c_len
} else {
p_len > c_len
};
}
rdx_tail_disorder_slow(data, p_lo, p_len, c_lo, c_len, ord)
}

/// Inline disorder check when at least one record is shorter than 8 bytes.
#[inline(always)]
pub(crate) fn rdx_short_disorder(data: &[u8], p_lo: u64, p_len: u64, c_lo: u64, c_len: u64, ord: CheckOrder) -> bool {
let reverse: bool = matches!(ord, CheckOrder::Desc | CheckOrder::DescUnique);
let unique: bool = matches!(ord, CheckOrder::AscUnique | CheckOrder::DescUnique);
let common: u64 = if p_len < c_len {
p_len
} else {
c_len
};
let mut k: u64 = 0;
while k < common {
let pb: u8 = data[p_lo.wrapping_add(k) as usize];
let cb: u8 = data[c_lo.wrapping_add(k) as usize];
if pb != cb {
return if reverse {
pb < cb
} else {
pb > cb
};
}
k = k.wrapping_add(1);
}
if p_len == c_len {
return unique;
}
if reverse {
p_len < c_len
} else {
p_len > c_len
}
}

#[inline(always)]
pub(crate) fn rdx_stripe_check_core(data: &[u8], span: (u64, u64), delim: u8, ord: CheckOrder, stop: &Atomic<u64>, target: (u64, bool)) -> StripeCheck {
let (lo, hi) = span;
let (slot, stop_all) = target;
let reverse: bool = matches!(ord, CheckOrder::Desc | CheckOrder::DescUnique);
let unique: bool = matches!(ord, CheckOrder::AscUnique | CheckOrder::DescUnique);
let n: u64 = data.len() as u64;
if lo > hi || hi > n {
return rdx_check_empty();
}
let mut start = lo;
let mut at = lo;
let mut lines: u64 = 0;
let mut has_prev = false;
let mut prev_lo: u64 = 0;
let mut prev_len: u64 = 0;
let mut prev_w: u64 = 0;
let mut blocks: u64 = 0;
while hi.wrapping_sub(at) >= 64 {
if (blocks & 63) == 0 && stop.load(rt::sync::Ordering::Relaxed) <= slot {
return StripeCheck { lines, bad: true, bad_lo: 0, bad_hi: 0, bad_line: 0 };
}
blocks = blocks.wrapping_add(1);
let mut mask = rt::bytes::mask64(data, at, delim);
while mask != 0 {
let hit = at.wrapping_add(mask.trailing_zeros() as u64);
lines = lines.wrapping_add(1);
let cur_len = hit.wrapping_sub(start);
let cur_w: u64 = if cur_len >= 8 {
load_u64_be(data, start)
} else {
0
};
if has_prev {
let bad: bool = if prev_len >= 8 && cur_len >= 8 {
if prev_w != cur_w {
if reverse {
prev_w < cur_w
} else {
prev_w > cur_w
}
} else {
rdx_tail_disorder(data, prev_lo, prev_len, start, cur_len, ord)
}
} else {
rdx_short_disorder(data, prev_lo, prev_len, start, cur_len, ord)
};
if bad {
rdx_stop_mark(stop, if stop_all {
0
} else {
slot.wrapping_add(1)
});
return StripeCheck { lines, bad: true, bad_lo: start, bad_hi: hit, bad_line: lines };
}
}
has_prev = true;
prev_lo = start;
prev_len = cur_len;
prev_w = cur_w;
start = hit.wrapping_add(1);
mask &= mask.wrapping_sub(1);
}
at = at.wrapping_add(64);
}
let mut scan = if at > start {
at
} else {
start
};
while start < hi {
let hit = rt::bytes::find_byte(data, scan, hi, delim);
lines = lines.wrapping_add(1);
let cur_len = hit.wrapping_sub(start);
if has_prev && eng_plain_disorder(&data[prev_lo as usize..prev_lo.wrapping_add(prev_len) as usize], &data[start as usize..hit as usize], reverse, unique) {
rdx_stop_mark(stop, if stop_all {
0
} else {
slot.wrapping_add(1)
});
return StripeCheck { lines, bad: true, bad_lo: start, bad_hi: hit, bad_line: lines };
}
has_prev = true;
prev_lo = start;
prev_len = cur_len;
start = hit.wrapping_add(1);
scan = start;
}
StripeCheck { lines, bad: false, bad_lo: 0, bad_hi: 0, bad_line: 0 }
}

/// Specialized plain-byte ordering scan for ascending non-unique mode (`!reverse && !unique`).
pub(crate) fn rdx_stripe_check_asc(data: &[u8], lo: u64, hi: u64, delim: u8, stop: &Atomic<u64>, slot: u64, stop_all: bool) -> StripeCheck {
rdx_stripe_check_core(data, (lo, hi), delim, CheckOrder::Asc, stop, (slot, stop_all))
}

/// Zero-allocation plain-byte ordering scan over `data[lo..hi]`, shared by `-c`
/// and the presorted fast path. Walks 64-byte delimiter masks and caches the
/// previous record's leading 8-byte word. When `stop_all` is true any disorder
/// aborts all lanes; otherwise only lanes strictly after `slot` abort so `-c`
/// always finds the earliest disorder and exact line count.
pub(crate) fn rdx_stripe_check_plain(data: &[u8], lo: u64, hi: u64, delim: u8, reverse: bool, unique: bool, stop: &Atomic<u64>, slot: u64, stop_all: bool) -> StripeCheck {
if !reverse && !unique {
return rdx_stripe_check_asc(data, lo, hi, delim, stop, slot, stop_all);
}
let ord: CheckOrder = if reverse {
if unique {
CheckOrder::DescUnique
} else {
CheckOrder::Desc
}
} else {
CheckOrder::AscUnique
};
rdx_stripe_check_core(data, (lo, hi), delim, ord, stop, (slot, stop_all))
}

/// Checks up to `pairs` adjacent records following the already-located first
/// record `data[first_lo..first_hi]` within `hi`.
pub(crate) fn rdx_pairs_after_plain(data: &[u8], first_lo: u64, first_hi: u64, hi: u64, delim: u8, reverse: bool, unique: bool, pairs: u64) -> bool {
if first_hi >= hi {
return false;
}
let mut prev_lo = first_lo;
let mut prev_hi = first_hi;
let mut start = first_hi + 1;
let mut seen: u64 = 0;
while seen < pairs && start < hi {
let end = rt::bytes::find_byte(data, start, hi, delim);
if eng_plain_disorder(&data[prev_lo as usize..prev_hi as usize], &data[start as usize..end as usize], reverse, unique) {
return true;
}
if end >= hi {
return false;
}
prev_lo = start;
prev_hi = end;
start = end + 1;
seen += 1;
}
false
}

/// Checks up to `pairs` adjacent records starting at `lo` within `hi`.
pub(crate) fn rdx_head_disorder_plain(data: &[u8], lo: u64, hi: u64, delim: u8, reverse: bool, unique: bool, pairs: u64) -> bool {
if lo >= hi {
return false;
}
let first_hi = rt::bytes::find_byte(data, lo, hi, delim);
rdx_pairs_after_plain(data, lo, first_hi, hi, delim, reverse, unique, pairs)
}

/// Cheap O(w) probe before scanning the whole input. Verifies the leading pairs,
/// every cross-stripe boundary pair (in order across non-empty stripes), and each
/// stripe's first and last pair without rescanning a known `first` delimiter.
pub(crate) fn rdx_probe_plain_order(data: &[u8], cuts: &[u64], delim: u8, first: u64, reverse: bool, unique: bool) -> bool {
let n = data.len() as u64;
if n == 0 || first + 1 >= n {
return true;
}
let mut has_prev = false;
let mut prev_lo: u64 = 0;
let mut prev_hi: u64 = 0;
for i in 0..cuts.len() as u64 - 1 {
let lo = cuts[i as usize];
let hi = cuts[(i + 1) as usize];
if lo >= hi {
continue;
}
let first_end = if i == 0 {
first
} else {
rt::bytes::find_byte(data, lo, hi, delim)
};
if has_prev && eng_plain_disorder(&data[prev_lo as usize..prev_hi as usize], &data[lo as usize..first_end as usize], reverse, unique) {
return false;
}
let head_pairs: u64 = if !has_prev {
4
} else {
1
};
if rdx_pairs_after_plain(data, lo, first_end, hi, delim, reverse, unique, head_pairs) {
return false;
}
let last_end = if data[(hi - 1) as usize] == delim {
hi - 1
} else {
hi
};
let last_start = if first_end >= last_end {
lo
} else {
rdx_prev_line_start(data, lo, last_end, delim)
};
if last_start > lo {
let pen_end = last_start - 1;
let pen_start = rdx_prev_line_start(data, lo, pen_end, delim);
if eng_plain_disorder(&data[pen_start as usize..pen_end as usize], &data[last_start as usize..last_end as usize], reverse, unique) {
return false;
}
}
prev_lo = last_start;
prev_hi = last_end;
has_prev = true;
}
if cuts.len() <= 2 && n >= 4096 {
let p1 = rt::bytes::find_byte(data, n / 3, n, delim);
if p1 < n && rdx_head_disorder_plain(data, p1 + 1, n, delim, reverse, unique, 2) {
return false;
}
let p2 = rt::bytes::find_byte(data, n / 3 * 2, n, delim);
if p2 < n && rdx_head_disorder_plain(data, p2 + 1, n, delim, reverse, unique, 2) {
return false;
}
}
true
}

/// Checks whether the whole raw buffer is already ordered (strictly when `unique`),
/// returning `(ordered, total_lines)` without allocating an index.
pub(crate) fn rdx_check_plain_all(data: &[u8], cuts: &[u64], delim: u8, first: u64, reverse: bool, unique: bool) -> (bool, u64) {
if !rdx_probe_plain_order(data, cuts, delim, first, reverse, unique) {
return (false, 0);
}
let w = cuts.len() as u64 - 1;
let stop = rt::Atomic::<u64>::new(u64::MAX);
if w <= 1 {
let res = rdx_stripe_check_plain(data, 0, data.len() as u64, delim, reverse, unique, &stop, 0, true);
let _ = stop.into_inner();
return (!res.bad, res.lines);
}
// SAFETY: `StripeCheck` has only numbers and `bool`s, and all of them are zero.
let mut results: Vec<StripeCheck> = unsafe { rt::zeroed(rdx_check_empty(), w as usize) };
rt::tasks::par_for_chunks_mut::<StripeCheck>(&mut results, 1, |i, slot| {
let lo = cuts[i as usize];
let hi = cuts[(i + 1) as usize];
if lo < hi {
slot[0] = rdx_stripe_check_plain(data, lo, hi, delim, reverse, unique, &stop, i, true);
}
});
let _ = stop.into_inner();
let mut total: u64 = 0;
for i in 0..w {
if results[i as usize].bad {
return (false, 0);
}
total += results[i as usize].lines;
}
(true, total)
}
