//! `pkg/terminal/grid_draw_tests.blood`.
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

pub(crate) fn tgt_row_str(g: &Grid, row: u64) -> Str {
let mut out: Str = Str::new();
for c in 0..g.cols {
if c < g.cols && row < g.rows {
out = rt::str_concat(&out, &cell_text(g, c, row));
}
}
out
}

pub(crate) fn tgt_steady_frames(g: &mut Grid, out: &mut Bytes, frames: u64) -> bool {
let _budget = AllocBudget::new(0);
let border_st: Style = style_fg_bg(rgb(120, 180, 255), ansi(ANSI_BLACK));
let text_st: Style = style_full(palette(220), Color::Default, attr_with(ATTR_BOLD, ATTR_UNDERLINE));
{
let mut f: u64 = 0;
loop {
if f >= frames {
break true;
} else {
out.clear();
push_clip(g, rect(2, 1, 80, 20));
clear_rect(g, rect(2, 1, 80, 20), default_style());
draw_box(g, rect(2, 1, 40, 8), Border::Rounded, border_st);
draw_divider_h(g, rect(2, 1, 40, 8), 3, Border::Rounded, border_st);
put_str(g, 4, 2, "Blood TUI 東京 👨‍👩‍👧", text_st);
let ch: u32 = rt::text::Char(65 + (f % 26) as u32);
put_char(g, 4 + (f % 30), 5, ch, text_st);
pop_clip(g);
if !verify_invariants(g) {
break false;
} else {
for r in 0..g.rows {
if is_row_damaged(g, r) && row_differs(g, r) && r < g.rows {
for c in 0..g.cols {
if c < g.cols {
let cl: Cell = cell(g, c, r);
write_cell_utf8(g, cl.a, out);
}
}
}
}
commit(g);
if has_damage(g) || !verify_invariants(g) {
break false;
} else {
{
f = f + 1;
continue;
};
}
}
}
}
}
}

#[test]
fn cell_packing_colors_attrs_widths_and_flags() {
rt::testing::check(|| {
let blank_ok: bool = CELL_BYTES == 16 && BLANK_A == pack_cell_a(32, ATTR_NONE, 1) && BLANK_B == pack_cell_b(Color::Default, Color::Default) && blank_cell() == (Cell { a: BLANK_A, b: BLANK_B });
let c_def: Color = Color::Default;
let c_ansi: Color = ansi(ANSI_BRIGHT_CYAN);
let c_pal: Color = palette(208);
let c_rgb: Color = rgb(0x12, 0xab, 0xef);
let colors_ok: bool = pack_color(c_def) == 0 && unpack_color(pack_color(c_def)) == c_def && unpack_color(pack_color(c_ansi)) == c_ansi && unpack_color(pack_color(c_pal)) == c_pal && unpack_color(pack_color(c_rgb)) == c_rgb && hex_color(0x12abef) == c_rgb;
let at: Attr = attr_without(attr_with(attr_with(ATTR_BOLD, ATTR_ITALIC), ATTR_STRIKE), ATTR_ITALIC);
let attr_ok: bool = attr_has(at, ATTR_BOLD) && !attr_has(at, ATTR_ITALIC) && attr_has(at, ATTR_STRIKE);
let a_max: u64 = pack_cell_a_flags(0x10ffff, Attr { bits: 0x00ff }, 2, 0x3fff);
let a_pool: u64 = pack_cell_a_flags(GLYPH_POOL_BIT | 0x7fff_ffff, ATTR_REVERSE, 0, 0x1234);
let b_pair: u64 = pack_cell_b(c_rgb, c_pal);
let lanes_ok: bool = unpack_glyph(a_max) == 0x10ffff && !is_pooled_glyph(unpack_glyph(a_max)) && unpack_attr(a_max) == (Attr { bits: 0x00ff }) && unpack_width(a_max) == 2 && unpack_flags(a_max) == 0x3fff && is_pooled_glyph(unpack_glyph(a_pool)) && pooled_glyph_index(unpack_glyph(a_pool)) == 0x7fff_ffff && unpack_attr(a_pool) == ATTR_REVERSE && unpack_width(a_pool) == 0 && unpack_flags(a_pool) == 0x1234 && unpack_fg(b_pair) == c_rgb && unpack_bg(b_pair) == c_pal;
assert!(blank_ok);
assert!(colors_ok);
assert!(attr_ok);
assert!(lanes_ok);
Ok(())
});
}

/// At `commit(mut g);`: Commit so `front` holds 5 live entries, then overwrite row 1 with 12
/// transient clusters on row 3.
///
/// At `clear_rect(mut g, rect(0, 1, 24, 1), st);`: Clear rows 1 and 3 and commit row 1 so only
/// row 2 ("e\u{0301}", "👨‍👩‍👧") + row 3's last ("p\u{0301}") stay live (3 live of 21).
#[test]
fn grapheme_pool_interns_multi_scalar_only_and_compacts() {
rt::testing::check(|| {
let mut g: Grid = new_grid(24, 4);
let st: Style = default_style();
put_str(&mut g, 0, 0, "Aé東😀", st);
let inline_only: bool = pool_len(&g.pool) == 0 && cell_width(&g, 0, 0) == 1 && cell_width(&g, 1, 0) == 1 && cell_width(&g, 2, 0) == 2 && cell_width(&g, 3, 0) == 0 && cell_width(&g, 4, 0) == 2 && cell_width(&g, 5, 0) == 0;
put_str(&mut g, 0, 1, "e\u{0301}☀\u{fe0f}👍🏽👨\u{200d}👩\u{200d}👧🇯🇵", st);
put_str(&mut g, 0, 2, "e\u{0301}👨\u{200d}👩\u{200d}👧", st);
let pooled_ok: bool = pool_len(&g.pool) == 5 && is_pooled_glyph(unpack_glyph(cell(&g, 0, 1).a)) && cell_width(&g, 0, 1) == 1 && cell_width(&g, 1, 1) == 2 && cell_width(&g, 3, 1) == 2 && cell_width(&g, 5, 1) == 2 && cell_width(&g, 7, 1) == 2 && cell(&g, 0, 1) == cell(&g, 0, 2) && cell(&g, 5, 1) == cell(&g, 1, 2) && cell_text(&g, 0, 1) == "e\u{0301}" && cell_text(&g, 5, 1) == "👨\u{200d}👩\u{200d}👧" && cell_text(&g, 6, 1) == "" && cell_text(&g, 7, 1) == "🇯🇵";
let utf8_ok: bool = {
let mut out: Bytes = Bytes::with_capacity(64);
for c in 0u64..9 {
if c < g.cols {
write_cell_utf8(&g, cell(&g, c, 1).a, &mut out);
}
}
let ok: bool = {
let sl = &out[..];
let s: Str = bytes_to_str(sl).unwrap_or_default();
s == "e\u{0301}☀\u{fe0f}👍🏽👨\u{200d}👩\u{200d}👧🇯🇵"
};
ok
};
commit(&mut g);
maybe_compact_pool(&mut g);
let no_early_compact: bool = pool_len(&g.pool) == 5;
for k in 0u64..16 {
let cluster: Str = rt::str_concat(&rt::text::from_scalar(97 + k as u32), "\u{0301}");
put_grapheme(&mut g, 0, 3, &cluster, st);

}
clear_rect(&mut g, rect(0, 1, 24, 1), st);
commit(&mut g);
let before_compact: u64 = pool_len(&g.pool);
maybe_compact_pool(&mut g);
let after_compact: u64 = pool_len(&g.pool);
let re_intern: u32 = pool_intern(&mut g.pool, "👨\u{200d}👩\u{200d}👧");
let compact_ok: bool = before_compact == 20 && after_compact == 3 && pool_len(&g.pool) == 3 && unpack_glyph(cell(&g, 1, 2).a) == re_intern && cell(&g, 1, 2) == front_cell(&g, 1, 2) && cell_text(&g, 0, 2) == "e\u{0301}" && cell_text(&g, 1, 2) == "👨\u{200d}👩\u{200d}👧" && cell_text(&g, 0, 3) == "p\u{0301}" && verify_invariants(&g);
assert!(inline_only);
assert!(pooled_ok);
assert!(utf8_ok);
assert!(no_early_compact);
assert!(compact_ok);
Ok(())
});
}

/// At `let _w2: u64 = put_str(mut g, 2, 64, "row64", st);`: Writing the identical content again
/// leaves `next == front` and marks zero rows damaged.
///
/// At `let _w3: u64 = put_str(mut g, 0, 1, "abcd東", st);`: Put a wide glyph spanning cols 4..6 on
/// row 1, then shrink cols to 5 so col 4 splits at right edge.
#[test]
fn double_buffer_retained_next_row_damage_and_resize() {
rt::testing::check(|| {
let mut g: Grid = new_grid(20, 130);
let st: Style = style_fg(rgb(10, 200, 120));
let clean_init: bool = !has_damage(&g) && damaged_row_count(&g) == 0 && damage_words(130) == 3 && verify_invariants(&g);
put_str(&mut g, 2, 64, "row64", st);
put_str(&mut g, 0, 129, "tail", st);
let two_dirty: bool = has_damage(&g) && damaged_row_count(&g) == 2 && is_row_damaged(&g, 64) && is_row_damaged(&g, 129) && !is_row_damaged(&g, 63) && row_differs(&g, 64) && row_differs(&g, 129) && !row_differs(&g, 0) && verify_invariants(&g);
commit(&mut g);
put_str(&mut g, 2, 64, "row64", st);
let retained_ok: bool = !has_damage(&g) && damaged_row_count(&g) == 0 && !row_differs(&g, 64) && cell(&g, 2, 64) == front_cell(&g, 2, 64) && verify_invariants(&g);
invalidate(&mut g);
let inv_ok: bool = damaged_row_count(&g) == 130 && row_differs(&g, 0) && cell_text(&g, 2, 64) == "r" && verify_invariants(&g);
commit(&mut g);
put_str(&mut g, 0, 1, "abcd東", st);
set_cursor(&mut g, 18, 120, true);
resize(&mut g, 5, 4);
let shrink_ok: bool = g.cols == 5 && g.rows == 4 && g.cursor_col == 4 && g.cursor_row == 3 && damaged_row_count(&g) == 4 && tgt_row_str(&g, 1) == "abcd " && verify_invariants(&g);
resize(&mut g, 0, 0);
let zero_ok: bool = g.cols == 0 && g.rows == 0 && !has_damage(&g) && verify_invariants(&g);
assert!(clean_init);
assert!(two_dirty);
assert!(retained_ok);
assert!(inv_ok);
assert!(shrink_ok);
assert!(zero_ok);
Ok(())
});
}

/// At `let _p1: u64 = put_str(mut g, 2, 0, "東", st);`: 1. Overwrite left half of wide glyph with
/// narrow char.
///
/// At `let _p3: u64 = put_str(mut g, 2, 0, "東", st);`: 2. Overwrite right half of wide glyph with
/// narrow char.
///
/// At `let _p5: u64 = put_str(mut g, 2, 0, "漢字", st);`: 3. Wide glyph overwriting middle of two
/// adjacent wide glyphs ("漢字" at 2..6, "界" at 3..5).
///
/// At `let _p7: u64 = put_str(mut g, 7, 0, "東", st);`: 4. Wide glyph at `cols - 1` blanks `cols -
/// 1` instead of dangling `width == 2`.
///
/// At `let _p8: u64 = put_str(mut g, 1, 1, "東京タワー", st);`: 5. `fill_rect` cutting across wide
/// glyphs on both left and right edges.
///
/// At `clear(mut g);`: 6. `put_str_clipped` with `max_cols = 1` before a wide glyph and
/// `put_str_signed` at `x = -1`.
#[test]
fn wide_glyph_partner_blanking_all_cases() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 2);
let st: Style = style_fg(ansi(ANSI_YELLOW));
put_str(&mut g, 2, 0, "東", st);
put_char(&mut g, 2, 0, rt::text::Char(65), st);
let left_half_ok: bool = cell_text(&g, 2, 0) == "A" && cell_text(&g, 3, 0) == " " && cell_width(&g, 3, 0) == 1 && verify_invariants(&g);
put_str(&mut g, 2, 0, "東", st);
put_char(&mut g, 3, 0, rt::text::Char(66), st);
let right_half_ok: bool = cell_text(&g, 2, 0) == " " && cell_width(&g, 2, 0) == 1 && cell_text(&g, 3, 0) == "B" && verify_invariants(&g);
put_str(&mut g, 2, 0, "漢字", st);
put_str(&mut g, 3, 0, "界", st);
let bridge_ok: bool = cell_text(&g, 2, 0) == " " && cell_width(&g, 2, 0) == 1 && cell_text(&g, 3, 0) == "界" && cell_width(&g, 3, 0) == 2 && cell_width(&g, 4, 0) == 0 && cell_text(&g, 5, 0) == " " && cell_width(&g, 5, 0) == 1 && verify_invariants(&g);
put_str(&mut g, 7, 0, "東", st);
let edge_ok: bool = cell_text(&g, 7, 0) == " " && cell_width(&g, 7, 0) == 1 && verify_invariants(&g);
put_str(&mut g, 1, 1, "東京タワー", st);
fill_rect(&mut g, rect(2, 1, 4, 1), rt::text::Char(46), st);
let fill_ok: bool = tgt_row_str(&g, 1) == "  ....  " && verify_invariants(&g);
clear(&mut g);
let end_c: u64 = put_str_clipped(&mut g, 0, 0, 3, "AB東", st);
let end_z: u64 = put_str_clipped(&mut g, 0, 1, 1, "東", st);
put_str_signed(&mut g, -1, 1, "東京!", st);
let clip_str_ok: bool = end_c == 2 && tgt_row_str(&g, 0) == "AB      " && end_z == 0 && tgt_row_str(&g, 1) == " 京!    " && verify_invariants(&g);
assert!(left_half_ok);
assert!(right_half_ok);
assert!(bridge_ok);
assert!(edge_ok);
assert!(fill_ok);
assert!(clip_str_ok);
Ok(())
});
}

#[test]
fn wide_clip_edges_blank_only_the_visible_half_without_interning() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 2);
let st: Style = style_fg(ansi(ANSI_YELLOW));
let cluster: Str = Str::lit("👍🏽");
fill_rect(&mut g, rect(0, 0, 8, 2), rt::text::Char(46), default_style());
push_clip(&mut g, rect(2, 0, 4, 2));
put_char(&mut g, 1, 0, rt::text::Char(0x6771), st);
put_char(&mut g, 3, 0, rt::text::Char(0x6771), st);
put_char(&mut g, 5, 0, rt::text::Char(0x6771), st);
assert_eq!(&*tgt_row_str(&g, 0), ".. 東 ..");
put_grapheme(&mut g, 0, 1, &cluster, st);
put_grapheme(&mut g, 1, 1, &cluster, st);
put_grapheme(&mut g, 5, 1, &cluster, st);
put_grapheme(&mut g, 6, 1, &cluster, st);
assert_eq!(pool_len(&g.pool), 0);
assert_eq!(&*tgt_row_str(&g, 1), ".. .. ..");
assert!(cell(&g, 2, 1) == cell(&g, 2, 0));
put_grapheme(&mut g, 3, 1, &cluster, st);
assert_eq!(pool_len(&g.pool), 1);
assert_eq!(&*tgt_row_str(&g, 1), ".. 👍🏽 ..");
pop_clip(&mut g);
let end: i64 = put_str_signed(&mut g, -1, 1, "🇯🇵!", st);
assert_eq!(end, 2);
assert_eq!(&*tgt_row_str(&g, 1), " ! 👍🏽 ..");
assert_eq!(pool_len(&g.pool), 1);
assert!(verify_invariants(&g));
Ok(())
});
}

/// A 40-cell name in 12 cells, cut at each side: every cut ends in one `…` and fills at most the
/// room; a fitting name is untouched; a wide glyph that would straddle the `…` goes whole; a cut
/// never leaves a space before or after the `…`.
#[test]
fn put_str_fit_cuts_each_side_with_an_ellipsis() {
rt::testing::check(|| {
let mut g: Grid = new_grid(12, 4);
let st: Style = style_fg(ansi(ANSI_YELLOW));
let name: Str = Str::lit("TaskSync_for_LocalLog.pull_everything_x");
let end_r: u64 = put_str_fit(&mut g, 0, 0, 12, &name, st, heme_ui_tokens::Cut::Right);
put_str_fit(&mut g, 0, 1, 12, &name, st, heme_ui_tokens::Cut::Left);
put_str_fit(&mut g, 0, 2, 12, &name, st, heme_ui_tokens::Cut::Middle);
let end_w: u64 = put_str_fit(&mut g, 0, 3, 5, "ab東京", st, heme_ui_tokens::Cut::Right);
let rows_ok: bool = rt::text::str_width(&name) == 39 && tgt_row_str(&g, 0) == "TaskSync_fo…" && end_r == 12 && tgt_row_str(&g, 1) == "…verything_x" && tgt_row_str(&g, 2) == "TaskSy…ing_x" && tgt_row_str(&g, 3) == "ab東…       " && end_w == 5 && verify_invariants(&g);
let words_ok: bool = heme_ui_tokens::fit("one two three", 9, heme_ui_tokens::Cut::Right) == "one two…" && heme_ui_tokens::fit("one two three", 8, heme_ui_tokens::Cut::Left) == "…o three" && heme_ui_tokens::fit("one two three", 7, heme_ui_tokens::Cut::Left) == "…three" && heme_ui_tokens::fit("short", 5, heme_ui_tokens::Cut::Middle) == "short" && heme_ui_tokens::fit("toolong", 1, heme_ui_tokens::Cut::Middle) == "…" && heme_ui_tokens::fit("toolong", 0, heme_ui_tokens::Cut::Right) == "";
assert!(rows_ok);
assert!(words_ok);
Ok(())
});
}

/// At `let _s2: u64 = put_str(mut g, 1, 2, "東", st);`: Wide glyph straddling left clip edge (`col
/// = 1`, `cx0 = 2`) and right clip edge (`col = 7`, `cx1 = 8`).
///
/// At `commit(mut g);`: Disjoint clip turns all draws into no-ops with zero new damage.
#[test]
fn scissor_clip_stack_nested_and_wide_straddle() {
rt::testing::check(|| {
let mut g: Grid = new_grid(10, 5);
let st: Style = style_fg(rgb(255, 100, 50));
push_clip(&mut g, rect(2, 1, 6, 3));
put_str(&mut g, 0, 1, "0123456789", st);
put_str(&mut g, 1, 2, "東", st);
put_str(&mut g, 7, 2, "京", st);
push_clip(&mut g, rect(4, 2, 2, 2));
let nested_ok: bool = clip_rect(&g) == rect(4, 2, 2, 2);
fill_rect(&mut g, rect(0, 0, 10, 5), rt::text::Char(35), st);
pop_clip(&mut g);
let restored_ok: bool = clip_rect(&g) == rect(2, 1, 6, 3);
commit(&mut g);
push_clip(&mut g, rect(9, 4, 1, 1));
let empty_ok: bool = rect_empty(clip_rect(&g));
put_str(&mut g, 0, 2, "ignored", st);
let noop_ok: bool = !has_damage(&g);
pop_clip(&mut g);
pop_clip(&mut g);
pop_clip(&mut g);
let full_ok: bool = clip_rect(&g) == rect(0, 0, 10, 5) && tgt_row_str(&g, 1) == "  234567  " && tgt_row_str(&g, 2) == "    ##    " && tgt_row_str(&g, 3) == "    ##    " && verify_invariants(&g);
assert!(nested_ok);
assert!(restored_ok);
assert!(empty_ok);
assert!(noop_ok);
assert!(full_ok);
Ok(())
});
}

#[test]
fn box_drawing_single_rounded_double_thick_and_dividers() {
rt::testing::check(|| {
let mut g: Grid = new_grid(12, 5);
let st: Style = default_style();
draw_box(&mut g, rect(0, 0, 5, 5), Border::Single, st);
draw_divider_h(&mut g, rect(0, 0, 5, 5), 2, Border::Single, st);
draw_divider_v(&mut g, rect(0, 0, 5, 5), 2, Border::Single, st);
let row0: Str = tgt_row_str(&g, 0);
let single_ok: bool = &row0[..15] == "┌─┬─┐" && cell_text(&g, 0, 0) == "┌" && cell_text(&g, 2, 0) == "┬" && cell_text(&g, 4, 0) == "┐" && cell_text(&g, 0, 2) == "├" && cell_text(&g, 4, 2) == "┤" && cell_text(&g, 0, 4) == "└" && cell_text(&g, 2, 4) == "┴" && cell_text(&g, 4, 4) == "┘";
draw_box(&mut g, rect(6, 0, 3, 3), Border::Rounded, st);
let rounded_ok: bool = cell_text(&g, 6, 0) == "╭" && cell_text(&g, 7, 0) == "─" && cell_text(&g, 8, 0) == "╮" && cell_text(&g, 6, 1) == "│" && cell_text(&g, 8, 1) == "│" && cell_text(&g, 6, 2) == "╰" && cell_text(&g, 8, 2) == "╯";
draw_box(&mut g, rect(9, 0, 3, 2), Border::Double, st);
let double_ok: bool = cell_text(&g, 9, 0) == "╔" && cell_text(&g, 10, 0) == "═" && cell_text(&g, 11, 0) == "╗" && cell_text(&g, 9, 1) == "╚" && cell_text(&g, 10, 1) == "═" && cell_text(&g, 11, 1) == "╝";
draw_box(&mut g, rect(6, 3, 6, 2), Border::Thick, st);
let thick_ok: bool = cell_text(&g, 6, 3) == "┏" && cell_text(&g, 7, 3) == "━" && cell_text(&g, 11, 3) == "┓" && cell_text(&g, 6, 4) == "┗" && cell_text(&g, 11, 4) == "┛" && border_glyphs(Border::Single).cross == 0x253c && border_glyphs(Border::Double).cross == 0x256c && border_glyphs(Border::Thick).cross == 0x254b && verify_invariants(&g);
assert!(single_ok);
assert!(rounded_ok);
assert!(double_ok);
assert!(thick_ok);
Ok(())
});
}

#[test]
fn steady_frame_zero_heap_allocations() {
rt::testing::check(|| {
let mut g: Grid = new_grid(120, 40);
pool_intern(&mut g.pool, "👨\u{200d}👩\u{200d}👧");
commit(&mut g);
let mut out: Bytes = Bytes::with_capacity(8192);
let ok: bool = tgt_steady_frames(&mut g, &mut out, 16);
assert!(ok);
Ok(())
});
}

/// At `let _glyph: u64 = put_char(mut g, col, 1, std.text.Char(88), defaul…`: Exercise both SoA
/// lanes independently, including the scalar tail after vector lanes.
pub(crate) fn tgt_compare_edges(g: &mut Grid) -> bool {
let _budget = AllocBudget::new(0);
commit(g);
let mut ok: bool = true;
for i in 0u64..3 {
let col: u64 = if i == 0 {
0
} else if i == 1 {
g.cols / 2
} else {
g.cols - 1
};
put_char(g, col, 1, rt::text::Char(88), default_style());
ok = ok && row_differs(g, 1) && !row_differs(g, 0);
commit_row(g, 1);
ok = ok && !row_differs(g, 1);
put_char(g, col, 1, rt::text::Char(88), style_fg(rgb(1, 2, 3)));
ok = ok && row_differs(g, 1);
commit_row(g, 1);
ok = ok && !row_differs(g, 1);
put_char(g, col, 1, rt::text::Char(32), default_style());
commit_row(g, 1);
}
ok && !{ let row = g.rows; row_differs(g, row) } && !has_damage(g)
}

#[test]
fn row_compare_scalar_vector_and_tail_lanes_allocate_nothing() {
rt::testing::check(|| {
let mut ok: bool = true;
for i in 0u64..5 {
let width: u64 = if i == 0 {
1
} else if i < 4 {
i + 6
} else {
300
};
let mut g: Grid = new_grid(width, 2);
ok = tgt_compare_edges(&mut g) && ok;
}
assert!(ok);
Ok(())
});
}

#[test]
fn random_wide_narrow_clipped_ops_preserve_invariants() {
fn run(_seed: u64, ops: [u8; 24], clip_x: u8, clip_w: u8) -> TestResult {
let mut g: Grid = new_grid(12, 4);
let st: Style = style_fg_bg(palette(45), ansi(ANSI_BLACK));
let cx: u64 = clip_x as u64 % 13;
let cw: u64 = clip_w as u64 % 13;
let ok: bool = {
let mut i: u64 = 0;
loop {
if i >= 24 {
break true;
} else {
let b: u64 = ops[i as usize] as u64;
let col: u64 = b % 13;
let row: u64 = (b >> 4) % 5;
let kind: u64 = (b >> 2) & 7;
if kind == 0 {
put_char(&mut g, col, row, rt::text::Char(65 + (b % 26) as u32), st);

} else if kind == 1 {
put_str(&mut g, col, row, "東京", st);

} else if kind == 2 {
put_str(&mut g, col, row, "👨‍👩‍👧e\u{0301}", st);

} else if kind == 3 {
fill_rect(&mut g, rect(col % 10, row % 4, (b % 5) + 1, 1), rt::text::Char(43), st);
} else if kind == 4 {
draw_box(&mut g, rect(col % 9, 0, (b % 5) + 1, 3), Border::Rounded, st);
} else if kind == 5 {
push_clip(&mut g, rect(cx, 0, cw, 4));
} else if kind == 6 {
pop_clip(&mut g);
} else {
commit(&mut g);
}
if !verify_invariants(&g) {
break false;
} else {
{
i = i + 1;
continue;
};
}
}
}
};
reset_clips(&mut g);
assert!(ok);
assert!(verify_invariants(&g));
Ok(())
}
rt::testing::check(|| {
(0..8).try_for_each(|seed| {
let (w, _) = rt::testing::case_words(seed, &[u64::MAX, u64::MAX, u64::MAX, 256, 256]);
run(seed, rt::testing::case_bytes(&w[0..]), w[3] as u8, w[4] as u8)
})
});
}

pub const TGT_TEXTS: [&str; 6] = ["abc de", "a東b", "hello, wide world", "x👨‍👩‍👧e\u{0301}y z", "東京", "  ~"];

/// Draws `s` one cluster at a time, each where the one before ended.
pub(crate) fn tgt_put_clusters(g: &mut Grid, col: u64, row: u64, s: &str, st: Style) {
{
let (mut i, mut x): (u64, u64) = (0, col);
loop {
if i >= s.len() as u64 {
break;
}
let cl: Cluster = rt::text::cluster_at(s, i);
if cl.width > 0 {
put_grapheme(g, x, row, &s[i as usize..cl.end as usize], st);
}
{
(i, x) = (cl.end, x + cl.width);
continue;
};
}
}
}

pub(crate) fn tgt_same_next(a: &Grid, b: &Grid) -> bool {
let cells: bool = {
let mut i: u64 = 0;
loop {
if i >= a.cols * a.rows {
break true;
}
if a.next_a[i as usize] != b.next_a[i as usize] || a.next_b[i as usize] != b.next_b[i as usize] {
break false;
}
{
i = i + 1;
continue;
};
}
};
cells && a.row_damage[0] == b.row_damage[0]
}

/// `put_str` writes runs of ASCII straight into the row; whatever is under them (wide glyphs,
/// their halves, a clip edge), the cells and the damage come out as cluster-by-cluster drawing
/// leaves them.
#[test]
fn a_string_is_drawn_as_its_clusters_would_be_one_by_one() {
fn run(_seed: u64, ops: [u8; 16], clip_x: u8, clip_w: u8) -> TestResult {
let mut a: Grid = new_grid(12, 3);
let mut b: Grid = new_grid(12, 3);
let ok: bool = {
let mut i: u64 = 0;
loop {
if i >= 16 {
break true;
}
let op: u64 = ops[i as usize] as u64;
let st: Style = if op & 1 == 0 {
default_style()
} else {
style_fg_bg(palette(45), ansi(ANSI_BLACK))
};
if i == 5 {
push_clip(&mut a, rect(clip_x as u64 % 13, 0, clip_w as u64 % 13, 3));
push_clip(&mut b, rect(clip_x as u64 % 13, 0, clip_w as u64 % 13, 3));
}
if i == 9 {
commit(&mut a);
commit(&mut b);
}
if i == 12 {
pop_clip(&mut a);
pop_clip(&mut b);
}
put_str(&mut a, op % 13, (op >> 4) % 4, TGT_TEXTS[((op >> 1) % 6) as usize], st);
tgt_put_clusters(&mut b, op % 13, (op >> 4) % 4, TGT_TEXTS[((op >> 1) % 6) as usize], st);
if tgt_same_next(&a, &b) && verify_invariants(&a) {
{
i = i + 1;
continue;
};
} else {
break false;
}
}
};
assert!(ok);
Ok(())
}
rt::testing::check(|| {
(0..8).try_for_each(|seed| {
let (w, _) = rt::testing::case_words(seed, &[u64::MAX, u64::MAX, 256, 256]);
run(seed, rt::testing::case_bytes(&w[0..]), w[2] as u8, w[3] as u8)
})
});
}

#[test]
fn put_str_range_rejects_non_boundary_utf_8_endpoints_without_drawing_or_interning() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 1);
let st: Style = default_style();
let pool0: u64 = g.pool.bytes.len() as u64;
let spans0: u64 = g.pool.spans.len() as u64;
assert_eq!(put_str_range(&mut g, 2, 0, 4, "é", 1, 2, st), 2);
assert_eq!(put_str_range(&mut g, 2, 0, 4, "é", 0, 1, st), 2);
assert_eq!(put_str_range(&mut g, 2, 0, 4, "東", 0, 1, st), 2);
assert!(g.pool.bytes.len() as u64 == pool0 && g.pool.spans.len() as u64 == spans0);
assert_eq!(&*cell_text(&g, 2, 0), " ");
assert!(verify_invariants(&g));
// Valid multibyte slice: "a" (1) + "é" (2) + "東" (3) + "b" (1) -> bytes 1..6 = "é東" (width 3).
assert_eq!(put_str_range(&mut g, 1, 0, 6, "aé東b", 1, 6, st), 4);
assert_eq!(&*cell_text(&g, 1, 0), "é");
assert_eq!(&*cell_text(&g, 2, 0), "東");
assert_eq!(&*cell_text(&g, 4, 0), " ");
assert!(verify_invariants(&g));
Ok(())
});
}
