//! `pkg/terminal/grid_tests.blood`.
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

#[test]
fn generation_clear_leaves_neither_half_of_a_stale_wide_cell() {
rt::testing::check(|| {
let mut g = new_grid(6, 3);
put_str(&mut g, 1, 1, "東京", style_fg(rgb(10, 20, 30)));
commit(&mut g);
clear(&mut g);
put_str(&mut g, 2, 1, "x", default_style());
assert_eq!(&*cell_text(&g, 1, 1), " ");
assert_eq!(cell_width(&g, 3, 1), 1);
assert_eq!(cell(&g, 4, 1).b, BLANK_B);
clear(&mut g);
assert_eq!(&*cell_text(&g, 2, 1), " ");
assert!(verify_damage(&g));
Ok(())
});
}

/// `put_u64` pads with blanks in the same style, keeps every digit past a too-narrow `w`, and
/// allocates nothing doing it.
pub(crate) fn gt_put_u64(g: &mut Grid, st: Style) -> bool {
let _budget = AllocBudget::new(0);
let a: u64 = put_u64(g, 1, 0, 6, 42, st);
let b: u64 = put_u64(g, 0, 1, 2, 12345, st);
let c: u64 = put_u64(g, 0, 2, 3, 0, st);
a == 7 && b == 5 && c == 3
}

#[test]
fn put_u64_right_aligns_overflows_past_w_and_never_allocates() {
rt::testing::check(|| {
let mut g = new_grid(10, 3);
let st: Style = style_fg(rgb(10, 20, 30));
assert!(gt_put_u64(&mut g, st));
assert_eq!(cell(&g, 1, 0).b, cell(&g, 6, 0).b);
assert!(cell_text(&g, 1, 0) == " " && cell_text(&g, 4, 0) == " " && cell_text(&g, 5, 0) == "4" && cell_text(&g, 6, 0) == "2");
assert!(cell_text(&g, 0, 1) == "1" && cell_text(&g, 2, 1) == "3" && cell_text(&g, 4, 1) == "5");
assert!(cell_text(&g, 0, 2) == " " && cell_text(&g, 2, 2) == "0");
assert!(verify_damage(&g));
Ok(())
});
}

#[test]
fn adversarial_wide_cjk_emoji_and_combining_marks_at_right_margin_and_overwrites() {
rt::testing::check(|| {
let mut g: Grid = new_grid(5, 2);
let st: Style = style_fg(rgb(200, 100, 50));
// Wide char at right edge (col 4 of 5) blanks cell 4 instead of overflowing to row 1.
put_str(&mut g, 0, 0, "abcd東", st);
assert!(cell_text(&g, 3, 0) == "d" && cell_text(&g, 4, 0) == " " && cell_width(&g, 4, 0) == 1);
assert_eq!(&*cell_text(&g, 0, 1), " ");
assert!(verify_invariants(&g));
// Emoji at right margin via put_char blanks cell 4 too.
put_char(&mut g, 4, 0, rt::text::Char(0x1f980), st);
assert!(cell_text(&g, 4, 0) == " " && cell_width(&g, 4, 0) == 1);
assert!(verify_invariants(&g));
// Combining mark cluster at right edge is width 1, pooled, and survives compact_pool.
put_str(&mut g, 4, 0, "e\u{301}", st);
assert!(cell_text(&g, 4, 0) == "e\u{301}" && cell_width(&g, 4, 0) == 1);
compact_pool(&mut g);
assert_eq!(&*cell_text(&g, 4, 0), "e\u{301}");
// Overwrite right half of wide CJK with another wide emoji: blanks left orphan.
put_str(&mut g, 0, 1, "東京", st);
put_str(&mut g, 1, 1, "🦀", st);
assert!(cell_text(&g, 0, 1) == " " && cell_text(&g, 1, 1) == "🦀" && cell_width(&g, 2, 1) == 0 && cell_text(&g, 3, 1) == " ");
assert!(verify_invariants(&g));
// Saturating put_str_clipped does not overflow on u64::MAX max_cols.
let end_col: u64 = put_str_clipped(&mut g, 2, 0, 0xffff_ffff_ffff_ffff, "hi", st);
assert!(end_col == 4 && cell_text(&g, 2, 0) == "h" && cell_text(&g, 3, 0) == "i");
assert!(verify_invariants(&g));
Ok(())
});
}

#[test]
fn adversarial_0x0_and_1x1_grid_creation_drawing_diff_and_wide_char_split_resize() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 2);
put_str(&mut g, 0, 0, "東京", default_style());
set_cursor(&mut g, 3, 1, true);
let mut e: Encoder = new_encoder(true);
let mut out: Bytes = Bytes::with_capacity(256);
let _ = diff(&mut g, &mut e, &mut out);
// Shrink to 1x1: splits wide char at (0,0) -> blanked, cursor clamped to (0,0).
resize(&mut g, 1, 1);
assert!(g.cols == 1 && g.rows == 1 && g.cursor_col == 0 && g.cursor_row == 0);
assert!(cell_text(&g, 0, 0) == " " && cell_width(&g, 0, 0) == 1);
assert!(verify_invariants(&g));
put_str(&mut g, 0, 0, "🦀", default_style());
assert!(cell_text(&g, 0, 0) == " " && verify_invariants(&g));
let _ = diff(&mut g, &mut e, &mut out);
// Shrink to 0x0: draw, clear, diff, and resize back without trapping.
resize(&mut g, 0, 0);
assert!(g.cols == 0 && g.rows == 0 && g.cursor_col == 0 && g.cursor_row == 0);
assert!(verify_invariants(&g));
put_str(&mut g, 0, 0, "hello東", default_style());
fill_rect(&mut g, rect(0, 0, 4, 4), rt::text::Char(b'x' as u32), default_style());
clear(&mut g);
let _ = diff(&mut g, &mut e, &mut out);
// Also degenerate 0x3 and 3x0.
let mut g0: Grid = new_grid(0, 3);
assert!(verify_invariants(&g0));
clear(&mut g0);
let _ = diff(&mut g0, &mut e, &mut out);
let mut g1: Grid = new_grid(3, 0);
assert!(verify_invariants(&g1));
let _ = diff(&mut g1, &mut e, &mut out);
// Regrow from 0x0.
resize(&mut g, 3, 2);
put_str(&mut g, 0, 0, "ok", default_style());
assert!(cell_text(&g, 0, 0) == "o" && cell_text(&g, 1, 0) == "k" && verify_invariants(&g));
// Undercurled space is not counted as a plain blank by scroll matching.
let mut gs: Grid = new_grid(4, 2);
put_char(&mut gs, 0, 0, rt::text::Char(32), style_full(Color::Default, Color::Default, ATTR_UNDERCURL));
commit(&mut gs);
assert_eq!(ts_matches(&gs, 0, 0), 1);
Ok(())
});
}

#[test]
fn hyperlinked_space_is_not_treated_as_a_plain_blank_by_scroll_matching() {
rt::testing::check(|| {
let mut g: Grid = new_grid(16, 3);
let sid: u64 = link_slot(&mut g, "https://example.com");
let linked: u64 = BLANK_A | ((sid & LINK_MASK) << FLAGS_SHIFT);
// Put a linked space at col 0 (aligned with TS_SAMPLE = 8) on row 1 in front, and row 0 in next.
put_char(&mut g, 0, 1, rt::text::Char(b'x' as u32), default_style());
g.next_a[16] = linked;
commit(&mut g);
g.next_a[16] = BLANK_A;
g.next_a[0] = linked;
assert_eq!(ts_matches(&g, 0, 1), 1);
assert_eq!(ts_matches(&g, 0, 0), 0);
let (stay, above, below) = ts_matches_3(&g, 0, false, true);
assert!(stay == 0 && above == 0 && below == 1);
let rough: TsRough = ts_rough_row(&g, 0);
assert!(rough.up == TS_SAMPLE as i64 && rough.down == 0);
Ok(())
});
}

#[test]
fn off_clip_put_str_saturates_column_addition_at_u64_max() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 4);
assert_eq!(put_str(&mut g, 0xffff_ffff_ffff_ffff, 99, "abc", default_style()), 0xffff_ffff_ffff_ffff);
assert!(verify_invariants(&g));
Ok(())
});
}

#[test]
fn in_clip_unbounded_wide_put_str_saturates_to_u64_max_consistently_with_off_clip_while_put_str_clipped_stops_before_overfl() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 4);
let near_max: u64 = 0xffff_ffff_ffff_fffe;
// Unbounded wide cluster at u64::MAX - 1 saturates to u64::MAX both in-clip (row 0) and off-clip (row 99).
assert_eq!(put_str(&mut g, near_max, 0, "中", default_style()), 0xffff_ffff_ffff_ffff);
assert_eq!(put_str(&mut g, near_max, 99, "中", default_style()), 0xffff_ffff_ffff_ffff);
assert_eq!(put_str(&mut g, near_max, 0, "a中", default_style()), 0xffff_ffff_ffff_ffff);
assert_eq!(put_str(&mut g, 0xffff_ffff_ffff_ffff, 0, "中", default_style()), 0xffff_ffff_ffff_ffff);
// Clipped wide cluster stops before exceeding the hard limit.
assert_eq!(put_str_clipped(&mut g, 0, 0, 1, "中", default_style()), 0);
assert_eq!(put_str_clipped(&mut g, near_max, 0, 1, "中", default_style()), near_max);
assert!(verify_invariants(&g));
Ok(())
});
}

#[test]
fn p0_term_4_link_slot_wrap_clears_stale_link_bits_in_next_a_and_invalidates_front() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 1);
let s1: u64 = link_slot(&mut g, "https://example.com/first");
assert_eq!(s1, 1);
put_char(&mut g, 0, 0, rt::text::Char(b'a' as u32), default_style());
g.next_a[0] = g.next_a[0] | (s1 << FLAGS_SHIFT);
commit(&mut g);
// Fill remaining slots up to LINK_MASK (16383) directly, keeping next_a[0] pointing to slot 1.
while (g.links.len() as u64) < LINK_MASK {
g.links.push(Str::lit("x"));
}
assert_eq!(g.links.len() as u64, LINK_MASK);
let wrapped: u64 = link_slot(&mut g, "https://evil.example/new");
assert_eq!(wrapped, 1);
assert_eq!(cell_link(g.next_a[0]), 0);
assert_eq!(g.front_a[0], INVALID_CELL_A);
assert!(is_row_damaged(&g, 0));
Ok(())
});
}

#[test]
fn r4_new_grid_skips_blank_hash_on_zero_rows_clamps_to_grid_max_dim_and_guards_pool_str() {
rt::testing::check(|| {
// 1. Huge zero-row grids clamp to GRID_MAX_DIM and finish immediately without hashing columns.
let gz: Grid = new_grid(1_000_000_000, 0);
assert!(gz.cols == GRID_MAX_DIM && gz.rows == 0 && verify_invariants(&gz));
let gmax: Grid = new_grid(0xffff_ffff_ffff_ffff, 0);
assert!(gmax.cols == GRID_MAX_DIM && gmax.rows == 0 && verify_invariants(&gmax));
// 2. pool_str / pool_span guard empty, stale (post-compact), and out-of-bounds spans.
let ep: GraphemePool = new_pool();
assert!(pool_str(&ep, 0) == "" && pool_str(&ep, 99) == "");
let mut gp: Grid = new_grid(2, 1);
let g_id: u32 = pool_intern(&mut gp.pool, "e\u{0301}");
let idx: u32 = pooled_glyph_index(g_id);
assert_eq!(&*pool_str(&gp.pool, idx), "e\u{0301}");
compact_pool(&mut gp);
assert_eq!(&*pool_str(&gp.pool, idx), "");
let mut bad_p: GraphemePool = new_pool();
bad_p.spans.push((10u64 << 32) | 5);
assert_eq!(&*pool_str(&bad_p, 0), "");
// 3. new_grid, resize, and reset_clips clamp dimensions to GRID_MAX_DIM so the last cell is drawable.
let mut gw: Grid = new_grid(65536, 1);
assert!(gw.cols == GRID_MAX_DIM && gw.rows == 1 && gw.clip.w == 65535 && gw.clip.h == 1);
put_char(&mut gw, 65534, 0, rt::text::Char(b'Z' as u32), default_style());
assert_eq!(&*cell_text(&gw, 65534, 0), "Z");
push_clip(&mut gw, rect(0, 0, 1, 1));
reset_clips(&mut gw);
assert!(gw.clip.w == 65535 && gw.clip.h == 1);
let mut gr: Grid = new_grid(2, 1);
resize(&mut gr, 65536, 1);
assert!(gr.cols == GRID_MAX_DIM && gr.rows == 1 && gr.clip.w == 65535);
put_char(&mut gr, 65534, 0, rt::text::Char(b'Q' as u32), default_style());
assert_eq!(&*cell_text(&gr, 65534, 0), "Q");
Ok(())
});
}

pub(crate) fn gt_seed_raw(g: &mut Grid, col: u64, row: u64, a: u64, b: u64) {
let idx: u64 = row * g.cols + col;
g.next_a[idx as usize] = a;
g.next_b[idx as usize] = b;
mark_row_damaged(g, row);
}

#[test]
fn stale_pooled_glyph_emits_in_both_cell_text_and_write_cell_utf8() {
rt::testing::check(|| {
let mut g: Grid = new_grid(4, 1);
let stale0: u64 = heme_ui_tokens::cell_a((GLYPH_POOL_BIT | 0) as u64, 0, 1);
let stale5: u64 = heme_ui_tokens::cell_a((GLYPH_POOL_BIT | 5) as u64, 0, 1);
let stale_cont: u64 = pack_cell_a(GLYPH_POOL_BIT | 5, ATTR_NONE, 0);
let cont: u64 = pack_cell_a(0, ATTR_NONE, 0);
let lb: [u64; 2] = [BLANK_B, BLANK_B];
// Seed directly so put_lanes does not sanitize before cell_text/write_cell_utf8 run.
gt_seed_raw(&mut g, 0, 0, stale0, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&g, 0, 0).a)));
let mut out: Bytes = Bytes::with_capacity(16);
write_cell_utf8(&g, cell(&g, 0, 0).a, &mut out);
assert!(cell_text(&g, 0, 0) == "?" && out.len() == 1 && out[0] == 63);
let _ = pool_intern(&mut g.pool, "e\u{0301}");
gt_seed_raw(&mut g, 1, 0, stale5, BLANK_B);
assert!(is_pooled_glyph(unpack_glyph(cell(&g, 1, 0).a)));
out.clear();
write_cell_utf8(&g, cell(&g, 1, 0).a, &mut out);
assert!(cell_text(&g, 1, 0) == "?" && out.len() == 1 && out[0] == 63);
gt_seed_raw(&mut g, 2, 0, stale_cont, BLANK_B);
out.clear();
write_cell_utf8(&g, cell(&g, 2, 0).a, &mut out);
assert!(cell_text(&g, 2, 0) == "" && out.is_empty());
let w2: u64 = pack_cell_a(0x4eac, ATTR_NONE, 2);
assert_eq!(put_lanes(&mut g, 0, 2, &[w2, cont], &lb), 2);
out.clear();
write_cell_utf8(&g, cell(&g, 3, 0).a, &mut out);
assert!(cell_text(&g, 3, 0) == "" && out.is_empty());
Ok(())
});
}

#[test]
fn put_lanes_eagerly_sanitizes_stale_pooled_glyph_so_later_intern_cannot_alias() {
rt::testing::check(|| {
let mut g: Grid = new_grid(2, 1);
let stale0: u64 = heme_ui_tokens::cell_a((GLYPH_POOL_BIT | 0) as u64, 0, 1);
let cont: u64 = pack_cell_a(0, ATTR_NONE, 0);
assert_eq!(put_lanes(&mut g, 0, 0, &[stale0, cont], &[BLANK_B, BLANK_B]), 2);
assert!(!is_pooled_glyph(unpack_glyph(cell(&g, 0, 0).a)) && cell_text(&g, 0, 0) == "?");
let _ = pool_intern(&mut g.pool, "e\u{0301}");
assert_eq!(&*cell_text(&g, 0, 0), "?");
Ok(())
});
}

#[test]
fn pack_cell_a_and_pack_cell_a_flags_clamp_width_above_2_without_wrapping() {
rt::testing::check(|| {
let ws: [u8; 7] = [0, 1, 2, 3, 4, 5, 255];
let want: [u8; 7] = [0, 1, 2, 2, 2, 2, 2];
for i in 0..7u64 {
let a: u64 = pack_cell_a(b'A' as u32, ATTR_BOLD, ws[i as usize]);
assert_eq!(unpack_width(a), want[i as usize]);
assert!(unpack_glyph(a) == b'A' as u32 && unpack_attr(a) == ATTR_BOLD && unpack_flags(a) == 0);
let af: u64 = pack_cell_a_flags(b'B' as u32, ATTR_ITALIC, ws[i as usize], 0x123);
assert_eq!(unpack_width(af), want[i as usize]);
assert!(unpack_glyph(af) == b'B' as u32 && unpack_attr(af) == ATTR_ITALIC && unpack_flags(af) == 0x123);
}
Ok(())
});
}

/// Forwards sub-slices of a borrowed `str` parameter to `put_str`, `pool_intern`, and
/// `link_slot`, as a draw helper does for text it was handed and a range into it.
pub(crate) fn gt_draw_slices(g: &mut Grid, src: &str, at: u64, end: u64, col: u64, row: u64, link_at: u64, link_end: u64) -> (u64, u32, u32, u64) {
let end_col: u64 = put_str(g, col, row, &src[at as usize..end as usize], default_style());
let first: u32 = pool_intern(&mut g.pool, &src[at as usize..end as usize]);
let again: u32 = pool_intern(&mut g.pool, &src[at as usize..end as usize]);
let slot: u64 = link_slot(g, &src[link_at as usize..link_end as usize]);
(end_col, first, again, slot)
}

pub(crate) fn gt_pool_intern_hit(p: &mut GraphemePool, src: &str, at: u64, end: u64) -> u32 {
let _budget = AllocBudget::new(0);
pool_intern(p, &src[at as usize..end as usize])
}

#[test]
fn sub_slices_of_local_str_forward_through_a_helper_to_put_str_pool_intern_and_link_slot() {
rt::testing::check(|| {
let mut g: Grid = new_grid(8, 6);
let comb: Str = Str::lit("e\u{0301}");
let zwj: Str = Str::lit("👨\u{200d}👩\u{200d}👧");
let sun: Str = Str::lit("\u{2600}");
// Short inline locals (<= 23 bytes), each with padding around the cluster sub-slice.
let s_comb: Str = rt::str_concat("a", &rt::str_concat(&comb, "b"));
let s_zwj: Str = rt::str_concat("x", &rt::str_concat(&zwj, "y"));
let s_sun: Str = rt::str_concat("z", &rt::str_concat(&sun, "q"));
assert!(s_comb.len() <= 23 && s_zwj.len() <= 23 && s_sun.len() <= 23);
let (e1, c1, c2, l1) = gt_draw_slices(&mut g, &s_comb, 1, 1 + comb.len() as u64, 0, 0, 1, 1 + comb.len() as u64);
assert!(e1 == 1 && cell_text(&g, 0, 0) == comb && c1 == c2);
assert!(is_pooled_glyph(c1) && g.links[(l1 - 1) as usize] == comb);
let (e2, z1, z2, l2) = gt_draw_slices(&mut g, &s_zwj, 1, 1 + zwj.len() as u64, 1, 0, 1, 1 + zwj.len() as u64);
assert!(e2 == 3 && cell_text(&g, 1, 0) == zwj && z1 == z2);
assert!(is_pooled_glyph(z1) && g.links[(l2 - 1) as usize] == zwj);
let (e3, u1, u2, l3) = gt_draw_slices(&mut g, &s_sun, 1, 1 + sun.len() as u64, 3, 0, 1, 1 + sun.len() as u64);
assert!(e3 == 4 && cell_text(&g, 3, 0) == sun && u1 == u2);
assert!(is_pooled_glyph(u1) && g.links[(l3 - 1) as usize] == sun);
// Longer heap-backed locals (> 23 bytes) around the same clusters.
let l_comb: Str = rt::str_concat(&rt::str_concat("0123456789", &comb), "abcdefghijklmnop");
let l_zwj: Str = rt::str_concat(&rt::str_concat("0123456789", &zwj), "abcdefghij");
let l_sun: Str = rt::str_concat(&rt::str_concat("0123456789", &sun), "abcdefghijklmnop");
assert!(l_comb.len() > 23 && l_zwj.len() > 23 && l_sun.len() > 23);
let (e4, c3, _, l4) = gt_draw_slices(&mut g, &l_comb, 10, 10 + comb.len() as u64, 0, 1, 10, 10 + comb.len() as u64);
assert!(e4 == 1 && cell_text(&g, 0, 1) == comb && c3 == c1 && g.links[(l4 - 1) as usize] == comb);
let (e5, z3, _, l5) = gt_draw_slices(&mut g, &l_zwj, 10, 10 + zwj.len() as u64, 1, 1, 10, 10 + zwj.len() as u64);
assert!(e5 == 3 && cell_text(&g, 1, 1) == zwj && z3 == z1 && g.links[(l5 - 1) as usize] == zwj);
let (e6, u3, _, l6) = gt_draw_slices(&mut g, &l_sun, 10, 10 + sun.len() as u64, 3, 1, 10, 10 + sun.len() as u64);
assert!(e6 == 4 && cell_text(&g, 3, 1) == sun && u3 == u1 && g.links[(l6 - 1) as usize] == sun);
// Links sanitize control bytes dropped from a slice, for both short and long locals.
let s_link: Str = rt::str_concat("k\u{1b}", "https://e.co\u{07}");
let l_link: Str = rt::str_concat("0123456789", "k\u{1b}https://example.com/a\u{07}tail-0123456789");
assert!(s_link.len() <= 23 && l_link.len() > 23);
let (_, _, _, sl) = gt_draw_slices(&mut g, &s_link, 0, 1, 0, 2, 0, s_link.len() as u64);
assert_eq!(&*g.links[(sl - 1) as usize], "khttps://e.co");
let (_, _, _, ll) = gt_draw_slices(&mut g, &l_link, 10, 11, 0, 3, 10, l_link.len() as u64 - 15);
assert_eq!(&*g.links[(ll - 1) as usize], "khttps://example.com/a");
// Parameters that are themselves slices of a caller's local, sub-sliced again inside the
// helper: non-zero outer and inner offsets for both short inline and long heap-backed locals.
let s_outer: Str = rt::str_concat("xa", &rt::str_concat(&comb, "bq"));
let l_outer: Str = rt::str_concat(&rt::str_concat("0123456789a", &comb), "babcdefghij");
assert!(s_outer.len() <= 23 && l_outer.len() > 23);
let (e7, c4, c5, l7) = gt_draw_slices(&mut g, &s_comb[..s_comb.len()], 1, 1 + comb.len() as u64, 0, 4, 1, 1 + comb.len() as u64);
assert!(e7 == 1 && cell_text(&g, 0, 4) == comb && c4 == c5 && c4 == c1 && g.links[(l7 - 1) as usize] == comb);
let (e8, c6, c7, l8) = gt_draw_slices(&mut g, &s_outer[1..s_outer.len() - 1], 1, 1 + comb.len() as u64, 1, 4, 1, 1 + comb.len() as u64);
assert!(e8 == 2 && cell_text(&g, 1, 4) == comb && c6 == c7 && c6 == c1 && g.links[(l8 - 1) as usize] == comb);
let (e9, c8, c9, l9) = gt_draw_slices(&mut g, &l_comb[1..l_comb.len()], 9, 9 + comb.len() as u64, 2, 4, 9, 9 + comb.len() as u64);
assert!(e9 == 3 && cell_text(&g, 2, 4) == comb && c8 == c9 && c8 == c1 && g.links[(l9 - 1) as usize] == comb);
let (e10, c10, c11, l10) = gt_draw_slices(&mut g, &l_outer[1..l_outer.len() - 1], 10, 10 + comb.len() as u64, 3, 4, 10, 10 + comb.len() as u64);
assert!(e10 == 4 && cell_text(&g, 3, 4) == comb && c10 == c11 && c10 == c1 && g.links[(l10 - 1) as usize] == comb);
// Re-interning a slice-of-slice already in the pool is a zero-allocation hit.
assert_eq!(gt_pool_intern_hit(&mut g.pool, &s_outer[1..s_outer.len() - 1], 1, 1 + comb.len() as u64), c1);
assert_eq!(gt_pool_intern_hit(&mut g.pool, &l_outer[1..l_outer.len() - 1], 10, 10 + comb.len() as u64), c1);
// A >23-byte cluster wrapped in a heap-backed local re-interns from a slice-of-slice with no
// allocation (an accidental owned copy would trip the budget).
let fam: Str = Str::lit("👨\u{200d}👩\u{200d}👧\u{200d}👦");
assert!(fam.len() > 23);
let l_fam: Str = rt::str_concat(&rt::str_concat("0123456789", &fam), "abcdefghijklmnop");
assert!(l_fam.len() > 23);
let fam_id: u32 = pool_intern(&mut g.pool, &fam);
assert!(is_pooled_glyph(fam_id));
assert_eq!(gt_pool_intern_hit(&mut g.pool, &l_fam[1..l_fam.len() - 1], 9, 9 + fam.len() as u64), fam_id);
// put_str on a padded multi-cluster slice-of-slice reaches the cluster draw path with non-zero `at`.
let s_pad: Str = rt::str_concat("ab", &rt::str_concat(&comb, &rt::str_concat(&sun, "cd")));
assert!(s_pad.len() <= 23);
let pad1 = &s_pad[1..s_pad.len()];
let pad2 = &pad1[..pad1.len() - 1];
assert_eq!(put_str(&mut g, 4, 5, pad2, default_style()), 8);
assert!(cell_text(&g, 5, 5) == comb && cell_text(&g, 6, 5) == sun);
// Brand-new combining clusters exercise the copy_from_str miss path on slice-of-slice locals.
let new_o: Str = Str::lit("o\u{0308}");
let new_u: Str = Str::lit("u\u{0308}");
let s_new: Str = rt::str_concat("xa", &rt::str_concat(&new_o, "yq"));
let l_new: Str = rt::str_concat(&rt::str_concat("0123456789", &new_u), "abcdefghijklmnop");
assert!(s_new.len() <= 23 && l_new.len() > 23);
let s_new_outer = &s_new[1..s_new.len() - 1];
let spans0: u64 = g.pool.spans.len() as u64;
let miss_o: u32 = pool_intern(&mut g.pool, &s_new_outer[1..1 + new_o.len()]);
assert!(is_pooled_glyph(miss_o) && g.pool.spans.len() as u64 == spans0 + 1);
let miss_o2: u32 = pool_intern(&mut g.pool, &s_new_outer[1..1 + new_o.len()]);
assert!(miss_o2 == miss_o && g.pool.spans.len() as u64 == spans0 + 1);
let (e11, n1, n2, _) = gt_draw_slices(&mut g, s_new_outer, 1, 1 + new_o.len() as u64, 0, 5, 0, 1);
assert!(e11 == 1 && cell_text(&g, 0, 5) == new_o && n1 == n2 && n1 == miss_o);
let (e12, n3, n4, _) = gt_draw_slices(&mut g, &l_new[1..l_new.len() - 1], 9, 9 + new_u.len() as u64, 2, 5, 0, 1);
assert!(e12 == 3 && cell_text(&g, 2, 5) == new_u && n3 == n4);
assert!(verify_invariants(&g));
Ok(())
});
}

#[test]
fn pool_intern_spreads_bmp_pua_scalars_across_low_byte_hash_buckets() {
rt::testing::check(|| {
let mut p: GraphemePool = new_pool();
for i in 0..16u64 {
let sc: Str = rt::text::from_scalar((0xe000 + i) as u32);
assert!(is_pooled_glyph(pool_intern(&mut p, &sc)));
}
assert_eq!(p.hashes.len() as u64, 16);
let distinct: u64 = {
let (mut i, mut n): (u64, u64) = (0, 0);
loop {
if i >= 16 {
break n;
}
let low: u64 = p.hashes[i as usize] & 0xff;
let dup: bool = {
let mut j: u64 = 0;
loop {
if j >= i {
break false;
} else if (p.hashes[j as usize] & 0xff) == low {
break true;
} else {
{
j = j + 1;
continue;
};
}
}
};
{
(i, n) = (i + 1, if dup {
n
} else {
n + 1
});
continue;
};
}
};
assert!(distinct >= 4);
Ok(())
});
}

#[test]
fn output_row_hash_depends_on_glyph_and_style_but_not_paint_history() {
rt::testing::check(|| {
let mut g = new_grid(4, 2);
let blank = row_hash(&g, 0);
put_str(&mut g, 1, 0, "x", default_style());
let plain = row_hash(&g, 0);
put_str(&mut g, 1, 0, "x", style_fg(rgb(1, 2, 3)));
assert!(row_hash(&g, 0) != plain);
assert!(plain != blank);
assert_eq!(row_hash(&g, 1), blank);
clear(&mut g);
put_str(&mut g, 1, 0, "x", default_style());
assert_eq!(row_hash(&g, 0), plain);
Ok(())
});
}

/// Swapping two cells changes the row hash wherever they sit (each of the four hash chains and
/// the tail past the last whole four).
#[test]
fn a_blank_row_hashes_to_the_blank_hash_at_every_width_and_cells_are_hashed_in_place() {
rt::testing::check(|| {
for cols in 1u64..10 {
let g = new_grid(cols, 1);
assert_eq!(row_hash(&g, 0), blank_hash(cols));
assert!(blank_hash(cols) != blank_hash(cols + 1));
}
for i in 0u64..8 {
let mut g = new_grid(9, 2);
put_str(&mut g, i, 0, "ab", default_style());
put_str(&mut g, i, 1, "ba", default_style());
assert!(row_hash(&g, 0) != row_hash(&g, 1));
assert!(row_hash(&g, 0) != blank_hash(9));
}
Ok(())
});
}

pub(crate) fn is_kitty_placeholder_zero_alloc(pool: &GraphemePool, a: u64) -> bool {
let _budget = AllocBudget::new(0);
is_kitty_placeholder(pool, a)
}

#[test]
fn is_kitty_placeholder_checks_width_diacritic_bounds_stale_pool_indices_and_zero_alloc() {
rt::testing::check(|| {
let ph = heme_ui_tokens::KITTY_PLACEHOLDER;
assert!(heme_ui_tokens::kitty_diacritic_index(0xA8E5) == Some(255));
assert!(heme_ui_tokens::kitty_diacritic_index(0xA8E6) == Some(256));
let mut pool = new_pool();
let empty = new_pool();
// Direct scalar: only U+10EEEE at width 1 is accepted.
assert!(is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(ph, ATTR_NONE, 1)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(ph, ATTR_NONE, 0)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(ph, ATTR_NONE, 2)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(ph, ATTR_NONE, 0) | (3u64 << WIDTH_SHIFT)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, INVALID_CELL_A));
for &cp in [0u32, 0x41u32, ph - 1, ph + 1].iter() {
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(cp, ATTR_NONE, 1)));
}
// Pooled clusters: 0..=3 official diacritics with 3rd (MSB) index <= 255.
let p_bare = pool_intern(&mut pool, "\u{10EEEE}");
let p_one = pool_intern(&mut pool, "\u{10EEEE}\u{0305}");
let p_two = pool_intern(&mut pool, "\u{10EEEE}\u{0305}\u{1D244}");
let p_msb_ok = pool_intern(&mut pool, "\u{10EEEE}\u{0305}\u{0305}\u{A8E5}");
for &gl in [p_bare, p_one, p_two, p_msb_ok].iter() {
assert!(is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(gl, ATTR_NONE, 1)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(gl, ATTR_NONE, 0)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(gl, ATTR_NONE, 2)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(gl, ATTR_NONE, 0) | (3u64 << WIDTH_SHIFT)));
}
let p_msb_hi = pool_intern(&mut pool, "\u{10EEEE}\u{0305}\u{0305}\u{A8E6}");
let p_four = pool_intern(&mut pool, "\u{10EEEE}\u{0305}\u{0305}\u{0305}\u{0305}");
let p_bad_mark = pool_intern(&mut pool, "\u{10EEEE}\u{0301}");
let p_other = pool_intern(&mut pool, "e\u{0305}");
for &gl in [p_msb_hi, p_four, p_bad_mark, p_other].iter() {
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(gl, ATTR_NONE, 1)));
}
// Stale and out-of-range pool indices return false.
let oob = GLYPH_POOL_BIT | pool_len(&pool) as u32;
let max_idx = GLYPH_POOL_BIT | GLYPH_POOL_INDEX_MASK;
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(oob, ATTR_NONE, 1)));
assert!(!is_kitty_placeholder_zero_alloc(&pool, pack_cell_a(max_idx, ATTR_NONE, 1)));
assert!(!is_kitty_placeholder_zero_alloc(&empty, pack_cell_a(p_two, ATTR_NONE, 1)));
Ok(())
});
}
