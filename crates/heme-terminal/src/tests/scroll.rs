//! `pkg/terminal/scroll_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_caps_encoder::*;
#[allow(unused_imports)]
use crate::tests_clip::*;
#[allow(unused_imports)]
use crate::tests_color_caps_parity::*;
#[allow(unused_imports)]
use crate::tests_decode::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_encode_parity::*;
#[allow(unused_imports)]
use crate::tests_encode::*;
#[allow(unused_imports)]
use crate::tests_exit_ir_audit::*;
#[allow(unused_imports)]
use crate::tests_exit_signal_r7::*;
#[allow(unused_imports)]
use crate::tests_grid_draw::*;
#[allow(unused_imports)]
use crate::tests_grid::*;
#[allow(unused_imports)]
use crate::tests_ground::*;
#[allow(unused_imports)]
use crate::tests_host_modes::*;
#[allow(unused_imports)]
use crate::tests_host::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_input_options::*;
#[allow(unused_imports)]
use crate::tests_input::*;
#[allow(unused_imports)]
use crate::tests_opentui_conformance::*;
#[allow(unused_imports)]
use crate::tests_palette::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_r12::*;
#[allow(unused_imports)]
use crate::tests_r7::*;
#[allow(unused_imports)]
use crate::tests_resize_reuse::*;
#[allow(unused_imports)]
use crate::tests_sanitize::*;
#[allow(unused_imports)]
use crate::tests_screen_r7::*;
#[allow(unused_imports)]
use crate::tests_screen::*;
#[allow(unused_imports)]
use crate::tests_split_scrollback::*;
#[allow(unused_imports)]
use crate::tests_subcell::*;
#[allow(unused_imports)]
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

/// A counter row over a list of unique rows starting at item `first`, the bar on list row
/// `sel`. With `rel`, each row is numbered by its distance from the bar, as an editor's relative
/// line numbers are, so every row changes a little when the list moves.
pub(crate) fn tst_page(g: &mut Grid, first: u64, sel: u64, tick: u64, rel: bool) {
clear(g);
let x: u64 = put_str(g, 0, 0, "picked ", tet_ink(1));
tet_number(g, x, 0, tick, tet_ink(4));
for r in 1..g.rows {
let k: u64 = r - 1;
let st: Style = if k == sel {
style_fg_bg(rgb(192, 202, 245), tet_tint())
} else {
tet_ink(0)
};
if k == sel {
{ let item_2__ = rect(0, r, g.cols, 1); fill_rect(g, item_2__, rt::text::Char(32), st) };
}
let n: u64 = if !rel {
first + k
} else if k > sel {
k - sel
} else {
sel - k
};
let y: u64 = tet_number(g, 1, r, n, st);
put_str(g, y + 1, r, TET_CODE[((first + k) % 12) as usize], st);

}
}

/// A frame's `diff` inside the steps a frame with no scroll search takes: 122k for the frame of
/// the first test below, where the search made it 273k.
pub(crate) fn tst_cheap_diff(g: &mut Grid, e: &mut Encoder, out: &mut Bytes) -> u64 {
let _steps = rt::steps::StepBudget::new(140000);
diff(g, e, out)
}

/// What the frame from `(first, sel, tick)` to `(first2, sel2, tick2)` wrote at 80x24, replayed
/// through the terminal model; no bytes when the model's screen came out wrong.
pub(crate) fn tst_frame(first: u64, sel: u64, first2: u64, sel2: u64, tick2: u64, rel: bool, hard: bool, cheap: bool) -> EncoderStats {
let mut g: Grid = new_grid(80, 24);
let mut e: Encoder = new_encoder(true);
e.hard_scroll = hard;
let mut m: TdtVt = tdt_vt(80, 24);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(80, 24) as usize);
tst_page(&mut g, first, sel, 0, rel);
let before: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
out.clear();
tst_page(&mut g, first2, sel2, tick2, rel);
let after: bool = if cheap {
tst_cheap_diff(&mut g, &mut e, &mut out);
tdt_apply(&mut m, &g, &out, 0) && tdt_matches(&m, &g) && !has_damage(&g)
} else {
tdt_frame(&mut g, &mut e, &mut m, &mut out)
};
if before && after {
e.stats
} else {
EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 }
}
}

/// The frame an app writes most: the bar moves a row and a figure elsewhere changes with it.
/// Three rows change, none of them is a row the last frame held somewhere else, and they are
/// not three rows in a run, so nothing could have scrolled and nothing is searched: the frame
/// fits a step budget the search alone used to exceed, and writes what it writes with hardware
/// scrolling off.
#[test]
fn a_selection_move_beside_a_changing_figure_is_not_searched_for_a_scroll() {
rt::testing::check(|| {
let moved: EncoderStats = tst_frame(40, 5, 40, 6, 1, false, true, true);
assert!(moved.bytes > 0 && moved.scroll_searches == 0 && moved.scrolls == 0);
let off: EncoderStats = tst_frame(40, 5, 40, 6, 1, false, false, false);
assert_eq!(off.bytes, moved.bytes);
Ok(())
});
}

/// Rows that turn blank equal every blank row the last frame held: that names no move.
#[test]
fn rows_that_turn_blank_are_not_searched_for_a_scroll() {
rt::testing::check(|| {
let mut g: Grid = new_grid(80, 24);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(80, 24) as usize);
clear(&mut g);
for r in 0u64..24 {
if r < 6 || (r & 1) == 1 {
put_str(&mut g, 2, r, TET_CODE[(r % 12) as usize], tet_ink(0));

}
}
diff(&mut g, &mut e, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
out.clear();
clear(&mut g);
for r in 0u64..24 {
if (r & 1) == 1 {
put_str(&mut g, 2, r, TET_CODE[(r % 12) as usize], tet_ink(0));

}
}
assert!(tst_cheap_diff(&mut g, &mut e, &mut out) > 0 && e.stats.scroll_searches == 0 && e.stats.erase_el == 3);
Ok(())
});
}

/// A list that moves under its bar is still found by its row hashes and scrolled, and the
/// figure that changed with it is repainted where it is.
#[test]
fn a_list_that_moves_is_still_searched_and_scrolled() {
rt::testing::check(|| {
let one: EncoderStats = tst_frame(40, 11, 41, 11, 1, false, true, false);
assert!(one.scroll_searches == 1 && one.scrolls == 1 && one.scroll_lines == 1);
let off: EncoderStats = tst_frame(40, 11, 41, 11, 1, false, false, false);
assert!(off.scroll_searches == 0 && one.bytes > 0 && 3 * one.bytes < off.bytes);
Ok(())
});
}

/// With relative line numbers no row moves whole: every row's number changes as it moves, so no
/// hash names a shift. The rows that changed are a run, so one line up and one line down are
/// still tried by cells, and the list scrolls.
#[test]
fn a_list_whose_every_row_changed_a_little_as_it_moved_is_still_scrolled() {
rt::testing::check(|| {
let one: EncoderStats = tst_frame(40, 11, 41, 11, 0, true, true, false);
assert!(one.scroll_searches == 1 && one.scrolls == 1 && one.scroll_lines == 1);
let off: EncoderStats = tst_frame(40, 11, 41, 11, 0, true, false, false);
assert!(one.bytes > 0 && 2 * one.bytes < off.bytes);
Ok(())
});
}

/// `commit_unhashed` leaves `front_hashes[r] == 0` (unknown). When hardware scrolling turns back
/// on, two unrelated unhashed rows must never match as `ts_moved` or pull a scroll anchor across them.
#[test]
fn unhashed_front_rows_hash_0_never_match_each_other_in_scroll_detection() {
rt::testing::check(|| {
let mut g: Grid = new_grid(80, 12);
let mut e: Encoder = new_encoder(false);
e.hard_scroll = false;
let mut m: TdtVt = tdt_vt(80, 12);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(80, 12) as usize);
for r in 0u64..12 {
let _ = put_str(&mut g, 0, r, TET_CODE[r as usize], tet_ink(0));
}
assert!(tdt_frame(&mut g, &mut e, &mut m, &mut out));
assert!(g.front_hashes[5] == 0 && g.front_hashes[6] == 0);
ts_keep_hashes(&mut g);
assert!(!ts_moved(&g, 5, 6) && !ts_moved(&g, 5, 5));
// Give row 0 a known hash while rows 2..12 stay unhashed (0), then move row 0 to row 1 and
// alter two other rows: row 0's anchor must not falsely extend across unhashed rows 2..12.
commit_row(&mut g, 0);
e.hard_scroll = true;
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
out.clear();
let _ = put_str(&mut g, 0, 1, TET_CODE[0], tet_ink(0));
let _ = put_str(&mut g, 0, 0, "fresh header row", tet_ink(1));
let _ = put_str(&mut g, 0, 2, "different row two", tet_ink(2));
let _ = diff(&mut g, &mut e, &mut out);
assert!(tdt_apply(&mut m, &g, &out, 0) && tdt_matches(&m, &g) && !has_damage(&g));
assert_eq!(e.stats.scrolls, 0);
Ok(())
});
}

pub(crate) fn tst_budget_hard_scroll_turns(g: &mut Grid, e: &mut Encoder, out: &mut Bytes) -> u64 {
let _budget = AllocBudget::new(0);
let mut total: u64 = 0;
for step in 1u64..6 {
tst_page(g, 40 + step, 11, step, false);
out.clear();
total = total + diff(g, e, out);
}
total
}

#[test]
fn steady_state_hardware_scroll_and_diff_hot_path_makes_zero_heap_allocations() {
rt::testing::check(|| {
let mut g: Grid = new_grid(80, 24);
let mut e: Encoder = new_encoder(true);
e.hard_scroll = true;
let mut out: Bytes = Bytes::with_capacity(frame_capacity(80, 24) as usize);
tst_page(&mut g, 40, 11, 0, false);
let _ = diff(&mut g, &mut e, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
let bytes: u64 = tst_budget_hard_scroll_turns(&mut g, &mut e, &mut out);
assert!(bytes > 0 && e.stats.scrolls == 5 && stats_accounted(e.stats) == e.stats.bytes);
Ok(())
});
}

pub(crate) fn td_blank_tail(na: &[u64], nb: &[u64], cols: u64) -> u64 {
tenc_blank_tail_mono(false, na, nb, cols)
}

pub(crate) fn td_same(blank: bool, a: u64, b: u64, ia: u64, ib: u64) -> bool {
tenc_same_mono(false, blank, a, b, ia, ib)
}

pub(crate) fn tst_ref_cost(g: &Grid, r: u64, fr: u64, fresh: bool, rep: bool) -> i64 {
let cols = g.cols;
{
let na = slice_u64(&g.next_a, r * cols, r * cols + cols);
let nb = slice_u64(&g.next_b, r * cols, r * cols + cols);
let fa = slice_u64(&g.front_a, fr * cols, fr * cols + cols);
let fb = slice_u64(&g.front_b, fr * cols, fr * cols + cols);
let tail: u64 = td_blank_tail(na, nb, cols);
{
let (mut i, mut n, mut run, mut pen, mut pen_attr, mut pen_b): (u64, i64, u64, bool, u64, u64) = (0, 0, 0, false, 0, 0);
loop {
if i >= cols {
break n;
}
if !fresh && na[i as usize] == fa[i as usize] && nb[i as usize] == fb[i as usize] {
{
(i, run) = (i + 1, 0);
continue;
};
}
let blank: bool = plain_blank(na[i as usize]);
let attr: u64 = (na[i as usize] >> ATTR_SHIFT) & ATTR_SGR;
let styled: bool = !pen || unpack_bg_raw(nb[i as usize]) != unpack_bg_raw(pen_b) || (!blank && (attr != pen_attr || nb[i as usize] != pen_b));
let sgr: i64 = if styled {
TS_SGR_COST
} else {
0
};
if i >= tail {
break n + 3 + sgr;
}
let joins: bool = i > 0 && (rep || blank) && td_same(blank, na[i as usize], nb[i as usize], na[(i - 1) as usize], nb[(i - 1) as usize]);
let len: u64 = if joins {
run + 1
} else {
1
};
let cell: i64 = if len <= 4 {
1
} else {
0
};
let b: u64 = if blank {
(pen_b & 0xffff_ffff) | (nb[i as usize] & 0xffff_ffff_0000_0000)
} else {
nb[i as usize]
};
{
(i, n, run, pen, pen_attr, pen_b) = (i + 1, n + cell + sgr, len, true, if blank {
pen_attr
} else {
attr
}, b);
continue;
};
}
}
}
}

#[test]
fn ts_cost_matches_reference_cost_across_plain_blanks_attrs_links_runs_and_tails() {
rt::testing::check(|| {
let mut g: Grid = new_grid(18, 2);
let link_id: u64 = link_slot(&mut g, "https://example.com/x") << FLAGS_SHIFT;
let mut rng: Rng = rt::rand::seeded(0x9e37_79b9_7f4a_7c15);
for case_i in 0u64..120 {
for r in 0u64..2 {
for c in 0u64..18 {
let word: u64 = rng.next();
let kind: u64 = (word >> 58) & 7;
let a: u64 = if kind < 3 {
// plain blank, sometimes with invisible attr (bold/italic)
let inv: u64 = if (word & 1) != 0 {
0x05u64 << ATTR_SHIFT
} else {
0
};
BLANK_A | inv
} else if kind == 3 {
// underlined blank (NOT plain blank)
BLANK_A | (0x08u64 << ATTR_SHIFT)
} else if kind == 4 {
// hyperlinked blank (NOT plain blank)
BLANK_A | link_id
} else {
pack_cell_a(65 + ((word >> 8) & 3) as u32, Attr { bits: ((word >> 16) & 0x0f) as u16 }, 1)
};
let bg: u32 = if ((word >> 24) & 3) == 0 {
0
} else {
0x0301_0200 | ((word >> 26) & 1) as u32
};
let fg: u32 = if ((word >> 28) & 1) == 0 {
0
} else {
0x03ff_0001
};
let b: u64 = fg as u64 | ((bg as u64) << 32);
let idx: u64 = r * 18 + c;
if (case_i & 1) == 0 && c >= 12 {
g.next_a[idx as usize] = BLANK_A;
g.next_b[idx as usize] = 0;
} else {
g.next_a[idx as usize] = a;
g.next_b[idx as usize] = b;
}
if ((word >> 32) & 3) == 0 {
g.front_a[idx as usize] = g.next_a[idx as usize];
g.front_b[idx as usize] = g.next_b[idx as usize];
} else {
g.front_a[idx as usize] = BLANK_A;
g.front_b[idx as usize] = ((word >> 34) & 3) << 32;
}
}
}
for fresh_i in 0u64..2 {
for rep_i in 0u64..2 {
let fresh: bool = fresh_i == 1;
let rep: bool = rep_i == 1;
assert_eq!(ts_cost(&g, 0, 0, fresh, rep), tst_ref_cost(&g, 0, 0, fresh, rep));
assert_eq!(ts_cost(&g, 0, 1, fresh, rep), tst_ref_cost(&g, 0, 1, fresh, rep));
}
}
assert_eq!(ts_pair_delta(&g, 0, 1, true, false), tst_ref_cost(&g, 0, 0, false, false) - tst_ref_cost(&g, 0, 1, false, false));
assert_eq!(ts_pair_delta(&g, 0, 1, false, true), 0 - tst_ref_cost(&g, 0, 1, false, true));
}
let empty: Grid = new_grid(0, 1);
assert_eq!(ts_cost(&empty, 0, 0, false, false), 0);
assert_eq!(ts_cost(&empty, 0, 0, true, true), 0);
Ok(())
});
}

/// Row `r` of a tall test screen: `"item <item>"` on a blank row, so different items hash
/// differently and identical items share a hash.
pub(crate) fn tst_tall_row(g: &mut Grid, r: u64, item: u64) {
{ let item_13__ = rect(0, r, g.cols, 1); fill_rect(g, item_13__, rt::text::Char(32), default_style()) };
let x: u64 = put_str(g, 0, r, "item ", tet_ink(0));
let end: u64 = tet_number(g, x, r, item, tet_ink(1));
assert!(end <= g.cols);
}

pub(crate) fn tst_tall_page(g: &mut Grid, base: u64) {
for r in 0..g.rows {
tst_tall_row(g, r, base + r);
}
}

pub(crate) fn tst_bytes_same(a: &Bytes, b: &Bytes) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
if a[i as usize] != b[i as usize] {
return false;
}
}
true
}

/// How many rows of `front` hold hash `h`, by linear scan.
pub(crate) fn tst_front_hash_count(g: &Grid, h: u64) -> u64 {
let mut n: u64 = 0;
for r in 0..g.rows {
if g.front_hashes[r as usize] == h {
n += 1;
}
}
n
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TstOdds {
pub(crate) moved: bool,
pub(crate) run: bool,
}

/// Independent linear-scan oracle for `ts_odds`: counts consecutive damaged rows and whether a
/// changed row's hash is held exactly once by `front`, reading the grid directly instead of the
/// linear-probe index.
pub(crate) fn tst_odds_oracle(g: &Grid) -> TstOdds {
let rows: u64 = g.rows;
let mut any: u64 = 0;
for s in 0..rows {
any |= g.front_hashes[s as usize];
}
let has_fh: bool = any != 0;
let mut moved: bool = false;
let mut run: u64 = 0;
let mut longest: u64 = 0;
for r in 0..rows {
if !is_row_damaged(g, r) {
run = 0;
} else {
let h: u64 = row_hash(g, r);
run = run + 1;
if run > longest {
longest = run;
}
if has_fh && !moved && h != 0 && tst_front_hash_count(g, h) == 1 {
moved = true;
}
}
}
TstOdds { moved, run: longest >= 3 }
}

/// Runs `ts_odds` and asserts its `moved` and `run` verdicts equal the linear-scan oracle's.
pub(crate) fn tst_odds_checked(g: &mut Grid) -> Odds {
let want: TstOdds = tst_odds_oracle(g);
let got: Odds = ts_odds(g);
assert!(got.moved == want.moved && got.run == want.run);
got
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TstTall {
pub(crate) ok: bool,
pub(crate) setup: bool,
pub(crate) moved: bool,
pub(crate) run: bool,
pub(crate) indexed: bool,
pub(crate) searches: u64,
pub(crate) scrolls: u64,
pub(crate) scroll_lines: u64,
pub(crate) bytes: u64,
}

/// Runs a two-frame scene on a 48x64 grid: kind 0 shifts every row up one, kind 1 has two
/// identical front rows and changes three rows to that duplicate hash, kind 2 changes three
/// rows to hashes absent from `front`. Frame 0 always indexes hashes so `hard` only gates the
/// measured frame. With `pre_odds`, reads `ts_odds` before `diff` to check its verdicts, and
/// asserts its `moved` and `run` against the linear-scan oracle.
pub(crate) fn tst_tall_run(out: &mut Bytes, kind: u64, pre_odds: bool, hard: bool) -> TstTall {
let cols: u64 = 48;
let rows: u64 = 64;
let mut g: Grid = new_grid(cols, rows);
let mut e: Encoder = new_encoder(true);
e.hard_scroll = true;
let mut m: TdtVt = tdt_vt(cols, rows);
tst_tall_page(&mut g, 0);
if kind == 1 {
tst_tall_row(&mut g, 10, 500);
tst_tall_row(&mut g, 11, 500);
}
let first: bool = tdt_frame(&mut g, &mut e, &mut m, out);
out.clear();
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
e.hard_scroll = hard;
if kind == 0 {
tst_tall_page(&mut g, 1);
} else if kind == 1 {
tst_tall_row(&mut g, 5, 500);
tst_tall_row(&mut g, 30, 500);
tst_tall_row(&mut g, 50, 500);
} else if kind == 2 {
tst_tall_row(&mut g, 2, 900);
tst_tall_row(&mut g, 20, 901);
tst_tall_row(&mut g, 45, 902);
}
let setup: bool = if kind == 0 {
g.front_hashes[1] != 0 && g.front_hashes[1] != g.front_hashes[0] && row_hash(&g, 0) == g.front_hashes[1]
} else if kind == 1 {
g.front_hashes[10] != 0 && g.front_hashes[10] == g.front_hashes[11] && tst_front_hash_count(&g, g.front_hashes[10]) == 2 && row_hash(&g, 5) == g.front_hashes[10] && row_hash(&g, 30) == g.front_hashes[10] && row_hash(&g, 50) == g.front_hashes[10]
} else if kind == 2 {
g.front_hashes[0] != 0 && g.front_hashes[63] != 0 && row_hash(&g, 2) != 0 && tst_front_hash_count(&g, row_hash(&g, 2)) == 0 && row_hash(&g, 20) != 0 && tst_front_hash_count(&g, row_hash(&g, 20)) == 0 && row_hash(&g, 45) != 0 && tst_front_hash_count(&g, row_hash(&g, 45)) == 0
} else {
false
};
let mut moved: bool = false;
let mut run: bool = false;
let mut indexed: bool = false;
if pre_odds && hard {
let odds: Odds = tst_odds_checked(&mut g);
moved = odds.moved;
run = odds.run;
indexed = odds.indexed;
}
let second: bool = tdt_frame(&mut g, &mut e, &mut m, out);
TstTall { ok: first && second, setup, moved, run, indexed, searches: e.stats.scroll_searches, scrolls: e.stats.scrolls, scroll_lines: e.stats.scroll_lines, bytes: out.len() as u64 }
}

/// A tall grid's indexed front hashes agree with the linear scan: a unique shifted row scrolls,
/// two identical front rows do not make their shared hash look unique, and all-new rows match
/// nothing. Output bytes are identical with or without the early `ts_odds` pass and, when no
/// scroll is found, with hardware scrolling off; scroll search counts follow the same rules.
#[test]
fn tall_grid_scroll_odds_index_front_hashes_without_changing_diff() {
rt::testing::check(|| {
let mut out_a: Bytes = Bytes::with_capacity(frame_capacity(48, 64) as usize);
let mut out_b: Bytes = Bytes::with_capacity(frame_capacity(48, 64) as usize);
let mut out_c: Bytes = Bytes::with_capacity(frame_capacity(48, 64) as usize);
let shifted: TstTall = tst_tall_run(&mut out_a, 0, true, true);
assert!(shifted.ok && shifted.setup && shifted.moved && shifted.run && shifted.indexed);
assert!(shifted.searches == 1 && shifted.scrolls == 1 && shifted.scroll_lines == 1);
let shifted_again: TstTall = tst_tall_run(&mut out_b, 0, false, true);
assert!(shifted_again.ok && shifted_again.searches == 1 && shifted_again.scrolls == 1);
assert!(tst_bytes_same(&out_a, &out_b));
let shifted_off: TstTall = tst_tall_run(&mut out_c, 0, false, false);
assert!(shifted_off.ok && shifted_off.searches == 0 && shifted_off.scrolls == 0);
assert!(shifted_off.bytes > shifted.bytes);
let dup: TstTall = tst_tall_run(&mut out_a, 1, true, true);
assert!(dup.ok && dup.setup && dup.indexed && !dup.moved && !dup.run);
assert!(dup.searches == 0 && dup.scrolls == 0);
let dup_again: TstTall = tst_tall_run(&mut out_b, 1, false, true);
assert!(dup_again.ok && dup_again.setup && dup_again.searches == 0 && dup_again.scrolls == 0);
assert!(tst_bytes_same(&out_a, &out_b));
let dup_off: TstTall = tst_tall_run(&mut out_c, 1, false, false);
assert!(dup_off.ok && dup_off.searches == 0 && dup_off.scrolls == 0);
assert!(dup_off.bytes == dup.bytes && tst_bytes_same(&out_a, &out_c));
let fresh: TstTall = tst_tall_run(&mut out_a, 2, true, true);
assert!(fresh.ok && fresh.setup && fresh.indexed && !fresh.moved && !fresh.run);
assert!(fresh.searches == 0 && fresh.scrolls == 0);
let fresh_again: TstTall = tst_tall_run(&mut out_b, 2, false, true);
assert!(fresh_again.ok && fresh_again.searches == 0 && fresh_again.scrolls == 0);
assert!(tst_bytes_same(&out_a, &out_b));
let fresh_off: TstTall = tst_tall_run(&mut out_c, 2, false, false);
assert!(fresh_off.ok && fresh_off.searches == 0 && fresh_off.scrolls == 0);
assert!(fresh_off.bytes == fresh.bytes && tst_bytes_same(&out_a, &out_c));
Ok(())
});
}

/// `ts_odds` against the linear-scan oracle on a 64-row probe collision that wraps from the
/// table's last slot to slot 0, and on an unchanged 64-row frame whose lazy indexing must not
/// run.
#[test]
fn tall_grid_ts_odds_oracle_covers_probe_wraparound_and_skips_indexing_unchanged_frames() {
rt::testing::check(|| {
let cols: u64 = 48;
let rows: u64 = 64;
let cap: u64 = 128;
let mut scratch: Grid = new_grid(cols, 1);
let mut item_a: u64 = 0;
let mut item_b: u64 = 0;
let mut h_a: u64 = 0;
let mut h_b: u64 = 0;
let mut scan: u64 = 1000;
while item_b == 0 && scan < 200000 {
tst_tall_row(&mut scratch, 0, scan);
let h: u64 = row_hash(&scratch, 0);
if h != 0 && (h & (cap - 1)) == cap - 1 {
if item_a == 0 {
item_a = scan;
h_a = h;
} else if h != h_a {
item_b = scan;
h_b = h;
}
}
scan = scan + 1;
}
assert!(item_a != 0 && item_b != 0 && h_a != h_b);
let mut g: Grid = new_grid(cols, rows);
let mut next_item: u64 = 5000;
for r in 0..rows {
if r == 60 {
tst_tall_row(&mut g, r, item_a);
} else if r == 61 {
tst_tall_row(&mut g, r, item_b);
} else {
let mut picked: bool = false;
while !picked && next_item < 205000 {
tst_tall_row(&mut scratch, 0, next_item);
let h: u64 = row_hash(&scratch, 0);
if h != 0 && (h & (cap - 1)) != cap - 1 && next_item != item_a && next_item != item_b {
tst_tall_row(&mut g, r, next_item);
picked = true;
}
next_item = next_item + 1;
}
assert!(picked);
}
}
commit(&mut g);
assert!(!has_damage(&g));
assert!(g.front_hashes[60] == h_a && g.front_hashes[61] == h_b);
assert!((h_a & (cap - 1)) == cap - 1 && (h_b & (cap - 1)) == cap - 1);
assert!(tst_front_hash_count(&g, h_a) == 1 && tst_front_hash_count(&g, h_b) == 1);
let only_tail_slot: bool = {
let mut r: u64 = 0;
loop {
if r >= rows {
break true;
}
if r != 60 && r != 61 && (g.front_hashes[r as usize] & (cap - 1)) == cap - 1 {
break false;
}
{
r = r + 1;
continue;
};
}
};
assert!(only_tail_slot);
let unchanged: Odds = tst_odds_checked(&mut g);
assert!(!unchanged.moved && !unchanged.run && !unchanged.indexed);
tst_tall_row(&mut g, 5, item_b);
tst_tall_row(&mut g, 6, 900000000);
tst_tall_row(&mut g, 7, 900000001);
assert!(row_hash(&g, 5) == h_b && damaged_row_count(&g) == 3);
assert!(is_row_damaged(&g, 5) && is_row_damaged(&g, 6) && is_row_damaged(&g, 7));
let collision: Odds = tst_odds_checked(&mut g);
assert!(collision.moved && collision.run && collision.indexed);
Ok(())
});
}
