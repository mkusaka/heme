//! `pkg/terminal/encode_tests.blood`.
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

/// Twelve lines of code, repeated down a page behind a line-number gutter so every row differs.
pub const TET_CODE: [&str; 12] = ["fn diff(mut g: Grid, mut e: Encoder, mut out: Bytes) -> u64 {", "    let start: u64 = out.len;", "    if e.sync {", "        write_private_mode(mut out, MODE_SYNC, true);", "    }", "    // scroll first, then repaint what is left", "    scroll_if_cheaper(mut g, mut e, mut out);", "    td_encode_rows(g, mut e, mut out);", "    let body: u64 = out.len - start - 8;", "    commit(mut g);", "    body", "}"];

pub(crate) fn tet_word(b: u8) -> bool {
(b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b'_'
}

pub(crate) fn tet_keyword(w: &str) -> bool {
w == "fn" || w == "let" || w == "if" || w == "mut" || w == "u64" || w == "true"
}

/// Inks of a code page: 0 punctuation, 1 keyword, 2 call, 3 name, 4 number, 5 comment, 6 gutter.
pub(crate) fn tet_ink(k: u64) -> Style {
if k == 0 {
style_fg(rgb(169, 177, 214))
} else if k == 1 {
style_fg(rgb(187, 154, 247))
} else if k == 2 {
style_fg(rgb(122, 162, 247))
} else if k == 3 {
style_fg(rgb(192, 202, 245))
} else if k == 4 {
style_fg(rgb(255, 158, 100))
} else if k == 5 {
style_full(rgb(86, 95, 137), Color::Default, ATTR_ITALIC)
} else {
style_fg(rgb(59, 66, 97))
}
}

/// Paints code line `n` on `row`: a right-aligned line number, then the line coloured by token,
/// or all in one ink when `plain`.
pub(crate) fn tet_code_row(g: &mut Grid, row: u64, n: u64, plain: bool) {
let num: u64 = n + 1;
for k in 0u64..4 {
let div: u64 = if k == 0 {
1000
} else if k == 1 {
100
} else if k == 2 {
10
} else {
1
};
if num >= div || k == 3 {
tdt_put(g, k, row, (48 + (num / div) % 10) as u32, tet_ink(6));
}
}
let s: Str = Str::from(TET_CODE[(n % 12) as usize]);
if plain {
put_str(g, 6, row, &s, tet_ink(6));

}
{
let mut i: u64 = 0;
loop {
if i >= s.len() as u64 || plain {
break;
}
let b: u8 = s.as_bytes()[i as usize];
if b == b' ' {
{
i = i + 1;
continue;
};
}
if b == b'/' && i + 1 < s.len() as u64 && s.as_bytes()[(i + 1) as usize] == b'/' {
put_str(g, 6 + i, row, &s[i as usize..s.len()], tet_ink(5));
break;
}
if tet_word(b) {
let j: u64 = {
let mut j: u64 = i;
loop {
if j < s.len() as u64 && tet_word(s.as_bytes()[j as usize]) {
{
j = j + 1;
continue;
};
} else {
break j;
}
}
};
let w = &s[i as usize..j as usize];
let kind: u64 = if b >= b'0' && b <= b'9' {
4
} else if tet_keyword(w) {
1
} else if j < s.len() as u64 && s.as_bytes()[j as usize] == b'(' {
2
} else {
3
};
put_str(g, 6 + i, row, w, tet_ink(kind));
{
i = j;
continue;
};
}
tdt_put(g, 6 + i, row, b as u32, tet_ink(0));
{
i = i + 1;
continue;
};
}
}
}

/// Clears the grid and paints a full screen of code starting at line `first`.
pub(crate) fn tet_page(g: &mut Grid, first: u64, plain: bool) {
clear(g);
for r in 0..g.rows {
tet_code_row(g, r, first + r, plain);
}
}

pub fn tet_tint() -> Color {
rgb(41, 46, 66)
}

/// A 60-column list pane over rows 5..25 of the page, with `sel` tinted across the pane and a
/// second pane to its right, so no list row ends in blanks.
pub(crate) fn tet_list(g: &mut Grid, sel: u64) {
for r in 5u64..25 {
let on: bool = r == sel;
let st: Style = if on {
style_fg_bg(rgb(192, 202, 245), tet_tint())
} else {
style_fg(rgb(169, 177, 214))
};
fill_rect(g, rect(0, r, 60, 1), rt::text::Char(32), st);
put_str(g, 2, r, "b13", st);
tdt_put(g, 5, r, (48 + r / 10) as u32, st);
tdt_put(g, 6, r, (48 + r % 10) as u32, st);
put_str(g, 9, r, TET_CODE[((r * 5) % 12) as usize], st);
fill_rect(g, rect(52, r, 8, 1), rt::text::Char(32), st);
put_str(g, 60, r, "| the detail pane beside the list", tet_ink(6));

}
}

/// A three-row toast over the top right of the page.
pub(crate) fn tet_toast(g: &mut Grid) {
let st: Style = style_fg_bg(rgb(192, 202, 245), tet_tint());
fill_rect(g, rect(84, 2, 32, 3), rt::text::Char(32), st);
put_str(g, 86, 3, "Saved  ~/notes/today.md", st);

}

/// One row of the benchmark screen other libraries were measured on (a title, a rounded box
/// showing 30 of 10,000 rows, the selection advancing one row an update). The row text is ours.
pub(crate) fn tet_bench_frame(g: &mut Grid, frame: u64) {
clear(g);
let sel: u64 = frame % 10000;
let start: u64 = if sel >= 29 {
sel - 29
} else {
0
};
let title: Style = style_full(rgb(187, 154, 247), Color::Default, ATTR_BOLD);
let x: u64 = put_str(g, 0, 0, "Bench frame ", title);
let y: u64 = tet_number(g, x, 0, frame, title);
put_str(g, y, 0, "/300", title);
draw_box(g, rect(0, 1, 60, 32), Border::Rounded, default_style());
for k in 0u64..30 {
let item: u64 = start + k;
let st: Style = if item == sel {
style_full(rgb(0, 0, 0), rgb(122, 162, 247), ATTR_BOLD)
} else {
default_style()
};
let a: u64 = put_str(g, 2, 2 + k, "Item ", st);
let b: u64 = tet_number(g, a, 2 + k, item, st);
put_str(g, b, 2 + k, ": the quick brown fox jumps", st);

}
}

/// Writes `n` in decimal at `(col, row)` and returns the column after it.
pub(crate) fn tet_number(g: &mut Grid, col: u64, row: u64, n: u64, st: Style) -> u64 {
let len: u64 = rt::text::decimal_len(n);
{
let (mut k, mut rest): (u64, u64) = (0, n);
loop {
if k >= len {
break;
}
tdt_put(g, col + len - 1 - k, row, (48 + rest % 10) as u32, st);
{
(k, rest) = (k + 1, rest / 10);
continue;
};
}
}
col + len
}

/// Paints scene `k` as it stands before the measured frame.
pub(crate) fn tet_before(g: &mut Grid, k: u64) {
tet_page(g, if k == 2 || k == 9 {
8
} else {
0
}, k == 9);
if k == 7 {
tet_list(g, 10);
}
if k == 8 {
set_cursor(g, 11, 20, true);
}
}

/// Paints the frame scene `k` measures: 0 nothing, 1 one cell, 2 a one-line scroll that brings
/// in the page's longest line, 3 a full redraw, 4 a 60-cell rule, 5 a 60-cell tint, 6 a toast,
/// 7 the selection moving a row, 8 the cursor alone, 9 the scroll of 2 in one ink.
pub(crate) fn tet_after(g: &mut Grid, e: &mut Encoder, k: u64) {
if k == 1 {
tdt_put(g, 57, 19, 88, tet_ink(3));
}
if k == 2 || k == 9 {
tet_page(g, 9, k == 9);
}
if k == 3 {
redraw(g, e);
}
if k == 4 {
fill_rect(g, rect(30, 12, 60, 1), rt::text::Char(45), tet_ink(6));
}
if k == 5 {
fill_rect(g, rect(30, 12, 60, 1), rt::text::Char(32), style_fg_bg(Color::Default, tet_tint()));
}
if k == 6 {
tet_toast(g);
}
if k == 7 {
tet_list(g, 11);
}
if k == 8 {
set_cursor(g, 12, 21, true);
}
}

/// What scene `k`'s measured frame wrote at 120x40 with synchronized output on, by mechanism.
pub(crate) fn tet_frame(k: u64, rep: bool) -> EncoderStats {
let mut g: Grid = new_grid(120, 40);
let mut e: Encoder = new_encoder(true);
e.rep = rep;
let mut out: Bytes = Bytes::with_capacity(frame_capacity(120, 40) as usize);
tet_before(&mut g, k);
diff(&mut g, &mut e, &mut out);
out.clear();
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
tet_after(&mut g, &mut e, k);
tdt_budget_diff(&mut g, &mut e, &mut out);
e.stats
}

/// What benchmark updates `first..first + n` wrote, after painting update `first - 1`.
pub(crate) fn tet_bench(first: u64, n: u64) -> EncoderStats {
let mut g: Grid = new_grid(120, 40);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(120, 40) as usize);
tet_bench_frame(&mut g, first - 1);
diff(&mut g, &mut e, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
for f in first..(first + n) {
out.clear();
tet_bench_frame(&mut g, f);
tdt_budget_diff(&mut g, &mut e, &mut out);

}
e.stats
}

#[test]
fn a_frame_that_changes_nothing_writes_nothing_and_is_counted_as_skipped() {
rt::testing::check(|| {
let s: EncoderStats = tet_frame(0, false);
assert_eq!(s.bytes, 0);
assert!(s.frames == 1 && s.frames_skipped == 1);
Ok(())
});
}

/// At `let cursor: EncoderStats = tet_frame(8, false);`: The cursor moving is not a cell update,
/// so the frame carries no mode 2026 bracket: LF and CUF 1, 4 bytes where it was 24.
#[test]
fn a_frame_with_no_cell_updates_has_no_sync_bracket() {
rt::testing::check(|| {
let cursor: EncoderStats = tet_frame(8, false);
assert!(cursor.bytes == 4 && cursor.sync_bytes == 0 && cursor.cells == 0);
assert!(cursor.move_lf == 1 && cursor.move_cuf == 1);
let cell: EncoderStats = tet_frame(1, false);
assert!(cell.sync_bytes == 16 && cell.cells == 1);
Ok(())
});
}

/// The byte budgets of the frames a TUI writes most. Each is what the encoder writes today, so a
/// change that adds a byte fails here and the counters beside it say which mechanism grew.
///
/// At `let cell: EncoderStats = tet_frame(1, false);`: One cell in the middle of a full screen: a
/// cursor move the search prices (7 B), a truecolor SGR (19 B), the glyph and the bracket (16 B).
///
/// At `let moved: EncoderStats = tet_frame(7, false);`: A selection moving one row rewrites two
/// 60-cell rows: one CUP, then CR and LF between them; the blank ends of both are ECH.
///
/// At `let toast: EncoderStats = tet_frame(6, false);`: Three tinted rows of 32 over text: the
/// blanks are ECH, and LF and CUB walk from row to row (was 166 B).
#[test]
fn common_frames_stay_inside_their_byte_budgets() {
rt::testing::check(|| {
let cell: EncoderStats = tet_frame(1, false);
assert!(cell.bytes <= 44);
assert_eq!(cell.move_bytes, 7);
assert_eq!(cell.sgr, 1);
let moved: EncoderStats = tet_frame(7, false);
assert!(moved.bytes <= 160);
assert!(moved.bytes <= 140);
assert_eq!(moved.move_cup, 1);
assert_eq!(moved.move_cr, 1);
assert_eq!(moved.move_lf, 1);
assert_eq!(moved.erase_ech, 2);
let toast: EncoderStats = tet_frame(6, false);
assert!(toast.bytes <= 102);
assert_eq!(toast.erase_ech, 3);
assert_eq!(toast.move_cup, 1);
Ok(())
});
}

/// At `let page: EncoderStats = tet_frame(3, false);`: A full redraw of 40 styled rows: one CUP,
/// then CR and LF; the SGR bytes (6,369) are the colors themselves (was 8,244 B).
#[test]
fn a_full_redraw_walks_the_rows_with_cr_and_lf() {
rt::testing::check(|| {
let page: EncoderStats = tet_frame(3, false);
assert!(page.bytes <= 8131);
assert_eq!(page.move_cup, 1);
assert_eq!(page.move_cr, 39);
assert_eq!(page.move_lf, 39);
assert_eq!(page.erase_el + page.erase_ech, 44);
assert_eq!(page.erase_cells, 3361);
Ok(())
});
}

/// At `let ink: EncoderStats = tet_frame(9, false);`: A full screen of one-ink text scrolling a
/// line: the whole screen moves, so CR and one LF on the last row scroll it (2 B where the
/// margins, SU and a CUP were 18), then the 67 cells of the new line and an EL.
///
/// At `let styled: EncoderStats = tet_frame(2, false);`: The same scroll bringing in the page's
/// most colorful line: 21 truecolor SGRs are 396 of its 490 bytes, and nothing but the colors
/// differs from the one-ink frame.
#[test]
fn a_one_line_scroll_of_a_full_screen_writes_the_new_line_and_little_else() {
rt::testing::check(|| {
let ink: EncoderStats = tet_frame(9, false);
assert!(ink.bytes <= 220);
assert!(ink.bytes <= 94);
assert_eq!(ink.scrolls, 1);
assert_eq!(ink.scroll_lines, 1);
assert_eq!(ink.scroll_bytes, 1);
assert_eq!(ink.cells, 67);
assert_eq!(ink.move_bytes, 1);
let styled: EncoderStats = tet_frame(2, false);
assert!(styled.bytes - styled.sgr_bytes <= 94 && styled.scrolls == 1 && styled.sgr == 21);
Ok(())
});
}

/// A list of unique rows under `head` fixed rows, the selection bar on its middle row, scrolled
/// to item `first`.
pub(crate) fn tet_bar_list(g: &mut Grid, head: u64, first: u64) {
clear(g);
let plain: Style = style_fg(rgb(169, 177, 214));
let bar: Style = style_fg_bg(rgb(192, 202, 245), tet_tint());
for r in 0..head {
put_str(g, 0, r, "a header that stays where it is", tet_ink(1));

}
for r in head..g.rows {
let st: Style = if r == (head + g.rows) / 2 {
bar
} else {
plain
};
if r == (head + g.rows) / 2 {
{ let item_11__ = rect(0, r, g.cols, 1); fill_rect(g, item_11__, rt::text::Char(32), bar) };
}
let x: u64 = tet_number(g, 1, r, first + r - head, st);
put_str(g, x + 1, r, TET_CODE[((first + r - head) % 12) as usize], st);

}
}

/// What moving the bar list `step` items on wrote at a given size, replayed through the
/// terminal model; no bytes when the model's screen came out wrong.
pub(crate) fn tet_bar_scroll_size(cols: u64, rows: u64, head: u64, step: u64, back: bool, hard: bool) -> EncoderStats {
let mut g: Grid = new_grid(cols, rows);
let mut e: Encoder = new_encoder(true);
e.hard_scroll = hard;
let mut m: TdtVt = tdt_vt(cols, rows);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(cols, rows) as usize);
tet_bar_list(&mut g, head, if back {
500 + step
} else {
500
});
let first: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
out.clear();
tet_bar_list(&mut g, head, if back {
500
} else {
500 + step
});
let second: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
if first && second {
e.stats
} else {
EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 }
}
}

/// The bar-list scroll at the 100x30 the tests below pin.
pub(crate) fn tet_bar_scroll(head: u64, step: u64, back: bool, hard: bool) -> EncoderStats {
tet_bar_scroll_size(100, 30, head, step, back, hard)
}

/// The frame a scrolling list writes most: the list moves under a selection bar that stays on
/// its row. No row at the bar moves whole (one loses the bar, one gains it), so the screen is
/// two runs of moved rows; scrolling only one of them rewrote the other half of the screen
/// (1,528 B a frame at 140x42 where 322 B had been).
///
/// At `let one: EncoderStats = tet_bar_scroll(0, 1, false, true);`: One scroll of the whole
/// screen, by LF. What is written is the row that lost the bar, the row that gained it and the
/// row scrolled in.
///
/// At `let three: EncoderStats = tet_bar_scroll(0, 3, false, true);`: A three-line jump is one
/// scroll too: the bar's two rows and the three scrolled in.
#[test]
fn a_list_scrolling_under_a_selection_bar_that_stays_put_is_one_scroll() {
rt::testing::check(|| {
let one: EncoderStats = tet_bar_scroll(0, 1, false, true);
assert!(one.scrolls == 1 && one.scroll_lines == 1 && one.scroll_bytes == 1);
assert!(one.bytes > 0 && one.bytes <= 193);
let repaint: EncoderStats = tet_bar_scroll(0, 1, false, false);
assert!(repaint.scrolls == 0 && repaint.bytes > 5 * one.bytes);
let three: EncoderStats = tet_bar_scroll(0, 3, false, true);
assert!(three.scrolls == 1 && three.scroll_lines == 3 && three.bytes > 0 && three.bytes <= 224);
Ok(())
});
}

/// At `let under: EncoderStats = tet_bar_scroll(2, 1, false, true);`: Under a header the band is
/// not the whole screen, so it scrolls between margins: 12 bytes more.
///
/// At `let back: EncoderStats = tet_bar_scroll(0, 1, true, true);`: Scrolling back is RI on the
/// first row.
#[test]
fn a_list_under_a_header_scrolls_between_margins_and_a_list_scrolling_back_by_ri() {
rt::testing::check(|| {
let under: EncoderStats = tet_bar_scroll(2, 1, false, true);
assert!(under.scrolls == 1 && under.scroll_lines == 1 && under.bytes > 0 && under.bytes <= 197);
let back: EncoderStats = tet_bar_scroll(0, 1, true, true);
assert!(back.scrolls == 1 && back.scroll_bytes == 2 && back.bytes > 0 && back.bytes <= 216);
Ok(())
});
}

/// The 140x42 bar-list scene with literals only: every row is a number and a line of text,
/// the middle row inverted as the selection bar. None of it touches the code-table helpers the
/// old compiler still refuses, so the scroll test below runs everywhere they do not.
pub(crate) fn tet_bar140(g: &mut Grid, first: u64) {
clear(g);
let mid: u64 = g.rows / 2;
for r in 0..g.rows {
let st: Style = if r == mid {
style_full(rgb(0, 0, 0), rgb(122, 162, 247), ATTR_BOLD)
} else {
default_style()
};
if r == mid {
{ let item_13__ = rect(0, r, g.cols, 1); fill_rect(g, item_13__, rt::text::Char(32), st) };
}
let x: u64 = tet_number(g, 1, r, first + r, st);
put_str(g, x + 1, r, "row of a list that scrolls under a bar", st);

}
}

/// The same one-line scroll at 140x42, the size FINDINGS measured the loss at: still one scroll
/// of the whole band, back near the 322 B the grid wrote before the hash-scroll change (the
/// broken state wrote 1,528 B; Bubble Tea 299 B).
#[test]
fn a_one_line_scroll_under_the_bar_at_140x42_is_one_scroll_and_at_most_400_bytes() {
rt::testing::check(|| {
let mut g: Grid = new_grid(140, 42);
let mut e: Encoder = new_encoder(true);
e.hard_scroll = true;
let mut m: TdtVt = tdt_vt(140, 42);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(140, 42) as usize);
tet_bar140(&mut g, 500);
let first: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
out.clear();
tet_bar140(&mut g, 501);
let second: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
assert!(first && second);
assert!(e.stats.scrolls == 1 && e.stats.scroll_lines == 1 && e.stats.bytes > 0 && e.stats.bytes <= 400);
Ok(())
});
}

/// A digit that changes every frame: the first move back to it pays one CUP, and every frame
/// after is one backspace and one cell inside the sync bracket — 18 B at 140x42, the 18 Bubble
/// Tea wrote, where the broken path paid a CUP a frame.
#[test]
fn a_changing_digit_is_a_backspace_and_one_cell_after_the_first_frame() {
rt::testing::check(|| {
let mut g: Grid = new_grid(140, 42);
let mut e: Encoder = new_encoder(true);
let mut m: TdtVt = tdt_vt(140, 42);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(140, 42) as usize);
let st: Style = tet_ink(3);
fill_rect(&mut g, rect(0, 0, 140, 42), rt::text::Char(32), st);
tdt_put(&mut g, 57, 19, 48, st);
let first: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
out.clear();
tdt_put(&mut g, 57, 19, 49, st);
let second: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
let two: EncoderStats = e.stats;
let steady: bool = {
let (mut k, mut ok): (u64, bool) = (0, true);
loop {
if k >= 6 {
break ok;
}
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
out.clear();
tdt_put(&mut g, 57, 19, (50 + k % 10) as u32, st);
let more: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
let s: EncoderStats = e.stats;
{
(k, ok) = (k + 1, ok && more && s.bytes > 0 && s.bytes <= 20 && s.move_bs == 1 && s.cells == 1 && s.move_cup == 0);
continue;
};
}
};
assert!(first && second && steady);
assert!(two.bytes > 0 && two.bytes <= 25 && two.cells == 1 && two.move_cup == 1);
Ok(())
});
}

/// `diff` inside a step budget.
pub(crate) fn tet_same_again(g: &mut Grid, e: &mut Encoder, out: &mut Bytes) -> u64 {
let _steps = rt::steps::StepBudget::new(200000);
diff(g, e, out)
}

/// At `let n: u64 = tet_same_again(mut g, mut e, mut out);`: Every row is cleared and
/// painted, so every row is damaged, and none differs: each is read once, and nothing is searched
/// for a scroll, hashed, encoded or copied. The step budget is what the paint and that one read
/// take; the searches and hashes this frame used to run do not fit in it.
#[test]
fn a_frame_repainted_the_same_reads_each_row_once_and_does_nothing_else() {
rt::testing::check(|| {
let mut g: Grid = new_grid(120, 40);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(120, 40) as usize);
tet_page(&mut g, 0, true);
diff(&mut g, &mut e, &mut out);
out.clear();
clear(&mut g);
let blank: u64 = damaged_row_count(&g);
tet_page(&mut g, 0, true);
assert!(blank == 40 && damaged_row_count(&g) == 40 && settle_damage(&mut g) == 0 && !has_damage(&g));
clear(&mut g);
tet_page(&mut g, 0, true);
let n: u64 = tet_same_again(&mut g, &mut e, &mut out);
assert!(n == 0 && out.is_empty() && !has_damage(&g));
tdt_put(&mut g, 7, 3, 88, tet_ink(6));
assert!(settle_damage(&mut g) == 1 && is_row_damaged(&g, 3));
Ok(())
});
}

/// At `let rule: EncoderStats = tet_frame(4, false);`: 60 identical glyphs are printed one by one
/// where REP is not known to work.
///
/// At `let repeated: EncoderStats = tet_frame(4, true);`: With REP, one glyph and `CSI 59 b`.
///
/// At `let tint: EncoderStats = tet_frame(5, false);`: 60 blanks on a tint in mid-row are one
/// `CSI 60 X` in the tint's pen (was 102 B).
#[test]
fn a_run_of_identical_cells_is_erased_or_repeated_when_that_is_shorter() {
rt::testing::check(|| {
let rule: EncoderStats = tet_frame(4, false);
assert!(rule.bytes == 100 && rule.cells == 60 && rule.rep == 0);
let repeated: EncoderStats = tet_frame(4, true);
assert!(repeated.bytes == 46 && repeated.cells == 1 && repeated.rep == 1 && repeated.rep_cells == 59 && repeated.rep_bytes == 5);
let tint: EncoderStats = tet_frame(5, false);
assert!(tint.bytes == 47 && tint.cells == 0 && tint.erase_ech == 1 && tint.erase_cells == 60 && tint.erase_bytes == 5);
Ok(())
});
}

/// Writes row 0 of a 40x2 grid as `paint` leaves it and reports what the frame wrote.
pub(crate) fn tet_run(kind: u64, rep: bool, bce: bool) -> EncoderStats {
let mut g: Grid = new_grid(40, 2);
let mut e: Encoder = new_encoder(false);
e.rep = rep;
e.bce = bce;
let mut m: TdtVt = tdt_vt(40, 2);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(40, 2) as usize);
put_str(&mut g, 0, 0, "the row as it stood before the frame ...", default_style());
let first: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
if kind == 0 {
fill_rect(&mut g, rect(4, 0, 20, 1), rt::text::Char(32), style_fg_bg(Color::Default, tet_tint()));
}
if kind == 1 {
fill_rect(&mut g, rect(4, 0, 20, 1), rt::text::Char(32), default_style());
}
if kind == 2 {
fill_rect(&mut g, rect(4, 0, 20, 1), rt::text::Char(0x2500), default_style());
}
if kind == 3 {
fill_rect(&mut g, rect(4, 0, 4, 1), rt::text::Char(45), default_style());
}
if kind == 4 {
fill_rect(&mut g, rect(4, 0, 3, 1), rt::text::Char(32), style_fg_bg(Color::Default, tet_tint()));
}
let second: bool = tdt_frame(&mut g, &mut e, &mut m, &mut out);
if first && second {
e.stats
} else {
EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 }
}
}

/// At `let tinted: EncoderStats = tet_run(0, false, false);`: A terminal that erases to its
/// default background (`bce` off) gets tinted blanks printed, never erased.
///
/// At `let spaces: EncoderStats = tet_run(0, true, false);`: With REP they are one space in the
/// tint's pen and `CSI 19 b`.
///
/// At `let plain: EncoderStats = tet_run(1, true, false);`: Blanks on the default background are
/// erased either way.
///
/// At `let line: EncoderStats = tet_run(2, true, true);`: REP is kept to printable ASCII, so a
/// run of box-drawing glyphs is printed.
///
/// At `let short: EncoderStats = tet_run(3, true, true);`: Four glyphs are 4 bytes printed and 5
/// as a glyph and `CSI 3 b`: printed.
///
/// At `let gap: EncoderStats = tet_run(4, true, true);`: Three blanks are 3 bytes printed and 4
/// as `CSI 3 X`: printed.
#[test]
fn erase_and_repeat_are_used_only_where_the_terminal_draws_them_right_and_they_are_shorter() {
rt::testing::check(|| {
let tinted: EncoderStats = tet_run(0, false, false);
assert!(tinted.cells == 20 && tinted.erase_ech == 0 && tinted.rep == 0);
let spaces: EncoderStats = tet_run(0, true, false);
assert!(spaces.cells == 1 && spaces.erase_ech == 0 && spaces.rep == 1 && spaces.rep_cells == 19);
let erased: EncoderStats = tet_run(0, true, true);
assert!(erased.cells == 0 && erased.erase_ech == 1 && erased.erase_cells == 20);
let plain: EncoderStats = tet_run(1, true, false);
assert!(plain.cells == 0 && plain.erase_ech == 1);
let line: EncoderStats = tet_run(2, true, true);
assert!(line.cells == 20 && line.rep == 0);
let short: EncoderStats = tet_run(3, true, true);
assert!(short.cells == 4 && short.rep == 0);
let gap: EncoderStats = tet_run(4, true, true);
assert!(gap.cells == 3 && gap.erase_ech == 0);
Ok(())
});
}

/// At `let s: EncoderStats = tet_bench(25, 10);`: The screen other libraries were measured on,
/// updates 25 to 34: the selection walks down 5 rows (two rows rewritten each time), then the
/// list scrolls under it 5 times. All 300 updates are 48,630 B here (97,105 B before the encoder
/// counted bytes); Bubble Tea was measured at 67.2 KB and ratatui at 193.7 KB on their own row
/// text, so the comparison is of the same screen shape, not of the same bytes.
#[test]
fn the_benchmark_list_writes_under_170_bytes_an_update() {
rt::testing::check(|| {
let s: EncoderStats = tet_bench(25, 10);
assert!(s.frames == 10 && s.frames_skipped == 0);
assert!(s.bytes <= 10 * 170);
assert_eq!(s.scrolls, 5);
assert_eq!(stats_accounted(s), s.bytes);
Ok(())
});
}

/// Row `r` shows item `item` of a list whose rows are of one `kind`: 0 short text, 1 long text,
/// 2 a rule, 3 a tinted blank bar, 4 text that changes color every two cells, 5 the same with
/// only one cell differing from row to row. Every kind but the first is 24 cells wide.
pub(crate) fn tet_kind_row(g: &mut Grid, r: u64, item: u64, kind: u64) {
let gray: Style = style_fg(rgb(200, 200, 200));
if kind == 0 || kind == 1 {
for i in 0u64..(if kind == 0 {
9
} else {
24
}) {
tdt_put(g, i, r, 65 + ((item * 7 + i * 3) % 26) as u32, gray);
}
} else if kind == 2 {
fill_rect(g, rect(0, r, 24, 1), rt::text::Char(45 + (item % 3) as u32), style_fg(rgb(200, 200, (item % 250) as u8)));
} else if kind == 3 {
fill_rect(g, rect(0, r, 24, 1), rt::text::Char(32), style_fg_bg(Color::Default, rgb(20 + ((item * 37) % 200) as u8, 40, 60)));
} else {
for i in 0u64..24 {
let ch: u64 = if kind == 4 {
65 + (item * 7 + i * 3) % 26
} else if i == 20 {
48 + item % 10
} else {
97 + i % 26
};
let red: u64 = 100 + ((i / 2) * 53 + (if kind == 4 {
item
} else {
0
})) % 150;
tdt_put(g, i, r, ch as u32, style_fg(rgb(red as u8, 120, 200)));
}
}
}

/// A header over `h` list rows of `kind` starting at item `first`.
pub(crate) fn tet_list_of(g: &mut Grid, h: u64, first: u64, kind: u64) {
clear(g);
put_str(g, 0, 0, "header", default_style());
for k in 0..h {
tet_kind_row(g, 2 + k, first + k, kind);
}
}

/// Bytes to move a list of `h` rows by `n` items, with hardware scrolling allowed or not. The
/// list is drawn from scratch first, so every case starts from the same screen and encoder.
pub(crate) fn tet_shift(g: &mut Grid, e: &mut Encoder, out: &mut Bytes, h: u64, n: u64, kind: u64, down: bool, hard: bool) -> u64 {
e.hard_scroll = hard;
e.rep = kind == 2;
tet_list_of(g, h, if down {
100 + n
} else {
100
}, kind);
redraw(g, e);
diff(g, e, out);
out.clear();
tet_list_of(g, h, if down {
100
} else {
100 + n
}, kind);
diff(g, e, out);
out.len() as u64
}

/// Totals over lists of `kind`: 2 to `most` rows moved 1 to 3 items each way.
#[derive(Clone, Copy, Debug)]
pub struct TetShifts {
pub cases: u64,
/// Cases where allowing the scroll wrote more than repainting.
pub worse: u64,
pub scrolled: u64,
pub repainted: u64,
}

pub(crate) fn tet_shifts(kind: u64, most: u64) -> TetShifts {
let mut t: TetShifts = TetShifts { cases: 0, worse: 0, scrolled: 0, repainted: 0 };
let mut g: Grid = new_grid(28, 10);
let mut e: Encoder = new_encoder(false);
let mut out: Bytes = Bytes::with_capacity(frame_capacity(28, 10) as usize);
for h in 2..(most + 1) {
for n in 1..h.min(4) {
for dir in 0u64..2 {
let on: u64 = tet_shift(&mut g, &mut e, &mut out, h, n, kind, dir == 1, true);
let off: u64 = tet_shift(&mut g, &mut e, &mut out, h, n, kind, dir == 1, false);
t.cases = t.cases + 1;
t.scrolled = t.scrolled + on;
t.repainted = t.repainted + off;
if on > off {
t.worse += 1;
}
}
}
}
t
}

/// The scroll guard, measured: for every small list move, allowing a hardware scroll never
/// writes more than repainting the rows, and over each kind of row but the last it writes less
/// in total. ncurses' hunk rule (`size >= 3` and `size + min(size / 8, 2) >= shift`) is not
/// applied: it only refuses scrolls this estimate has already priced as cheaper.
#[test]
fn a_hardware_scroll_of_short_text_is_taken_only_when_it_is_cheaper_than_the_repaint() {
rt::testing::check(|| {
let short: TetShifts = tet_shifts(0, 6);
assert!(short.cases == 24 && short.worse == 0 && short.scrolled * 10 < short.repainted * 9);
Ok(())
});
}

#[test]
fn a_hardware_scroll_of_long_text_is_taken_only_when_it_is_cheaper_than_the_repaint() {
rt::testing::check(|| {
let long: TetShifts = tet_shifts(1, 6);
assert!(long.cases == 24 && long.worse == 0 && long.scrolled * 3 < long.repainted * 2);
Ok(())
});
}

#[test]
fn a_hardware_scroll_of_rules_is_taken_only_when_it_is_cheaper_than_the_repaint() {
rt::testing::check(|| {
let rules: TetShifts = tet_shifts(2, 6);
assert!(rules.cases == 24 && rules.worse == 0 && rules.scrolled < rules.repainted);
Ok(())
});
}

#[test]
fn a_hardware_scroll_of_tinted_bars_is_taken_only_when_it_is_cheaper_than_the_repaint() {
rt::testing::check(|| {
let bars: TetShifts = tet_shifts(3, 6);
assert!(bars.cases == 24 && bars.worse == 0 && bars.scrolled < bars.repainted);
Ok(())
});
}

#[test]
fn a_hardware_scroll_of_colored_text_is_taken_only_when_it_is_cheaper_than_the_repaint() {
rt::testing::check(|| {
let inks: TetShifts = tet_shifts(4, 5);
assert!(inks.cases == 18 && inks.worse == 0 && inks.scrolled * 3 < inks.repainted * 2);
Ok(())
});
}

/// Rows that differ from their neighbours in one cell are a move and a glyph each to repaint,
/// less than a scroll's own bytes: none is taken.
#[test]
fn a_hardware_scroll_is_not_taken_for_rows_that_differ_by_a_cell() {
rt::testing::check(|| {
let edits: TetShifts = tet_shifts(5, 5);
assert!(edits.cases == 18 && edits.worse == 0 && edits.scrolled == edits.repainted);
Ok(())
});
}

/// `out[from..]` equals `want`, byte for byte.
pub(crate) fn tenc_is(out: &Bytes, from: u64, want: &str) -> bool {
if out.len() as u64 - from != want.len() as u64 {
false
} else {
{
let mut i: u64 = 0;
loop {
if i >= want.len() as u64 {
break true;
} else if out[(from + i) as usize] == want.as_bytes()[i as usize] {
{
i = i + 1;
continue;
};
} else {
break false;
}
}
}
}
}

pub(crate) fn tenc_attr(bits: u16) -> Attr {
Attr { bits }
}

#[test]
fn mono_drops_color_sgr_while_keeping_bold_and_underline() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(128);
let mut e: Encoder = new_encoder(false);
e.depth = ColorDepth::Mono;
let attrs: Attr = tenc_attr(ATTR_BOLD.bits | ATTR_UNDERLINE.bits);
let a: u64 = pack_cell_a(65, attrs, 1);
write_sgr(&mut e, a, pack_cell_b(rgb(255, 0, 0), rgb(0, 0, 255)), &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[0;1;4m"));
out.clear();
write_sgr(&mut e, a, pack_cell_b(palette(196), ansi(21)), &mut out);
assert_eq!(out.len() as u64, 0);
out.clear();
write_sgr(&mut e, a, pack_cell_b(ansi(1), palette(21)), &mut out);
assert_eq!(out.len() as u64, 0);
let mut plain_e: Encoder = new_encoder(false);
plain_e.depth = ColorDepth::Mono;
out.clear();
write_sgr(&mut plain_e, pack_cell_a(65, ATTR_NONE, 1), pack_cell_b(ansi(1), palette(21)), &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[0m"));
Ok(())
});
}

#[test]
fn a_mono_frame_paints_differently_colored_cells_with_no_color_sgr() {
rt::testing::check(|| {
let mut g: Grid = new_grid(3, 1);
let mut e: Encoder = new_encoder(false);
e.depth = ColorDepth::Mono;
let mut out: Bytes = Bytes::with_capacity(256);
let attrs: Attr = tenc_attr(ATTR_BOLD.bits | ATTR_UNDERLINE.bits);
put_char(&mut g, 0, 0, rt::text::Char(65), style_full(rgb(255, 0, 0), rgb(0, 0, 255), attrs));
put_char(&mut g, 1, 0, rt::text::Char(66), style_full(palette(196), ansi(21), attrs));
put_char(&mut g, 2, 0, rt::text::Char(67), style_full(ansi(1), palette(21), attrs));
diff(&mut g, &mut e, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[H\u{1b}[0;1;4mABC\u{1b}[?25l"));
out.clear();
put_char(&mut g, 1, 0, rt::text::Char(66), style_full(rgb(1, 2, 3), rgb(4, 5, 6), attrs));
diff(&mut g, &mut e, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[1;2HB"));
Ok(())
});
}

#[test]
fn cursor_shapes_write_every_decscusr_code() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(32);
write_cursor_shape(&mut out, CursorShape::Default);
assert!(tenc_is(&out, 0, "\u{1b}[0 q"));
out.clear();
write_cursor_shape(&mut out, CursorShape::BlockBlink);
assert!(tenc_is(&out, 0, "\u{1b}[1 q"));
out.clear();
write_cursor_shape(&mut out, CursorShape::Block);
assert!(tenc_is(&out, 0, "\u{1b}[2 q"));
out.clear();
write_cursor_shape(&mut out, CursorShape::UnderlineBlink);
assert!(tenc_is(&out, 0, "\u{1b}[3 q"));
out.clear();
write_cursor_shape(&mut out, CursorShape::Underline);
assert!(tenc_is(&out, 0, "\u{1b}[4 q"));
out.clear();
write_cursor_shape(&mut out, CursorShape::BarBlink);
assert!(tenc_is(&out, 0, "\u{1b}[5 q"));
out.clear();
write_cursor_shape(&mut out, CursorShape::Bar);
assert!(tenc_is(&out, 0, "\u{1b}[6 q"));
Ok(())
});
}

#[test]
fn a_title_is_written_as_osc_2_with_hazards_stripped() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(64);
write_title(&mut out, "Blood");
assert!(tenc_is(&out, 0, "\u{1b}]2;Blood\u{1b}\\"));
out.clear();
write_title(&mut out, "hi\u{1b}]0;pwn\u{7}x\n\u{1b}\\y\u{7}z");
assert!(tenc_is(&out, 0, "\u{1b}]2;hix yz\u{1b}\\"));
Ok(())
});
}

#[test]
fn progress_states_write_osc_9_4_and_clamp_the_percentage() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(64);
write_progress(&mut out, ProgressState::Hidden);
assert!(tenc_is(&out, 0, "\u{1b}]9;4;0;0\u{1b}\\"));
out.clear();
write_progress(&mut out, ProgressState::Normal(42));
assert!(tenc_is(&out, 0, "\u{1b}]9;4;1;42\u{1b}\\"));
out.clear();
write_progress(&mut out, ProgressState::Error(7));
assert!(tenc_is(&out, 0, "\u{1b}]9;4;2;7\u{1b}\\"));
out.clear();
write_progress(&mut out, ProgressState::Indeterminate);
assert!(tenc_is(&out, 0, "\u{1b}]9;4;3;0\u{1b}\\"));
out.clear();
write_progress(&mut out, ProgressState::Paused(55));
assert!(tenc_is(&out, 0, "\u{1b}]9;4;4;55\u{1b}\\"));
out.clear();
write_progress(&mut out, ProgressState::Normal(250));
assert!(tenc_is(&out, 0, "\u{1b}]9;4;1;100\u{1b}\\"));
Ok(())
});
}

#[test]
fn sgr_tables_share_reset_codes_for_bold_and_dim() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(128);
let mut e: Encoder = new_encoder(false);
let rich: Attr = tenc_attr(ATTR_BOLD.bits | ATTR_DIM.bits | ATTR_ITALIC.bits | ATTR_UNDERLINE.bits | ATTR_REVERSE.bits);
let dim_rich: Attr = tenc_attr(ATTR_DIM.bits | ATTR_ITALIC.bits | ATTR_UNDERLINE.bits | ATTR_REVERSE.bits);
write_sgr(&mut e, pack_cell_a(65, rich, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[0;1;2;3;4;7m"));
out.clear();
write_sgr(&mut e, pack_cell_a(65, dim_rich, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[22;2m"));
out.clear();
write_sgr(&mut e, pack_cell_a(65, rich, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[1m"));
Ok(())
});
}

#[test]
fn sgr_tables_share_reset_codes_for_underline_and_undercurl() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(128);
let mut e: Encoder = new_encoder(false);
let under: Attr = tenc_attr(ATTR_UNDERLINE.bits | ATTR_ITALIC.bits | ATTR_REVERSE.bits);
let curl: Attr = tenc_attr(ATTR_UNDERCURL.bits | ATTR_ITALIC.bits | ATTR_REVERSE.bits);
let both: Attr = tenc_attr(ATTR_UNDERLINE.bits | ATTR_UNDERCURL.bits | ATTR_ITALIC.bits | ATTR_REVERSE.bits);
let plain: Attr = tenc_attr(ATTR_ITALIC.bits | ATTR_REVERSE.bits);
write_sgr(&mut e, pack_cell_a(65, under, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[0;3;4;7m"));
out.clear();
write_sgr(&mut e, pack_cell_a(65, curl, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[24;4:3m"));
out.clear();
write_sgr(&mut e, pack_cell_a(65, both, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[4m"));
out.clear();
write_sgr(&mut e, pack_cell_a(65, plain, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[24m"));
out.clear();
write_sgr(&mut e, pack_cell_a(65, both, 1), BLANK_B, &mut out);
assert!(tenc_is(&out, 0, "\u{1b}[4;4:3m"));
Ok(())
});
}

pub(crate) fn tenc_sgr_str(e: &mut Encoder, fg: Color, bg: Color) -> Str {
let mut out: Bytes = Bytes::with_capacity(64);
e.pen_known = false;
write_sgr(e, pack_cell_a(b'A' as u32, ATTR_NONE, 1), pack_cell_b(fg, bg), &mut out);
ot_bytes_str(&out)
}

#[test]
fn r6_c256_semantic_ink_pen_and_tone_color_avoid_palette_collisions_while_literal_indices_stay_intact() {
rt::testing::check(|| {
let light: Look = Look { theme: heme_ui_tokens::Theme::Light, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let dark: Look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let ok_fg: Color = ink_pen(light, heme_ui_tokens::Ink::Ok, 0).fg;
let sunk_bg: Color = tone_color(dark, heme_ui_tokens::Tone::Sunken);
assert!(ok_fg == c256_color(22) && sunk_bg == c256_color(232));
let mut e: Encoder = new_encoder(false);
e.depth = ColorDepth::C256;
assert_eq!(&*tenc_sgr_str(&mut e, ok_fg, Color::Default), "\u{1b}[0;38;5;22m");
assert_eq!(&*tenc_sgr_str(&mut e, Color::Default, sunk_bg), "\u{1b}[0;48;5;232m");
for &t in heme_ui_tokens::TONE_SLOTS.iter() {
assert_eq!(td_color_nearest(&mut e, pack_color(tone_color(dark, t)), false), heme_ui_tokens::Theme::Dark.tone(t).c256);
assert_eq!(td_color_nearest(&mut e, pack_color(tone_color(light, t)), false), heme_ui_tokens::Theme::Light.tone(t).c256);
}
// Overwrite slot 22 with magenta: semantic Light Ink.Ok remaps (pending and confirmed), literal 22 stays 22.
assert_eq!(tpt_define(&mut e, &vec![1, 2, 3, 4, 5, 6, 0xff00ff]), 7);
let ok_pend: Str = tenc_sgr_str(&mut e, ok_fg, Color::Default);
assert!(ok_pend == "\u{1b}[0;38;5;58m" && tenc_sgr_str(&mut e, palette(22), Color::Default) == "\u{1b}[0;38;5;22m");
palette_heard(&mut e, Event::Palette { slot: 22, rgb: 0xff00ff });
let ok_conf: Str = tenc_sgr_str(&mut e, ok_fg, Color::Default);
assert!(e.pal_on && ok_conf == "\u{1b}[0;38;5;58m" && tenc_sgr_str(&mut e, palette(22), Color::Default) == "\u{1b}[0;38;5;22m");
// Full pending 240-red palette remaps semantic Dark Sunken to ANSI-16 while preserving literal 232.
let mut reds: Vec<u32> = Vec::new();
for i in 0u32..240 {
reds.push(0x100000 + i * 0x010000);
}
assert_eq!(tpt_define(&mut e, &reds), 240);
assert_eq!(&*tenc_sgr_str(&mut e, Color::Default, sunk_bg), "\u{1b}[0;48;5;0m");
assert_eq!(&*tenc_sgr_str(&mut e, Color::Default, palette(232)), "\u{1b}[0;48;5;232m");
Ok(())
});
}

#[test]
fn inline_area_clamps_std_u64_max_to_grid_max_dim_without_overflowing_td_area() {
rt::testing::check(|| {
let mut g: Grid = new_grid(2, 1);
let mut e: Encoder = new_encoder(false);
encoder_inline(&mut e);
inline_area(&mut e, u64::MAX);
assert_eq!(e.area, GRID_MAX_DIM);
let mut out: Bytes = Bytes::with_capacity(64);
let n: u64 = diff(&mut g, &mut e, &mut out);
assert!(n > GRID_MAX_DIM && e.area == 0 && ot_bytes_str(&out).contains("\u{1b}[65534A\u{1b}7"));
e.area = u64::MAX;
out.clear();
let n2: u64 = diff(&mut g, &mut e, &mut out);
assert!(n2 > GRID_MAX_DIM && e.area == 0 && ot_bytes_str(&out).contains("\u{1b}[65534A\u{1b}7"));
Ok(())
});
}

#[test]
fn diff_does_not_emit_an_unpaired_sync_end_when_only_closing_a_lingering_osc_8_link() {
rt::testing::check(|| {
let mut g = new_grid(4, 1);
let mut e = new_encoder(true);
e.osc8 = true;
let mut out = Bytes::with_capacity(64);
let _ = diff(&mut g, &mut e, &mut out);
out.clear();
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
e.pen_link = 1;
let n = diff(&mut g, &mut e, &mut out);
let wire = ot_bytes_str(&out);
assert!(n > 0);
assert_eq!(e.pen_link, 0);
assert!(!wire.contains("\u{1b}[?2026h"));
assert!(!wire.contains("\u{1b}[?2026l"));
assert_eq!(e.stats.sync_bytes, 0);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
// Same when osc8 is false and out already carries a prefix.
out.clear();
rt::push_bytes(&mut out, "PRE".as_bytes());
e.osc8 = false;
e.pen_link = 2;
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
let np = diff(&mut g, &mut e, &mut out);
let pw = ot_bytes_str(&out);
assert!(pw.starts_with("PRE"));
assert_eq!(np, out.len() as u64 - 3);
assert!(!pw.contains("\u{1b}[?2026l"));
assert_eq!(e.stats.sync_bytes, 0);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
out.clear();
e.stats = EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 };
put_char(&mut g, 0, 0, rt::text::Char(b'x' as u32), default_style());
let _ = diff(&mut g, &mut e, &mut out);
let changed_wire = ot_bytes_str(&out);
assert!(changed_wire.starts_with("\u{1b}[?2026h"));
assert!(changed_wire.ends_with("\u{1b}[?2026l"));
assert_eq!(e.stats.sync_bytes, 16);
assert_eq!(stats_accounted(e.stats), e.stats.bytes);
Ok(())
});
}
