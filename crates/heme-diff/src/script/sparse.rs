//! Myers' greedy search with a full trace, for inputs with few changes.
use super::{Edit, Lines, root_scale};

/// Where row `d` starts in the triangular trace. Cell `p` of a row is the furthest line of `a`
/// reached with `p` deletions.
fn row_at(d: usize) -> usize {
    d * (d + 1) / 2
}

/// Follows equal lines from `(x, y)`. `y` may have wrapped below zero.
#[inline]
fn snake(a: Lines, b: Lines, mut x: usize, y: usize) -> usize {
    let (n, m) = (a.len(), b.len());
    let mut y = y;
    while x < n && y < m && a.at(x) == b.at(y) {
        x += 1;
        y += 1;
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
    for d in 1..=limit {
        if d == 33 {
            // No path gained more than plain deletions would: a rewrite, not a small edit.
            let best = cur.iter().copied().max().unwrap_or(0) as usize;
            if best <= first + 32 {
                return None;
            }
        }
        // After the cheap start, skip diagonals that cannot reach the end within the limit.
        let (lo, hi) = if d > 32 {
            let max_p = (limit + n - m) / 2;
            let max_q = (limit + m - n) / 2;
            (d.saturating_sub(max_q), d.min(max_p))
        } else {
            (0, d)
        };
        if lo > hi {
            return None;
        }
        cur.push(0);
        let mut left = if lo == 0 { 0 } else { cur[lo - 1] };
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
            let y = (x + d).wrapping_sub(2 * p);
            let end = snake(a, b, x, y);
            if end == n && (end + d).wrapping_sub(2 * p) == m {
                traceback(&trace, d, p, n, m, &mut out);
                return Some(out);
            }
            *cell = end as u32;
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
