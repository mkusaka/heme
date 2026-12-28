//! `pkg/terminal/resize_reuse_tests.blood`.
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

/// True when every `front` cell is `(INVALID_CELL_A, BLANK_B)`, every `front_hashes` entry is `0`,
/// and every row is marked damaged with valid grid invariants.
pub(crate) fn resize_front_invalidated(g: &Grid) -> bool {
let total: u64 = g.cols * g.rows;
let lanes_ok: bool = g.front_a.len() as u64 == total && g.front_b.len() as u64 == total && g.next_a.len() as u64 == total && g.next_b.len() as u64 == total && {
let mut i: u64 = 0;
loop {
if i >= total {
break true;
} else if g.front_a[i as usize] != INVALID_CELL_A || g.front_b[i as usize] != BLANK_B {
break false;
} else {
{
i = i + 1;
continue;
};
}
}
};
let hashes_ok: bool = g.front_hashes.len() as u64 == g.rows && {
let mut r: u64 = 0;
loop {
if r >= g.rows {
break true;
} else if g.front_hashes[r as usize] != 0 || !is_row_damaged(g, r) {
break false;
} else {
{
r = r + 1;
continue;
};
}
}
};
lanes_ok && hashes_ok && damaged_row_count(g) == g.rows && verify_invariants(g)
}

/// True when every `front` cell equals its corresponding `next` cell.
pub(crate) fn resize_front_matches_next(g: &Grid) -> bool {
let total: u64 = g.cols * g.rows;
{
let mut i: u64 = 0;
loop {
if i >= total {
break true;
} else if g.front_a[i as usize] != g.next_a[i as usize] || g.front_b[i as usize] != g.next_b[i as usize] {
break false;
} else {
{
i = i + 1;
continue;
};
}
}
}
}

/// Distinct ASCII glyph + style for coordinate `(col, row)` with `seed`, catching stride/offset
/// bugs and any stale-cell bleed from recycled `front` buffers.
pub(crate) fn resize_pattern_style(col: u64, row: u64, seed: u64) -> Style {
let fg: Color = rgb(((col * 17 + seed * 31) % 251) as u8, ((row * 29 + 13) % 251) as u8, ((col + row * 7 + seed) % 251) as u8);
let bg: Color = rgb(((row * 19 + seed * 11) % 241) as u8, ((col * 23 + 5) % 241) as u8, ((row + seed * 3) % 241) as u8);
let attr: Attr = if ((col + row + seed) & 1) == 0 {
ATTR_BOLD
} else {
ATTR_UNDERLINE
};
style_full(fg, bg, attr)
}

pub(crate) fn resize_pattern_char(col: u64, row: u64, seed: u64) -> u32 {
(33 + ((col * 13 + row * 41 + seed * 7) % 90)) as u32
}

/// Fills `g` with `seed`'s pattern in `front` (via `commit`) and `seed + 1` in `next` so both
/// double-buffer lanes carry distinct non-blank data before a resize.
pub(crate) fn resize_paint_pair(g: &mut Grid, seed: u64) {
for r in 0..g.rows {
for c in 0..g.cols {
put_char(g, c, r, rt::text::Char(resize_pattern_char(c, r, seed)), resize_pattern_style(c, r, seed));
}
}
commit(g);
for r in 0..g.rows {
for c in 0..g.cols {
put_char(g, c, r, rt::text::Char(resize_pattern_char(c, r, seed + 1)), resize_pattern_style(c, r, seed + 1));
}
}
}

/// True when `g` equals the exact `seed` pattern inside `0..old_cols x 0..old_rows` and plain
/// blanks `(BLANK_A, BLANK_B)` everywhere outside it, plus fully invalidated `front`.
pub(crate) fn resize_matches_crop(g: &Grid, old_cols: u64, old_rows: u64, seed: u64) -> bool {
let keep_c: u64 = old_cols.min(g.cols);
let keep_r: u64 = old_rows.min(g.rows);
let cells_ok: bool = {
let mut r: u64 = 0;
loop {
if r >= g.rows {
break true;
} else {
let row_ok: bool = {
let mut c: u64 = 0;
loop {
if c >= g.cols {
break true;
} else {
let got: Cell = cell(g, c, r);
let ok: bool = if r < keep_r && c < keep_c {
let st: Style = resize_pattern_style(c, r, seed);
got.a == pack_cell_a(resize_pattern_char(c, r, seed), st.attr, 1) && got.b == pack_cell_b(st.fg, st.bg)
} else {
got.a == BLANK_A && got.b == BLANK_B
};
if ok {
{
c = c + 1;
continue;
};
} else {
break false;
}
}
}
};
if row_ok {
{
r = r + 1;
continue;
};
} else {
break false;
}
}
}
};
cells_ok && resize_front_invalidated(g)
}

/// True when every element of `b[0..want_len]` equals `want_val`.
pub(crate) fn resize_buf_all_eq(b: &Vec<u64>, want_len: u64, want_val: u64) -> bool {
b.len() as u64 == want_len && {
let mut i: u64 = 0;
loop {
if i >= want_len {
break true;
} else if b[i as usize] != want_val {
break false;
} else {
{
i = i + 1;
continue;
};
}
}
}
}

/// Exercises shrink, regrow (including `1`, `2`, `3`, and odd sizes), same-size, and full-capacity
/// reuse of `tg_reuse_u64_buf` with strictly zero heap allocations.
pub(crate) fn reuse_u64_zero_alloc_cycle(b: &mut Vec<u64>, cap: u64) -> bool {
let _budget = AllocBudget::new(0);
let c1: u64 = tg_reuse_u64_buf(b, cap, 400, 0x11);
let ok1: bool = c1 == cap && b.len() == 400 && b[0] == 0x11 && b[399] == 0x11;
let c2: u64 = tg_reuse_u64_buf(b, c1, 999, 0x22);
let ok2: bool = c2 == cap && b.len() == 999 && b[0] == 0x22 && b[511] == 0x22 && b[998] == 0x22;
let c3: u64 = tg_reuse_u64_buf(b, c2, 999, 0x33);
let ok3: bool = c3 == cap && b.len() == 999 && b[0] == 0x33 && b[998] == 0x33;
let c4: u64 = tg_reuse_u64_buf(b, c3, 1, 0x44);
let ok4: bool = c4 == cap && b.len() == 1 && b[0] == 0x44;
let c5: u64 = tg_reuse_u64_buf(b, c4, 2, 0x55);
let ok5: bool = c5 == cap && b.len() == 2 && b[0] == 0x55 && b[1] == 0x55;
let c6: u64 = tg_reuse_u64_buf(b, c5, 3, 0x66);
let ok6: bool = c6 == cap && b.len() == 3 && b[0] == 0x66 && b[1] == 0x66 && b[2] == 0x66;
let c7: u64 = tg_reuse_u64_buf(b, c6, cap, 0x77);
let ok7: bool = c7 == cap && b.len() as u64 == cap && b[0] == 0x77 && b[(cap - 1) as usize] == 0x77;
ok1 && ok2 && ok3 && ok4 && ok5 && ok6 && ok7
}

/// Checks `tg_reuse_u64_buf` at the exact `TG_CELL_SHRINK_MIN` (8192) boundary stays zero-alloc.
pub(crate) fn reuse_u64_at_threshold(b: &mut Vec<u64>) -> bool {
let _budget = AllocBudget::new(0);
let c1: u64 = tg_reuse_u64_buf(b, TG_CELL_SHRINK_MIN, 1, 0xaa);
let c2: u64 = tg_reuse_u64_buf(b, c1, TG_CELL_SHRINK_MIN, 0xbb);
c1 == TG_CELL_SHRINK_MIN && c2 == TG_CELL_SHRINK_MIN && b.len() as u64 == TG_CELL_SHRINK_MIN && b[0] == 0xbb && b[(TG_CELL_SHRINK_MIN - 1) as usize] == 0xbb
}

#[test]
fn reuses_and_releases_cell_buffers_across_0x0_and_degenerate_dimensions() {
rt::testing::check(|| {
let mut g: Grid = new_grid(0, 0);
assert!(g.cell_cap == 0 && resize_front_invalidated(&g));
// Repeated 0x0 stays empty with zero cell capacity.
resize(&mut g, 0, 0);
assert!(g.cell_cap == 0 && resize_front_invalidated(&g));
// Grow from 0x0, taint cells, then collapse through 0x5 and 7x0 back to 0x0.
resize(&mut g, 5, 3);
assert!(g.cols == 5 && g.rows == 3 && g.cell_cap == 15 && resize_front_invalidated(&g));
let all_blank: bool = {
let mut i: u64 = 0;
loop {
if i >= 15 {
break true;
} else if g.next_a[i as usize] != BLANK_A || g.next_b[i as usize] != BLANK_B {
break false;
} else {
{
i = i + 1;
continue;
};
}
}
};
assert!(all_blank);
resize_paint_pair(&mut g, 3);
resize(&mut g, 0, 5);
assert!(g.cols == 0 && g.rows == 5 && g.cell_cap == 0 && resize_front_invalidated(&g));
resize(&mut g, 7, 2);
assert!(g.cols == 7 && g.rows == 2 && g.cell_cap == 14 && resize_matches_crop(&g, 0, 5, 0));
resize_paint_pair(&mut g, 5);
resize(&mut g, 7, 0);
assert!(g.cols == 7 && g.rows == 0 && g.cell_cap == 0 && resize_front_invalidated(&g));
resize(&mut g, 0, 0);
assert!(g.cols == 0 && g.rows == 0 && g.cell_cap == 0 && resize_front_invalidated(&g));
resize(&mut g, 4, 2);
assert!(g.cols == 4 && g.rows == 2 && g.cell_cap == 8 && resize_matches_crop(&g, 0, 0, 0));
Ok(())
});
}

#[test]
fn same_size_resize_still_invalidates_front_damages_all_rows_resets_clip_clamps_cursor_and_compacts_pool() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 4);
let st: Style = style_fg_bg(rgb(120, 200, 80), palette(42));
let _p0: u64 = put_str(&mut g, 0, 0, "keep", st);
let _p1: u64 = put_str(&mut g, 0, 1, "e\u{0301}", st);
commit(&mut g);
// Put a dead pooled cluster in front/pool (overwritten by plain text in next) and an extra unreferenced entry.
let _p2: u64 = put_str(&mut g, 0, 2, "a\u{0301}", st);
commit(&mut g);
put_char(&mut g, 0, 2, rt::text::Char(88), st);
let _dead: u32 = pool_intern(&mut g.pool, "o\u{0308}");
assert_eq!(pool_len(&g.pool), 3);
commit(&mut g);
assert!(!has_damage(&g));
push_clip(&mut g, rect(1, 1, 2, 2));
push_clip(&mut g, rect(1, 1, 1, 1));
set_cursor(&mut g, 25, 19, true);
assert_eq!(g.clip_depth, 2);
// Inject a dangling width-2 cell at column `nc - 1` directly to verify same-size repair still runs.
g.next_a[(3 * 8 + 7) as usize] = pack_cell_a(0x6771, ATTR_NONE, 2);
resize(&mut g, 8, 4);
assert!(g.cols == 8 && g.rows == 4 && g.cell_cap == 32);
assert!(resize_front_invalidated(&g));
assert!(g.clip_depth == 0 && clip_rect(&g) == rect(0, 0, 8, 4));
assert!(g.cursor_col == 7 && g.cursor_row == 3 && g.cursor_visible);
assert!(cell_text(&g, 0, 0) == "k" && cell_text(&g, 3, 0) == "p" && cell_style(&g, 0, 0) == st);
assert_eq!(&*cell_text(&g, 0, 1), "e\u{0301}");
assert_eq!(&*cell_text(&g, 0, 2), "X");
assert!(cell_text(&g, 7, 3) == " " && cell_width(&g, 7, 3) == 1);
assert_eq!(pool_len(&g.pool), 1);
Ok(())
});
}

#[test]
fn row_only_width_only_and_simultaneous_grow_or_shrink_preserve_exact_cells_and_blank_exposed_slots() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 4);
// Row-only grow (6x4 -> 6x7) and row-only shrink (6x7 -> 6x2).
resize_paint_pair(&mut g, 1);
resize(&mut g, 6, 7);
assert!(resize_matches_crop(&g, 6, 4, 2));
resize_paint_pair(&mut g, 3);
resize(&mut g, 6, 2);
assert!(resize_matches_crop(&g, 6, 7, 4));
// Width-only grow (6x2 -> 11x2) and width-only shrink (11x2 -> 4x2).
resize_paint_pair(&mut g, 5);
resize(&mut g, 11, 2);
assert!(resize_matches_crop(&g, 6, 2, 6));
resize_paint_pair(&mut g, 7);
resize(&mut g, 4, 2);
assert!(resize_matches_crop(&g, 11, 2, 8));
// Wider + shorter (4x6 -> 9x3).
resize(&mut g, 4, 6);
resize_paint_pair(&mut g, 9);
resize(&mut g, 9, 3);
assert!(resize_matches_crop(&g, 4, 6, 10));
// Narrower + taller (9x3 -> 5x8).
resize_paint_pair(&mut g, 11);
resize(&mut g, 5, 8);
assert!(resize_matches_crop(&g, 9, 3, 12));
// Wider + taller (5x8 -> 12x10).
resize_paint_pair(&mut g, 13);
resize(&mut g, 12, 10);
assert!(resize_matches_crop(&g, 5, 8, 14));
// Narrower + shorter (12x10 -> 7x5).
resize_paint_pair(&mut g, 15);
resize(&mut g, 7, 5);
assert!(resize_matches_crop(&g, 12, 10, 16));
Ok(())
});
}

#[test]
fn narrow_widths_1_2_3_and_grid_max_dim_clamping_resize_cleanly_without_overflow() {
rt::testing::check(|| {
let mut g: Grid = new_grid(5, 3);
let _p0: u64 = put_str(&mut g, 0, 0, "ABCDE", default_style());
let _p1: u64 = put_str(&mut g, 0, 1, "12345", default_style());
let _p2: u64 = put_str(&mut g, 0, 2, "vwxyz", default_style());
commit(&mut g);
resize(&mut g, 3, 2);
assert!(resize_front_invalidated(&g) && cell_text(&g, 2, 0) == "C" && cell_text(&g, 2, 1) == "3");
resize(&mut g, 2, 4);
assert!(resize_front_invalidated(&g) && cell_text(&g, 1, 0) == "B" && cell_text(&g, 1, 1) == "2" && cell(&g, 0, 2).a == BLANK_A && cell(&g, 1, 3).a == BLANK_A);
resize(&mut g, 1, 3);
assert!(resize_front_invalidated(&g) && cell_text(&g, 0, 0) == "A" && cell_text(&g, 0, 1) == "1" && cell(&g, 0, 2).a == BLANK_A);
resize(&mut g, 1, 1);
assert!(resize_front_invalidated(&g) && cell_text(&g, 0, 0) == "A");
resize(&mut g, 2, 1);
assert!(resize_front_invalidated(&g) && cell_text(&g, 0, 0) == "A" && cell(&g, 1, 0).a == BLANK_A);
resize(&mut g, 3, 1);
assert!(resize_front_invalidated(&g) && cell_text(&g, 0, 0) == "A" && cell(&g, 1, 0).a == BLANK_A && cell(&g, 2, 0).a == BLANK_A);
// Clamping at GRID_MAX_DIM (65535) with one-axis zero or 1 to stay tiny in memory.
let mut gc: Grid = new_grid(2, 2);
resize(&mut gc, 0, 70000);
assert!(gc.cols == 0 && gc.rows == GRID_MAX_DIM && gc.cell_cap == 0 && damaged_row_count(&gc) == GRID_MAX_DIM && verify_invariants(&gc));
resize(&mut gc, 70000, 0);
assert!(gc.cols == GRID_MAX_DIM && gc.rows == 0 && gc.cell_cap == 0 && verify_invariants(&gc));
resize(&mut gc, 1, 70000);
assert!(gc.cols == 1 && gc.rows == GRID_MAX_DIM && gc.cell_cap == GRID_MAX_DIM && gc.next_a.len() as u64 == GRID_MAX_DIM && gc.front_a[(GRID_MAX_DIM - 1) as usize] == INVALID_CELL_A && verify_invariants(&gc));
put_char(&mut gc, 0, GRID_MAX_DIM - 1, rt::text::Char(89), default_style());
assert_eq!(&*cell_text(&gc, 0, GRID_MAX_DIM - 1), "Y");
resize(&mut gc, 70000, 1);
assert!(gc.cols == GRID_MAX_DIM && gc.rows == 1 && gc.cell_cap == GRID_MAX_DIM && gc.front_a[(GRID_MAX_DIM - 1) as usize] == INVALID_CELL_A && verify_invariants(&gc));
put_char(&mut gc, GRID_MAX_DIM - 1, 0, rt::text::Char(90), default_style());
assert_eq!(&*cell_text(&gc, GRID_MAX_DIM - 1, 0), "Z");
// Shrinking back releases the 65535-cell backing.
resize(&mut gc, 4, 2);
assert!(gc.cols == 4 && gc.rows == 2 && gc.cell_cap == 8 && resize_front_invalidated(&gc));
Ok(())
});
}

#[test]
fn split_wide_glyphs_width_3_clusters_and_pooled_wide_graphemes_repair_and_compact_cleanly() {
rt::testing::check(|| {
let mut g: Grid = new_grid(6, 4);
let st: Style = style_fg(rgb(250, 180, 40));
// Row 0: "a東bc" -> cols 0='a', 1..2='東', 3='b', 4='c'.
let _r0: u64 = put_str(&mut g, 0, 0, "a東bc", st);
// Row 1: pooled width-2 at cols 0..1 ("👍🏽") and another pooled width-2 at cols 3..4 ("👨‍👩‍👧").
let _r1a: u64 = put_str(&mut g, 0, 1, "👍🏽", st);
put_char(&mut g, 2, 1, rt::text::Char(45), st);
let _r1b: u64 = put_str(&mut g, 3, 1, "👨‍👩‍👧", st);
// Row 2: width-3 Devanagari cluster at cols 0..2, plus 'X' at col 3.
let w3: u64 = put_str(&mut g, 0, 2, "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}X", st);
assert_eq!(w3, 4);
// Row 3: pooled width-2 at cols 2..3 ("👍🏽").
let _r3: u64 = put_str(&mut g, 2, 3, "👍🏽", st);
commit(&mut g);
// Cut to width 4: splits "👨‍👩‍👧" on row 1 (col 3 leader, col 4 continuation), keeps "a東b" and "👍🏽".
resize(&mut g, 4, 4);
assert!(resize_front_invalidated(&g));
assert!(cell_text(&g, 0, 0) == "a" && cell_text(&g, 1, 0) == "東" && cell_width(&g, 2, 0) == 0 && cell_text(&g, 3, 0) == "b");
assert!(cell_text(&g, 0, 1) == "👍🏽" && cell_text(&g, 2, 1) == "-" && cell_text(&g, 3, 1) == " " && cell_width(&g, 3, 1) == 1);
assert!(cell_text(&g, 2, 3) == "👍🏽" && cell_width(&g, 3, 3) == 0);
// Cut to width 2: splits '東' on row 0 (col 1 leader, col 2 continuation), blanks width-3 cluster
// on row 2 (cols 0 and 1), keeps "👍🏽" on row 1 (cols 0..1), drops "👍🏽" on row 3.
resize(&mut g, 2, 4);
assert!(resize_front_invalidated(&g));
assert!(cell_text(&g, 0, 0) == "a" && cell_text(&g, 1, 0) == " " && cell_width(&g, 1, 0) == 1 && cell(&g, 1, 0).a == BLANK_A && cell(&g, 1, 0).b == BLANK_B);
assert!(cell_text(&g, 0, 1) == "👍🏽" && cell_width(&g, 0, 1) == 2 && cell_width(&g, 1, 1) == 0);
assert!(cell_text(&g, 0, 2) == " " && cell_text(&g, 1, 2) == " " && cell_width(&g, 0, 2) == 1 && cell_width(&g, 1, 2) == 1);
// Only "👍🏽" remains live in the pool after compaction.
assert_eq!(pool_len(&g.pool), 1);
// Cut to width 1: splits the surviving "👍🏽" and compacts the pool to empty.
resize(&mut g, 1, 4);
assert!(resize_front_invalidated(&g));
assert_eq!(&*cell_text(&g, 0, 0), "a");
assert!(cell(&g, 0, 1).a == BLANK_A && cell(&g, 0, 1).b == BLANK_B);
assert_eq!(pool_len(&g.pool), 0);
Ok(())
});
}

#[test]
fn next_two_diff_frames_after_grow_shrink_and_reuse_replay_accurately_into_tdtvt() {
rt::testing::check(|| {
let mut g: Grid = new_grid(12, 4);
let st: Style = style_full(rgb(100, 220, 160), palette(236), ATTR_BOLD);
let _p0: u64 = put_str(&mut g, 0, 0, "hello 東京", st);
let _p1: u64 = put_str(&mut g, 1, 2, "👍🏽 ok!", default_style());
set_cursor(&mut g, 10, 3, true);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(16, 6) as usize);
let _init: u64 = diff(&mut g, &mut e, &mut out);
// Grow: 12x4 -> 16x6, then diff frame 1 (full repaint) and frame 2 (incremental edit).
resize(&mut g, 16, 6);
encoder_forget(&mut e);
let mut vt1: TdtVt = tdt_vt(16, 6);
out.clear();
let f1: u64 = diff(&mut g, &mut e, &mut out);
assert!(f1 > 0 && tdt_apply(&mut vt1, &g, &out, 0) && tdt_matches(&vt1, &g) && !has_damage(&g) && resize_front_matches_next(&g));
// Frame 2: edit in newly exposed area + retained area.
let _e1: u64 = put_str(&mut g, 12, 5, "tail", st);
put_char(&mut g, 0, 0, rt::text::Char(72), st);
out.clear();
let f2: u64 = diff(&mut g, &mut e, &mut out);
assert!(f2 > 0 && tdt_apply(&mut vt1, &g, &out, 0) && tdt_matches(&vt1, &g) && !has_damage(&g) && resize_front_matches_next(&g));
// Idle frame emits zero bytes.
out.clear();
assert_eq!(diff(&mut g, &mut e, &mut out), 0);
// Shrink within retained cap (16x6 -> 7x3, splitting '東' at col 6..7), then check next two frames.
resize(&mut g, 7, 3);
assert!(g.cell_cap == 96 && resize_front_invalidated(&g));
encoder_forget(&mut e);
let mut vt2: TdtVt = tdt_vt(7, 3);
out.clear();
let f3: u64 = diff(&mut g, &mut e, &mut out);
assert!(f3 > 0 && tdt_apply(&mut vt2, &g, &out, 0) && tdt_matches(&vt2, &g) && !has_damage(&g) && resize_front_matches_next(&g));
// Second frame with no edits emits 0 bytes.
out.clear();
assert_eq!(diff(&mut g, &mut e, &mut out), 0);
// Third frame updates cursor and a cell.
set_cursor(&mut g, 2, 1, false);
put_char(&mut g, 6, 0, rt::text::Char(33), default_style());
out.clear();
let f4: u64 = diff(&mut g, &mut e, &mut out);
assert!(f4 > 0 && tdt_apply(&mut vt2, &g, &out, 0) && tdt_matches(&vt2, &g) && !has_damage(&g));
// Regrow back within retained cap (7x3 -> 14x5), then verify next two diff frames.
resize(&mut g, 14, 5);
assert!(g.cell_cap == 96 && resize_front_invalidated(&g));
encoder_forget(&mut e);
let mut vt3: TdtVt = tdt_vt(14, 5);
out.clear();
let f5: u64 = diff(&mut g, &mut e, &mut out);
assert!(f5 > 0 && tdt_apply(&mut vt3, &g, &out, 0) && tdt_matches(&vt3, &g) && !has_damage(&g));
let _e2: u64 = put_str(&mut g, 8, 4, "grown", default_style());
out.clear();
let f6: u64 = diff(&mut g, &mut e, &mut out);
assert!(f6 > 0 && tdt_apply(&mut vt3, &g, &out, 0) && tdt_matches(&vt3, &g) && !has_damage(&g));
Ok(())
});
}

#[test]
fn reuses_cell_buffers_with_zero_cell_allocations_within_capacity_and_shrinks_over_retained_buffers() {
rt::testing::check(|| {
// 1. Direct helper budget gate: shrink, regrow, same-size, and 1/2/3 lengths do zero heap allocs.
let mut b: Vec<u64> = vec![0; 1000];
assert!(reuse_u64_zero_alloc_cycle(&mut b, 1000));
assert!(resize_buf_all_eq(&b, 1000, 0x77));
// 2. Threshold boundary: cap == 8192 retains without allocating; cap == 8193 retains at 2049
//    (2049 * 4 = 8196 >= 8193) and shrinks at 2048 (2048 * 4 = 8192 < 8193).
let mut bt: Vec<u64> = vec![1; TG_CELL_SHRINK_MIN as usize];
assert!(reuse_u64_at_threshold(&mut bt));
let over_cap: u64 = TG_CELL_SHRINK_MIN + 1;
let mut bo: Vec<u64> = vec![2; over_cap as usize];
let a_keep0: u64 = heap_allocs();
let kept: u64 = tg_reuse_u64_buf(&mut bo, over_cap, 2049, 0x99);
assert!(kept == over_cap && heap_allocs() == a_keep0 && resize_buf_all_eq(&bo, 2049, 0x99));
let shrunk: u64 = tg_reuse_u64_buf(&mut bo, kept, 2048, 0xcc);
assert!(shrunk == 2048 && resize_buf_all_eq(&bo, 2048, 0xcc));
let zeroed: u64 = tg_reuse_u64_buf(&mut bo, shrunk, 0, 0);
assert!(zeroed == 0 && bo.is_empty());
// 3. Repeated Grid grow/shrink cycles inside retained capacity (5000 cells): 0 cell allocations
//    (only the <= 8 small row-scratch buffers), 0 buffer copies, exact cell parity.
let mut g: Grid = new_grid(100, 50);
assert_eq!(g.cell_cap, 5000);
let mut cycles_ok: bool = true;
let dims: [(u64, u64); 6] = [(80, 40), (60, 30), (90, 45), (100, 50), (50, 100), (100, 50)];
for round in 0..4u64 {
for idx in 0..6u64 {
let oc: u64 = g.cols;
let or: u64 = g.rows;
let seed: u64 = round * 10 + idx + 1;
let (nc, nr): (u64, u64) = dims[idx as usize];
// Spot-paint the retained corner so parity is verified on every iteration without scanning 5000 cells.
put_char(&mut g, 0, 0, rt::text::Char((65 + (seed % 26)) as u32), resize_pattern_style(0, 0, seed));
put_char(&mut g, oc - 1, or - 1, rt::text::Char((97 + (seed % 26)) as u32), default_style());
let a0: u64 = heap_allocs();
let cp0: u64 = rt::perf::buffer_copies();
resize(&mut g, nc, nr);
let da: u64 = heap_allocs() - a0;
let dcp: u64 = rt::perf::buffer_copies() - cp0;
let corner_ok: bool = cell_text(&g, 0, 0) == rt::text::from_scalar((65 + (seed % 26)) as u32) && cell_style(&g, 0, 0) == resize_pattern_style(0, 0, seed);
let exposed_ok: bool = (nc <= oc || (cell(&g, nc - 1, 0).a == BLANK_A && cell(&g, nc - 1, 0).b == BLANK_B)) && (nr <= or || (cell(&g, 0, nr - 1).a == BLANK_A && cell(&g, 0, nr - 1).b == BLANK_B));
if g.cell_cap != 5000 || da > 8 || dcp != 0 || !corner_ok || !exposed_ok || !resize_front_invalidated(&g) {
cycles_ok = false;
}
}
}
assert!(cycles_ok);
// 4. Huge transient Grid (200x100 = 20000) keeps capacity at 100x50 (5000 * 4 == 20000),
//    then shrinks backing cleanly when resized down to 20x10 (200 * 4 < 20000).
let mut big: Grid = new_grid(200, 100);
assert_eq!(big.cell_cap, 20000);
let _pb: u64 = put_str(&mut big, 3, 2, "retained", default_style());
let ab0: u64 = heap_allocs();
resize(&mut big, 100, 50);
assert!(big.cell_cap == 20000 && heap_allocs() - ab0 <= 8 && cell_text(&big, 3, 2) == "r");
resize(&mut big, 20, 10);
assert!(big.cell_cap == 200 && cell_text(&big, 3, 2) == "r" && cell_text(&big, 10, 2) == "d" && resize_front_invalidated(&big));
resize(&mut big, 0, 0);
assert!(big.cell_cap == 0 && resize_front_invalidated(&big));
Ok(())
});
}
