//! `pkg/terminal/scroll.blood`.
use crate::*;

/// A scroll: the rows `top..=bot` move `n` lines, up or down (the `n` lines at the far end are
/// scrolled in), and the cells that gains.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Band {
pub(crate) top: u64,
pub(crate) bot: u64,
pub(crate) n: u64,
pub(crate) up: bool,
pub(crate) gain: i64,
}

/// How far the screen moved and which way, as the row hashes have it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shift {
pub(crate) n: u64,
pub(crate) up: bool,
}

/// About what a scroll between margins costs beyond the rows it brings in: the margins, SU or SD
/// and the margin reset (11 to 15 bytes), and the CUP after them, since setting margins homes
/// the cursor.
pub(crate) const TS_SCROLL_COST: i64 = 20;

/// The cells a band no row hash vouches for must gain before it is priced: chance matches
/// between neighbouring rows (a brace under a brace) come to less on a frame that did not
/// scroll, and pricing a band reads its rows twice.
pub(crate) const TS_UNHASHED_GAIN: i64 = 16;

/// About what a whole-screen scroll by LF or RI costs: the move to the edge row and a byte or
/// two a line.
pub(crate) const TS_EDGE_SCROLL_COST: i64 = 8;

/// About what one SGR change costs: 5 bytes for an ANSI color, 19 for truecolor.
pub(crate) const TS_SGR_COST: i64 = 10;

/// Cell-word `a` bitmask matching `plain_blank` (glyph, width, visible blank attributes, and OSC 8 link slot).
pub(crate) const TS_PLAIN_BLANK_MASK: u64 = GLYPH_MASK | (WIDTH_MASK << WIDTH_SHIFT) | (BLANK_ATTR_MASK << ATTR_SHIFT) | (LINK_MASK << FLAGS_SHIFT);

/// About how many bytes a repaint writes to turn `front` row `fr` into `next` row `r` (every cell
/// of it when `fresh`, as after it is scrolled in): one for each cell that differs before the
/// row's blank tail and `TS_SGR_COST` each time such a cell's style differs from the one written
/// before it, 3 for the EL when the tail changes (and an SGR when its background is not the
/// pen's), and nothing past the fourth cell of a run that is erased or repeated (blanks, or any
/// glyph when `rep`).
/// Inline raw-color counterpart to `tenc_blank_tail_mono(false, ...)` (same bit semantics as `plain_blank` and
/// `tenc_blank_tail_mono(false, ...)`), kept in `scroll.blood` so `ts_pays` prices rows without
/// per-cell cross-file calls or recomputing the tail twice for the same `next` row.
pub(crate) fn ts_blank_tail(na: &[u64], nb: &[u64], cols: u64) -> u64 {
if cols == 0 || cols > na.len() as u64 || cols > nb.len() as u64 {
return 0;
}
let bg: u64 = nb[cols.wrapping_sub(1) as usize] >> 32;
let mut i: u64 = cols;
while i > 0 {
let prev: u64 = i.wrapping_sub(1);
if (na[prev as usize] & TS_PLAIN_BLANK_MASK) == BLANK_A && (nb[prev as usize] >> 32) == bg {
i = prev;
} else {
break;
}
}
i
}

pub(crate) fn ts_cost_slices(na: &[u64], nb: &[u64], fa: &[u64], fb: &[u64], cols: u64, tail: u64, fresh: bool, rep: bool) -> i64 {
if cols > na.len() as u64 || cols > nb.len() as u64 || (!fresh && (cols > fa.len() as u64 || cols > fb.len() as u64)) {
return 0;
}
let limit: u64 = if tail < cols {
tail
} else {
cols
};
let mut n: i64 = 0;
let mut run: u64 = 0;
let mut pen: bool = false;
let mut pen_attr: u64 = 0;
let mut pen_fg: u64 = 0;
let mut pen_bg: u64 = 0;
let mut prev_a: u64 = 0;
let mut prev_b: u64 = 0;
for i in 0..limit {
let a: u64 = na[i as usize];
let b: u64 = nb[i as usize];
if !fresh && ((a ^ fa[i as usize]) | (b ^ fb[i as usize])) == 0 {
run = 0;
prev_a = a;
prev_b = b;
continue;
}
let bg: u64 = b >> 32;
let fg: u64 = b & 0xffff_ffff;
let blank: bool = (a & TS_PLAIN_BLANK_MASK) == BLANK_A;
let attr: u64 = a.wrapping_shr(ATTR_SHIFT as u32) & ATTR_SGR;
let styled: bool = !pen || bg != pen_bg || (!blank && (attr != pen_attr || fg != pen_fg));
if styled {
n = n.wrapping_add(TS_SGR_COST);
}
let joins: bool = if i > 0 && (rep || blank) {
if blank {
(prev_a & TS_PLAIN_BLANK_MASK) == BLANK_A && (prev_b >> 32) == bg
} else {
a == prev_a && b == prev_b
}
} else {
false
};
run = if joins {
run.wrapping_add(1)
} else {
1
};
if run <= 4 {
n = n.wrapping_add(1);
}
pen = true;
pen_bg = bg;
if !blank {
pen_attr = attr;
pen_fg = fg;
}
prev_a = a;
prev_b = b;
}
if limit < cols {
let tail_bg: u64 = nb[limit as usize] >> 32;
let sgr: i64 = if !pen || tail_bg != pen_bg {
TS_SGR_COST
} else {
0
};
if fresh {
n = n.wrapping_add(3).wrapping_add(sgr);
} else {
for i in limit..cols {
if ((na[i as usize] ^ fa[i as usize]) | (nb[i as usize] ^ fb[i as usize])) != 0 {
n = n.wrapping_add(3).wrapping_add(sgr);
break;
}
}
}
}
n
}

pub(crate) fn ts_cost(g: &Grid, r: u64, fr: u64, fresh: bool, rep: bool) -> i64 {
let cols = g.cols;
{
let na = slice_u64(&g.next_a, r * cols, r * cols + cols);
let nb = slice_u64(&g.next_b, r * cols, r * cols + cols);
let tail: u64 = ts_blank_tail(na, nb, cols);
if fresh {
ts_cost_slices(na, nb, na, nb, cols, tail, true, rep)
} else {
let fa = slice_u64(&g.front_a, fr * cols, fr * cols + cols);
let fb = slice_u64(&g.front_b, fr * cols, fr * cols + cols);
ts_cost_slices(na, nb, fa, fb, cols, tail, false, rep)
}
}
}

/// Net bytes saved on row `r` by shifting `front` row `src` into `r` instead of repainting `r`
/// in place, computing `next` row `r`'s blank tail once.
pub(crate) fn ts_pair_delta(g: &Grid, r: u64, src: u64, damaged: bool, rep: bool) -> i64 {
let cols = g.cols;
{
let na = slice_u64(&g.next_a, r * cols, r * cols + cols);
let nb = slice_u64(&g.next_b, r * cols, r * cols + cols);
let tail: u64 = ts_blank_tail(na, nb, cols);
let fs_a = slice_u64(&g.front_a, src * cols, src * cols + cols);
let fs_b = slice_u64(&g.front_b, src * cols, src * cols + cols);
let after: i64 = ts_cost_slices(na, nb, fs_a, fs_b, cols, tail, false, rep);
if damaged {
let fr_a = slice_u64(&g.front_a, r * cols, r * cols + cols);
let fr_b = slice_u64(&g.front_b, r * cols, r * cols + cols);
ts_cost_slices(na, nb, fr_a, fr_b, cols, tail, false, rep) - after
} else {
0 - after
}
}
}

/// What scrolling row `v` in costs over repainting it where it is: it is painted from nothing.
pub(crate) fn ts_fresh_cost(g: &Grid, v: u64, rep: bool) -> i64 {
let cols: u64 = g.cols;
let damaged = is_row_damaged(g, v);
{
let na = slice_u64(&g.next_a, v * cols, v * cols + cols);
let nb = slice_u64(&g.next_b, v * cols, v * cols + cols);
let tail: u64 = ts_blank_tail(na, nb, cols);
let fresh_n: i64 = ts_cost_slices(na, nb, na, nb, cols, tail, true, rep);
if damaged {
let fa = slice_u64(&g.front_a, v * cols, v * cols + cols);
let fb = slice_u64(&g.front_b, v * cols, v * cols + cols);
fresh_n - ts_cost_slices(na, nb, fa, fb, cols, tail, false, rep)
} else {
fresh_n
}
}
}

/// Cells where `next` row `r` equals `front` row `fr` and is not a plain blank: a blank costs
/// next to nothing to repaint (it is erased with its run), so a match there saves nothing.
pub(crate) fn ts_matches(g: &Grid, r: u64, fr: u64) -> u64 {
let cols: u64 = g.cols;
let mask: u64 = TS_PLAIN_BLANK_MASK;
let blank = BLANK_A;
{
let na = slice_u64(&g.next_a, r.wrapping_mul(cols), r.wrapping_mul(cols).wrapping_add(cols));
let nb = slice_u64(&g.next_b, r.wrapping_mul(cols), r.wrapping_mul(cols).wrapping_add(cols));
let fa = slice_u64(&g.front_a, fr.wrapping_mul(cols), fr.wrapping_mul(cols).wrapping_add(cols));
let fb = slice_u64(&g.front_b, fr.wrapping_mul(cols), fr.wrapping_mul(cols).wrapping_add(cols));
if cols <= na.len() as u64 && cols <= nb.len() as u64 && cols <= fa.len() as u64 && cols <= fb.len() as u64 {
let mut n: u64 = 0;
for i in 0..cols {
n = n.wrapping_add((if ((na[i as usize] ^ fa[i as usize]) | (nb[i as usize] ^ fb[i as usize])) == 0 && (na[i as usize] & mask) != blank {
1
} else {
0
}));
}
n
} else {
0
}
}
}

/// One cell in this many is read by `ts_rough_pays`.
pub(crate) const TS_SAMPLE: u64 = 8;

/// Row `r` of `next` against `front` rows `r - 1`, `r` and `r + 1` at every `TS_SAMPLE`th cell,
/// as `ts_matches` counts (equal and not a plain blank), scaled back up to cells: the estimated
/// gains of moving the row down a line (`down`) and up a line (`up`) over leaving it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TsRough {
pub(crate) down: i64,
pub(crate) up: i64,
}

pub(crate) fn ts_rough_row(g: &Grid, r: u64) -> TsRough {
let cols: u64 = g.cols;
let mask: u64 = TS_PLAIN_BLANK_MASK;
let blank: u64 = BLANK_A;
let above: u64 = if r > 0 {
r - 1
} else {
r
};
let below = if r + 1 < g.rows {
r + 1
} else {
r
};
{
let na = slice_u64(&g.next_a, r * cols, r * cols + cols);
let nb = slice_u64(&g.next_b, r * cols, r * cols + cols);
let fa = slice_u64(&g.front_a, above * cols, below * cols + cols);
let fb = slice_u64(&g.front_b, above * cols, below * cols + cols);
let at: u64 = (r - above) * cols;
let dn: u64 = (below - above) * cols;
if cols <= na.len() as u64 && cols <= nb.len() as u64 && dn + cols <= fa.len() as u64 && dn + cols <= fb.len() as u64 {
let mut stay: i64 = 0;
let mut from_above: i64 = 0;
let mut from_below: i64 = 0;
for k in 0..cols / TS_SAMPLE {
let i: u64 = k * TS_SAMPLE;
let x: u64 = na[i as usize];
let y: u64 = nb[i as usize];
if (x & mask) != blank {
stay = stay + (if (x ^ fa[(at + i) as usize]) == 0 && (y ^ fb[(at + i) as usize]) == 0 {
1
} else {
0
});
from_above = from_above + (if (x ^ fa[i as usize]) == 0 && (y ^ fb[i as usize]) == 0 {
1
} else {
0
});
from_below = from_below + (if (x ^ fa[(dn + i) as usize]) == 0 && (y ^ fb[(dn + i) as usize]) == 0 {
1
} else {
0
});
}
}
let k: i64 = TS_SAMPLE as i64;
TsRough { down: if r > 0 {
(from_above - stay) * k
} else {
0
}, up: if r + 1 < g.rows {
(from_below - stay) * k
} else {
0
} }
} else {
TsRough { down: 0, up: 0 }
}
}
}

/// Whether `ts_find`'s band for a one-line shift, either way, could clear `floor`, estimated from
/// every `TS_SAMPLE`th cell of the changed rows (Kadane over each direction at once). A frame
/// where no row hash names a shift is searched by cells only when it could: a dot picture changes
/// every row in place, and the full search reads the screen three times to find nothing.
pub(crate) fn ts_rough_pays(g: &Grid, floor: i64) -> bool {
{
let (mut r, mut run_up, mut run_down): (u64, i64, i64) = (0, 0, 0);
loop {
if r >= g.rows {
break false;
} else if !is_row_damaged(g, r) {
{
r = r + 1;
continue;
};
} else {
let e: TsRough = ts_rough_row(g, r);
let up: i64 = if run_up > 0 {
run_up + e.up
} else {
e.up
};
let down: i64 = if run_down > 0 {
run_down + e.down
} else {
e.down
};
if up > floor || down > floor {
break true;
}
{
(r, run_up, run_down) = (r + 1, up, down);
continue;
};
}
}
}
}

/// `next` row `r` is `front` row `fr`, as far as their hashes say. Hash `0` marks an unknown
/// row (after `invalidate`, `resize` or `commit_unhashed`) and never matches.
pub(crate) fn ts_moved(g: &Grid, r: u64, fr: u64) -> bool {
let fh: u64 = g.front_hashes[fr as usize];
fh != 0 && g.anchors.hashes[r as usize] == fh
}

/// The band a shift of `n` lines (`n < g.rows`) gains the most cells by: the run of rows that
/// match the row they would move from in more cells than they match where they are (Kadane),
/// widened by the `n` lines the scroll brings in. `gain` is in cells that are not blank.
/// `g.anchors.hashes` holds every `next` row's hash and `g.anchors.stay` the cells each row
/// matches where it is; a row whose hash equals the row it would move from matches it in every
/// cell.
pub(crate) fn ts_find(g: &Grid, n: u64, up: bool) -> Band {
// A shift of at least the screen is no band; without this, `g.rows - n` below would wrap.
if n >= g.rows || g.rows == 0 {
return Band { top: 0, bot: 0, n, up, gain: 0 };
}
let cols: u64 = g.cols;
let first: u64 = if up {
0
} else {
n
};
let last: u64 = if up {
g.rows - n
} else {
g.rows
};
let best: Band = {
let (mut r, mut start, mut run, mut b): (u64, u64, i64, Band) = (first, first, 0, Band { top: 0, bot: 0, n, up, gain: 0 });
loop {
if r >= last {
break b;
} else {
let src: u64 = if up {
r + n
} else {
r - n
};
let moved: u64 = if ts_moved(g, r, src) {
cols
} else if is_row_damaged(g, r) {
ts_matches(g, r, src)
} else {
0
};
let gain: i64 = moved as i64 - g.anchors.stay[r as usize] as i64;
let s: u64 = if run > 0 {
start
} else {
r
};
let total: i64 = if run > 0 {
run + gain
} else {
gain
};
{
(r, start, run, b) = (r + 1, s, total, if total > b.gain {
Band { top: s, bot: r, n, up, gain: total }
} else {
b
});
continue;
};
}
}
};
if best.gain <= 0 {
best
} else if up {
Band { top: best.top, bot: best.bot + n, n, up, gain: best.gain }
} else {
Band { top: best.top - n, bot: best.bot, n, up, gain: best.gain }
}
}

/// Non-blank matches of `next` row `r` against `front` rows `r`, `r - 1` (`want_above`), and
/// `r + 1` (`want_below`) in one pass, returning `(stay, above, below)`.
pub(crate) fn ts_matches_3(g: &Grid, r: u64, want_above: bool, want_below: bool) -> (u64, u64, u64) {
let cols: u64 = g.cols;
let mask: u64 = TS_PLAIN_BLANK_MASK;
let above: u64 = if want_above {
r.wrapping_sub(1)
} else {
r
};
let below: u64 = if want_below {
r.wrapping_add(1)
} else {
r
};
let na = slice_u64(&g.next_a, r.wrapping_mul(cols), r.wrapping_mul(cols).wrapping_add(cols));
let nb = slice_u64(&g.next_b, r.wrapping_mul(cols), r.wrapping_mul(cols).wrapping_add(cols));
let fa = slice_u64(&g.front_a, above.wrapping_mul(cols), below.wrapping_mul(cols).wrapping_add(cols));
let fb = slice_u64(&g.front_b, above.wrapping_mul(cols), below.wrapping_mul(cols).wrapping_add(cols));
let at: u64 = r.wrapping_sub(above).wrapping_mul(cols);
let dn: u64 = below.wrapping_sub(above).wrapping_mul(cols);
let mut stay: u64 = 0;
let mut from_above: u64 = 0;
let mut from_below: u64 = 0;
if cols <= na.len() as u64 && cols <= nb.len() as u64 && dn.wrapping_add(cols) <= fa.len() as u64 && dn.wrapping_add(cols) <= fb.len() as u64 {
for i in 0..cols {
let x: u64 = na[i as usize];
if (x & mask) != BLANK_A {
let y: u64 = nb[i as usize];
if ((x ^ fa[at.wrapping_add(i) as usize]) | (y ^ fb[at.wrapping_add(i) as usize])) == 0 {
stay = stay.wrapping_add(1);
}
if want_above && ((x ^ fa[i as usize]) | (y ^ fb[i as usize])) == 0 {
from_above = from_above.wrapping_add(1);
}
if want_below && ((x ^ fa[dn.wrapping_add(i) as usize]) | (y ^ fb[dn.wrapping_add(i) as usize])) == 0 {
from_below = from_below.wrapping_add(1);
}
}
}
}
(stay, from_above, from_below)
}

#[inline]
pub(crate) fn ts_kadane(r: u64, up: bool, gain: i64, start: &mut u64, run: &mut i64, best: &mut Band) {
if *run > 0 {
*run += gain;
} else {
*start = r;
*run = gain;
}
if *run > best.gain {
*best = Band { top: *start, bot: r, n: 1, up, gain: *run };
}
}

/// Fused equivalent of `ts_find(g, 1, true)` vs `ts_find(g, 1, false)` (ties go to `up`), scanning
/// each damaged row at most once for `stay`, `r - 1` and `r + 1`.
pub(crate) fn ts_find_one(g: &Grid) -> Band {
let rows: u64 = g.rows;
let cols: u64 = g.cols;
let mut s_up: u64 = 0;
let mut r_up: i64 = 0;
let mut b_up: Band = Band { top: 0, bot: 0, n: 1, up: true, gain: 0 };
let mut s_dn: u64 = 1;
let mut r_dn: i64 = 0;
let mut b_dn: Band = Band { top: 0, bot: 0, n: 1, up: false, gain: 0 };
for r in 0..rows {
let has_dn: bool = r > 0;
let has_up: bool = r + 1 < rows;
let hit_dn: bool = has_dn && ts_moved(g, r, r - 1);
let hit_up: bool = has_up && ts_moved(g, r, r + 1);
let (stay, from_above, from_below): (u64, u64, u64) = if !is_row_damaged(g, r) {
(cols, 0, 0)
} else if (has_dn && !hit_dn) || (has_up && !hit_up) {
ts_matches_3(g, r, has_dn && !hit_dn, has_up && !hit_up)
} else {
(ts_matches(g, r, r), 0, 0)
};
let stay_i: i64 = stay as i64;
if has_up {
ts_kadane(r, true, (if hit_up {
cols
} else {
from_below
}) as i64 - stay_i, &mut s_up, &mut r_up, &mut b_up);
}
if has_dn {
ts_kadane(r, false, (if hit_dn {
cols
} else {
from_above
}) as i64 - stay_i, &mut s_dn, &mut r_dn, &mut b_dn);
}
}
if b_up.gain > 0 {
b_up.bot += 1;
}
if b_dn.gain > 0 {
b_dn.top -= 1;
}
if b_up.gain >= b_dn.gain {
b_up
} else {
b_dn
}
}

/// Scrolling band `b` saves more than `cost` bytes: what repainting its moving rows where they
/// are would write, less what is left to repaint once they have moved, less painting afresh the
/// lines scrolled in. A row that moved whole (by its hash) has nothing left to repaint and an
/// undamaged row costs nothing where it is. The rows that did not move whole are priced first;
/// the others can only add, so pricing stops at the first one that carries the total past
/// `cost` (a list that scrolls prices a row or two, not the screen).
pub(crate) fn ts_pays(g: &Grid, b: Band, rep: bool, cost: i64) -> bool {
let n: u64 = b.n;
let first: u64 = if b.up {
b.top
} else {
b.top + n
};
let last: u64 = if b.up {
b.bot + 1 - n
} else {
b.bot + 1
};
let mut saved: i64 = 0 - cost;
for k in 0..n {
saved = saved - ts_fresh_cost(g, if b.up {
last + k
} else {
b.top + k
}, rep);
}
for r in first..last {
let src: u64 = if b.up {
r + n
} else {
r - n
};
if !ts_moved(g, r, src) {
saved = saved + ts_pair_delta(g, r, src, is_row_damaged(g, r), rep);
}
}
{
let (mut r, mut total): (u64, i64) = (first, saved);
loop {
if total > 0 || r >= last {
break total > 0;
}
let whole: bool = ts_moved(g, r, if b.up {
r + n
} else {
r - n
});
{
(r, total) = (r + 1, if whole && is_row_damaged(g, r) {
total + ts_cost(g, r, r, false, rep)
} else {
total
});
continue;
};
}
}
}

/// Scrolls `front` rows `top..=bot` by `n` lines as the terminal just did, marks them damaged,
/// and leaves the lines scrolled in unknown, so the diff rewrites them.
pub(crate) fn ts_shift_front(g: &mut Grid, top: u64, bot: u64, up: bool, n: u64) {
let cols: u64 = g.cols;
let move_count: u64 = (bot + 1 - top - n) * cols;
if move_count > 0 {
let dst: u64 = (if up {
top
} else {
top + n
}) * cols;
let src: u64 = (if up {
top + n
} else {
top
}) * cols;
rt::bytes::buf_copy_within(&mut g.front_a, dst, src, move_count);
rt::bytes::buf_copy_within(&mut g.front_b, dst, src, move_count);
}
let fresh: u64 = if up {
bot + 1 - n
} else {
top
};
let count: u64 = cols * n;
if count > 0 {
let base = fresh * cols;
{
let fa = &mut g.front_a[base as usize..(base + count) as usize];
if count <= fa.len() as u64 {
for i in 0..count {
fa[i as usize] = INVALID_CELL_A;
}
}
}
}
for r in top..(bot + 1) {
mark_row_damaged(g, r);
}
}

/// The band is the whole screen and LF is a plain line feed, so LF on the last row or RI on the
/// first scrolls it.
pub(crate) fn ts_edge_scroll(g: &Grid, e: &Encoder, b: Band) -> bool {
e.lf && !e.rows_clamped && (g.rows as u32) < MAX_TERM_ROWS && b.top == 0 && b.bot + 1 == g.rows
}

/// Scrolls the terminal as `b` says. A whole-screen band where LF is a plain line feed: the
/// cursor goes to the last row and LF scrolls up, or to the first and RI (`ESC M`) scrolls down,
/// and stays where it is. Any other band: DECSTBM `CSI top;bot r`, SU `CSI n S` or SD `CSI n T`,
/// and `CSI r` to reset the margins; both margin changes home the cursor, so its position is
/// unknown after.
pub(crate) fn ts_write_scroll(g: &Grid, e: &mut Encoder, b: Band, out: &mut Bytes) {
if ts_edge_scroll(g, e, b) {
td_move(g, e, 0, if b.up {
g.rows - 1
} else {
0
}, out);
if b.up {
if b.n > 0 {
out.resize((out.len() as u64 + b.n) as usize, 10);
}
} else if b.n > 0 {
let esc_m: [u8; 32] = [27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77, 27, 77];
let mut rem: u64 = b.n * 2;
bytes_reserve(out, rem);
while rem > 0 {
let chunk: u64 = if rem > 32 {
32
} else {
rem
};
rt::push_bytes(out, &esc_m[..chunk as usize]);
rem -= chunk;
}
}
e.stats.scroll_bytes = e.stats.scroll_bytes + (if b.up {
b.n
} else {
2 * b.n
});
} else {
let from: u64 = out.len() as u64;
td_csi(out);
td_decimal(out, b.top + 1);
rt::push_byte(out, 59);
td_decimal(out, b.bot + 1);
rt::push_byte(out, 114);
td_csi(out);
if b.n > 1 {
td_decimal(out, b.n);
}
rt::push_byte(out, if b.up {
83
} else {
84
});
td_csi(out);
rt::push_byte(out, 114);
e.pos_known = false;
e.stats.scroll_bytes = e.stats.scroll_bytes + (out.len() as u64 - from);
}
e.stats.scrolls = e.stats.scrolls + 1;
e.stats.scroll_lines = e.stats.scroll_lines + b.n;
}

/// Scratch for the searches, sized once for the grid: a table of `front` row hashes (`source`,
/// `count`), every `next` row's hash and table slot, and the cells each row matches where it is.
#[derive(Clone, Debug)]
pub(crate) struct ScrollScratch {
pub(crate) source: Vec<u64>,
pub(crate) count: Vec<u64>,
pub(crate) hashes: Vec<u64>,
pub(crate) slots: Vec<u64>,
pub(crate) stay: Vec<u64>,
}

pub(crate) fn ts_scratch(rows: u64) -> ScrollScratch {
let mut cap: u64 = 4;
let want: u64 = if rows > 0x7fff_ffff_ffff_ffff {
0xffff_ffff_ffff_ffff
} else {
2 * rows
};
while cap < want && cap < 0x4000_0000_0000_0000 {
cap *= 2;
}
ScrollScratch { source: tg_make_u64_buf(cap, rows), count: tg_make_u64_buf(cap, 0), hashes: tg_make_u64_buf(rows, 0), slots: tg_make_u64_buf(rows, 0), stay: tg_make_u64_buf(rows, 0) }
}

/// What a frame's changed rows say before anything is searched: `moved`, one of them is a row
/// `front` held exactly once, so a hash may name a shift; `run`, three or more of them are
/// consecutive, so they may have moved together and changed on the way; `indexed`, `ts_odds`
/// filled `g.anchors.source` and `g.anchors.count` from `front` so `ts_shift` need not.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Odds {
pub(crate) moved: bool,
pub(crate) run: bool,
pub(crate) indexed: bool,
}

/// Linear-probe slot for non-zero `front` hash `h` in `g.anchors.source` (power-of-two `cap`,
/// at least `2 * rows`, with `rows` marking empty slots).
pub(crate) fn ts_probe(g: &Grid, h: u64, rows: u64, cap: u64) -> u64 {
let mut i: u64 = h & (cap - 1);
while g.anchors.source[i as usize] != rows && g.front_hashes[g.anchors.source[i as usize] as usize] != h {
i = (i + 1) & (cap - 1);
}
i
}

/// Indexes `front`'s non-zero row hashes into `g.anchors.source` (first row) and
/// `g.anchors.count` (0 until a duplicate hash sets it to 2), with `rows` marking empty slots.
pub(crate) fn ts_index_front(g: &mut Grid) {
let rows = g.rows;
let cap = g.anchors.source.len() as u64;
for i in 0..cap {
g.anchors.source[i as usize] = rows;
g.anchors.count[i as usize] = 0;
}
for r in 0..rows {
let h = g.front_hashes[r as usize];
if h == 0 {
continue;
}
let i = ts_probe(g, h, rows, cap);
if g.anchors.source[i as usize] == rows {
g.anchors.source[i as usize] = r;
} else {
g.anchors.count[i as usize] = 2;
}
}
}

/// Hashes the rows this frame changes into `g.anchors.hashes`, where the commit reads them, and
/// reads the odds of a scroll off them: on a tall grid (`rows >= 32`), `front`'s row hashes are
/// indexed lazily on the first non-zero changed-row lookup and then checked via linear probing;
/// on a short grid each changed row scans `front`'s hashes until one names a move.
pub(crate) fn ts_odds(g: &mut Grid) -> Odds {
let rows: u64 = g.rows;
let cap: u64 = g.anchors.source.len() as u64;
let has_fh: bool = {
let fh = slice_u64(&g.front_hashes, 0, rows);
let mut any: u64 = 0;
for &v in fh.iter() {
any |= v;
}
any != 0
};
let mut indexed: bool = false;
let mut moved: bool = false;
let mut run: u64 = 0;
let mut longest: u64 = 0;
for w_idx in 0..g.row_damage.len() as u64 {
let mut w: u64 = g.row_damage[w_idx as usize];
if w == 0 {
run = 0;
continue;
}
let mut prev_bit: u64 = 0;
while w != 0 {
let bit: u64 = w.trailing_zeros() as u64;
w = w & (w - 1);
let r: u64 = w_idx * 64 + bit;
if r >= rows {
prev_bit = 64;
break;
}
if bit != prev_bit {
run = 0;
}
prev_bit = bit + 1;
let h: u64 = row_hash(g, r);
g.anchors.hashes[r as usize] = h;
run += 1;
if run > longest {
longest = run;
}
if has_fh && !moved && h != 0 {
if rows >= 32 {
if !indexed {
ts_index_front(g);
indexed = true;
}
let slot = ts_probe(g, h, rows, cap);
moved = g.anchors.source[slot as usize] != rows && g.anchors.count[slot as usize] == 0;
} else {
let fh = slice_u64(&g.front_hashes, 0, rows);
let mut n: u64 = 0;
for &v in fh.iter() {
if v == h {
n += 1;
}
}
moved = n == 1;
}
}
}
if prev_bit < 64 {
run = 0;
}
}
Odds { moved, run: longest >= 3, indexed }
}

/// Completes `g.anchors.hashes` (`ts_odds` hashed the changed rows; the others keep their
/// `front` hash) and names the shift of the longest run of rows that moved together.
/// `front` hashes are indexed by linear probing, already done when `indexed`. A hash unique on
/// both sides anchors a run; its equal neighbours extend it, so it can take in duplicate rows.
/// Hashes only nominate a move: the band is found by cells and the cell diff repairs even a
/// hash collision.
pub(crate) fn ts_shift(g: &mut Grid, indexed: bool) -> Option<Shift> {
let rows = g.rows;
let cap = g.anchors.source.len() as u64;
if !indexed {
ts_index_front(g);
}
for r in 0..rows {
let h = if is_row_damaged(g, r) {
g.anchors.hashes[r as usize]
} else {
g.front_hashes[r as usize]
};
g.anchors.hashes[r as usize] = h;
if h == 0 {
g.anchors.slots[r as usize] = 0;
continue;
}
let mut i = h & (cap - 1);
while g.anchors.source[i as usize] != rows && g.front_hashes[g.anchors.source[i as usize] as usize] != h {
i = (i + 1) & (cap - 1);
}
g.anchors.slots[r as usize] = i;
g.anchors.count[i as usize] = g.anchors.count[i as usize] + 1;
}
let mut found: Option<Shift> = None;
let mut longest: u64 = 0;
let mut r: u64 = 0;
while r < rows {
let i = g.anchors.slots[r as usize];
let src = g.anchors.source[i as usize];
if g.anchors.hashes[r as usize] != 0 && g.anchors.count[i as usize] == 1 && src < rows && src != r {
let mut first = r;
let mut from = src;
let mut last = r;
let mut to = src;
while first > 0 && from > 0 && ts_moved(g, first - 1, from - 1) {
first -= 1;
from -= 1;
}
while last + 1 < rows && to + 1 < rows && ts_moved(g, last + 1, to + 1) {
last += 1;
to += 1;
}
if last + 1 - first > longest {
longest = last + 1 - first;
found = Some(Shift { n: if src > r {
src - r
} else {
r - src
}, up: src > r });
}
r = last + 1;
} else {
r += 1;
}
}
found
}

/// The unchanged rows' hashes, which `ts_shift` fills when it runs and the cell search reads.
pub(crate) fn ts_keep_hashes(g: &mut Grid) {
for r in 0..g.rows {
if !is_row_damaged(g, r) {
g.anchors.hashes[r as usize] = g.front_hashes[r as usize];
}
}
}

/// Scrolls the band that saves the most when it saves more than the scroll costs. `changed` is
/// how many rows this frame changes (`settle_damage`): under 3, nothing is hashed or searched
/// and the result is false; else every changed row's hash is left in `g.anchors.hashes` for
/// `commit_hashed` and the result is true, and the rows are searched only when `ts_odds` says a
/// scroll could pay.
pub(crate) fn scroll_if_cheaper(g: &mut Grid, e: &mut Encoder, out: &mut Bytes, changed: u64) -> bool {
if !e.hard_scroll || g.rows < 3 || changed < 3 {
false
} else {
let odds: Odds = ts_odds(g);
let shift: Option<Shift> = if odds.moved {
ts_shift(g, odds.indexed)
} else {
None
};
let named: bool = matches!(shift, Some(_));
if named || (odds.run && ts_rough_pays(g, TS_UNHASHED_GAIN)) {
e.stats.scroll_searches = e.stats.scroll_searches + 1;
if !odds.moved {
ts_keep_hashes(g);
}
let floor: i64 = if named {
0
} else {
TS_UNHASHED_GAIN
};
let b: Band = match shift {
Some(value) => {
for r in 0..g.rows {
let stay: u64 = if is_row_damaged(g, r) {
ts_matches(g, r, r)
} else {
g.cols
};
g.anchors.stay[r as usize] = stay;
}
ts_find(g, value.n, value.up)
},
None => ts_find_one(g),
};
if b.gain > floor && { let cost = if ts_edge_scroll(g, e, b) {
TS_EDGE_SCROLL_COST
} else {
TS_SCROLL_COST
}; ts_pays(g, b, e.rep, cost) } {
ts_write_scroll(g, e, b, out);
ts_shift_front(g, b.top, b.bot, b.up, b.n);
}
}
true
}
}
