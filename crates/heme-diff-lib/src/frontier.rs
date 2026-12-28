//! `pkg/diff/frontier.blood`.
use crate::*;

/// The two Myers wavefronts share one diagonal convention: k is progress
/// in A minus progress in B from the respective origin. Thus the reflected
/// diagonal is delta - k. Check crossings in descending absolute k on both
/// waves; the first one also decides the tie between shortest paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchKind {
    Bounded,
    Standard,
    Exact(u64),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BoxRange {
    pub(crate) a0: u64,
    pub(crate) a1: u64,
    pub(crate) b0: u64,
    pub(crate) b1: u64,
    pub(crate) mode: SearchKind,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Division {
    Meet { x: u64, y: u64 },
    Forward { x: u64, y: u64 },
    Backward { x: u64, y: u64 },
    Stop,
}

/// The most advanced point in this wave. Clamp overshoots back along
/// their diagonal to the rectangle. Ties follow the search's visit order.
pub(crate) fn furthest(v: &[i32], n: u64, m: u64, d: u64, side: Side) -> (u64, u64) {
    let mut best_x: u64 = 0;
    let mut best_y: u64 = 0;
    let mut k = d as i64;
    while k >= 0i64.wrapping_sub(d as i64) {
        let diag = if matches!(side, Side::Left) {
            k
        } else {
            0i64.wrapping_sub(k)
        };
        if diag <= n as i64 && diag >= 0i64.wrapping_sub(m as i64) {
            let last = (n as i64).min((m as i64).wrapping_add(diag));
            let value = v[(diag.wrapping_add(d as i64) as u64 / 2).wrapping_add(1) as usize] as i64;
            let x = (if matches!(side, Side::Left) {
                value
            } else {
                (n as i64).wrapping_sub(value)
            })
            .min(last);
            let y = x.wrapping_sub(diag);
            if x >= 0 && y >= 0 && x.wrapping_add(y) as u64 > best_x.wrapping_add(best_y) {
                best_x = x as u64;
                best_y = y as u64;
            }
        }
        k = k.wrapping_sub(2);
    }
    (best_x, best_y)
}

pub(crate) fn frontier_limit(mode: SearchKind, n: u64, m: u64) -> u64 {
    let half = (n + m + 1) / 2;
    let bound: u64 = match mode {
        SearchKind::Bounded => {
            if n + m < ANCHOR_MIN {
                MAX_D
            } else {
                (rt::u64_::isqrt((n + m)) >> 1).min(384).max(128)
            }
        }
        SearchKind::Standard => root_scale(n + m).max(4096),
        SearchKind::Exact(limit) => limit,
    };
    half.min(bound)
}

/// One cell per reachable diagonal, addressed as 1 + (d + k) / 2.
/// On the previous wave, k - 1 and k + 1 therefore occupy cells i - 1
/// and i. Carry the former and update the latter in place. A coordinate
/// fits i32: each side has fewer than 2^30 rows, even adding all overshoot.
#[inline(always)]
pub(crate) fn wave(row: &mut [i32], a: &[u32], b: &[u32], lo: i64, side: Side) {
    let mut neighbor = row[0];
    if matches!(side, Side::Left) {
        let mut k = lo as u64;
        for i in 1..row.len() as u64 {
            let prev = neighbor;
            neighbor = row[i as usize];
            let mut x = prev.wrapping_add(1).max(neighbor) as u64;
            let mut y = x.wrapping_sub(k);
            while x < a.len() as u64 && y < b.len() as u64 && a[x as usize] == b[y as usize] {
                x = x.wrapping_add(1);
                y = y.wrapping_add(1);
            }
            row[i as usize] = x as i32;
            k = k.wrapping_add(2);
        }
    } else {
        // Store absolute positions in both waves. In the backward
        // wave k is reflected about delta; negative indices wrap
        // high and stop the snake before touching the input.
        let mut bk = (b.len() as u64)
            .wrapping_sub(a.len() as u64)
            .wrapping_add(lo as u64);
        for i in 1..row.len() as u64 {
            let prev = neighbor;
            neighbor = row[i as usize];
            let mut x = (prev.wrapping_sub(1).min(neighbor) as u64).wrapping_sub(1);
            let mut y = x.wrapping_add(bk);
            while x < a.len() as u64 && y < b.len() as u64 && a[x as usize] == b[y as usize] {
                x = x.wrapping_sub(1);
                y = y.wrapping_sub(1);
            }
            row[i as usize] = x.wrapping_add(1) as i32;
            bk = bk.wrapping_add(2);
        }
    }
}

/// Only the interval shared by both waves can contain a crossing.
pub(crate) fn crossing(
    vf: &[i32],
    vb: &[i32],
    r: BoxRange,
    depth: i64,
    lo: i64,
    hi: i64,
) -> Division {
    let n = r.a1.wrapping_sub(r.a0) as i64;
    let m = r.b1.wrapping_sub(r.b0) as i64;
    let delta = n.wrapping_sub(m);
    let odd = delta % 2 != 0;
    let back = if odd { depth.wrapping_sub(1) } else { depth };
    let k = hi.min(delta.wrapping_add(back));
    let first = lo.max(delta.wrapping_sub(back));
    if k < first {
        return Division::Stop;
    }
    let steps = (k.wrapping_sub(first) as u64 / 2).wrapping_add(1);
    let i_end = (depth.wrapping_add(k) as u64 / 2).wrapping_add(1);
    let j_start = (back.wrapping_add(delta).wrapping_sub(k) as u64 / 2).wrapping_add(1);
    let fslice =
        &vf[i_end.wrapping_add(1).wrapping_sub(steps) as usize..i_end.wrapping_add(1) as usize];
    let bslice = &vb[j_start as usize..j_start.wrapping_add(steps) as usize];
    if fslice.len() as u64 == steps && bslice.len() as u64 == steps {
        if steps >= 32 {
            let mut mf: i32 = -1;
            let mut mb: i32 = i32::MAX;
            for t in 0..steps {
                if fslice[t as usize] > mf {
                    mf = fslice[t as usize];
                }
                if bslice[t as usize] < mb {
                    mb = bslice[t as usize];
                }
            }
            if mf < mb {
                return Division::Stop;
            }
        }
        for t in 0..steps {
            let f = fslice[steps.wrapping_sub(1).wrapping_sub(t) as usize] as i64;
            let rev = bslice[t as usize] as i64;
            if f >= rev {
                let x = if odd { f } else { rev };
                let y = x.wrapping_sub(k.wrapping_sub(t.wrapping_mul(2) as i64));
                if x >= 0 && x <= n && y >= 0 && y <= m {
                    return Division::Meet {
                        x: r.a0.wrapping_add(x as u64),
                        y: r.b0.wrapping_add(y as u64),
                    };
                }
            }
        }
    }
    Division::Stop
}

/// Linear-space bidirectional Myers. A meeting *point* lets each child peel
/// its own common edges, even when the tie is inside a repeated run.
pub(crate) fn bisect(
    a: &[u32],
    b: &[u32],
    r: BoxRange,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
) -> Division {
    let n = r.a1.wrapping_sub(r.a0);
    let m = r.b1.wrapping_sub(r.b0);
    let limit = frontier_limit(r.mode, n, m);
    let need = limit.wrapping_add(2);
    if (vf.len() as u64) < need {
        *vf = vec![0; need as usize];
        *vb = vec![0; need as usize];
    }
    let ni = n as i64;
    let mi = m as i64;
    let delta = ni.wrapping_sub(mi);
    let odd = delta % 2 != 0;
    // Matching edges are already stripped: distance zero ends at the
    // origin. Sentinels outside the old band give both edges the same
    // recurrence as the interior. Only those two cells need resetting.
    let aa = &a[r.a0 as usize..r.a1 as usize];
    let bb = &b[r.b0 as usize..r.b1 as usize];
    vf[1] = 0;
    vb[1] = n as i32;
    for d in 1..limit.wrapping_add(1) {
        let depth = d as i64;
        let lo = 0i64.wrapping_sub(depth.min(mi)).wrapping_add(
            (if depth > mi {
                depth.wrapping_sub(mi) & 1
            } else {
                0
            }),
        );
        let hi = depth.min(ni).wrapping_sub(
            (if depth > ni {
                depth.wrapping_sub(ni) & 1
            } else {
                0
            }),
        );
        if hi < lo {
            return Division::Stop;
        }
        let cost = (hi.wrapping_sub(lo) as u64).wrapping_add(2);
        if work.steps < cost {
            return Division::Stop;
        }
        work.steps = work.steps.wrapping_sub(cost);
        let start = depth.wrapping_add(lo) as u64 / 2;
        let end = (depth.wrapping_add(hi) as u64 / 2).wrapping_add(2);
        if hi == depth || hi == ni {
            vf[end.wrapping_sub(1) as usize] = -1;
            vb[end.wrapping_sub(1) as usize] = (n as i32).wrapping_add(1);
        }
        if lo == 0i64.wrapping_sub(depth) || lo == 0i64.wrapping_sub(mi) {
            vf[start as usize] = -1;
            vb[start as usize] = (n as i32).wrapping_add(1);
        }
        {
            let row = &mut vf[start as usize..end as usize];
            wave(row, aa, bb, lo, Side::Left);
        }
        // At odd distance compare with the *previous* backward wave.
        let overlap = delta >= 0i64.wrapping_sub(2i64.wrapping_mul(depth))
            && delta <= 2i64.wrapping_mul(depth);
        if odd && overlap {
            let hit = crossing(vf, vb, r, depth, lo, hi);
            if matches!(hit, Division::Meet { .. }) {
                return hit;
            }
        }
        {
            let row = &mut vb[start as usize..end as usize];
            wave(row, aa, bb, lo, Side::Right);
        }
        if !odd && overlap {
            let hit = crossing(vf, vb, r, depth, lo, hi);
            if matches!(hit, Division::Meet { .. }) {
                return hit;
            }
        }
    }
    if matches!(r.mode, SearchKind::Exact(_)) {
        return Division::Stop;
    }
    let (fx, fy) = furthest(vf, n, m, limit, Side::Left);
    let (bx, by) = furthest(vb, n, m, limit, Side::Right);
    if matches!(r.mode, SearchKind::Bounded)
        && fx.wrapping_add(fy).max(bx.wrapping_add(by)) < 3u64.wrapping_mul(limit)
    {
        // Reserve work for later anchor gaps even if this probe fails.
        if n.wrapping_add(m) <= MAX_D.wrapping_mul(2) && work.steps > RETRY_RESERVE {
            let cap = work.steps.wrapping_sub(RETRY_RESERVE).min(RETRY_PROBE_MAX);
            let mut probe = Work { steps: cap };
            let retry = BoxRange {
                a0: r.a0,
                b0: r.b0,
                a1: r.a1,
                b1: r.b1,
                mode: SearchKind::Exact(MAX_D),
            };
            let result = bisect(a, b, retry, &mut probe, vf, vb);
            work.steps = work.steps.wrapping_sub(cap.wrapping_sub(probe.steps));
            return result;
        }
        return Division::Stop;
    }
    if fx.wrapping_add(fy) > bx.wrapping_add(by) {
        return Division::Forward {
            x: r.a0.wrapping_add(fx),
            y: r.b0.wrapping_add(fy),
        };
    }
    Division::Backward {
        x: r.a1.wrapping_sub(bx),
        y: r.b1.wrapping_sub(by),
    }
}

pub(crate) const HIST_MAX_CHAIN: u32 = 64;

pub(crate) const HIST_MIN_SIDE: u64 = 64;

pub(crate) const PATIENCE_MIN_SUM: u64 = 128;

#[derive(Clone, Debug)]
pub(crate) struct HistScratch {
    pub(crate) head: Vec<u32>,
    pub(crate) count: Vec<u32>,
    pub(crate) next: Vec<u32>,
    pub(crate) touched: Vec<u32>,
}

/// Histogram split over `r`: finds the lowest-occurrence token (<= `HIST_MAX_CHAIN`) in `a[r.a0..r.a1]`
/// that appears in `b[r.b0..r.b1]` and anchors the longest contiguous matching run through it.
/// Resets only touched slots so repeated sub-box calls cost O(box_size) rather than O(n_classes).
pub(crate) fn histogram_split(
    a: &[u32],
    b: &[u32],
    r: BoxRange,
    n_classes: u64,
    st: &mut HistScratch,
) -> Option<(u64, u64, u64)> {
    let n = r.a1.wrapping_sub(r.a0);
    let m = r.b1.wrapping_sub(r.b0);
    if n <= HIST_MIN_SIDE || m <= HIST_MIN_SIDE || n_classes == 0 {
        return None;
    }
    let need_cls = n_classes.wrapping_add(1);
    if (st.head.len() as u64) < need_cls {
        st.head = vec![0; need_cls as usize];
        st.count = vec![0; need_cls as usize];
    }
    if (st.next.len() as u64) < n {
        st.next = vec![0; n as usize];
    }
    st.touched.clear();
    let aa = &a[r.a0 as usize..r.a1 as usize];
    let bb = &b[r.b0 as usize..r.b1 as usize];
    let head = &mut st.head[..need_cls as usize];
    let count = &mut st.count[..need_cls as usize];
    let next = &mut st.next[..n as usize];
    if aa.len() as u64 != n
        || bb.len() as u64 != m
        || head.len() as u64 != need_cls
        || count.len() as u64 != need_cls
        || next.len() as u64 != n
    {
        return None;
    }
    // Build chains in reverse so walking `head -> next` visits ascending indices in A.
    let mut cand_cnt: u64 = 0;
    let mut i = n;
    while i > 0 {
        i = i.wrapping_sub(1);
        let id = aa[i as usize] as u64;
        let c = count[id as usize];
        if c == 0 {
            st.touched.push(id as u32);
            cand_cnt = cand_cnt.wrapping_add(1);
        }
        if c < HIST_MAX_CHAIN {
            next[i as usize] = head[id as usize];
            head[id as usize] = i.wrapping_add(1) as u32;
            count[id as usize] = c.wrapping_add(1);
        } else if c == HIST_MAX_CHAIN {
            count[id as usize] = HIST_MAX_CHAIN.wrapping_add(1);
            cand_cnt = cand_cnt.wrapping_sub(1);
        }
    }
    let base_skew = if n > m {
        n.wrapping_sub(m)
    } else {
        m.wrapping_sub(n)
    };
    let mut best_a: u64 = 0;
    let mut best_b: u64 = 0;
    let mut best_len: u64 = 0;
    let mut best_cnt: u32 = HIST_MAX_CHAIN;
    let mut j: u64 = if cand_cnt == 0 { m } else { 0 };
    while j < m {
        let id = bb[j as usize] as u64;
        let c = count[id as usize];
        if c == 0 || c > best_cnt {
            j = j.wrapping_add(1);
            continue;
        }
        let mut next_j = j.wrapping_add(1);
        let mut cur = head[id as usize];
        while cur != 0 {
            let ai = cur.wrapping_sub(1) as u64;
            let mut la = ai;
            let mut lb = j;
            while la > 0
                && lb > 0
                && aa[la.wrapping_sub(1) as usize] == bb[lb.wrapping_sub(1) as usize]
            {
                la = la.wrapping_sub(1);
                lb = lb.wrapping_sub(1);
            }
            let mut ra = ai.wrapping_add(1);
            let mut rb = j.wrapping_add(1);
            while ra < n && rb < m && aa[ra as usize] == bb[rb as usize] {
                ra = ra.wrapping_add(1);
                rb = rb.wrapping_add(1);
            }
            let run_len = ra.wrapping_sub(la);
            if rb > next_j {
                next_j = rb;
            }
            // Reject skewed tiny anchors whose forced diagonal skew exceeds the edits they save
            // (e.g. a single moved rare line inside a 20k-line low-entropy file).
            let skew_l = if la > lb {
                la.wrapping_sub(lb)
            } else {
                lb.wrapping_sub(la)
            };
            let tail_a = n.wrapping_sub(ra);
            let tail_b = m.wrapping_sub(rb);
            let skew_r = if tail_a > tail_b {
                tail_a.wrapping_sub(tail_b)
            } else {
                tail_b.wrapping_sub(tail_a)
            };
            let added_skew = skew_l.wrapping_add(skew_r).wrapping_sub(base_skew);
            if run_len.wrapping_mul(2) >= added_skew
                && (run_len > best_len || (run_len == best_len && c < best_cnt))
            {
                best_a = la;
                best_b = lb;
                best_len = run_len;
                best_cnt = c;
            }
            cur = next[ai as usize];
        }
        j = next_j;
    }
    let touched = &st.touched[..];
    for k in 0..touched.len() as u64 {
        let tid = touched[k as usize] as u64;
        head[tid as usize] = 0;
        count[tid as usize] = 0;
    }
    if best_len > 0 {
        Some((
            r.a0.wrapping_add(best_a),
            r.b0.wrapping_add(best_b),
            best_len,
        ))
    } else {
        None
    }
}

/// Push a gap onto `todo`, or zero the lone non-empty side directly when the other side is empty.
pub(crate) fn push_or_zero_gap(
    a: &mut Vec<u32>,
    b: &mut Vec<u32>,
    a0: u64,
    a1: u64,
    b0: u64,
    b1: u64,
    mode: SearchKind,
    todo: &mut Vec<BoxRange>,
) {
    if a0 == a1 {
        for j in b0..b1 {
            b[j as usize] = 0;
        }
    } else if b0 == b1 {
        for i in a0..a1 {
            a[i as usize] = 0;
        }
    } else {
        todo.push(BoxRange {
            a0,
            a1,
            b0,
            b1,
            mode,
        });
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SearchScratch {
    pub(crate) todo: Vec<BoxRange>,
    pub(crate) hist: HistScratch,
    pub(crate) pos_a: Vec<u32>,
    pub(crate) anchors: Vec<Anchor>,
    pub(crate) piles: Piles,
}

/// When shared-class subsequences match 1-for-1 in order, matching them is the unique LCS.
pub(crate) fn try_exact_in_order(a: &mut Vec<u32>, b: &mut Vec<u32>, cs: &[Class]) -> bool {
    let av = &*a;
    let bv = &*b;
    let mut ia: u64 = 0;
    let mut ib: u64 = 0;
    loop {
        while ia < av.len() as u64
            && (av[ia as usize] == 0
                || cs[(av[ia as usize] as u64).wrapping_sub(1) as usize].left == 0
                || cs[(av[ia as usize] as u64).wrapping_sub(1) as usize].right == 0)
        {
            ia = ia.wrapping_add(1);
        }
        while ib < bv.len() as u64
            && (bv[ib as usize] == 0
                || cs[(bv[ib as usize] as u64).wrapping_sub(1) as usize].left == 0
                || cs[(bv[ib as usize] as u64).wrapping_sub(1) as usize].right == 0)
        {
            ib = ib.wrapping_add(1);
        }
        if ia == av.len() as u64 || ib == bv.len() as u64 {
            break;
        }
        if av[ia as usize] != bv[ib as usize] {
            return false;
        }
        ia = ia.wrapping_add(1);
        ib = ib.wrapping_add(1);
    }
    if ia != av.len() as u64 || ib != bv.len() as u64 {
        return false;
    }
    let am = &mut a[..];
    for item in am.iter_mut() {
        if *item != 0
            && (cs[(*item as u64).wrapping_sub(1) as usize].left == 0
                || cs[(*item as u64).wrapping_sub(1) as usize].right == 0)
        {
            *item = 0;
        }
    }
    let bm = &mut b[..];
    for item in bm.iter_mut() {
        if *item != 0
            && (cs[(*item as u64).wrapping_sub(1) as usize].left == 0
                || cs[(*item as u64).wrapping_sub(1) as usize].right == 0)
        {
            *item = 0;
        }
    }
    true
}

/// Zero out unmatched IDs using Patience unique-class anchoring (O(N), zero rehashing or byte
/// compares) + Histogram sub-box splitting + Myers fallback. Exact mode (`-d`) bypasses
/// heuristics and runs exact bidirectional Myers directly.
pub(crate) fn mark_changes_anchored(
    a: &mut Vec<u32>,
    b: &mut Vec<u32>,
    classes: &[Class],
    mode: SearchKind,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
    search: &mut SearchScratch,
) {
    search.todo.clear();
    // When the average class already fills a histogram chain, rare
    // sub-box anchors can split a better path through repeated blocks.
    // Keep Standard's frontier and work limits, but let Myers choose.
    let repetitive = (classes.len() as u64).wrapping_mul(HIST_MAX_CHAIN as u64)
        <= (a.len() as u64).min(b.len() as u64);
    if matches!(mode, SearchKind::Exact(_))
        && !classes.is_empty()
        && try_exact_in_order(a, b, classes)
    {
        return;
    }
    if matches!(mode, SearchKind::Exact(_)) || (matches!(mode, SearchKind::Standard) && repetitive)
    {
        search.todo.push(BoxRange {
            a0: 0,
            a1: a.len() as u64,
            b0: 0,
            b1: b.len() as u64,
            mode,
        });
        mark_changes_queue(a, b, 0, &mut search.todo, &mut search.hist, work, vf, vb);
        return;
    }
    let mut a0: u64 = 0;
    let mut a1 = a.len() as u64;
    let mut b0: u64 = 0;
    let mut b1 = b.len() as u64;
    while a0 < a1 && b0 < b1 && a[a0 as usize] == b[b0 as usize] {
        a0 = a0.wrapping_add(1);
        b0 = b0.wrapping_add(1);
    }
    while a0 < a1 && b0 < b1 && a[a1.wrapping_sub(1) as usize] == b[b1.wrapping_sub(1) as usize] {
        a1 = a1.wrapping_sub(1);
        b1 = b1.wrapping_sub(1);
    }
    if a0 == a1 {
        for j in b0..b1 {
            b[j as usize] = 0;
        }
        return;
    }
    if b0 == b1 {
        for i in a0..a1 {
            a[i as usize] = 0;
        }
        return;
    }
    let n_classes = classes.len() as u64;
    if a1.wrapping_sub(a0).wrapping_add(b1.wrapping_sub(b0)) >= PATIENCE_MIN_SUM && n_classes > 0 {
        if (search.pos_a.len() as u64) <= n_classes {
            search.pos_a = vec![0; n_classes.wrapping_add(1) as usize];
        } else {
            let clr = &mut search.pos_a[..n_classes.wrapping_add(1) as usize];
            for item in clr.iter_mut() {
                *item = 0;
            }
        }
        for i in a0..a1 {
            let id = a[i as usize] as u64;
            let c = classes[id.wrapping_sub(1) as usize];
            if c.left == 1 && c.right == 1 {
                search.pos_a[id as usize] = i.wrapping_add(1) as u32;
            }
        }
        search.anchors.clear();
        let mut monotonic = true;
        let mut last_ai: u64 = 0;
        for j in b0..b1 {
            let p = search.pos_a[b[j as usize] as u64 as usize];
            if p != 0 {
                let ai = p.wrapping_sub(1) as u64;
                if !search.anchors.is_empty() && ai <= last_ai {
                    monotonic = false;
                }
                last_ai = ai;
                search.anchors.push(Anchor { ai, bi: j });
            }
        }
        let min_side = a1.wrapping_sub(a0).min(b1.wrapping_sub(b0));
        if !monotonic
            && search.anchors.len() >= 8
            && (search.anchors.len() as u64).wrapping_mul(64) >= min_side
        {
            longest_increasing_ai(&mut search.anchors, &mut search.piles);
        }
        // Only commit a Patience chain when it covers enough lines and its forced gap skew does
        // not exceed the edits it saves; otherwise leave the box to Histogram / Myers.
        let mut use_anchors =
            search.anchors.len() >= 8 && (search.anchors.len() as u64).wrapping_mul(64) >= min_side;
        if use_anchors {
            let base_skew = if a1.wrapping_sub(a0) > b1.wrapping_sub(b0) {
                a1.wrapping_sub(a0).wrapping_sub(b1.wrapping_sub(b0))
            } else {
                b1.wrapping_sub(b0).wrapping_sub(a1.wrapping_sub(a0))
            };
            let mut skew_sum: u64 = 0;
            let mut pa = a0;
            let mut pb = b0;
            for k in 0..search.anchors.len() as u64 {
                let an = search.anchors[k as usize];
                let ga = an.ai.wrapping_sub(pa);
                let gb = an.bi.wrapping_sub(pb);
                skew_sum = skew_sum.wrapping_add(if ga > gb {
                    ga.wrapping_sub(gb)
                } else {
                    gb.wrapping_sub(ga)
                });
                pa = an.ai.wrapping_add(1);
                pb = an.bi.wrapping_add(1);
            }
            let ga = a1.wrapping_sub(pa);
            let gb = b1.wrapping_sub(pb);
            skew_sum = skew_sum.wrapping_add(if ga > gb {
                ga.wrapping_sub(gb)
            } else {
                gb.wrapping_sub(ga)
            });
            if skew_sum > base_skew
                && skew_sum.wrapping_sub(base_skew) > (search.anchors.len() as u64).wrapping_mul(2)
            {
                use_anchors = false;
            }
        }
        if use_anchors {
            let mut pa = a0;
            let mut pb = b0;
            for k in 0..search.anchors.len() as u64 {
                let an = search.anchors[k as usize];
                if an.ai > pa || an.bi > pb {
                    push_or_zero_gap(a, b, pa, an.ai, pb, an.bi, mode, &mut search.todo);
                }
                pa = an.ai.wrapping_add(1);
                pb = an.bi.wrapping_add(1);
            }
            if pa < a1 || pb < b1 {
                push_or_zero_gap(a, b, pa, a1, pb, b1, mode, &mut search.todo);
            }
        } else {
            search.todo.push(BoxRange {
                a0,
                a1,
                b0,
                b1,
                mode,
            });
        }
    } else {
        search.todo.push(BoxRange {
            a0,
            a1,
            b0,
            b1,
            mode,
        });
    }
    mark_changes_queue(
        a,
        b,
        n_classes,
        &mut search.todo,
        &mut search.hist,
        work,
        vf,
        vb,
    );
}

/// Zero out unmatched IDs. An explicit stack bounds the call depth even
/// on a long sequence of skewed splits. A failed search replaces its
/// rectangle; no unproved match can reach the output.
pub(crate) fn mark_changes_queue(
    a: &mut Vec<u32>,
    b: &mut Vec<u32>,
    n_classes: u64,
    todo: &mut Vec<BoxRange>,
    hist: &mut HistScratch,
    work: &mut Work,
    vf: &mut Vec<i32>,
    vb: &mut Vec<i32>,
) {
    while !todo.is_empty() {
        let mut r = todo[(todo.len() as u64).wrapping_sub(1) as usize];
        todo.truncate((todo.len() as u64).wrapping_sub(1) as usize);
        while r.a0 < r.a1 && r.b0 < r.b1 && a[r.a0 as usize] == b[r.b0 as usize] {
            r.a0 = r.a0.wrapping_add(1);
            r.b0 = r.b0.wrapping_add(1);
        }
        while r.a0 < r.a1
            && r.b0 < r.b1
            && a[r.a1.wrapping_sub(1) as usize] == b[r.b1.wrapping_sub(1) as usize]
        {
            r.a1 = r.a1.wrapping_sub(1);
            r.b1 = r.b1.wrapping_sub(1);
        }
        if r.a0 < r.a1 && r.b0 < r.b1 && work.steps > 0 {
            if !matches!(r.mode, SearchKind::Exact(_))
                && n_classes > 0
                && r.a1.wrapping_sub(r.a0) > HIST_MIN_SIDE
                && r.b1.wrapping_sub(r.b0) > HIST_MIN_SIDE
            {
                let cost =
                    r.a1.wrapping_sub(r.a0)
                        .wrapping_add(r.b1.wrapping_sub(r.b0));
                work.steps = if work.steps > cost {
                    work.steps.wrapping_sub(cost)
                } else {
                    0
                };
                if let Some((ha, hb, hlen)) = histogram_split(a, b, r, n_classes, hist) {
                    push_or_zero_gap(
                        a,
                        b,
                        ha.wrapping_add(hlen),
                        r.a1,
                        hb.wrapping_add(hlen),
                        r.b1,
                        r.mode,
                        todo,
                    );
                    push_or_zero_gap(a, b, r.a0, ha, r.b0, hb, r.mode, todo);
                    continue;
                }
            }
            let split = if work.steps > 0 {
                bisect(a, b, r, work, vf, vb)
            } else {
                Division::Stop
            };
            let (x, y) = match split {
                Division::Meet { x, y }
                | Division::Forward { x, y }
                | Division::Backward { x, y } => (x, y),
                Division::Stop => (r.a0, r.b0),
            };
            if (x > r.a0 || y > r.b0) && (x < r.a1 || y < r.b1) {
                // The selected wave already reached one child. Its true
                // distance cannot exceed this depth, even for a long snake.
                let exact = SearchKind::Exact(frontier_limit(
                    r.mode,
                    r.a1.wrapping_sub(r.a0),
                    r.b1.wrapping_sub(r.b0),
                ));
                let front = if matches!(split, Division::Forward { .. }) {
                    exact
                } else {
                    r.mode
                };
                let back = if matches!(split, Division::Backward { .. }) {
                    exact
                } else {
                    r.mode
                };
                todo.push(BoxRange {
                    a0: x,
                    b0: y,
                    a1: r.a1,
                    b1: r.b1,
                    mode: back,
                });
                todo.push(BoxRange {
                    a0: r.a0,
                    b0: r.b0,
                    a1: x,
                    b1: y,
                    mode: front,
                });
                continue;
            }
        }
        for i in r.a0..r.a1 {
            a[i as usize] = 0;
        }
        for j in r.b0..r.b1 {
            b[j as usize] = 0;
        }
    }
}
