//! `pkg/terminal/bulk_tests.blood`.
use crate::*;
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
use crate::tests_scroll::*;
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

/// A row of octants in two colours a cell, as a dot canvas makes it, shifted by `f`.
pub(crate) fn tbt_row(cols: u64, f: u64) -> Vec<Cell> {
let mut out: Vec<Cell> = Vec::new();
for x in 0..cols {
let k: u64 = (x * 7 + f * 3) % 256;
out.push(Cell { a: pack_cell_a(octant_char(k as u8), ATTR_NONE, 1), b: pack_cell_b(rgb((k * 5 % 256) as u8, 40, (255 - k) as u8), rgb(10, (k % 64) as u8, 30)) });
}
out
}

pub(crate) fn tbt_lanes(cells: &Vec<Cell>) -> Vec<u64> {
let mut a: Vec<u64> = vec![0; (cells.len() as u64 * 2) as usize];
for i in 0..cells.len() as u64 {
a[i as usize] = cells[i as usize].a;
a[(cells.len() as u64 + i) as usize] = cells[i as usize].b;
}
a
}

/// Writes `cells` at `(x0, row)` through `put_lanes`, from one buffer holding the `a` words then
/// the `b` words.
pub(crate) fn tbt_put(g: &mut Grid, row: u64, x0: u64, cells: &Vec<Cell>) -> u64 {
let n: u64 = cells.len() as u64;
let w: Vec<u64> = tbt_lanes(cells);
put_lanes(g, row, x0, &w[..n as usize], &w[n as usize..(2 * n) as usize])
}

pub(crate) fn tbt_frame(g: &mut Grid, e: &mut Encoder) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(frame_capacity(g.cols, g.rows) as usize);
diff(g, e, &mut out);
out
}

/// The same cells through `put_char` and through `put_lanes` make the same grid and the same
/// bytes, frame after frame; writing a row again unchanged marks nothing and writes nothing.
#[test]
fn put_lanes_stores_what_put_char_does_and_marks_a_row_only_when_it_changed() {
rt::testing::check(|| {
let mut by_char: Grid = new_grid(48, 4);
let mut by_lanes: Grid = new_grid(48, 4);
let mut e1: Encoder = new_encoder(true);
let mut e2: Encoder = new_encoder(true);
for f in 0..3u64 {
for row in 0..4u64 {
let cells: Vec<Cell> = tbt_row(48, f + row);
for x in 0..48u64 {
put_char(&mut by_char, x, row, rt::text::Char(unpack_glyph(cells[x as usize].a)), unpack_style(cells[x as usize].a, cells[x as usize].b));
}
assert_eq!(tbt_put(&mut by_lanes, row, 0, &cells), 48);
}
for i in 0..48u64 * 4 {
assert!(by_char.next_a[i as usize] == by_lanes.next_a[i as usize] && by_char.next_b[i as usize] == by_lanes.next_b[i as usize]);
}
let x: Bytes = tbt_frame(&mut by_char, &mut e1);
let y: Bytes = tbt_frame(&mut by_lanes, &mut e2);
assert!(x.len() as u64 > 48 * 4 && x.len() == y.len());
for i in 0..x.len() as u64 {
assert_eq!(x[i as usize], y[i as usize]);
}
}
assert_eq!(tbt_put(&mut by_lanes, 2, 0, &tbt_row(48, 4)), 48);
assert!(!has_damage(&by_lanes));
assert_eq!(tbt_frame(&mut by_lanes, &mut e2).len() as u64, 0);
Ok(())
});
}

/// The clip and the row bound what is written; cells left of the clip come off the front of the
/// slices; a row outside the grid or the clip takes nothing.
#[test]
fn put_lanes_keeps_to_the_row_and_the_clip() {
rt::testing::check(|| {
let mut g: Grid = new_grid(20, 3);
let cells: Vec<Cell> = tbt_row(30, 1);
assert_eq!(tbt_put(&mut g, 0, 5, &cells), 15);
assert!(g.next_a[5] == cells[0].a && g.next_a[19] == cells[14].a && g.next_a[20] == BLANK_A);
push_clip(&mut g, rect(4, 1, 6, 1));
assert_eq!(tbt_put(&mut g, 1, 2, &cells), 6);
assert!(g.next_a[20 + 3] == BLANK_A && g.next_a[20 + 4] == cells[2].a && g.next_a[20 + 9] == cells[7].a && g.next_a[20 + 10] == BLANK_A);
assert!(tbt_put(&mut g, 2, 0, &cells) == 0 && tbt_put(&mut g, 1, 12, &cells) == 0);
pop_clip(&mut g);
assert!(tbt_put(&mut g, 3, 0, &cells) == 0 && tbt_put(&mut g, 0, 20, &cells) == 0);
assert!(verify_invariants(&g));
Ok(())
});
}

/// A wide glyph in the row loses its other half when a span starts on its continuation or ends on
/// its head, and the row stays a valid row.
#[test]
fn put_lanes_blanks_a_wide_glyph_it_cuts_at_either_edge() {
rt::testing::check(|| {
let mut g: Grid = new_grid(12, 2);
let st: Style = style_fg(rgb(200, 80, 40));
put_char(&mut g, 4, 0, rt::text::Char(0x6771), st);
put_char(&mut g, 8, 0, rt::text::Char(0x4eac), st);
assert_eq!(tbt_put(&mut g, 0, 5, &tbt_row(2, 0)), 2);
assert_eq!(g.next_a[4], BLANK_A);
assert_eq!(tbt_put(&mut g, 0, 7, &tbt_row(2, 1)), 2);
assert_eq!(g.next_a[9], BLANK_A);
assert!(verify_invariants(&g));
Ok(())
});
}

/// Writing a row of a 240-column grid by hand, as blood-sim's canvas did (slices of the grid's own
/// lanes, a change test, the damage bit): native `@budget` gate + baseline for the VM ratio test.
pub(crate) fn tbt_by_hand(g: &mut Grid, row: u64, a: &[u64], b: &[u64]) {
let _steps = rt::steps::StepBudget::new(10440);
let cols: u64 = g.cols;
let changed: bool = {
let na = &mut g.next_a[(row * cols) as usize..(row * cols + cols) as usize];
let nb = &mut g.next_b[(row * cols) as usize..(row * cols + cols) as usize];
let mut diff: u64 = 0;
if cols <= na.len() as u64 && cols <= nb.len() as u64 && cols <= a.len() as u64 && cols <= b.len() as u64 {
for x in 0..cols {
diff = diff | (na[x as usize] ^ a[x as usize]) | (nb[x as usize] ^ b[x as usize]);
na[x as usize] = a[x as usize];
nb[x as usize] = b[x as usize];
}
}
diff != 0
};
if changed {
mark_row_damaged(g, row);
}
}

/// Public write measured against `tbt_by_hand`: native `@budget(max_steps)` keeps the ceiling
/// within 5% of `tbt_by_hand`'s budget, and VM runs check the exact `std.perf.steps()` ratio.
pub(crate) fn tbt_by_put_lanes(g: &mut Grid, row: u64, a: &[u64], b: &[u64]) -> u64 {
let _steps = rt::steps::StepBudget::new(10870);
put_lanes(g, row, 0, a, b)
}

/// The public write matches writing the lanes by hand on grid output, row damage, allocation/copy
/// counts, native `@budget(max_steps)`, and (under `blood sim --engine vm`, where
/// `std.perf.steps()` is live) within 1.05x of `tbt_by_hand`'s VM steps.
#[test]
fn put_lanes_costs_what_writing_the_lanes_by_hand_does() {
fn run(seed: u64) -> TestResult {
let mut g: Grid = new_grid(240, 2);
let w: Vec<u64> = tbt_lanes(&tbt_row(240, 3 + (seed % 256)));
let mut s0: u64 = 0;
let mut hand: u64 = 0;
let mut bulk: u64 = 0;
let mut written: u64 = 0;
let mut hand_allocs: u64 = 0;
let mut bulk_allocs: u64 = 0;
let mut hand_copies: u64 = 0;
let mut bulk_copies: u64 = 0;
{
let sa = &w[..240];
let sb = &w[240..480];
let a0: u64 = heap_allocs();
let c0: u64 = rt::perf::buffer_copies();
s0 = rt::perf::steps();
tbt_by_hand(&mut g, 0, sa, sb);
let s1: u64 = rt::perf::steps();
let a1: u64 = heap_allocs();
let c1: u64 = rt::perf::buffer_copies();
written = tbt_by_put_lanes(&mut g, 1, sa, sb);
let s2: u64 = rt::perf::steps();
let a2: u64 = heap_allocs();
let c2: u64 = rt::perf::buffer_copies();
hand = s1 - s0;
bulk = s2 - s1;
hand_allocs = a1 - a0;
bulk_allocs = a2 - a1;
hand_copies = c1 - c0;
bulk_copies = c2 - c1;
}
assert_eq!(written, 240);
assert!(bulk_allocs <= hand_allocs && bulk_copies <= hand_copies);
if s0 > 0 {
assert!(hand > 0 && bulk * 100 <= hand * 105);
} else {
// Native `steps()` is always 0; the `@budget(max_steps)` attributes on `tbt_by_hand`
// and `tbt_by_put_lanes` enforce the native step gate above.
assert!(hand == 0 && bulk == 0);
}
assert!(is_row_damaged(&g, 0) && is_row_damaged(&g, 1));
for i in 0..240u64 {
assert!(g.next_a[i as usize] == g.next_a[(240 + i) as usize] && g.next_b[i as usize] == g.next_b[(240 + i) as usize]);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn p0_term_4_put_lanes_preserves_wide_invariants_and_bg_on_clipped_spans_and_neighbor_splits() {
rt::testing::check(|| {
let mut g: Grid = new_grid(12, 2);
let bg_old: Color = rgb(10, 20, 30);
let bg_new: Color = rgb(40, 50, 60);
let st_old: Style = style_fg_bg(rgb(200, 80, 40), bg_old);
let st_new: Style = style_fg_bg(rgb(180, 220, 240), bg_new);
let wide_head: Cell = Cell { a: pack_cell_a(0x4eac, ATTR_NONE, 2), b: pack_cell_b(st_new.fg, bg_new) };
let wide_cont: Cell = Cell { a: pack_cell_a(0, ATTR_NONE, 0), b: pack_cell_b(st_new.fg, bg_new) };
let plain_x: Cell = Cell { a: pack_cell_a(b'x' as u32, ATTR_NONE, 1), b: pack_cell_b(st_new.fg, bg_new) };
// Clipped wide continuation on the left and clipped wide head on the right.
put_char(&mut g, 3, 0, rt::text::Char(0x6771), st_old); // cols 3,4
put_char(&mut g, 7, 0, rt::text::Char(0x6771), st_old); // cols 7,8
push_clip(&mut g, rect(4, 0, 4, 1)); // active cols 4..8
let span: Vec<Cell> = vec![wide_head, wide_cont, plain_x, plain_x, wide_head, wide_cont]; // placed at x0=3 -> cols 4..8 get [cont, x, x, head]
assert_eq!(tbt_put(&mut g, 0, 3, &span), 4);
pop_clip(&mut g);
// Both old partner cells (3, 8) and newly clipped halves (4, 7) must be blanked keeping bg.
assert!(g.next_a[3] == BLANK_A && unpack_bg(g.next_b[3]) == bg_old);
assert!(g.next_a[4] == BLANK_A && unpack_bg(g.next_b[4]) == bg_new);
assert!(g.next_a[7] == BLANK_A && unpack_bg(g.next_b[7]) == bg_new);
assert!(g.next_a[8] == BLANK_A && unpack_bg(g.next_b[8]) == bg_old);
assert!(verify_invariants(&g));
// Wide glyph clipped directly at right grid edge (col 11).
assert_eq!(tbt_put(&mut g, 1, 11, &vec![wide_head, wide_cont]), 1);
assert!(g.next_a[12 + 11] == BLANK_A && unpack_bg(g.next_b[12 + 11]) == bg_new);
assert!(verify_invariants(&g));
Ok(())
});
}
