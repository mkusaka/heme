//! Myers' greedy search with a full trace, for inputs with few changes.
use super::classes::three;
use super::{Edit, HASH_MIX, Lines, root_scale};
use crate::simd::{common_prefix, half, same, word};

/// Rows of the triangular trace that are always computed in full and without tags.
const SHALLOW: usize = 32;

/// Where row `d` starts in the triangular trace. Cell `p` of a row is the furthest line of `a`
/// reached with `p` deletions.
fn row_at(d: usize) -> usize {
    d * (d + 1) / 2
}

/// The last index from `first` to `last` whose start is at most `end`. It is usually near `first`.
fn through(starts: &[usize], first: usize, last: usize, end: usize) -> usize {
    let (mut lo, mut hi, mut step) = (first, last, 8);
    while step < hi - lo {
        if starts[lo + step] > end {
            hi = lo + step - 1;
            break;
        }
        lo += step;
        step <<= 1;
    }
    lo + starts[lo + 1..=hi].partition_point(|s| *s <= end)
}

/// Whether two lines of the same length can be equal, from a few words. Exact up to 24 bytes.
#[inline(always)]
pub fn similar(a: &[u8], b: &[u8]) -> bool {
    let n = a.len();
    if n >= 8 {
        let x = |i: usize| word(a, i) ^ word(b, i);
        return x(0) | x(n - 8) == 0 && (n <= 16 || x((n - 8) >> 1) == 0);
    }
    if n >= 4 {
        return (half(a, 0) ^ half(b, 0)) | (half(a, n - 4) ^ half(b, n - 4)) == 0;
    }
    n == 0 || three(a) == three(b)
}

/// Follows equal lines from `(x, y)`, whose lines are [`similar`].
#[cold]
fn snake_on(a: Lines, b: Lines, x: usize, y: usize) -> usize {
    let (n, m) = (a.len(), b.len());
    let stop = (n - x).min(m - y);
    if a.width(x) > 24 && !same(a.at(x), b.at(y)) {
        return x;
    }
    if stop == 1 || !a.same(x + 1, b, y + 1) {
        return x + 1;
    }
    if stop == 2 {
        return x + 2;
    }
    let (from_a, from_b) = (a.starts[x + 2], b.starts[y + 2]);
    let equal = common_prefix(a.bytes(x + 2, n), b.bytes(y + 2, m));
    let end = through(a.starts, x + 2, x + stop, from_a + equal);
    // The last line of `a` can lack the newline that `b` has.
    if end == n && a.starts[end] - from_a != b.starts[y + end - x] - from_b {
        end - 1
    } else {
        end
    }
}

/// Follows equal lines from `(x, y)`. `y` may have wrapped below zero.
#[inline(always)]
pub fn snake(a: Lines, b: Lines, x: usize, y: usize) -> usize {
    if x < a.len() && y < b.len() {
        let (la, lb) = (a.at(x), b.at(y));
        if la.len() == lb.len() && similar(la, lb) {
            return snake_on(a, b, x, y);
        }
    }
    x
}

/// Appends the script when its size is within the limit of this search.
pub fn append(a: Lines, b: Lines, a0: usize, b0: usize, out: &mut Vec<Edit>) -> bool {
    let Some(edits) = script(a, b) else {
        return false;
    };
    out.extend(edits.into_iter().rev().map(|e| Edit {
        a: e.a + a0,
        b: e.b + b0,
        ..e
    }));
    true
}

/// A few hash bits of every line. Equal tags only allow a match.
fn tags(t: Lines) -> Vec<u32> {
    let mix = |h: u64, w: u64| (h ^ w).wrapping_mul(HASH_MIX);
    (0..t.len())
        .map(|i| {
            let d = t.at(i);
            let n = d.len();
            let mut h = 0xcbf2_9ce4_8422_2325 ^ n as u64;
            if n >= 8 {
                h = mix(h, word(d, 0) ^ word(d, n - 8).rotate_left(29));
                if n > 16 {
                    h = mix(h, word(d, (n - 8) >> 1));
                }
            } else if n >= 4 {
                h = mix(h, u64::from(half(d, 0)) | u64::from(half(d, n - 4)) << 32);
            } else if n > 0 {
                h = mix(h, three(d));
            }
            (h >> 32) as u32
        })
        .collect()
}

/// Computes cells `lo..=hi` of row `d` in place from the row before. Returns the cell that reached
/// the end of both sides.
#[inline(always)]
fn advance(
    cur: &mut [u32],
    (n, m): (usize, usize),
    lo: usize,
    hi: usize,
    snake: impl Fn(usize, usize) -> usize,
) -> Option<usize> {
    let d = cur.len() - 1;
    let mut left = if lo == 0 { 0 } else { cur[lo - 1] };
    // Diagonals below zero wrap around.
    let mut k = d.wrapping_sub(2 * lo);
    for (p, cell) in (lo..).zip(&mut cur[lo..=hi]) {
        let up = *cell;
        let x = if p == 0 {
            up
        } else if p == d {
            left + 1
        } else {
            up.max(left + 1)
        } as usize;
        left = up;
        let end = snake(x, x.wrapping_add(k));
        if end == n && end.wrapping_add(k) == m {
            return Some(p);
        }
        *cell = end as u32;
        k = k.wrapping_sub(2);
    }
    None
}

/// The smallest script, last edit first.
fn script(a: Lines, b: Lines) -> Option<Vec<Edit>> {
    let (n, m) = (a.len(), b.len());
    let mut out = Vec::new();
    if n == 0 || m == 0 {
        gap(&mut out, 0, 0, n, m);
        return Some(out);
    }
    let limit = (4 * root_scale(n + m)).clamp(16, 640);
    if n.abs_diff(m) > limit {
        return None;
    }
    let first = snake(a, b, 0, 0);
    if first == n && first == m {
        return Some(vec![Edit::equal(0, 0, n)]);
    }
    let mut trace = vec![first as u32];
    // The row before, updated in place. Cells outside the band keep their old values, which the
    // traceback reads.
    let mut cur = vec![first as u32];
    // Deep rows mostly compare lines that differ. Tags save the look at their bytes, once there
    // are enough such rows left to pay for them.
    let tag_from = ((n + m) / 96).clamp(96, 240);
    let use_tags = tag_from + 128 <= limit && (limit - tag_from) * 512 >= n + m;
    let mut tagged = None;
    for d in 1..=limit {
        // After the cheap start, skip diagonals that cannot reach the end within the limit.
        let (mut lo, mut hi) = (0, d);
        if d > SHALLOW {
            if d == SHALLOW + 1 {
                // No path gained more than plain deletions would: a rewrite, not a small edit.
                let best = cur.iter().copied().max().unwrap_or(0) as usize;
                if best <= first + SHALLOW {
                    return None;
                }
            }
            lo = d.saturating_sub((limit + m - n) / 2);
            hi = d.min((limit + n - m) / 2);
            if lo > hi {
                return None;
            }
            if use_tags && d == tag_from {
                tagged = Some((tags(a), tags(b)));
            }
        }
        cur.push(0);
        let hit = match &tagged {
            None => advance(&mut cur, (n, m), lo, hi, |x, y| snake(a, b, x, y)),
            Some((ta, tb)) => advance(&mut cur, (n, m), lo, hi, |x, y| {
                match (ta.get(x), tb.get(y)) {
                    (Some(s), Some(t)) if s == t => snake(a, b, x, y),
                    _ => x,
                }
            }),
        };
        if let Some(p) = hit {
            traceback(&trace, d, p, n, m, &mut out);
            return Some(out);
        }
        trace.extend_from_slice(&cur);
    }
    None
}

fn gap(out: &mut Vec<Edit>, x: usize, y: usize, end_a: usize, end_b: usize) {
    if y < end_b {
        out.push(Edit::insert(end_a, y, end_b - y));
    }
    if x < end_a {
        out.push(Edit::delete(x, end_a - x, y));
    }
}

fn traceback(
    trace: &[u32],
    distance: usize,
    deletes: usize,
    n: usize,
    m: usize,
    out: &mut Vec<Edit>,
) {
    let (mut end_a, mut end_b, mut x, mut y, mut p) = (n, m, n, m, deletes);
    for d in (1..=distance).rev() {
        let row = row_at(d - 1);
        let delete = p > 0 && (p == d || trace[row + p - 1] >= trace[row + p]);
        if delete {
            p -= 1;
        }
        let px = trace[row + p] as usize;
        let py = px + (d - 1) - 2 * p;
        let start = if delete { px + 1 } else { px };
        let count = x - start;
        if count > 0 {
            gap(out, x, y, end_a, end_b);
            end_a = start;
            end_b = y - count;
            out.push(Edit::equal(end_a, end_b, count));
        }
        (x, y) = (px, py);
    }
    gap(out, x, y, end_a, end_b);
    if x > 0 {
        out.push(Edit::equal(0, 0, x));
    }
}
