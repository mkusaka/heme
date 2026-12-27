//! Finds a band of rows that moved, and scrolls it when that writes fewer bytes than redrawing.
//!
//! Rows that moved whole are found by hash. When none is found, a sample of the cells decides
//! whether a full comparison with the rows above and below is worth it.
use crate::cell::*;
use crate::encode::{Encoder, csi, decimal};
use crate::grid::Grid;
use crate::input::MAX_ROWS;

/// Rows `top` to `bottom` that hold content `by` rows away from where the terminal shows it.
#[derive(Clone, Copy)]
struct Band {
    top: usize,
    bottom: usize,
    by: usize,
    up: bool,
    /// Cells that a scroll puts in place, less those that it takes out of place.
    gain: i64,
}

const SCROLL_COST: i64 = 20;
const EDGE_SCROLL_COST: i64 = 8;
pub(crate) const SGR_COST: i64 = 10;
/// Gain needed when no row moved whole.
const UNHASHED_GAIN: i64 = 16;
/// Every how many cells the first estimate looks.
pub(crate) const SAMPLE: usize = 8;

/// Space for the search, one entry per row.
pub(crate) struct Scratch {
    /// Open addressing by hash: a front row, or `rows` for none.
    source: Vec<usize>,
    /// How often the hash in a slot occurs on the next screen, or more than one when the front
    /// has it twice.
    count: Vec<usize>,
    pub hashes: Vec<u64>,
    slots: Vec<usize>,
    stay: Vec<usize>,
}

impl Scratch {
    pub fn new(rows: usize) -> Scratch {
        let cap = (2 * rows).next_power_of_two().max(4);
        Scratch {
            source: vec![rows; cap],
            count: vec![0; cap],
            hashes: vec![0; rows],
            slots: vec![0; rows],
            stay: vec![0; rows],
        }
    }
}

type Row<'a> = (&'a [u64], &'a [u64]);

/// Start of the blanks in one background colour that end the row.
fn blank_tail((a, b): Row) -> usize {
    let Some(last) = b.last().map(|b| bg(*b)) else {
        return 0;
    };
    let blank = |(a, b): &(&u64, &u64)| is_blank(**a) && bg(**b) == last;
    a.len() - a.iter().zip(b).rev().take_while(blank).count()
}

/// Rough number of bytes that turn `old` into `new`. `None` stands for unknown content.
fn cost(new: Row, old: Option<Row>, tail: usize, rep: bool) -> i64 {
    let same = |i: usize| old.is_some_and(|o| o.0[i] == new.0[i] && o.1[i] == new.1[i]);
    let (mut n, mut run) = (0, 0);
    let mut pen: Option<(u16, u32, u32)> = None;
    for i in 0..tail {
        if same(i) {
            run = 0;
            continue;
        }
        let (a, b) = (new.0[i], new.1[i]);
        let blank = is_blank(a);
        let attr = attr(a);
        let styled = pen.is_none_or(|(pen_attr, pen_fg, pen_bg)| {
            bg(b) != pen_bg || !blank && (attr != pen_attr || fg(b) != pen_fg)
        });
        if styled {
            n += SGR_COST;
        }
        let joins = i > 0
            && if blank {
                is_blank(new.0[i - 1]) && bg(new.1[i - 1]) == bg(b)
            } else {
                rep && (a, b) == (new.0[i - 1], new.1[i - 1])
            };
        run = if joins { run + 1 } else { 1 };
        if run <= 4 {
            n += 1;
        }
        let (old_attr, old_fg, _) = pen.unwrap_or_default();
        pen = Some(if blank {
            (old_attr, old_fg, bg(b))
        } else {
            (attr, fg(b), bg(b))
        });
    }
    if (tail..new.0.len()).any(|i| !same(i)) {
        let restyle = pen.is_none_or(|p| p.2 != bg(new.1[tail]));
        n += 3 + if restyle { SGR_COST } else { 0 };
    }
    n
}

impl Grid {
    fn next_row(&self, r: usize) -> Row<'_> {
        let at = r * self.cols..(r + 1) * self.cols;
        (&self.next.a[at.clone()], &self.next.b[at])
    }

    fn front_row(&self, r: usize) -> Row<'_> {
        let at = r * self.cols..(r + 1) * self.cols;
        (&self.front.a[at.clone()], &self.front.b[at])
    }

    /// Bytes to draw row `r` over front row `over`.
    pub(crate) fn row_cost(&self, r: usize, over: Option<usize>, rep: bool) -> i64 {
        let new = self.next_row(r);
        cost(new, over.map(|o| self.front_row(o)), blank_tail(new), rep)
    }

    /// Bytes to draw row `r` where it is, or zero when it is unchanged.
    fn stay_cost(&self, r: usize, rep: bool) -> i64 {
        if self.is_damaged(r) {
            self.row_cost(r, Some(r), rep)
        } else {
            0
        }
    }

    /// Cells other than blanks that row `r` shares with front row `other`.
    pub(crate) fn matches(&self, r: usize, other: usize) -> usize {
        let (new, old) = (self.next_row(r), self.front_row(other));
        let new = new.0.iter().zip(new.1);
        new.zip(old.0.iter().zip(old.1))
            .map(|(n, o)| (n == o && !is_blank(*n.0)) as usize)
            .sum()
    }

    /// Whether row `r` is exactly what front row `other` shows.
    pub(crate) fn moved(&self, r: usize, other: usize) -> bool {
        self.hashes[other] != 0 && self.scratch.hashes[r] == self.hashes[other]
    }
}

/// Estimated gain of moving row `r` down and up by one.
pub(crate) fn rough_row(g: &Grid, r: usize) -> (i64, i64) {
    let new = g.next_row(r);
    let sample = |other: usize| -> i64 {
        let old = g.front_row(other);
        let n = (0..g.cols / SAMPLE)
            .map(|k| k * SAMPLE)
            .filter(|i| !is_blank(new.0[*i]) && new.0[*i] == old.0[*i] && new.1[*i] == old.1[*i])
            .count();
        n as i64 * SAMPLE as i64
    };
    let stay = sample(r);
    let down = if r > 0 { sample(r - 1) - stay } else { 0 };
    let up = if r + 1 < g.rows {
        sample(r + 1) - stay
    } else {
        0
    };
    (down, up)
}

fn rough_pays(g: &Grid) -> bool {
    let (mut run_down, mut run_up) = (0, 0);
    let mut next = g.next_damaged(0);
    while let Some(r) = next {
        next = g.next_damaged(r + 1);
        let (down, up) = rough_row(g, r);
        run_down = run_down.max(0) + down;
        run_up = run_up.max(0) + up;
        if run_up > UNHASHED_GAIN || run_down > UNHASHED_GAIN {
            return true;
        }
    }
    false
}

/// The run of rows with the largest total gain (Kadane's algorithm).
struct Best {
    start: usize,
    run: i64,
    band: Band,
}

impl Best {
    fn new(by: usize, up: bool) -> Best {
        let band = Band {
            top: 0,
            bottom: 0,
            by,
            up,
            gain: 0,
        };
        Best {
            start: 0,
            run: 0,
            band,
        }
    }

    fn add(&mut self, r: usize, gain: i64) {
        if self.run > 0 {
            self.run += gain;
        } else {
            (self.start, self.run) = (r, gain);
        }
        if self.run > self.band.gain {
            (self.band.top, self.band.bottom) = (self.start, r);
            self.band.gain = self.run;
        }
    }

    /// The band with the rows that scroll out of it.
    fn finish(mut self) -> Band {
        if self.band.gain <= 0 {
        } else if self.band.up {
            self.band.bottom += self.band.by;
        } else {
            self.band.top -= self.band.by;
        }
        self.band
    }
}

/// The best band for a known distance.
fn find(g: &Grid, by: usize, up: bool) -> Band {
    let mut best = Best::new(by, up);
    let rows = if up { 0..g.rows - by } else { by..g.rows };
    for r in rows {
        let from = if up { r + by } else { r - by };
        let there = if g.moved(r, from) {
            g.cols
        } else if g.is_damaged(r) {
            g.matches(r, from)
        } else {
            0
        };
        best.add(r, there as i64 - g.scratch.stay[r] as i64);
    }
    best.finish()
}

/// The best band for a distance of one row in either direction.
fn find_one(g: &Grid) -> Band {
    let (mut up, mut down) = (Best::new(1, true), Best::new(1, false));
    for r in 0..g.rows {
        let damaged = g.is_damaged(r);
        let stay = if damaged { g.matches(r, r) } else { g.cols };
        let there = |other: usize| {
            if g.moved(r, other) {
                g.cols
            } else if damaged {
                g.matches(r, other)
            } else {
                0
            }
        };
        if r + 1 < g.rows {
            up.add(r, there(r + 1) as i64 - stay as i64);
        }
        if r > 0 {
            down.add(r, there(r - 1) as i64 - stay as i64);
        }
    }
    let (up, down) = (up.finish(), down.finish());
    if up.gain >= down.gain { up } else { down }
}

/// Whether scrolling `b` for `price` bytes saves more than that.
fn pays(g: &Grid, b: Band, rep: bool, price: i64) -> bool {
    let (first, last) = if b.up {
        (b.top, b.bottom + 1 - b.by)
    } else {
        (b.top + b.by, b.bottom + 1)
    };
    let from = |r: usize| if b.up { r + b.by } else { r - b.by };
    let mut saved = -price;
    let fresh = if b.up { last } else { b.top };
    for r in fresh..fresh + b.by {
        saved -= g.row_cost(r, None, rep) - g.stay_cost(r, rep);
    }
    for r in first..last {
        if !g.moved(r, from(r)) {
            saved += g.stay_cost(r, rep) - g.row_cost(r, Some(from(r)), rep);
        }
    }
    for r in first..last {
        if saved > 0 {
            break;
        }
        if g.moved(r, from(r)) {
            saved += g.stay_cost(r, rep);
        }
    }
    saved > 0
}

/// Moves the front rows as the terminal does.
fn shift_front(g: &mut Grid, b: Band) {
    let cols = g.cols;
    let (dst, src) = if b.up {
        (b.top, b.top + b.by)
    } else {
        (b.top + b.by, b.top)
    };
    let len = (b.bottom + 1 - b.top - b.by) * cols;
    for lane in [&mut g.front.a, &mut g.front.b] {
        lane.copy_within(src * cols..src * cols + len, dst * cols);
    }
    let fresh = if b.up { b.bottom + 1 - b.by } else { b.top };
    g.front.a[fresh * cols..(fresh + b.by) * cols].fill(INVALID);
    (b.top..=b.bottom).for_each(|r| g.mark(r));
}

/// Whether a line feed or a reverse index at the edge of the screen scrolls the band.
fn is_edge_scroll(g: &Grid, e: &Encoder, b: Band) -> bool {
    !e.rows_clamped && g.rows < MAX_ROWS && b.top == 0 && b.bottom + 1 == g.rows
}

/// Whether scrolling the whole screen up by one row takes a line feed.
#[cfg(test)]
pub(crate) fn is_bottom_scroll(g: &Grid, e: &Encoder) -> bool {
    let band = Band {
        top: 0,
        bottom: g.rows - 1,
        by: 1,
        up: true,
        gain: 1,
    };
    is_edge_scroll(g, e, band)
}

fn write_scroll(g: &Grid, e: &mut Encoder, b: Band, out: &mut Vec<u8>) {
    if is_edge_scroll(g, e, b) {
        e.move_to(g, 0, if b.up { g.rows - 1 } else { 0 }, out);
        for _ in 0..b.by {
            out.extend_from_slice(if b.up { b"\n" } else { b"\x1bM" });
        }
        return;
    }
    out.extend_from_slice(b"\x1b[");
    decimal(out, b.top + 1);
    out.push(b';');
    decimal(out, b.bottom + 1);
    out.push(b'r');
    csi(out, b.by, if b.up { b'S' } else { b'T' });
    out.extend_from_slice(b"\x1b[r");
    e.position = None;
}

impl Grid {
    /// The slot of `hash` in the index of front rows, or the empty one where it would be.
    fn slot(&self, hash: u64) -> usize {
        let (source, mask) = (&self.scratch.source, self.scratch.source.len() - 1);
        let mut i = hash as usize & mask;
        while source[i] != self.rows && self.hashes[source[i]] != hash {
            i = (i + 1) & mask;
        }
        i
    }

    fn index_front(&mut self) {
        self.scratch.source.fill(self.rows);
        self.scratch.count.fill(0);
        for r in 0..self.rows {
            if self.hashes[r] == 0 {
                continue;
            }
            let i = self.slot(self.hashes[r]);
            if self.scratch.source[i] == self.rows {
                self.scratch.source[i] = r;
            } else {
                self.scratch.count[i] = 2;
            }
        }
    }
}

pub(crate) struct Odds {
    /// A damaged row has the hash of exactly one front row.
    pub moved: bool,
    /// Three or more damaged rows are next to each other.
    pub run: bool,
    pub indexed: bool,
}

/// Hashes the damaged rows and looks for signs that something scrolled.
pub(crate) fn odds(g: &mut Grid) -> Odds {
    let known = g.hashes.iter().any(|h| *h != 0);
    let (mut moved, mut indexed) = (false, false);
    let (mut run, mut longest, mut after) = (0, 0, 0);
    let mut next = g.next_damaged(0);
    while let Some(r) = next {
        next = g.next_damaged(r + 1);
        run = if r == after { run + 1 } else { 1 };
        after = r + 1;
        longest = longest.max(run);
        let h = g.row_hash(r);
        g.scratch.hashes[r] = h;
        if !known || moved || h == 0 {
        } else if g.rows >= 32 {
            if !indexed {
                g.index_front();
                indexed = true;
            }
            let i = g.slot(h);
            moved = g.scratch.source[i] != g.rows && g.scratch.count[i] == 0;
        } else {
            moved = g.hashes.iter().filter(|v| **v == h).count() == 1;
        }
    }
    Odds {
        moved,
        run: longest >= 3,
        indexed,
    }
}

/// The hashes of undamaged rows are those of the front.
pub(crate) fn keep_hashes(g: &mut Grid) {
    for r in 0..g.rows {
        if !g.is_damaged(r) {
            g.scratch.hashes[r] = g.hashes[r];
        }
    }
}

/// Distance and direction of the longest block that moved, anchored at rows whose hash is
/// unique on both screens.
fn shift(g: &mut Grid, indexed: bool) -> Option<(usize, bool)> {
    if !indexed {
        g.index_front();
    }
    keep_hashes(g);
    for r in 0..g.rows {
        let h = g.scratch.hashes[r];
        g.scratch.slots[r] = 0;
        if h != 0 {
            let i = g.slot(h);
            g.scratch.slots[r] = i;
            g.scratch.count[i] += 1;
        }
    }
    let mut found = None;
    let (mut longest, mut r) = (0, 0);
    while r < g.rows {
        let i = g.scratch.slots[r];
        let from = g.scratch.source[i];
        let anchor = g.scratch.hashes[r] != 0 && g.scratch.count[i] == 1;
        if !anchor || from >= g.rows || from == r {
            r += 1;
            continue;
        }
        let before = (1..=r.min(from))
            .take_while(|k| g.moved(r - k, from - k))
            .count();
        let after = (1..g.rows - r.max(from))
            .take_while(|k| g.moved(r + k, from + k))
            .count();
        if before + after + 1 > longest {
            longest = before + after + 1;
            found = Some((from.abs_diff(r), from > r));
        }
        r += after + 1;
    }
    found
}

/// Scrolls if that is cheaper than redrawing. Returns whether the scratch space now holds the
/// hashes of the damaged rows, and whether the terminal scrolled.
pub(crate) fn scroll_if_cheaper(
    g: &mut Grid,
    e: &mut Encoder,
    out: &mut Vec<u8>,
    changed: usize,
) -> (bool, bool) {
    if !e.hard_scroll || g.rows < 3 || changed < 3 {
        return (false, false);
    }
    let odds = odds(g);
    let shift = if odds.moved {
        shift(g, odds.indexed)
    } else {
        None
    };
    if shift.is_none() && !(odds.run && rough_pays(g)) {
        return (true, false);
    }
    #[cfg(test)]
    {
        e.searches += 1;
    }
    if !odds.moved {
        keep_hashes(g);
    }
    let (band, floor) = match shift {
        Some((by, up)) => {
            for r in 0..g.rows {
                g.scratch.stay[r] = if g.is_damaged(r) {
                    g.matches(r, r)
                } else {
                    g.cols
                };
            }
            (find(g, by, up), 0)
        }
        None => (find_one(g), UNHASHED_GAIN),
    };
    let price = if is_edge_scroll(g, e, band) {
        EDGE_SCROLL_COST
    } else {
        SCROLL_COST
    };
    if band.gain <= floor || !pays(g, band, e.rep, price) {
        return (true, false);
    }
    write_scroll(g, e, band, out);
    shift_front(g, band);
    (true, true)
}
