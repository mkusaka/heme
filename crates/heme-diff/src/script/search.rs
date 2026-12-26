//! Finds which ids of both sides match: unique lines as anchors, then rare lines, then Myers'
//! bidirectional search in linear space. Unmatched ids become zero.
use super::classes::Class;
use super::{Mode, root_scale};

/// The steps one comparison may still spend. A range left without budget is replaced whole.
pub struct Work(pub u64);

impl Work {
    pub fn new(unlimited: bool) -> Work {
        Work(if unlimited { u64::MAX } else { 1_500_000_000 })
    }
}

/// Lines `a0..a1` against `b0..b1`.
#[derive(Clone, Copy)]
pub struct Range {
    pub a0: usize,
    pub a1: usize,
    pub b0: usize,
    pub b1: usize,
    pub mode: Mode,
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
    pub todo: Vec<Range>,
    forward: Vec<i32>,
    backward: Vec<i32>,
    // Histogram: per id the first occurrence (from 1) and the count, per line the next one.
    head: Vec<u32>,
    count: Vec<u32>,
    next: Vec<u32>,
    /// The ids `head` and `count` were changed for.
    touched: Vec<u32>,
    /// Per id its only line in `a`, from 1.
    place: Vec<u32>,
    anchors: Vec<(usize, usize)>,
    piles: Piles,
}

/// Buffers of [`longest_increasing`].
#[derive(Default)]
struct Piles {
    tails: Vec<usize>,
    values: Vec<usize>,
    previous: Vec<usize>,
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
    let k = hi.min(delta + back);
    let first = lo.max(delta - back);
    if k < first {
        return Split::Stop;
    }
    // The shared diagonals: ascending in the forward wave, descending in the backward one.
    let steps = (k - first) as usize / 2 + 1;
    let end = (depth + k) as usize / 2 + 2;
    let start = (back + delta - k) as usize / 2 + 1;
    let (vf, vb) = (&vf[end - steps..end], &vb[start..start + steps]);
    if steps >= 32 {
        // Most rows have no crossing, and this finds that out in vectors.
        let furthest = vf.iter().fold(-1, |m, x| m.max(*x));
        let nearest = vb.iter().fold(i32::MAX, |m, x| m.min(*x));
        if furthest < nearest {
            return Split::Stop;
        }
    }
    for (t, (f, r)) in vf.iter().rev().zip(vb).enumerate() {
        if f >= r {
            let x = i64::from(if odd { *f } else { *r });
            let y = x - (k - 2 * t as i64);
            if (0..=n).contains(&x) && (0..=m).contains(&y) {
                return Split::Meet(x as usize, y as usize);
            }
        }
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
    pub fn run(
        &mut self,
        a: &mut [u32],
        b: &mut [u32],
        classes: &[Class],
        mode: Mode,
        work: &mut Work,
    ) {
        let kinds = classes.len();
        let whole = Range {
            a0: 0,
            a1: a.len(),
            b0: 0,
            b1: b.len(),
            mode,
        };
        self.todo.clear();
        if mode != Mode::Standard {
            if in_order(a, b, classes) {
                return;
            }
            self.todo.push(whole);
            return self.drain(a, b, 0, work);
        }
        // When the average line is already frequent, rare lines split better paths.
        if kinds * MAX_CHAIN as usize <= a.len().min(b.len()) {
            self.todo.push(whole);
            return self.drain(a, b, 0, work);
        }
        let mut r = whole;
        trim(a, b, &mut r);
        if r.a0 == r.a1 || r.b0 == r.b1 {
            a[r.a0..r.a1].fill(0);
            b[r.b0..r.b1].fill(0);
            return;
        }
        let many = (r.a1 - r.a0) + (r.b1 - r.b0) >= 128;
        if !many || !self.unique_anchors(a, b, &r, classes) {
            self.todo.push(r);
        } else {
            let mut gap = r;
            for k in 0..self.anchors.len() {
                let (ai, bi) = self.anchors[k];
                (gap.a1, gap.b1) = (ai, bi);
                self.push_gap(a, b, gap);
                (gap.a0, gap.b0) = (ai + 1, bi + 1);
            }
            (gap.a1, gap.b1) = (r.a1, r.b1);
            self.push_gap(a, b, gap);
        }
        self.drain(a, b, kinds, work);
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

    /// Solves the queue. `kinds` is the number of ids, or 0 to search without rare lines.
    pub fn drain(&mut self, a: &mut [u32], b: &mut [u32], kinds: usize, work: &mut Work) {
        while let Some(mut r) = self.todo.pop() {
            trim(a, b, &mut r);
            let (n, m) = (r.a1 - r.a0, r.b1 - r.b0);
            if n > 0 && m > 0 && work.0 > 0 {
                if kinds > 0 && r.mode == Mode::Standard && n > 64 && m > 64 {
                    work.0 = work.0.saturating_sub((n + m) as u64);
                    if let Some((ha, hb, len)) =
                        self.histogram(&a[r.a0..r.a1], &b[r.b0..r.b1], kinds)
                    {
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
    fn histogram(&mut self, a: &[u32], b: &[u32], kinds: usize) -> Option<(usize, usize, usize)> {
        let (n, m) = (a.len(), b.len());
        if self.head.len() <= kinds {
            self.head = vec![0; kinds + 1];
            self.count = vec![0; kinds + 1];
        }
        if self.next.len() < n {
            self.next = vec![0; n];
        }
        self.touched.clear();
        let (head, count) = (&mut self.head[..], &mut self.count[..]);
        let next = &mut self.next[..n];
        // Ids that can still be anchors.
        let mut candidates = 0;
        for (i, id) in a.iter().enumerate().rev() {
            let at = *id as usize;
            let c = count[at];
            if c == 0 {
                self.touched.push(*id);
                candidates += 1;
            }
            if c < MAX_CHAIN {
                next[i] = head[at];
                head[at] = i as u32 + 1;
                count[at] = c + 1;
            } else if c == MAX_CHAIN {
                count[at] = MAX_CHAIN + 1;
                candidates -= 1;
            }
        }
        let base_skew = n.abs_diff(m);
        let mut best = (0, 0, 0);
        let mut best_count = MAX_CHAIN;
        let mut j = if candidates == 0 { m } else { 0 };
        while j < m {
            let id = b[j] as usize;
            let c = count[id];
            if c == 0 || c > best_count {
                j += 1;
                continue;
            }
            let mut next_j = j + 1;
            let mut cur = head[id];
            while cur != 0 {
                let ai = cur as usize - 1;
                let (mut la, mut lb) = (ai, j);
                while la > 0 && lb > 0 && a[la - 1] == b[lb - 1] {
                    la -= 1;
                    lb -= 1;
                }
                let (mut ra, mut rb) = (ai + 1, j + 1);
                while ra < n && rb < m && a[ra] == b[rb] {
                    ra += 1;
                    rb += 1;
                }
                let len = ra - la;
                next_j = next_j.max(rb);
                // An anchor far off the diagonal has to be long enough to pay for the detour.
                let skew = la.abs_diff(lb) + (n - ra).abs_diff(m - rb) - base_skew;
                if len * 2 >= skew && (len > best.2 || len == best.2 && c < best_count) {
                    best = (la, lb, len);
                    best_count = c;
                }
                cur = next[ai];
            }
            j = next_j;
        }
        for id in &self.touched {
            head[*id as usize] = 0;
            count[*id as usize] = 0;
        }
        (best.2 > 0).then_some(best)
    }

    /// Collects the lines that occur once on each side, in an order both sides share. False when
    /// they cover too little or would force the match far off the diagonal.
    fn unique_anchors(&mut self, a: &[u32], b: &[u32], r: &Range, classes: &[Class]) -> bool {
        let place = &mut self.place;
        place.clear();
        place.resize(classes.len() + 1, 0);
        for (i, id) in (r.a0..).zip(&a[r.a0..r.a1]) {
            let c = &classes[*id as usize - 1];
            if c.indexed == 1 && c.probed == 1 {
                place[*id as usize] = i as u32 + 1;
            }
        }
        let anchors = &mut self.anchors;
        anchors.clear();
        let mut sorted = true;
        for j in r.b0..r.b1 {
            let p = place[b[j] as usize] as usize;
            if p != 0 {
                sorted &= anchors.last().is_none_or(|l: &(usize, usize)| l.0 < p - 1);
                anchors.push((p - 1, j));
            }
        }
        let (n, m) = (r.a1 - r.a0, r.b1 - r.b0);
        let enough = |anchors: &[_]| anchors.len() >= 8 && anchors.len() * 64 >= n.min(m);
        if !sorted && enough(anchors) {
            longest_increasing(anchors, &mut self.piles);
        }
        if !enough(anchors) {
            return false;
        }
        let (mut skew, mut pa, mut pb) = (0, r.a0, r.b0);
        for (ai, bi) in anchors.iter().copied().chain([(r.a1, r.b1)]) {
            skew += (ai - pa).abs_diff(bi - pb);
            (pa, pb) = (ai + 1, bi + 1);
        }
        let base = n.abs_diff(m);
        skew <= base || skew - base <= anchors.len() * 2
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
fn in_order(a: &mut [u32], b: &mut [u32], classes: &[Class]) -> bool {
    let shared = |id: &u32| {
        *id != 0 && {
            let c = &classes[*id as usize - 1];
            c.indexed > 0 && c.probed > 0
        }
    };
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

/// Keeps the longest subsequence whose first fields increase, by patience sorting.
fn longest_increasing(items: &mut Vec<(usize, usize)>, piles: &mut Piles) {
    let Piles {
        tails,
        values,
        previous,
    } = piles;
    tails.clear();
    values.clear();
    previous.clear();
    for (i, item) in items.iter().enumerate() {
        // Mostly the next item goes on top of the last pile.
        let at = if values.last().is_none_or(|v| *v < item.0) {
            values.len()
        } else {
            values.partition_point(|v| *v < item.0)
        };
        previous.push(if at > 0 { tails[at - 1] } else { usize::MAX });
        if at == tails.len() {
            tails.push(i);
            values.push(item.0);
        } else {
            tails[at] = i;
            values[at] = item.0;
        }
    }
    let mut k = tails.last().copied().unwrap_or(usize::MAX);
    for t in tails.iter_mut().rev() {
        *t = k;
        k = previous[k];
    }
    for (i, t) in tails.iter().enumerate() {
        items[i] = items[*t];
    }
    items.truncate(tails.len());
}
