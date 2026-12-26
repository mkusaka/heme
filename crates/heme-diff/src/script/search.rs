//! Finds which ids of both sides match: unique lines as anchors, then rare lines, then Myers'
//! bidirectional search in linear space. Unmatched ids become zero.
use super::classes::Classes;
use super::{Mode, root_scale};

/// The steps one comparison may still spend. A range left without budget is replaced whole.
pub struct Work(u64);

impl Work {
    pub fn new(unlimited: bool) -> Work {
        Work(if unlimited { u64::MAX } else { 1_500_000_000 })
    }
}

/// Lines `a0..a1` against `b0..b1`.
#[derive(Clone, Copy)]
struct Range {
    a0: usize,
    a1: usize,
    b0: usize,
    b1: usize,
    mode: Mode,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Split {
    /// Both waves met here.
    Meet(usize, usize),
    /// The forward or the backward wave got furthest within the limit.
    Forward(usize, usize),
    Backward(usize, usize),
    Stop,
}

/// Lines with more occurrences are no histogram anchors.
const MAX_CHAIN: u32 = 64;

#[derive(Default)]
pub struct Search {
    todo: Vec<Range>,
    forward: Vec<i32>,
    backward: Vec<i32>,
    // Histogram: per id the first occurrence (from 1) and the count, per line the next one.
    head: Vec<u32>,
    count: Vec<u32>,
    next: Vec<u32>,
}

fn limit(mode: Mode, n: usize, m: usize) -> usize {
    let bound = match mode {
        Mode::Standard => root_scale(n + m).max(4096),
        Mode::Exact(limit) => limit,
    };
    (n + m).div_ceil(2).min(bound)
}

/// Advances one wave by one edit. `row` holds a cell before its first diagonal `lo`; diagonals are
/// two apart.
fn forward_wave(row: &mut [i32], a: &[u32], b: &[u32], lo: i64) {
    let mut near = row[0];
    let mut k = lo;
    for cell in &mut row[1..] {
        let before = std::mem::replace(&mut near, *cell);
        let mut x = (before + 1).max(near) as usize;
        let mut y = (x as i64 - k) as usize;
        while x < a.len() && y < b.len() && a[x] == b[y] {
            x += 1;
            y += 1;
        }
        *cell = x as i32;
        k += 2;
    }
}

/// The same from the end. Positions below zero wrap high and end the run.
fn backward_wave(row: &mut [i32], a: &[u32], b: &[u32], lo: i64) {
    let mut near = row[0];
    let mut k = b.len() as i64 - a.len() as i64 + lo;
    for cell in &mut row[1..] {
        let before = std::mem::replace(&mut near, *cell);
        let mut x = (i64::from((before - 1).min(near)) - 1) as usize;
        let mut y = (x as i64).wrapping_add(k) as usize;
        while x < a.len() && y < b.len() && a[x] == b[y] {
            x = x.wrapping_sub(1);
            y = y.wrapping_sub(1);
        }
        *cell = x.wrapping_add(1) as i32;
        k += 2;
    }
}

/// The meeting point of both waves on the highest diagonal they share.
fn crossing(vf: &[i32], vb: &[i32], n: i64, m: i64, depth: i64, lo: i64, hi: i64) -> Split {
    let delta = n - m;
    let odd = delta % 2 != 0;
    let back = if odd { depth - 1 } else { depth };
    let mut k = hi.min(delta + back);
    let first = lo.max(delta - back);
    while k >= first {
        let f = i64::from(vf[(depth + k) as usize / 2 + 1]);
        let r = i64::from(vb[(back + delta - k) as usize / 2 + 1]);
        if f >= r {
            let x = if odd { f } else { r };
            let y = x - k;
            if (0..=n).contains(&x) && (0..=m).contains(&y) {
                return Split::Meet(x as usize, y as usize);
            }
        }
        k -= 2;
    }
    Split::Stop
}

/// The most advanced point of a wave, as lines consumed on both sides.
fn furthest(v: &[i32], n: i64, m: i64, d: i64, backward: bool) -> (i64, i64) {
    let mut best = (0, 0);
    let mut k = d;
    while k >= -d {
        let diagonal = if backward { -k } else { k };
        if diagonal <= n && diagonal >= -m {
            let value = i64::from(v[(diagonal + d) as usize / 2 + 1]);
            let x = if backward { n - value } else { value };
            let x = x.min(n.min(m + diagonal));
            let y = x - diagonal;
            if x >= 0 && y >= 0 && x + y > best.0 + best.1 {
                best = (x, y);
            }
        }
        k -= 2;
    }
    best
}

impl Search {
    /// Zeroes every id without a partner.
    pub fn run(&mut self, c: &mut Classes, mode: Mode, work: &mut Work) {
        let kinds = c.count_a.len() - 1;
        let (a, b) = (&mut c.a, &mut c.b);
        let whole = Range {
            a0: 0,
            a1: a.len(),
            b0: 0,
            b1: b.len(),
            mode,
        };
        self.todo.clear();
        if mode != Mode::Standard {
            if in_order(a, b, &c.count_a, &c.count_b) {
                return;
            }
            self.todo.push(whole);
            return self.drain(a, b, false, work);
        }
        // When the average line is already frequent, rare lines split better paths.
        if kinds * MAX_CHAIN as usize <= a.len().min(b.len()) {
            self.todo.push(whole);
            return self.drain(a, b, false, work);
        }
        let mut r = whole;
        trim(a, b, &mut r);
        if r.a0 == r.a1 || r.b0 == r.b1 {
            a[r.a0..r.a1].fill(0);
            b[r.b0..r.b1].fill(0);
            return;
        }
        let anchors = if (r.a1 - r.a0) + (r.b1 - r.b0) >= 128 {
            unique_anchors(a, b, &r, &c.count_a, &c.count_b)
        } else {
            Vec::new()
        };
        if anchors.is_empty() {
            self.todo.push(r);
        } else {
            let mut gap = r;
            for (ai, bi) in anchors {
                (gap.a1, gap.b1) = (ai, bi);
                self.push_gap(a, b, gap);
                (gap.a0, gap.b0) = (ai + 1, bi + 1);
            }
            (gap.a1, gap.b1) = (r.a1, r.b1);
            self.push_gap(a, b, gap);
        }
        self.drain(a, b, true, work);
    }

    /// Queues a range, or settles it when one side is empty.
    fn push_gap(&mut self, a: &mut [u32], b: &mut [u32], r: Range) {
        if r.a0 == r.a1 || r.b0 == r.b1 {
            a[r.a0..r.a1].fill(0);
            b[r.b0..r.b1].fill(0);
        } else {
            self.todo.push(r);
        }
    }

    fn drain(&mut self, a: &mut [u32], b: &mut [u32], rare: bool, work: &mut Work) {
        while let Some(mut r) = self.todo.pop() {
            trim(a, b, &mut r);
            let (n, m) = (r.a1 - r.a0, r.b1 - r.b0);
            if n > 0 && m > 0 && work.0 > 0 {
                if rare && r.mode == Mode::Standard && n > 64 && m > 64 {
                    work.0 = work.0.saturating_sub((n + m) as u64);
                    if let Some((ha, hb, len)) = self.histogram(&a[r.a0..r.a1], &b[r.b0..r.b1]) {
                        let (ha, hb) = (ha + r.a0, hb + r.b0);
                        let after = Range {
                            a0: ha + len,
                            b0: hb + len,
                            ..r
                        };
                        let before = Range {
                            a1: ha,
                            b1: hb,
                            ..r
                        };
                        self.push_gap(a, b, after);
                        self.push_gap(a, b, before);
                        continue;
                    }
                }
                let split = if work.0 > 0 {
                    self.bisect(&a[r.a0..r.a1], &b[r.b0..r.b1], r.mode, work)
                } else {
                    Split::Stop
                };
                let (x, y) = match split {
                    Split::Meet(x, y) | Split::Forward(x, y) | Split::Backward(x, y) => (x, y),
                    Split::Stop => (0, 0),
                };
                if (x > 0 || y > 0) && (x < n || y < m) {
                    // The wave that got here has bounded the distance of its own part.
                    let exact = Mode::Exact(limit(r.mode, n, m));
                    let part = |this: bool| if this { exact } else { r.mode };
                    let (x, y) = (r.a0 + x, r.b0 + y);
                    self.todo.push(Range {
                        a0: x,
                        b0: y,
                        mode: part(matches!(split, Split::Backward(..))),
                        ..r
                    });
                    self.todo.push(Range {
                        a1: x,
                        b1: y,
                        mode: part(matches!(split, Split::Forward(..))),
                        ..r
                    });
                    continue;
                }
            }
            a[r.a0..r.a1].fill(0);
            b[r.b0..r.b1].fill(0);
        }
    }

    /// The longest common run through one of the rarest lines: its start on both sides and length.
    fn histogram(&mut self, a: &[u32], b: &[u32]) -> Option<(usize, usize, usize)> {
        let (n, m) = (a.len(), b.len());
        let kinds = a.iter().chain(b).copied().max().unwrap_or(0) as usize + 1;
        if self.head.len() < kinds {
            self.head.resize(kinds, 0);
            self.count.resize(kinds, 0);
        }
        if self.next.len() < n {
            self.next.resize(n, 0);
        }
        for (i, id) in a.iter().enumerate().rev() {
            let id = *id as usize;
            let c = self.count[id];
            if c < MAX_CHAIN {
                self.next[i] = self.head[id];
                self.head[id] = i as u32 + 1;
            }
            self.count[id] = (c + 1).min(MAX_CHAIN + 1);
        }
        let base_skew = n.abs_diff(m);
        let mut best = (0, 0, 0);
        let mut best_count = MAX_CHAIN;
        let mut j = 0;
        while j < m {
            let id = b[j] as usize;
            let c = self.count[id];
            if c == 0 || c > best_count {
                j += 1;
                continue;
            }
            let mut next_j = j + 1;
            let mut cur = self.head[id];
            while cur != 0 {
                let ai = cur as usize - 1;
                let before = a[..ai].iter().rev().zip(b[..j].iter().rev());
                let back = before.take_while(|(x, y)| x == y).count();
                let after = a[ai + 1..].iter().zip(&b[j + 1..]);
                let ahead = after.take_while(|(x, y)| x == y).count();
                let (la, lb, len) = (ai - back, j - back, back + 1 + ahead);
                next_j = next_j.max(j + 1 + ahead);
                // An anchor far off the diagonal has to be long enough to pay for the detour.
                let skew = la.abs_diff(lb) + (n - la - len).abs_diff(m - lb - len) - base_skew;
                if len * 2 >= skew && (len > best.2 || len == best.2 && c < best_count) {
                    best = (la, lb, len);
                    best_count = c;
                }
                cur = self.next[ai];
            }
            j = next_j;
        }
        for id in a {
            self.head[*id as usize] = 0;
            self.count[*id as usize] = 0;
        }
        (best.2 > 0).then_some(best)
    }

    fn bisect(&mut self, a: &[u32], b: &[u32], mode: Mode, work: &mut Work) -> Split {
        let (n, m) = (a.len() as i64, b.len() as i64);
        let limit = limit(mode, a.len(), b.len());
        if self.forward.len() < limit + 2 {
            self.forward = vec![0; limit + 2];
            self.backward = vec![0; limit + 2];
        }
        let (vf, vb) = (&mut self.forward, &mut self.backward);
        let delta = n - m;
        let odd = delta % 2 != 0;
        // Common edges are gone, so distance zero ends at the origin.
        vf[1] = 0;
        vb[1] = n as i32;
        for depth in 1..=limit as i64 {
            let lo = -depth.min(m) + if depth > m { (depth - m) & 1 } else { 0 };
            let hi = depth.min(n) - if depth > n { (depth - n) & 1 } else { 0 };
            if hi < lo {
                return Split::Stop;
            }
            let cost = (hi - lo) as u64 + 2;
            if work.0 < cost {
                return Split::Stop;
            }
            work.0 -= cost;
            let start = (depth + lo) as usize / 2;
            let end = (depth + hi) as usize / 2 + 2;
            // Values outside the band that lose against every neighbor.
            if hi == depth || hi == n {
                vf[end - 1] = -1;
                vb[end - 1] = n as i32 + 1;
            }
            if lo == -depth || lo == -m {
                vf[start] = -1;
                vb[start] = n as i32 + 1;
            }
            let overlap = delta.abs() <= 2 * depth;
            forward_wave(&mut vf[start..end], a, b, lo);
            if odd && overlap {
                let hit = crossing(vf, vb, n, m, depth, lo, hi);
                if hit != Split::Stop {
                    return hit;
                }
            }
            backward_wave(&mut vb[start..end], a, b, lo);
            if !odd && overlap {
                let hit = crossing(vf, vb, n, m, depth, lo, hi);
                if hit != Split::Stop {
                    return hit;
                }
            }
        }
        if mode != Mode::Standard {
            return Split::Stop;
        }
        let (fx, fy) = furthest(vf, n, m, limit as i64, false);
        let (bx, by) = furthest(vb, n, m, limit as i64, true);
        if fx + fy > bx + by {
            Split::Forward(fx as usize, fy as usize)
        } else {
            Split::Backward((n - bx) as usize, (m - by) as usize)
        }
    }
}

/// Takes equal lines off both ends of a range.
fn trim(a: &[u32], b: &[u32], r: &mut Range) {
    while r.a0 < r.a1 && r.b0 < r.b1 && a[r.a0] == b[r.b0] {
        r.a0 += 1;
        r.b0 += 1;
    }
    while r.a0 < r.a1 && r.b0 < r.b1 && a[r.a1 - 1] == b[r.b1 - 1] {
        r.a1 -= 1;
        r.b1 -= 1;
    }
}

/// When the shared lines come in the same order on both sides, matching all of them is best.
fn in_order(a: &mut [u32], b: &mut [u32], count_a: &[u32], count_b: &[u32]) -> bool {
    let shared = |id: &u32| *id != 0 && count_a[*id as usize] > 0 && count_b[*id as usize] > 0;
    let left = a.iter().filter(|id| shared(id));
    if !left.eq(b.iter().filter(|id| shared(id))) {
        return false;
    }
    for id in a.iter_mut().chain(b) {
        if !shared(id) {
            *id = 0;
        }
    }
    true
}

/// Lines that occur once on each side, in an order both sides share. Empty when they cover too
/// little or would force the match far off the diagonal.
fn unique_anchors(
    a: &[u32],
    b: &[u32],
    r: &Range,
    count_a: &[u32],
    count_b: &[u32],
) -> Vec<(usize, usize)> {
    let mut place = vec![0; count_a.len()];
    for (i, id) in (r.a0..).zip(&a[r.a0..r.a1]) {
        let id = *id as usize;
        if count_a[id] == 1 && count_b[id] == 1 {
            place[id] = i + 1;
        }
    }
    let mut anchors: Vec<(usize, usize)> = (r.b0..r.b1)
        .filter(|j| place[b[*j] as usize] != 0)
        .map(|j| (place[b[j] as usize] - 1, j))
        .collect();
    let (n, m) = (r.a1 - r.a0, r.b1 - r.b0);
    let enough = |anchors: &[(usize, usize)]| anchors.len() >= 8 && anchors.len() * 64 >= n.min(m);
    if !anchors.is_sorted_by(|x, y| x.0 < y.0) && enough(&anchors) {
        anchors = longest_increasing(&anchors);
    }
    if !enough(&anchors) {
        return Vec::new();
    }
    let (mut skew, mut pa, mut pb) = (0, r.a0, r.b0);
    for (ai, bi) in anchors.iter().copied().chain([(r.a1, r.b1)]) {
        skew += (ai - pa).abs_diff(bi - pb);
        (pa, pb) = (ai + 1, bi + 1);
    }
    let base = n.abs_diff(m);
    if skew > base && skew - base > anchors.len() * 2 {
        return Vec::new();
    }
    anchors
}

/// The longest subsequence whose first fields increase, by patience sorting.
fn longest_increasing(items: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous = vec![usize::MAX; items.len()];
    for (i, item) in items.iter().enumerate() {
        let at = tails.partition_point(|t| items[*t].0 < item.0);
        if at > 0 {
            previous[i] = tails[at - 1];
        }
        if at == tails.len() {
            tails.push(i);
        } else {
            tails[at] = i;
        }
    }
    let mut out = Vec::with_capacity(tails.len());
    let mut k = tails.last().copied().unwrap_or(usize::MAX);
    while k != usize::MAX {
        out.push(items[k]);
        k = previous[k];
    }
    out.reverse();
    out
}
