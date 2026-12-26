//! Splitting the input at record boundaries, and checking plain byte order
//! without an index.
use crate::engine::for_each_slot;
use crate::simd::{Block, find};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The first `delim`, or the length of `data`. Only input without one near the
/// start is searched by several workers.
pub fn find_parallel(data: &[u8], delim: u8, workers: usize) -> usize {
    const PROBE: usize = 1 << 16;
    const PART: usize = 1 << 21;
    let n = data.len();
    let head = find(data, 0, n.min(PROBE), delim);
    if head < n.min(PROBE) || n <= PROBE {
        return head;
    }
    let rest = n - PROBE;
    let w = workers.min(rest / PART);
    if w <= 1 || rest < 2 * PART {
        return find(data, PROBE, n, delim);
    }
    let best = AtomicUsize::new(n);
    for_each_slot(&mut vec![(); w], |i, ()| {
        let mut at = PROBE + rest / w * i;
        let end = if i + 1 == w {
            n
        } else {
            PROBE + rest / w * (i + 1)
        };
        while at < end && best.load(Ordering::Relaxed) > at {
            let to = end.min(at + 2 * PART);
            let hit = find(data, at, to, delim);
            if hit < to {
                best.fetch_min(hit, Ordering::Relaxed);
                return;
            }
            at = to;
        }
    });
    best.into_inner()
}

/// `w` ranges that end at record boundaries, as `w + 1` cuts. `first` is the
/// position of the first delimiter. Long records can leave ranges empty.
pub fn split(data: &[u8], delim: u8, w: usize, first: usize) -> Vec<usize> {
    let n = data.len();
    let mut at = (first + 1).min(n);
    let mut cuts = Vec::with_capacity(w + 1);
    cuts.push(0);
    for i in 1..=w {
        let target = if i == w { n } else { n / w * i };
        if target > at {
            at = (find(data, target, n, delim) + 1).min(n);
        }
        cuts.push(at);
    }
    cuts
}

/// Start of the record that ends at `end`, in a range starting at `lo`.
pub fn prev_start(data: &[u8], lo: usize, end: usize, delim: u8) -> usize {
    memchr::memrchr(delim, &data[lo..end]).map_or(lo, |p| lo + p + 1)
}

/// Whether `b` may not follow `a` in plain byte order.
#[inline]
pub fn plain_disorder(a: &[u8], b: &[u8], reverse: bool, unique: bool) -> bool {
    let order = if reverse { b.cmp(a) } else { a.cmp(b) };
    order.is_gt() || unique && order.is_eq()
}

/// The first record of `data[lo..hi]` that breaks the order: its 1-based number
/// there and its range. Otherwise the number of records. Compares the first
/// words before anything else. `None` when `stop` says that it does not matter.
#[inline(always)]
pub fn first_bad(
    data: &[u8],
    (lo, hi): (usize, usize),
    delim: u8,
    bad: impl Fn(&[u8], &[u8], u64, u64) -> bool,
    stop: impl Fn() -> bool,
) -> Option<Result<usize, (usize, usize, usize)>> {
    let word = |s: &[u8]| s.first_chunk().map_or(0, |w| u64::from_be_bytes(*w));
    let (mut start, mut lines) = (lo, 0);
    let mut prev: Option<(&[u8], u64)> = None;
    let mut visit = |end: usize| {
        let line = &data[start..end];
        lines += 1;
        let w = word(line);
        if prev.is_some_and(|(p, pw)| bad(p, line, pw, w)) {
            return Some((lines, start, end));
        }
        prev = Some((line, w));
        start = end + 1;
        None
    };
    let (blocks, tail) = data[lo..hi].as_chunks::<64>();
    for (i, bytes) in blocks.iter().enumerate() {
        if i % 64 == 0 && stop() {
            return None;
        }
        let mut hits = Block::load(bytes).eq(delim);
        while hits != 0 {
            if let Some(hit) = visit(lo + i * 64 + hits.trailing_zeros() as usize) {
                return Some(Err(hit));
            }
            hits &= hits - 1;
        }
    }
    let from = hi - tail.len();
    for p in memchr::memchr_iter(delim, tail) {
        if let Some(hit) = visit(from + p) {
            return Some(Err(hit));
        }
    }
    if data[lo..hi].last().is_some_and(|b| *b != delim)
        && let Some(hit) = visit(hi)
    {
        return Some(Err(hit));
    }
    Some(Ok(lines))
}

/// `first_bad` for plain byte order.
pub fn first_bad_plain(
    data: &[u8],
    range: (usize, usize),
    delim: u8,
    reverse: bool,
    unique: bool,
    stop: impl Fn() -> bool,
) -> Option<Result<usize, (usize, usize, usize)>> {
    let bad = |a: &[u8], b: &[u8], x: u64, y: u64| {
        if x != y && a.len() >= 8 && b.len() >= 8 {
            if reverse { x < y } else { x > y }
        } else {
            plain_disorder(a, b, reverse, unique)
        }
    };
    first_bad(data, range, delim, bad, stop)
}

/// A few pairs that settle most unsorted input: the first ones, and those
/// around every cut.
fn looks_ordered(
    data: &[u8],
    cuts: &[usize],
    delim: u8,
    first: usize,
    reverse: bool,
    unique: bool,
) -> bool {
    let n = data.len();
    let pairs = |lo: usize, mut end: usize, hi: usize, count: usize| {
        let mut prev = lo;
        for _ in 0..count {
            let start = end + 1;
            if start >= hi {
                break;
            }
            let next = find(data, start, hi, delim);
            if plain_disorder(&data[prev..end], &data[start..next], reverse, unique) {
                return false;
            }
            (prev, end) = (start, next);
        }
        true
    };
    let mut before: Option<(usize, usize)> = None;
    for (i, c) in cuts.windows(2).enumerate() {
        let (lo, hi) = (c[0], c[1]);
        if lo >= hi {
            continue;
        }
        let end = if i == 0 {
            first
        } else {
            find(data, lo, hi, delim)
        };
        if before.is_some_and(|(a, b)| plain_disorder(&data[a..b], &data[lo..end], reverse, unique))
            || !pairs(lo, end, hi, if before.is_none() { 4 } else { 1 })
        {
            return false;
        }
        let last_end = hi - usize::from(data[hi - 1] == delim);
        let last = if end >= last_end {
            lo
        } else {
            prev_start(data, lo, last_end, delim)
        };
        if last > lo && !pairs(prev_start(data, lo, last - 1, delim), last - 1, hi, 1) {
            return false;
        }
        before = Some((last, last_end));
    }
    let probe = |at: usize| {
        let start = find(data, at, n, delim) + 1;
        start >= n || pairs(start, find(data, start, n, delim), n, 2)
    };
    cuts.len() > 2 || n < 4_096 || probe(n / 3) && probe(n / 3 * 2)
}

/// The number of records if all of them are in order.
pub fn all_ordered(
    data: &[u8],
    cuts: &[usize],
    delim: u8,
    first: usize,
    reverse: bool,
    unique: bool,
) -> Option<usize> {
    if !looks_ordered(data, cuts, delim, first, reverse, unique) {
        return None;
    }
    let stop = AtomicUsize::new(0);
    let mut lines = vec![None; cuts.len() - 1];
    for_each_slot(&mut lines, |i, lines| {
        let stopped = || stop.load(Ordering::Relaxed) != 0;
        let range = (cuts[i], cuts[i + 1]);
        *lines = first_bad_plain(data, range, delim, reverse, unique, stopped).and_then(Result::ok);
        if lines.is_none() {
            stop.store(1, Ordering::Relaxed);
        }
    });
    lines.into_iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_cover_the_input_at_record_boundaries() {
        let data = b"a\nbb\n\ncccccccccc\nd";
        for w in 1..12 {
            let cuts = split(data, b'\n', w, 1);
            assert_eq!((cuts.len(), cuts[0], cuts[w]), (w + 1, 0, data.len()));
            assert!(
                cuts[1..w]
                    .iter()
                    .all(|c| data[c - 1] == b'\n' || *c == data.len())
            );
        }
    }

    #[test]
    fn order_checks_agree_with_a_sorted_copy() {
        let mut rows: Vec<String> = (0..500).map(|i| format!("{:03}-row", i / 2)).collect();
        for at in [None, Some(0), Some(77), Some(499)] {
            if let Some(at) = at {
                rows[at] = "zzz".into();
            }
            let data = rows.join("\n");
            let data = data.as_bytes();
            for (reverse, unique) in [(false, false), (true, false), (false, true)] {
                let bad = rows.windows(2).position(|w| {
                    plain_disorder(w[0].as_bytes(), w[1].as_bytes(), reverse, unique)
                });
                let whole = (0, data.len());
                let got = first_bad_plain(data, whole, b'\n', reverse, unique, || false).unwrap();
                assert_eq!(got.map_err(|h| h.0), bad.map_or(Ok(500), |i| Err(i + 2)));
                let first = rows[0].len();
                for w in [1, 3] {
                    let cuts = split(data, b'\n', w, first);
                    let all = all_ordered(data, &cuts, b'\n', first, reverse, unique);
                    // A range does not see the pair around its own cut.
                    assert_eq!(all.is_some(), bad.is_none(), "{at:?} {w}");
                }
            }
        }
    }
}
