//! `pkg/terminal/split_scrollback_tests.blood`.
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
use crate::tests_scroll::*;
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
fn split_scrollback_starts_empty() {
rt::testing::check(|| {
let s = SplitScrollback::new();
assert_eq!(s.published_rows, 0);
assert_eq!(s.tail_column, 0);
assert_eq!(s.render_offset(6), 0);
assert_eq!(s.render_offset_for_viewport(10, 2), 0);
assert_eq!(s.render_offset_for_viewport(10, 0), 0);
assert_eq!(s.render_offset_for_viewport(0, 0), 0);
assert_eq!(s.render_offset_for_viewport(0, 1), 0);
assert_eq!(s.render_offset_for_viewport(1, 0), 0);
assert_eq!(s.render_offset_for_viewport(1, 1), 0);
Ok(())
});
}

#[test]
fn split_scrollback_reset_seeds_pinned_rows() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.reset(6);
assert_eq!(s.published_rows, 6);
assert_eq!(s.tail_column, 0);
assert_eq!(s.render_offset(6), 6);
assert_eq!(s.render_offset(0), 0);
s.publish_snapshot_rows(1, 1, 40, RowEnd::Continue);
assert_eq!(s.render_offset(6), 6);
assert_eq!(s.tail_column, 1);
s.reset(0);
assert_eq!(s.published_rows, 0);
assert_eq!(s.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_render_offset_preserves_growth_created_gap() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.reset(7);
s.note_viewport_scroll(5);
assert_eq!(s.render_offset(2), 2);
assert_eq!(s.render_offset(7), 2);
s.note_newline();
s.note_newline();
assert_eq!(s.render_offset(7), 4);
assert_eq!(s.render_offset_for_viewport(9, 2), 4);
assert_eq!(s.render_offset_for_viewport(5, 2), 3);
assert_eq!(s.render_offset_for_viewport(4, 0), 4);
assert_eq!(s.render_offset_for_viewport(3, 0), 3);
assert_eq!(s.render_offset_for_viewport(4, 4), 0);
assert_eq!(s.render_offset_for_viewport(10, 99), 0);
assert_eq!(s.render_offset_for_viewport(0, 0), 0);
assert_eq!(s.render_offset_for_viewport(0, 1), 0);
assert_eq!(s.render_offset_for_viewport(1, 0), 1);
assert_eq!(s.render_offset_for_viewport(1, 1), 0);
assert_eq!(s.render_offset_for_viewport(u32::MAX, 0), 4);
assert_eq!(s.render_offset_for_viewport(u32::MAX, u32::MAX), 0);
s.reset(u32::MAX);
assert_eq!(s.render_offset_for_viewport(u32::MAX, 0), u32::MAX);
assert_eq!(s.render_offset_for_viewport(u32::MAX, 1), u32::MAX - 1);
assert_eq!(s.render_offset_for_viewport(u32::MAX, u32::MAX), 0);
Ok(())
});
}

#[test]
fn split_scrollback_snapshot_rows_start_at_line_boundary_after_explicit_newline() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_snapshot_rows(1, 4, 20, RowEnd::Continue);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, 4);
s.note_newline();
s.publish_snapshot_rows(2, 8, 20, RowEnd::Newline);
assert_eq!(s.published_rows, 4);
assert_eq!(s.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_empty_snapshot_rows_with_newline_advance_from_empty() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_snapshot_rows(2, 0, 4, RowEnd::Newline);
assert_eq!(s.published_rows, 3);
assert_eq!(s.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_snapshot_rows_wrap_visible_columns() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_snapshot_rows(1, 6, 4, RowEnd::Newline);
assert_eq!(s.published_rows, 3);
assert_eq!(s.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_snapshot_rows_can_omit_trailing_newline() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_snapshot_rows(1, 6, 4, RowEnd::Continue);
assert_eq!(s.published_rows, 2);
assert_eq!(s.tail_column, 2);
Ok(())
});
}

#[test]
fn split_scrollback_tail_wraps_on_the_next_cell_not_on_exact_width() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_row(4, 4, RowEnd::Continue);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, 4);
s.publish_columns(1, 4);
assert_eq!(s.published_rows, 2);
assert_eq!(s.tail_column, 1);
let mut exact_nl = SplitScrollback::new();
exact_nl.publish_row(4, 4, RowEnd::Newline);
assert_eq!(exact_nl.published_rows, 2);
assert_eq!(exact_nl.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_widening_while_wrap_is_pending_continues_on_same_row() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_columns(4, 4);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, 4);
s.publish_columns(1, 8);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, 5);
Ok(())
});
}

#[test]
fn split_scrollback_entry_wrap_triggers_after_width_shrink() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_columns(6, 4);
assert_eq!(s.published_rows, 2);
assert_eq!(s.tail_column, 2);
s.publish_columns(1, 2);
assert_eq!(s.published_rows, 3);
assert_eq!(s.tail_column, 1);
Ok(())
});
}

#[test]
fn split_scrollback_oversized_tail_wraps_once_after_width_shrink() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_columns(6, 8);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, 6);
s.publish_columns(0, 2);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, 6);
s.publish_columns(1, 2);
assert_eq!(s.published_rows, 2);
assert_eq!(s.tail_column, 1);
Ok(())
});
}

#[test]
fn split_scrollback_zero_width_clamps_and_zero_columns_is_a_no_op() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_columns(0, 4);
assert_eq!(s.published_rows, 0);
assert_eq!(s.tail_column, 0);
s.publish_snapshot_rows(0, 4, 10, RowEnd::Newline);
assert_eq!(s.published_rows, 0);
assert_eq!(s.tail_column, 0);
s.publish_row(3, 0, RowEnd::Continue);
assert_eq!(s.published_rows, 3);
assert_eq!(s.tail_column, 1);
Ok(())
});
}

#[test]
fn split_scrollback_viewport_scroll_clamps_and_clears_tail_at_zero() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.reset(2);
s.publish_columns(3, 10);
s.note_viewport_scroll(1);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, 3);
s.note_viewport_scroll(5);
assert_eq!(s.published_rows, 0);
assert_eq!(s.tail_column, 0);
s.note_viewport_scroll(5);
assert_eq!(s.published_rows, 0);
assert_eq!(s.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_newline_from_empty_publishes_two_rows() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.note_newline();
assert_eq!(s.published_rows, 2);
assert_eq!(s.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_newline_clears_tail_and_saturates_at_u32_max() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_columns(3, 10);
s.note_newline();
assert_eq!(s.published_rows, 2);
assert_eq!(s.tail_column, 0);
s.reset(u32::MAX);
s.note_newline();
assert_eq!(s.published_rows, u32::MAX);
assert_eq!(s.tail_column, 0);
Ok(())
});
}

#[test]
fn split_scrollback_publishing_saturates_for_u32_max_inputs() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.reset(u32::MAX);
s.publish_columns(5, 2);
assert_eq!(s.published_rows, u32::MAX);
assert_eq!(s.tail_column, 1);
let mut big = SplitScrollback::new();
big.publish_columns(u32::MAX, 1);
assert_eq!(big.published_rows, u32::MAX);
assert_eq!(big.tail_column, 1);
let mut big_snap = SplitScrollback::new();
big_snap.publish_snapshot_rows(u32::MAX, 10, 4, RowEnd::Newline);
assert_eq!(big_snap.published_rows, u32::MAX);
assert_eq!(big_snap.tail_column, 0);
let mut big_zero_width = SplitScrollback::new();
big_zero_width.publish_snapshot_rows(3, u32::MAX, 0, RowEnd::Continue);
assert_eq!(big_zero_width.published_rows, u32::MAX);
assert_eq!(big_zero_width.tail_column, 1);
let mut max_all = SplitScrollback::new();
max_all.reset(u32::MAX);
max_all.publish_snapshot_rows(u32::MAX, u32::MAX, 0, RowEnd::Newline);
assert_eq!(max_all.published_rows, u32::MAX);
assert_eq!(max_all.tail_column, 0);
let mut near_max = SplitScrollback::new();
near_max.reset(u32::MAX - 3);
near_max.publish_snapshot_rows(3, 5, 4, RowEnd::Continue);
assert_eq!(near_max.published_rows, u32::MAX);
assert_eq!(near_max.tail_column, 1);
Ok(())
});
}

#[test]
fn split_scrollback_maximum_width_defers_wrapping() {
rt::testing::check(|| {
let mut s = SplitScrollback::new();
s.publish_columns(u32::MAX, u32::MAX);
assert_eq!(s.published_rows, 1);
assert_eq!(s.tail_column, u32::MAX);
s.publish_columns(1, u32::MAX);
assert_eq!(s.published_rows, 2);
assert_eq!(s.tail_column, 1);
Ok(())
});
}

#[test]
fn split_scrollback_snapshot_closed_form_matches_row_by_row_publishing() {
rt::testing::check(|| {
let seeds: &[u32] = &[0, u32::MAX - 3, u32::MAX];
let endings: &[RowEnd] = &[RowEnd::Continue, RowEnd::Newline];
let counts: &[u32] = &[0, 1, 2, 3, 5];
let cols_list: &[u32] = &[0, 1, 3, 4, 5, 8, 9];
let widths: &[u32] = &[0, 1, 4];
let initial_tails: &[u32] = &[0, 2, 4, 6];
for &seed in seeds.iter() {
for &ending in endings.iter() {
for &count in counts.iter() {
for &cols in cols_list.iter() {
for &width in widths.iter() {
for &init_tail in initial_tails.iter() {
let mut fast = SplitScrollback::new();
let mut slow = SplitScrollback::new();
fast.reset(seed);
slow.reset(seed);
if init_tail > 0 {
fast.publish_columns(init_tail, 8);
slow.publish_columns(init_tail, 8);
}
fast.publish_snapshot_rows(count, cols, width, ending);
let mut i: u32 = 0;
while i < count {
let row_end: RowEnd = if i + 1 < count {
RowEnd::Newline
} else {
ending
};
slow.publish_row(cols, width, row_end);
i += 1;
}
assert!(fast == slow);
}
}
}
}
}
}
Ok(())
});
}

pub(crate) fn split_ref_push_bytes(rows: &mut Vec<u32>, width: u32, text: &[u8]) {
for &b in text.iter() {
if rows.is_empty() {
rows.push(0);
}
let last_idx = rows.len() as u64 - 1;
if b == 10 || rows[last_idx as usize] == width {
rows.push(0);
}
if b != 10 {
let cur_idx = rows.len() as u64 - 1;
rows[cur_idx as usize] = rows[cur_idx as usize] + 1;
}
}
}

#[test]
fn split_scrollback_transition_model_follows_reference_terminal_tail() {
rt::testing::check(|| {
let width: u32 = 3;
let mut rng: Rng = rt::rand::seeded(0x5EED_C0DE_1234_5678);
for _ in 0u64..32 {
let mut s = SplitScrollback::new();
let mut rows: Vec<u32> = Vec::new();
for _ in 0u64..48 {
let ev = rng.next() % 6;
if ev == 0 {
s.reset(2);
rows.clear();
rows.push(0);
rows.push(0);
} else if ev == 1 {
s.note_viewport_scroll(2);
let removed = if rows.len() < 2 {
rows.len() as u64
} else {
2
};
let keep = rows.len() as u64 - removed;
let mut next: Vec<u32> = Vec::new();
for idx in 0..keep {
next.push(rows[(removed + idx) as usize]);
}
rows = next;
} else if ev == 2 {
s.note_newline();
split_ref_push_bytes(&mut rows, width, b"\n");
} else if ev == 3 {
s.publish_row(1, width, RowEnd::Continue);
split_ref_push_bytes(&mut rows, width, b"x");
} else if ev == 4 {
s.publish_row(3, width, RowEnd::Continue);
split_ref_push_bytes(&mut rows, width, b"xxx");
} else {
s.publish_snapshot_rows(2, 2, width, RowEnd::Newline);
split_ref_push_bytes(&mut rows, width, b"xx\nxx\n");
}
let expected_rows = rows.len() as u64 as u32;
let expected_tail: u32 = if rows.is_empty() {
0
} else {
rows[rows.len() - 1]
};
let expected_offset: u32 = if expected_rows < 2 {
expected_rows
} else {
2
};
assert_eq!(s.published_rows, expected_rows);
assert_eq!(s.tail_column, expected_tail);
assert_eq!(s.render_offset(2), expected_offset);
assert_eq!(s.render_offset_for_viewport(5, 3), expected_offset);
}
}
Ok(())
});
}

#[test]
fn split_footer_transition_helpers_match_renderer_sequences() {
rt::testing::check(|| {
let mut out = Bytes::with_capacity(64);
write_split_scroll_down(&mut out, 1);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[1T");
out.clear();
write_split_scroll_down(&mut out, 3);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[3T");
out.clear();
write_split_scroll_down(&mut out, 0);
assert_eq!(out.len() as u64, 0);
out.clear();
rt::push_bytes(&mut out, "pre".as_bytes());
write_split_scroll_down(&mut out, u32::MAX);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "pre\u{1b}[65535T");
out.clear();
write_split_linefeeds_at_bottom(&mut out, 2);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[65535H\n\n");
out.clear();
write_split_linefeeds_at_bottom(&mut out, 0);
assert_eq!(out.len() as u64, 0);
// Preserves existing buffer prefix and clamps line count to SPLIT_FOOTER_BOTTOM_ROW.
out.clear();
rt::push_bytes(&mut out, "pre".as_bytes());
write_split_linefeeds_at_bottom(&mut out, SPLIT_FOOTER_BOTTOM_ROW + 17);
assert_eq!(out.len() as u64, 3 + 8 + SPLIT_FOOTER_BOTTOM_ROW as u64);
assert_eq!((&out)[0], b'p');
assert_eq!((&out)[3], 27);
assert_eq!((&out)[10], b'H');
assert_eq!((&out)[11], 10);
assert_eq!((&out)[out.len() - 1], 10);
out.clear();
write_split_clear_line(&mut out);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[2K");
out.clear();
write_split_clear_row(&mut out, 5);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[5;1H\u{1b}[2K");
out.clear();
write_split_clear_row(&mut out, 0);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[1;1H\u{1b}[2K");
out.clear();
rt::push_bytes(&mut out, "pre".as_bytes());
write_split_clear_row(&mut out, u32::MAX);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "pre\u{1b}[65535;1H\u{1b}[2K");
out.clear();
write_split_viewport_scroll(&mut out, 4, 5, 1);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[1T");
out.clear();
write_split_viewport_scroll(&mut out, 7, 3, 2);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "\u{1b}[65535H\n\n");
out.clear();
write_split_viewport_scroll(&mut out, 3, 3, 2);
write_split_viewport_scroll(&mut out, 4, 5, 0);
assert_eq!(out.len() as u64, 0);
out.clear();
rt::push_bytes(&mut out, "prefix".as_bytes());
write_split_scroll_down(&mut out, 0);
write_split_linefeeds_at_bottom(&mut out, 0);
write_split_viewport_scroll(&mut out, 3, 3, 2);
write_split_viewport_scroll(&mut out, 4, 5, 0);
write_split_viewport_scroll(&mut out, 5, 4, 0);
assert_eq!(&*rt::text::from_utf8_lossy(&out), "prefix");
Ok(())
});
}
