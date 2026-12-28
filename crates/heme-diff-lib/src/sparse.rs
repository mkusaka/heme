//! `pkg/diff/sparse.blood`.
use crate::*;

/// The furthest x at distance d with p deletions lives at d*(d+1)/2+p.
/// Bound this triangular trace: a miss commits nothing, so the linear-space
/// search can take over without inheriting any guesses about the alignment.
pub(crate) const TRACE_LIMIT: u64 = 640;

#[inline(always)]
pub(crate) fn trace_row(d: u64) -> u64 {
    d.wrapping_mul(d.wrapping_add(1)) / 2
}

/// Before the next edit, come from the previous row at p (insert) or p-1
/// (delete). Recompute this decision on traceback rather than storing links.
#[inline(always)]
pub(crate) fn from_delete(trace: &[u32], row: u64, d: u64, p: u64) -> bool {
    p > 0
        && (p == d
            || trace[row.wrapping_add(p).wrapping_sub(1) as usize]
                >= trace[row.wrapping_add(p) as usize])
}

/// Largest start index whose byte offset is at most `end`.
/// Exponentially probes from `first` first so sparse local snakes stay in L1 cache.
#[inline(always)]
pub(crate) fn through(starts: &[u64], first: u64, last: u64, end: u64) -> u64 {
    if first >= last || last >= starts.len() as u64 {
        return first;
    }
    let mut lo = first;
    let mut hi = last;
    let mut step: u64 = 8;
    while step < hi.wrapping_sub(lo) {
        let probe = lo.wrapping_add(step);
        if starts[probe as usize] <= end {
            lo = probe;
            step <<= 1;
        } else {
            hi = probe.wrapping_sub(1);
            break;
        }
    }
    while lo < hi {
        let mid = lo.wrapping_add(hi).wrapping_add(1) >> 1;
        if starts[mid as usize] <= end {
            lo = mid;
        } else {
            hi = mid.wrapping_sub(1);
        }
    }
    lo
}

/// Fast scalar pre-filter for equal-length lines in Myers frontier probes: rejects >95% of
/// mismatched diagonals without leaving the register file or emitting `vzeroupper`. Exact for
/// `len <= 24`; returns a conservative `true` above 24 so [[snake_continue]] verifies all bytes.
#[inline(always)]
pub(crate) fn line_eq_probe(
    a: &[u8],
    pa0: u64,
    pa1: u64,
    b: &[u8],
    pb0: u64,
    pb1: u64,
    len: u64,
) -> bool {
    let la = &a[pa0 as usize..pa1 as usize];
    let lb = &b[pb0 as usize..pb1 as usize];
    if la.len() as u64 == len && lb.len() as u64 == len {
        if len >= 8 {
            let tail = len.wrapping_sub(8);
            let d0 = load_u64_le(la, 0) ^ load_u64_le(lb, 0);
            let d1 = load_u64_le(la, tail) ^ load_u64_le(lb, tail);
            if (d0 | d1) != 0 {
                return false;
            }
            if len > 16 {
                let mid = tail >> 1;
                if load_u64_le(la, mid) != load_u64_le(lb, mid) {
                    return false;
                }
            }
            return true;
        }
        if len >= 4 {
            return ((load_u32_le(la, 0) ^ load_u32_le(lb, 0))
                | (load_u32_le(la, len.wrapping_sub(4)) ^ load_u32_le(lb, len.wrapping_sub(4))))
                == 0;
        }
        if len > 0 {
            return ((la[0] ^ lb[0])
                | (la[(len >> 1) as usize] ^ lb[(len >> 1) as usize])
                | (la[len.wrapping_sub(1) as usize] ^ lb[len.wrapping_sub(1) as usize]))
                == 0;
        }
    }
    true
}

/// Full continuation once line `(x, y)` passed [[line_eq_probe]]. Confirms line `x` when longer
/// than 24 bytes, checks the second line, then jumps across longer equal runs via SIMD prefix scan.
/// The last byte-equal row may be unterminated only on one side.
#[cold]
pub(crate) fn snake_continue(a: &[u8], sa: &[u64], x: u64, b: &[u8], sb: &[u64], y: u64) -> u64 {
    let n = (sa.len() as u64).wrapping_sub(1);
    let m = (sb.len() as u64).wrapping_sub(1);
    let stop = n.wrapping_sub(x).min(m.wrapping_sub(y));
    let pa0 = sa[x as usize];
    let pa1 = sa[x.wrapping_add(1) as usize];
    let pb0 = sb[y as usize];
    let pb1 = sb[y.wrapping_add(1) as usize];
    let len0 = pa1.wrapping_sub(pa0);
    if len0 > 24
        && !bytes_eq_inline(
            &a[pa0 as usize..pa1 as usize],
            &b[pb0 as usize..pb1 as usize],
        )
    {
        return x;
    }
    if stop == 1 {
        return x.wrapping_add(1);
    }
    let pa2 = sa[x.wrapping_add(2) as usize];
    let pb2 = sb[y.wrapping_add(2) as usize];
    if pa2.wrapping_sub(pa1) != pb2.wrapping_sub(pb1)
        || !bytes_eq_inline(
            &a[pa1 as usize..pa2 as usize],
            &b[pb1 as usize..pb2 as usize],
        )
    {
        return x.wrapping_add(1);
    }
    if stop == 2 {
        return x.wrapping_add(2);
    }
    let matched = rt::bytes::common_prefix_len(
        &a[pa2 as usize..sa[n as usize] as usize],
        &b[pb2 as usize..sb[m as usize] as usize],
    );
    let end = through(
        sa,
        x.wrapping_add(2),
        x.wrapping_add(stop),
        pa2.wrapping_add(matched),
    );
    if end == n
        && sa[end as usize].wrapping_sub(pa2)
            != sb[y.wrapping_add(end).wrapping_sub(x) as usize].wrapping_sub(pb2)
    {
        return end.wrapping_sub(1);
    }
    end
}

/// Short snakes need only a line comparison. Reject obvious first-line mismatches inline, then
/// delegate matching diagonals to [[snake_continue]].
#[inline(always)]
pub(crate) fn snake(a: &[u8], sa: &[u64], x: u64, b: &[u8], sb: &[u64], y: u64) -> u64 {
    let n = (sa.len() as u64).wrapping_sub(1);
    let m = (sb.len() as u64).wrapping_sub(1);
    if x >= n || y >= m {
        return x;
    }
    if sa.len() as u64 != n.wrapping_add(1) || sb.len() as u64 != m.wrapping_add(1) {
        return x;
    }
    let pa0 = sa[x as usize];
    let pa1 = sa[x.wrapping_add(1) as usize];
    let pb0 = sb[y as usize];
    let pb1 = sb[y.wrapping_add(1) as usize];
    let len_a = pa1.wrapping_sub(pa0);
    if len_a != pb1.wrapping_sub(pb0) || !line_eq_probe(a, pa0, pa1, b, pb0, pb1, len_a) {
        return x;
    }
    snake_continue(a, sa, x, b, sb, y)
}

/// We walk backwards. Emit each changed gap in reverse order, combining
/// adjacent single edits into one replacement before reversing the script.
#[cold]
pub(crate) fn reverse_gap(out: &mut Vec<Edit>, x: u64, y: u64, end_a: u64, end_b: u64) {
    if y < end_b {
        emit(out, EditOp::Insert, end_a, 0, y, end_b - y);
    }
    if x < end_a {
        emit(out, EditOp::Delete, x, end_a - x, y, 0);
    }
}

#[cold]
pub(crate) fn traceback(
    trace: &[u32],
    distance: u64,
    deletes: u64,
    n: u64,
    m: u64,
    out: &mut Vec<Edit>,
) {
    let mut end_a = n;
    let mut end_b = m;
    let mut x = n;
    let mut y = m;
    let mut p = deletes;
    let mut d = distance;
    while d > 0 {
        let row = trace_row(d.wrapping_sub(1));
        let del = from_delete(trace, row, d, p);
        if del {
            p = p.wrapping_sub(1);
        }
        d = d.wrapping_sub(1);
        let px = trace[row.wrapping_add(p) as usize] as u64;
        let py = px.wrapping_add(d).wrapping_sub(2u64.wrapping_mul(p));
        let start = if del { px.wrapping_add(1) } else { px };
        let count = x.wrapping_sub(start);
        if count > 0 {
            reverse_gap(out, x, y, end_a, end_b);
            end_a = start;
            end_b = y.wrapping_sub(count);
            emit(out, EditOp::Equal, end_a, count, end_b, count);
        }
        x = px;
        y = py;
    }
    reverse_gap(out, x, y, end_a, end_b);
    if x > 0 {
        emit(out, EditOp::Equal, 0, x, 0, x);
    }
    out.reverse();
}

#[inline(always)]
pub(crate) fn trace_limit(rows: u64) -> u64 {
    TRACE_LIMIT.min((4 * root_scale(rows)).max(16))
}

/// O(1)-per-line 32-bit fingerprint (length + head/mid/tail sample) into reusable `tags`;
/// every tag hit calls [[snake_exact]] so collisions never change the result.
pub(crate) fn build_line_tags_into(d: &[u8], s: &[u64], tags: &mut Vec<u32>) {
    if s.is_empty() {
        return;
    }
    let n = (s.len() as u64).wrapping_sub(1);
    if (tags.len() as u64) < n {
        *tags = vec![0; n as usize];
    }
    let out = &mut tags[..n as usize];
    if out.len() as u64 != n {
        return;
    }
    let mut prev = s[0];
    for i in 0..n {
        let cur = s[i.wrapping_add(1) as usize];
        let ln = cur.wrapping_sub(prev);
        let mut h: u64 = FNV_OFFSET ^ ln;
        if ln >= 8 && cur <= d.len() as u64 {
            let w0 = load_u64_le(d, prev);
            let w1 = load_u64_le(d, cur.wrapping_sub(8));
            h = (h ^ w0 ^ w1.rotate_left(29 as u32)).wrapping_mul(HASH_MIX);
            if ln > 16 {
                h = (h ^ load_u64_le(d, prev.wrapping_add((ln.wrapping_sub(8) >> 1))))
                    .wrapping_mul(HASH_MIX);
            }
        } else if ln >= 4 && cur <= d.len() as u64 {
            let w =
                load_u32_le(d, prev) as u64 | ((load_u32_le(d, cur.wrapping_sub(4)) as u64) << 32);
            h = (h ^ w).wrapping_mul(HASH_MIX);
        } else if ln > 0 && cur <= d.len() as u64 {
            h = (h
                ^ (d[prev as usize] as u64
                    | ((d[prev.wrapping_add((ln >> 1)) as usize] as u64) << 8)
                    | ((d[cur.wrapping_sub(1) as usize] as u64) << 16)))
                .wrapping_mul(HASH_MIX);
        }
        out[i as usize] = (h >> 32) as u32;
        prev = cur;
    }
}

#[cold]
pub(crate) fn snake_exact(a: &[u8], sa: &[u64], x: u64, b: &[u8], sb: &[u64], y: u64) -> u64 {
    snake(a, sa, x, b, sb, y)
}

#[inline(always)]
pub(crate) fn sparse_probe(
    a: &[u8],
    sa: &[u64],
    x: u64,
    b: &[u8],
    sb: &[u64],
    y: u64,
    n: u64,
    m: u64,
    ta: &[u32],
    tb: &[u32],
) -> u64 {
    if ta.len() as u64 == n && tb.len() as u64 == m {
        return if x < n && y < m && ta[x as usize] == tb[y as usize] {
            snake_exact(a, sa, x, b, sb, y)
        } else {
            x
        };
    }
    if x < n && y < m {
        let pa0 = sa[x as usize];
        let pa1 = sa[x.wrapping_add(1) as usize];
        let pb0 = sb[y as usize];
        let pb1 = sb[y.wrapping_add(1) as usize];
        if pa1.wrapping_sub(pa0) == pb1.wrapping_sub(pb0)
            && line_eq_probe(a, pa0, pa1, b, pb0, pb1, pa1.wrapping_sub(pa0))
        {
            return snake_continue(a, sa, x, b, sb, y);
        }
    }
    x
}

#[inline(always)]
pub(crate) fn sparse_deep_row(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    ta: &[u32],
    tb: &[u32],
    n: u64,
    m: u64,
    d: u64,
    p_lo: u64,
    p_hi: u64,
    row: &mut [u32],
) -> u64 {
    if row.len() as u64 != d.wrapping_add(1)
        || sa.len() as u64 != n.wrapping_add(1)
        || sb.len() as u64 != m.wrapping_add(1)
        || n >= SLOT_LIMIT
        || m >= SLOT_LIMIT
    {
        return u64::MAX;
    }
    let mut left: u32 = if p_lo == 0 {
        row[0]
    } else {
        row[p_lo.wrapping_sub(1) as usize]
    };
    let mut start_p: u64 = p_lo;
    if p_lo == 0 {
        let x0 = left as u64;
        let end0 = sparse_probe(a, sa, x0, b, sb, x0.wrapping_add(d), n, m, ta, tb);
        if end0 == n && end0.wrapping_add(d) == m {
            return 0;
        }
        row[0] = end0 as u32;
        start_p = 1;
    }
    let inner_end = if p_hi < d { p_hi.wrapping_add(1) } else { d };
    let mut k = d.wrapping_sub((start_p << 1));
    let mut p = start_p;
    while p < inner_end {
        let up = row[p as usize];
        let del_x = left.wrapping_add(1);
        let x = (if del_x > up { del_x } else { up }) as u64;
        left = up;
        let end = sparse_probe(a, sa, x, b, sb, x.wrapping_add(k), n, m, ta, tb);
        if end == n && end.wrapping_add(k) == m {
            return p;
        }
        row[p as usize] = end as u32;
        k = k.wrapping_sub(2);
        p = p.wrapping_add(1);
    }
    if p_hi == d {
        let xd = (left as u64).wrapping_add(1);
        let end_d = sparse_probe(a, sa, xd, b, sb, xd.wrapping_sub(d), n, m, ta, tb);
        if end_d == n && end_d.wrapping_sub(d) == m {
            return d;
        }
        row[d as usize] = end_d as u32;
    }
    u64::MAX
}

/// Exact Myers on line boundaries without a step budget, specializing away `budget`/`steps`
/// tracking and using exact diamond bounds `p <= (limit + n - m) / 2`, `d - p <= (limit + m - n) / 2`
/// past `d = 32`. Lazily indexes 32-bit line fingerprints at `raw_d` in `96..=240`
/// (`clamp((n + m) / 96, 96, 240)`) when `raw_d + 128 <= limit && (limit - raw_d) * 512 >= n + m`,
/// avoiding random byte probes on mismatched diagonals.
#[cold]
pub(crate) fn sparse_unbounded_deep(
    a: &[u8],
    sa: &[u64],
    n: u64,
    b: &[u8],
    sb: &[u64],
    m: u64,
    limit: u64,
    trace: &mut Vec<u32>,
    cur: &mut Vec<u32>,
    ta_v: &mut Vec<u32>,
    tb_v: &mut Vec<u32>,
    out: &mut Vec<Edit>,
) -> bool {
    let max_p = limit.wrapping_add(n).wrapping_sub(m) >> 1;
    let max_q = limit.wrapping_add(m).wrapping_sub(n) >> 1;
    cur.clear();
    buf_reserve(cur, limit.wrapping_add(1));
    let r32 = trace_row(32);
    for k in 0..33u64 {
        cur.push(trace[r32.wrapping_add(k) as usize]);
    }
    let raw_d = (n.wrapping_add(m) / 96).max(96).min(240u64);
    let use_tags = raw_d.wrapping_add(128) <= limit
        && limit.wrapping_sub(raw_d).wrapping_mul(512) >= n.wrapping_add(m);
    let split = if use_tags {
        raw_d
    } else {
        limit.wrapping_add(1)
    };
    let empty: [u32; 0] = [];
    for d in 33..split {
        let p_lo = if d > max_q { d.wrapping_sub(max_q) } else { 0 };
        let p_hi = if d < max_p { d } else { max_p };
        if p_lo > p_hi {
            return false;
        }
        cur.push(0);
        let row = &mut cur[..d.wrapping_add(1) as usize];
        let hit = sparse_deep_row(a, sa, b, sb, &empty, &empty, n, m, d, p_lo, p_hi, row);
        if hit != u64::MAX {
            traceback(trace, d, hit, n, m, out);
            return true;
        }
        trace.extend_from_slice(cur);
    }
    if !use_tags {
        return false;
    }
    build_line_tags_into(a, sa, ta_v);
    build_line_tags_into(b, sb, tb_v);
    let ta = &ta_v[..n as usize];
    let tb = &tb_v[..m as usize];
    for d in split..limit.wrapping_add(1) {
        let p_lo = if d > max_q { d.wrapping_sub(max_q) } else { 0 };
        let p_hi = if d < max_p { d } else { max_p };
        if p_lo > p_hi {
            return false;
        }
        cur.push(0);
        let row = &mut cur[..d.wrapping_add(1) as usize];
        let hit = sparse_deep_row(a, sa, b, sb, ta, tb, n, m, d, p_lo, p_hi, row);
        if hit != u64::MAX {
            traceback(trace, d, hit, n, m, out);
            return true;
        }
        trace.extend_from_slice(cur);
    }
    false
}

/// Exact Myers on line boundaries, with no dictionary or per-line marks.
/// The first path to the opposite corner has minimum insertion/deletion cost.
#[inline(always)]
pub(crate) fn sparse_script(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    trace: &mut Vec<u32>,
    scratch_row: &mut Vec<u32>,
    out: &mut Vec<Edit>,
) -> bool {
    let mut ta: Vec<u32> = Vec::new();
    let mut tb: Vec<u32> = Vec::new();
    sparse_script_into(a, sa, b, sb, trace, scratch_row, &mut ta, &mut tb, out)
}

#[inline(always)]
pub(crate) fn sparse_script_into(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    trace: &mut Vec<u32>,
    scratch_row: &mut Vec<u32>,
    ta: &mut Vec<u32>,
    tb: &mut Vec<u32>,
    out: &mut Vec<Edit>,
) -> bool {
    let n = (sa.len() as u64).wrapping_sub(1);
    let m = (sb.len() as u64).wrapping_sub(1);
    if n == 0 || m == 0 {
        reverse_gap(out, 0, 0, n, m);
        return true;
    }
    let limit = trace_limit(n.wrapping_add(m));
    if n >= SLOT_LIMIT || m >= SLOT_LIMIT || n > m.wrapping_add(limit) || m > n.wrapping_add(limit)
    {
        return false;
    }
    if sa.len() as u64 != n.wrapping_add(1) || sb.len() as u64 != m.wrapping_add(1) {
        return false;
    }
    trace.clear();
    let first = snake(a, sa, 0, b, sb, 0);
    if first == n && first == m {
        emit(out, EditOp::Equal, 0, n, 0, n);
        return true;
    }
    trace.push(first as u32);
    let shallow = if limit < 32 { limit } else { 32 };
    for d in 1..shallow.wrapping_add(1) {
        let row = trace_row(d.wrapping_sub(1));
        buf_reserve(trace, d.wrapping_add(1));
        let mut left: u32 = trace[row as usize];
        let x0 = left as u64;
        let end0 = snake(a, sa, x0, b, sb, x0.wrapping_add(d));
        if end0 == n && d.wrapping_add(end0) == m {
            traceback(trace, d, 0, n, m, out);
            return true;
        }
        trace.push(end0 as u32);
        let mut k = d.wrapping_sub(2);
        for p in 1..d {
            let up = trace[row.wrapping_add(p) as usize];
            let del_x = left.wrapping_add(1);
            let x = (if del_x > up { del_x } else { up }) as u64;
            left = up;
            let end = snake(a, sa, x, b, sb, x.wrapping_add(k));
            if end == n && end.wrapping_add(k) == m {
                traceback(trace, d, p, n, m, out);
                return true;
            }
            trace.push(end as u32);
            k = k.wrapping_sub(2);
        }
        let xd = (left as u64).wrapping_add(1);
        let end_d = snake(a, sa, xd, b, sb, xd.wrapping_sub(d));
        if end_d == n && end_d.wrapping_sub(d) == m {
            traceback(trace, d, d, n, m, out);
            return true;
        }
        trace.push(end_d as u32);
    }
    if limit <= 32 {
        return false;
    }
    let mut best = first;
    for k in trace_row(32)..trace.len() as u64 {
        best = best.max(trace[k as usize] as u64);
    }
    if best <= first.wrapping_add(32) {
        return false;
    }
    sparse_unbounded_deep(a, sa, n, b, sb, m, limit, trace, scratch_row, ta, tb, out)
}

/// Count the unpruned wave as an upper bound on jsdiff's live cells.
/// If the bound is inconclusive, the caller runs its pruned search.
#[inline(always)]
pub(crate) fn sparse_within(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    trace: &mut Vec<u32>,
    out: &mut Vec<Edit>,
    budget: u64,
) -> bool {
    let mut steps: u64 = 0;
    let n = (sa.len() as u64).wrapping_sub(1);
    let m = (sb.len() as u64).wrapping_sub(1);
    if n == 0 || m == 0 {
        reverse_gap(out, 0, 0, n, m);
        return true;
    }
    let limit = trace_limit(n.wrapping_add(m));
    if n >= SLOT_LIMIT || m >= SLOT_LIMIT || n > m.wrapping_add(limit) || m > n.wrapping_add(limit)
    {
        return false;
    }
    trace.clear();
    let first = snake(a, sa, 0, b, sb, 0);
    if first == n && first == m {
        emit(out, EditOp::Equal, 0, n, 0, n);
        return true;
    }
    trace.push(first as u32);
    for d in 1..limit.wrapping_add(1) {
        let row = trace_row(d.wrapping_sub(1));
        buf_reserve(trace, d.wrapping_add(1));
        let mut left: u32 = trace[row as usize];
        // p = 0: always comes from insert at (row + 0).
        let x0 = left as u64;
        let end0 = snake(a, sa, x0, b, sb, x0.wrapping_add(d));
        if end0 == n && d.wrapping_add(end0) == m {
            traceback(trace, d, 0, n, m, out);
            return true;
        }
        if budget != u64::MAX {
            steps = steps.wrapping_add(2u64.wrapping_add(end0).wrapping_sub(x0));
        }
        trace.push(end0 as u32);
        for p in 1..d {
            let up = trace[row.wrapping_add(p) as usize];
            let del_x = left.wrapping_add(1);
            let x = (if del_x > up { del_x } else { up }) as u64;
            left = up;
            let y = x.wrapping_add(d).wrapping_sub(2u64.wrapping_mul(p));
            let end = snake(a, sa, x, b, sb, y);
            if end == n && y.wrapping_add(end).wrapping_sub(x) == m {
                traceback(trace, d, p, n, m, out);
                return true;
            }
            if budget != u64::MAX {
                steps = steps.wrapping_add(2u64.wrapping_add(end).wrapping_sub(x));
            }
            trace.push(end as u32);
        }
        // p = d: always comes from delete at (row + d - 1), still held in `left`.
        let xd = (left as u64).wrapping_add(1);
        let yd = xd.wrapping_sub(d);
        let end_d = snake(a, sa, xd, b, sb, yd);
        if end_d == n && yd.wrapping_add(end_d).wrapping_sub(xd) == m {
            traceback(trace, d, d, n, m, out);
            return true;
        }
        if budget != u64::MAX {
            steps = steps.wrapping_add(2u64.wrapping_add(end_d).wrapping_sub(xd));
        }
        trace.push(end_d as u32);
        if budget != u64::MAX && steps > budget {
            return false;
        }
        // A dense rewrite should not pay for a full triangular trace.
        // No diagonal gained even a row beyond a pure deletion run.
        if d == 32 {
            let mut best = first;
            for k in trace_row(d)..trace.len() as u64 {
                best = best.max(trace[k as usize] as u64);
            }
            if best <= first.wrapping_add(d) {
                return false;
            }
        }
    }
    false
}

/// Keep the caller's prefix and suffix immovable even for ambiguous runs
/// crossing the context horizon in a pretrimmed report.
pub(crate) fn append_sparse(
    a: &[u8],
    sa: &[u64],
    b: &[u8],
    sb: &[u64],
    a0: u64,
    b0: u64,
    out: &mut Vec<Edit>,
) -> bool {
    let mut trace: Vec<u32> = Vec::new();
    let mut row: Vec<u32> = Vec::new();
    let mut edits: Vec<Edit> = Vec::new();
    if !sparse_script(a, sa, b, sb, &mut trace, &mut row, &mut edits) {
        return false;
    }
    for &e in edits.iter() {
        emit(out, e.op, a0 + e.a_start, e.a_len, b0 + e.b_start, e.b_len);
    }
    true
}
