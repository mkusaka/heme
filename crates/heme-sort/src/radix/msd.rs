//! Stable MSD radix sorting of index entries by their words, the unstable
//! in-place partition, and the exchange of buckets between workers.
use super::{Rec, Stripe, shift_for};
use crate::engine::for_each_slot;

/// Runs up to this length are sorted by insertion.
pub const LEAF: usize = 24;
/// Bucket counts grow with the run: 16, 64, 256, 2,048, then 32,768.
const RADIX16: usize = 64;
const RADIX64: usize = 256;
const RADIX2048: usize = 4_096;
const WIDE: usize = 12_288;
const WIDE_BITS: u32 = 15;

/// Orders two entries without a branch; equal words keep their order.
#[inline(always)]
fn ordered(a: Rec, b: Rec) -> (Rec, Rec) {
    let gt = a.key > b.key;
    let pick = |x: Rec, y: Rec| Rec {
        key: if gt { y.key } else { x.key },
        off: if gt { y.off } else { x.off },
        len: if gt { y.len } else { x.len },
    };
    (pick(a, b), pick(b, a))
}

#[inline(always)]
pub fn sort3(r: [Rec; 3]) -> [Rec; 3] {
    let (a, b) = ordered(r[0], r[1]);
    let (b, c) = ordered(b, r[2]);
    let (a, b) = ordered(a, b);
    [a, b, c]
}

#[inline(always)]
pub fn sort4(r: [Rec; 4]) -> [Rec; 4] {
    let (a0, a1) = ordered(r[0], r[1]);
    let (a2, a3) = ordered(r[2], r[3]);
    let (b1, b2) = ordered(a1, a2);
    let (r0, c1) = ordered(a0, b1);
    let (c2, r3) = ordered(b2, a3);
    let (r1, r2) = ordered(c1, c2);
    [r0, r1, r2, r3]
}

/// Stable insertion sort that takes two entries at a time. `next(i)` yields
/// entry `i`, which may still sit in `dst` itself.
#[inline(always)]
fn insert_pairs(dst: &mut [Rec], next: impl Fn(&[Rec], usize) -> Rec) {
    let n = dst.len();
    let mut i = 0;
    while i + 1 < n {
        let (lo, hi) = ordered(next(dst, i), next(dst, i + 1));
        let mut j = i;
        while j > 0 && dst[j - 1].key > hi.key {
            dst[j + 1] = dst[j - 1];
            j -= 1;
        }
        dst[j + 1] = hi;
        while j > 0 && dst[j - 1].key > lo.key {
            dst[j] = dst[j - 1];
            j -= 1;
        }
        dst[j] = lo;
        i += 2;
    }
    if i < n {
        let r = next(dst, i);
        while i > 0 && dst[i - 1].key > r.key {
            dst[i] = dst[i - 1];
            i -= 1;
        }
        dst[i] = r;
    }
}

pub fn insertion(rows: &mut [Rec]) {
    insert_pairs(rows, |rows, i| rows[i]);
}

/// Sorts `src` straight into `dst`, which saves a copy when a leaf ends up on
/// the wrong side.
pub fn insertion_into(src: &[Rec], dst: &mut [Rec]) {
    let src = &src[..dst.len()];
    insert_pairs(dst, |_, i| src[i]);
}

/// Smallest and largest word.
#[inline]
pub fn bounds(rows: &[Rec]) -> (u64, u64) {
    let wider = |(lo, hi): (u64, u64), r: &Rec| (lo.min(r.key), hi.max(r.key));
    rows.iter().fold((u64::MAX, 0), wider)
}

/// Stably scatters `src` into `dst` by `BITS` bits at `shift` above `min`. Then
/// bucket `b` is `ends[b]..ends[b + 1]`. `ends` starts as zeros, one more than
/// there are buckets.
#[inline(always)]
pub fn distribute(src: &[Rec], dst: &mut [Rec], ends: &mut [u32], min: u64, shift: u32) {
    let mask = ends.len() - 2;
    assert!((mask + 1).is_power_of_two());
    assert!(src.len() <= dst.len() && u32::try_from(src.len()).is_ok());
    let slot = |r: &Rec| 1 + ((r.key.wrapping_sub(min) >> shift) as usize & mask);
    for r in src {
        // SAFETY: `slot` is at most `mask + 1`, the last index of `ends`.
        unsafe { *ends.get_unchecked_mut(slot(r)) += 1 };
    }
    let mut at = 0;
    for end in &mut ends[1..] {
        at += std::mem::replace(end, at);
    }
    for r in src {
        // SAFETY: `slot` as above. The counts of all slots add up to `src.len()`,
        // and slot `s` starts where the ones before it end and advances once per
        // entry counted for it, so `pos` stays below `src.len() <= dst.len()`.
        unsafe {
            let end = ends.get_unchecked_mut(slot(r));
            let pos = *end as usize;
            *end += 1;
            *dst.get_unchecked_mut(pos) = *r;
        }
    }
}

/// Sorts `a` by word, using `b` as scratch. The result goes to `b` when `to_b`.
pub fn sort(a: &mut [Rec], b: &mut [Rec], to_b: bool) {
    if a.len() <= LEAF {
        if to_b {
            insertion_into(a, b);
        } else {
            insertion(a);
        }
        return;
    }
    let (min, max) = bounds(a);
    sort_between(a, b, to_b, min, max);
}

/// `sort` for a run whose smallest and largest words are known.
pub fn sort_between(a: &mut [Rec], b: &mut [Rec], to_b: bool, min: u64, max: u64) {
    let (n, span) = (a.len(), max - min);
    if span == 0 {
        if to_b {
            b.copy_from_slice(a);
        }
    } else if n <= LEAF {
        sort(a, b, to_b);
    } else if n <= RADIX16 {
        level(a, b, &mut [0; 17], to_b, min, span, 4);
    } else if n <= RADIX64 {
        level(a, b, &mut [0; 65], to_b, min, span, 6);
    } else if n >= WIDE && span >= 2_048 {
        level(
            a,
            b,
            &mut vec![0; (1 << WIDE_BITS) + 1],
            to_b,
            min,
            span,
            WIDE_BITS,
        );
    } else if n >= RADIX2048 && span >= 256 {
        level(a, b, &mut [0; 2_049], to_b, min, span, 11);
    } else {
        level(a, b, &mut [0; 257], to_b, min, span, 8);
    }
}

/// One radix pass, after which source and scratch have changed roles.
#[inline(always)]
pub fn level(
    a: &mut [Rec],
    b: &mut [Rec],
    ends: &mut [u32],
    to_b: bool,
    min: u64,
    span: u64,
    bits: u32,
) {
    // Scaling to the actual range skips digits that all words share.
    let shift = (64 - bits).saturating_sub(span.leading_zeros());
    distribute(a, b, ends, min, shift);
    if shift == 0 {
        if !to_b {
            a.copy_from_slice(b);
        }
        return;
    }
    let buckets = (span >> shift) as usize + 1;
    let mut lo = 0;
    for end in &ends[1..=buckets] {
        let hi = *end as usize;
        if lo < hi {
            finish(&mut a[lo..hi], &mut b[lo..hi], !to_b);
        }
        lo = hi;
    }
}

/// Sorts a bucket that sits in `b`; the result goes to `a` when `to_a`.
#[inline(always)]
pub fn finish(a: &mut [Rec], b: &mut [Rec], to_a: bool) {
    match b {
        [r] => {
            if to_a {
                a[0] = *r;
            }
        }
        [r, s] => {
            let (r, s) = ordered(*r, *s);
            (if to_a { a } else { b }).copy_from_slice(&[r, s]);
        }
        [r, s, t] => {
            let sorted = sort3([*r, *s, *t]);
            (if to_a { a } else { b }).copy_from_slice(&sorted);
        }
        [r, s, t, u] => {
            let sorted = sort4([*r, *s, *t, *u]);
            (if to_a { a } else { b }).copy_from_slice(&sorted);
        }
        _ => sort(b, a, to_a),
    }
}

/// American-flag partition by eight bits: no scratch, but not stable. Bucket `b`
/// becomes `ends[b]..ends[b + 1]`.
pub fn partition_in_place(rows: &mut [Rec], min: u64, shift: u32) -> Vec<usize> {
    assert!(u32::try_from(rows.len()).is_ok());
    let bucket = |r: Rec| (r.key.wrapping_sub(min) >> shift) as usize & 255;
    let mut next = [0u32; 256];
    for r in rows.iter() {
        next[bucket(*r)] += 1;
    }
    let mut ends = Vec::with_capacity(257);
    ends.push(0);
    let mut at = 0;
    for n in &mut next {
        at += std::mem::replace(n, at);
        ends.push(at as usize);
    }
    let n = rows.len();
    for b in 0..255 {
        let stop = ends[b + 1];
        let mut at = next[b] as usize;
        // A big bucket is filled through two exchange cycles at a time, whose
        // cache misses overlap.
        if n >= 1 << 18 && stop > at + 8 && (stop - at) * 3 <= n - at {
            at = fill_two_cycles(rows, &mut next, b, at, stop, &bucket);
        }
        while at < stop {
            let mut item = rows[at];
            let mut to = bucket(item);
            if to != b {
                while to != b {
                    let slot = &mut next[to];
                    std::mem::swap(&mut rows[*slot as usize], &mut item);
                    *slot += 1;
                    to = bucket(item);
                }
                rows[at] = item;
            }
            at += 1;
        }
        next[b] = at as u32;
    }
    ends
}

/// An entry on its way to its bucket, and the hole it left.
#[derive(Clone, Copy)]
struct Cycle {
    hole: usize,
    item: Rec,
    to: usize,
}

fn fill_two_cycles(
    rows: &mut [Rec],
    next: &mut [u32; 256],
    b: usize,
    mut at: usize,
    stop: usize,
    bucket: &impl Fn(Rec) -> usize,
) -> usize {
    let idle = Cycle {
        hole: 0,
        item: Rec::BLANK,
        to: b,
    };
    let mut cycles = [idle; 2];
    let step = |rows: &mut [Rec], next: &mut [u32; 256], c: &mut Cycle| {
        let slot = &mut next[c.to];
        std::mem::swap(&mut rows[*slot as usize], &mut c.item);
        *slot += 1;
        c.to = bucket(c.item);
    };
    loop {
        for c in &mut cycles {
            while c.to == b && at < stop {
                let item = rows[at];
                let to = bucket(item);
                if to != b {
                    *c = Cycle { hole: at, item, to };
                }
                at += 1;
            }
        }
        if cycles.iter().any(|c| c.to == b) {
            break;
        }
        let [x, y] = &mut cycles;
        while x.to != b && y.to != b {
            step(rows, next, x);
            step(rows, next, y);
        }
        for c in &cycles {
            if c.to == b {
                rows[c.hole] = c.item;
            }
        }
    }
    for c in &mut cycles {
        if c.to != b {
            while c.to != b {
                step(rows, next, c);
            }
            rows[c.hole] = c.item;
        }
    }
    at
}

/// Partitions one stripe by eight bits, in place when order may be lost.
fn partition(part: &mut Stripe, min: u64, shift: u32, unstable: bool) {
    if unstable && part.rows.len() >= RADIX2048 {
        part.ends = partition_in_place(&mut part.rows, min, shift);
    } else {
        *part = scatter(&part.rows, Vec::new(), min, shift);
    }
}

/// `n` blank entries, in the memory of `spare` when it is large enough.
pub fn blank_rows(mut spare: Vec<Rec>, n: usize) -> Vec<Rec> {
    if spare.capacity() < n {
        spare = Vec::new();
    }
    spare.clear();
    spare.resize(n, Rec::BLANK);
    spare
}

/// Stably copies rows into buckets of eight bits.
fn scatter(src: &[Rec], spare: Vec<Rec>, min: u64, shift: u32) -> Stripe {
    let mut rows = blank_rows(spare, src.len());
    let mut ends = [0; 257];
    distribute(src, &mut rows, &mut ends, min, shift);
    let ends = [0].into_iter().chain(ends[1..].iter().map(|e| *e as usize));
    Stripe {
        rows,
        ends: ends.collect(),
        ..Stripe::default()
    }
}

/// Worker boundaries between buckets, each target rank rounded to the nearer
/// edge. Equal words stay together, so some workers may get nothing.
fn bucket_cuts(parts: &[Stripe], total: usize) -> Vec<usize> {
    let w = parts.len();
    let mut cuts = vec![0; w + 1];
    cuts[w] = 256;
    let (mut lane, mut before) = (1, 0);
    for d in 1..257 {
        let after = parts.iter().map(|p| p.ends[d]).sum();
        while lane < w && total * lane / w <= after {
            let target = total * lane / w;
            cuts[lane] = if target - before < after - target {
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

/// Collects buckets `lo..hi` of all parts, in part order.
fn collect(parts: &[Stripe], lo: usize, hi: usize) -> Stripe {
    let n = parts.iter().map(|p| p.ends[hi] - p.ends[lo]).sum();
    let mut rows = Vec::with_capacity(n);
    let mut ends = Vec::with_capacity(hi - lo + 1);
    ends.push(0);
    for d in lo..hi {
        for p in parts {
            rows.extend_from_slice(&p.rows[p.ends[d]..p.ends[d + 1]]);
        }
        ends.push(rows.len());
    }
    Stripe {
        rows,
        ends,
        ..Stripe::default()
    }
}

/// Index buffers that later steps may reuse.
pub type Spares = Vec<Vec<Rec>>;

/// Turns stripes of the input into stripes of the key range: every worker
/// partitions its own rows, then gathers its buckets from all others. The memory
/// of the old stripes comes back as `Spares`: the allocator may keep blocks that
/// large resident without using them again.
pub fn transpose(mut parts: Vec<Stripe>, unstable: bool) -> (Vec<Stripe>, Spares) {
    let min = parts.iter().map(|p| p.min).min().unwrap_or(0);
    let max = parts.iter().map(|p| p.max).max().unwrap_or(0);
    if parts.iter().all(|p| p.rows.is_empty()) {
        return (vec![], vec![]);
    }
    let shift = shift_for(min, max);
    for_each_slot(&mut parts, |_, part| partition(part, min, shift, unstable));
    let out = exchange(&parts);
    (out, parts.into_iter().map(|p| p.rows).collect())
}

/// Gathers the buckets of partitioned stripes into one stripe per worker.
fn exchange(parts: &[Stripe]) -> Vec<Stripe> {
    let total = parts.iter().map(|p| p.rows.len()).sum();
    let cuts = bucket_cuts(parts, total);
    let mut out: Vec<Stripe> = parts.iter().map(|_| Stripe::default()).collect();
    for_each_slot(&mut out, |i, stripe| {
        *stripe = collect(parts, cuts[i], cuts[i + 1]);
    });
    out
}

/// The bucket of `s` with more than `limit` rows, if there is one.
pub fn heavy_bucket(s: &Stripe, limit: usize) -> Option<(usize, usize)> {
    let ranges = s.ends.windows(2).map(|w| (w[0], w[1]));
    ranges
        .max_by_key(|(lo, hi)| hi - lo)
        .filter(|(lo, hi)| hi - lo > limit)
}

/// Splits a bucket that holds more than 3/8 of all rows again, by its next
/// differing bits, so that it does not keep a single worker busy.
pub fn balance(
    stripes: Vec<Stripe>,
    spares: &mut Spares,
    workers: usize,
    min_split: usize,
) -> Vec<Stripe> {
    let workers = workers.min(32);
    let total: usize = stripes.iter().map(|s| s.rows.len()).sum();
    let limit = (total / 8 * 3).max(min_split);
    if workers < 2 || total <= limit || stripes.iter().all(|s| heavy_bucket(s, limit).is_none()) {
        return stripes;
    }
    let mut out = Vec::with_capacity(stripes.len() + workers);
    for s in stripes {
        let Some((lo, hi)) = heavy_bucket(&s, limit) else {
            out.push(s);
            continue;
        };
        // Upstream copies the chunks before it scatters them; that copy is saved.
        let chunk = (hi - lo).div_ceil(workers);
        let chunks: Vec<&[Rec]> = s.rows[lo..hi].chunks(chunk).collect();
        let mut ranges = vec![(0, 0); chunks.len()];
        for_each_slot(&mut ranges, |i, range| *range = bounds(chunks[i]));
        let min = ranges.iter().map(|r| r.0).min().unwrap_or(0);
        let max = ranges.iter().map(|r| r.1).max().unwrap_or(0);
        if min >= max {
            out.push(s);
            continue;
        }
        let mut parts: Vec<Stripe> = (chunks.iter())
            .map(|_| Stripe {
                rows: spares.pop().unwrap_or_default(),
                ..Stripe::default()
            })
            .collect();
        for_each_slot(&mut parts, |i, part| {
            let spare = std::mem::take(&mut part.rows);
            *part = scatter(chunks[i], spare, min, shift_for(min, max));
        });
        let slice = |from: usize, to: usize| Stripe {
            rows: s.rows[from..to].to_vec(),
            ends: (s.ends.iter().filter(|e| (from..=to).contains(e)))
                .map(|e| e - from)
                .collect(),
            ..Stripe::default()
        };
        if lo > 0 {
            out.push(slice(0, lo));
        }
        out.extend(exchange(&parts).into_iter().filter(|s| !s.rows.is_empty()));
        spares.extend(parts.into_iter().map(|p| p.rows));
        if hi < s.rows.len() {
            out.push(slice(hi, s.rows.len()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows whose offsets tell their original order.
    fn rows(n: usize, span: u64) -> Vec<Rec> {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        (0..n as u32)
            .map(|off| Rec {
                key: 1_000_000 + next() % span,
                off,
                len: 0,
            })
            .collect()
    }

    fn sorted(rows: &[Rec]) -> Vec<Rec> {
        let mut want = rows.to_vec();
        want.sort_by_key(|r| r.key);
        want
    }

    #[test]
    fn every_size_and_range_sorts_stably_to_both_sides() {
        let sizes = [0, 1, 2, 3, 4, 5, 23, 24, 25, 64, 65, 256, 257];
        let large: &[usize] = if cfg!(miri) {
            &[]
        } else {
            &[4_096, 5_000, 12_288, 40_000]
        };
        for n in sizes.iter().chain(large) {
            for span in [1, 3, 200, 255, 256, 2_047, 5_000, 1 << 40, u64::MAX >> 1] {
                let input = rows(*n, span);
                let want = sorted(&input);
                for to_b in [false, true] {
                    let (mut a, mut b) = (input.clone(), vec![Rec::BLANK; *n]);
                    sort(&mut a, &mut b, to_b);
                    assert!((if to_b { b } else { a }) == want, "{n} rows below {span}");
                }
            }
        }
    }

    #[test]
    fn the_in_place_partition_keeps_every_row() {
        let sizes: &[usize] = if cfg!(miri) {
            &[0, 1, 500]
        } else {
            &[0, 1, 500, 300_000]
        };
        for n in sizes {
            for span in [1, 7, 300, 1 << 50] {
                let input = rows(*n, span);
                let (min, max) = bounds(&input);
                let shift = if *n == 0 { 0 } else { shift_for(min, max) };
                let mut got = input.clone();
                let ends = partition_in_place(&mut got, min, shift);
                assert_eq!((ends.len(), ends[256]), (257, *n));
                for b in 0..256 {
                    let bucket = &got[ends[b]..ends[b + 1]];
                    assert!(
                        bucket
                            .iter()
                            .all(|r| ((r.key - min) >> shift) as usize == b)
                    );
                }
                got.sort_by_key(|r| r.off);
                assert!(got == input);
            }
        }
    }
}
