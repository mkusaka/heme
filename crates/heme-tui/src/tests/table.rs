//! `pkg/tui/table_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_budget::*;
#[allow(unused_imports)]
use crate::tests_harness::*;
#[allow(unused_imports)]
use crate::tests_input_widget::*;
#[allow(unused_imports)]
use crate::tests_link::*;
#[allow(unused_imports)]
use crate::tests_paint::*;
#[allow(unused_imports)]
use crate::tests_r10::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_runtime::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum TableAction {
Pick,
}

pub(crate) fn test_event(code: u32, mods: u8, kind: u8, key: u32) -> heme_terminal::Event {
heme_terminal::Event::Key { code, mods, kind, key, us_key: None }
}

pub(crate) fn test_cols() -> Vec<TableCol> {
let mut cols: Vec<TableCol> = Vec::with_capacity(4);
cols.push(TableCol { title: Str::lit("PID"), width: Sizing::fixed(6), align: heme_ui_tokens::TextAlign::Start, sortable: true });
cols.push(TableCol { title: Str::lit("Name"), width: Sizing::Fill, align: heme_ui_tokens::TextAlign::End, sortable: true });
cols.push(TableCol { title: Str::lit("CPU"), width: Sizing::fixed(5), align: heme_ui_tokens::TextAlign::End, sortable: false });
cols
}

pub(crate) fn sort_is(sort: Option<TableSort>, col: u64, desc: bool) -> bool {
match sort {
Some(s) => s.col == col && s.desc == desc,
None => false,
}
}

pub(crate) fn test_text(d: &Decl, i: u64) -> Str {
let off: u64 = d.text_off[i as usize] as u64;
let len: u64 = d.text_len[i as usize] as u64;
Str::from(&d.text[off as usize..(off + len) as usize])
}

pub(crate) fn test_build(v: &mut View<TableAction>, st: TableState, cols: &Vec<TableCol>) {
v.col_keyed("root", Box::fill(), |v| {
table_header(v, "hdr", cols, st, 1);
for i in 0..3u64 {
rt::sure(table_row(v, i, i == 1, 1, |row| -> Result<_, std::convert::Infallible> {
let cell_fg: heme_ui_tokens::PackedColor = row.theme().text.foreground;
table_cell(row, "42", &TableCol { title: Str::lit("PID"), width: Sizing::fixed(6), align: heme_ui_tokens::TextAlign::Start, sortable: true }, cell_fg, 0);
let c1 = &cols[1];
table_cell(row, "blood", c1, cell_fg, 0);
Ok(())
}));
}
});
v.finish_build();
}

#[test]
fn tui_table_clamp_select_and_move() {
rt::testing::check(|| {
let mut st: TableState = TableState::new();
assert!(st.selected == 0 && st.offset == 0 && matches!(st.sort, None));
st.clamp(0, 5);
assert!(st.selected == 0 && st.offset == 0);
st.select(99, 10, 4);
assert!(st.selected == 9 && st.offset == 6);
assert!(!st.move_by(1, 10, 4));
assert!(st.selected == 9 && st.offset == 6);
assert!(st.move_by(-3, 10, 4));
assert!(st.selected == 6 && st.offset == 6);
assert!(st.move_by(-1, 10, 4));
assert!(st.selected == 5 && st.offset == 5);
assert!(st.move_by(-100, 10, 4));
assert!(st.selected == 0 && st.offset == 0);
assert!(!st.move_by(-1, 10, 4));
st.select(4, 10, 4);
assert!(st.selected == 4 && st.offset == 1);
st.select(7, 10, 4);
assert!(st.selected == 7 && st.offset == 4);
st.select(8, 10, 4);
assert!(st.selected == 8 && st.offset == 5);
assert!(st.move_by(20, 10, 4));
assert!(st.selected == 9 && st.offset == 6);
st.select(3, 0, 4);
assert!(st.selected == 0 && st.offset == 0);
assert!(!st.move_by(5, 0, 4));
st.select(0, 2, 10);
assert!(st.selected == 0 && st.offset == 0);
st.clamp(2, 10);
assert!(st.selected == 0 && st.offset == 0);
Ok(())
});
}

#[test]
fn tui_table_toggle_sort() {
rt::testing::check(|| {
let cols: Vec<TableCol> = test_cols();
let mut st: TableState = TableState::new();
assert!(matches!(st.sort, None));
// Column 2 (CPU) has sortable: false and is rejected.
assert!(!st.toggle_sort(&cols, 2));
assert!(!st.toggle_sort(&cols, 9));
assert!(matches!(st.sort, None));
assert!(st.toggle_sort(&cols, 1) && sort_is(st.sort, 1, true));
assert!(st.toggle_sort(&cols, 1) && sort_is(st.sort, 1, false));
assert!(st.toggle_sort(&cols, 0) && sort_is(st.sort, 0, true));
Ok(())
});
}

#[test]
fn tui_table_visible_bounds() {
rt::testing::check(|| {
let mut st: TableState = TableState::new();
let (e0f, e0e) = st.visible_bounds(0, 5);
assert!(e0f == 0 && e0e == 0);
let (z0f, z0e) = st.visible_bounds(5, 0);
assert!(z0f == 0 && z0e == 0);
let (b0f, b0e) = st.visible_bounds(10, 4);
assert!(b0f == 0 && b0e == 4);
st.select(7, 10, 4);
assert_eq!(st.offset, 4);
let (b1f, b1e) = st.visible_bounds(10, 4);
assert!(b1f == 4 && b1e == 8);
st.select(9, 10, 4);
assert_eq!(st.offset, 6);
let (b2f, b2e) = st.visible_bounds(10, 4);
assert!(b2f == 6 && b2e == 10);
st.select(0, 2, 10);
let (b3f, b3e) = st.visible_bounds(2, 10);
assert!(b3f == 0 && b3e == 2);
let far: TableState = TableState { selected: 0, offset: 999, sort: None };
let (ff, fe) = far.visible_bounds(10, 4);
assert!(ff == 10 && fe == 10);
Ok(())
});
}

#[test]
fn tui_table_handle_key_navigation() {
rt::testing::check(|| {
let mut st: TableState = TableState::new();
assert!(!st.handle_key(test_event(heme_terminal::KEY_DOWN, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_DOWN), 0, 5));
assert!(st.selected == 0 && st.offset == 0);
assert!(st.handle_key(test_event(heme_terminal::KEY_DOWN, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_DOWN), 20, 5));
assert!(st.selected == 1 && st.offset == 0);
assert!(st.handle_key(test_event(b'j' as u32, 0, heme_terminal::KEY_PRESS, b'j' as u32), 20, 5));
assert!(st.selected == 2 && st.offset == 0);
assert!(st.handle_key(test_event(b'k' as u32, 0, heme_terminal::KEY_PRESS, b'k' as u32), 20, 5));
assert!(st.selected == 1 && st.offset == 0);
assert!(st.handle_key(test_event(heme_terminal::KEY_UP, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_UP), 20, 5));
assert!(st.selected == 0 && st.offset == 0);
assert!(!st.handle_key(test_event(heme_terminal::KEY_UP, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_UP), 20, 5));
assert!(st.handle_key(test_event(heme_terminal::KEY_PAGE_DOWN, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_DOWN), 20, 5));
assert!(st.selected == 5 && st.offset == 1);
assert!(st.handle_key(test_event(b'd' as u32, heme_terminal::MOD_CTRL, heme_terminal::KEY_PRESS, b'd' as u32), 20, 5));
assert!(st.selected == 10 && st.offset == 6);
assert!(st.handle_key(test_event(heme_terminal::KEY_PAGE_UP, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_UP), 20, 5));
assert!(st.selected == 5 && st.offset == 5);
assert!(st.handle_key(test_event(b'u' as u32, heme_terminal::MOD_CTRL, heme_terminal::KEY_PRESS, b'u' as u32), 20, 5));
assert!(st.selected == 0 && st.offset == 0);
st.select(10, 20, 5);
assert!(st.handle_key(test_event(21, heme_terminal::MOD_CTRL, heme_terminal::KEY_PRESS, b'u' as u32), 20, 5));
assert!(st.selected == 5 && st.offset == 5);
assert!(st.handle_key(test_event(b'G' as u32, 0, heme_terminal::KEY_PRESS, b'g' as u32), 20, 5));
assert!(st.selected == 19 && st.offset == 15);
assert!(!st.handle_key(test_event(heme_terminal::KEY_PAGE_DOWN, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_DOWN), 20, 5));
assert!(st.selected == 19 && st.offset == 15);
assert!(st.handle_key(test_event(b'g' as u32, 0, heme_terminal::KEY_PRESS, b'g' as u32), 20, 5));
assert!(st.selected == 0 && st.offset == 0);
assert!(st.handle_key(test_event(heme_terminal::KEY_END, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_END), 20, 5));
assert!(st.selected == 19 && st.offset == 15);
assert!(st.handle_key(test_event(heme_terminal::KEY_HOME, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_HOME), 20, 5));
assert!(st.selected == 0 && st.offset == 0);
assert!(st.handle_key(test_event(b'g' as u32, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'g' as u32), 20, 5));
assert!(st.selected == 19 && st.offset == 15);
assert!(!st.handle_key(test_event(heme_terminal::KEY_DOWN, 0, heme_terminal::KEY_RELEASE, heme_terminal::KEY_DOWN), 20, 5));
assert!(st.selected == 19 && st.offset == 15);
assert!(!st.handle_key(test_event(b'd' as u32, heme_terminal::MOD_CTRL, heme_terminal::KEY_RELEASE, b'd' as u32), 20, 5));
assert!(st.selected == 19 && st.offset == 15);
assert!(!st.handle_key(heme_terminal::Event::None, 20, 5));
assert!(!st.handle_key(test_event(b'x' as u32, 0, heme_terminal::KEY_PRESS, b'x' as u32), 20, 5));
// Shift rejects k/j and Ctrl+U/Ctrl+D (including legacy uppercase K/J without MOD_SHIFT).
st.select(10, 20, 5);
assert!(!st.handle_key(test_event(b'k' as u32, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'k' as u32), 20, 5));
assert!(!st.handle_key(test_event(b'j' as u32, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'j' as u32), 20, 5));
assert!(!st.handle_key(test_event(b'K' as u32, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'k' as u32), 20, 5));
assert!(!st.handle_key(test_event(b'J' as u32, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'j' as u32), 20, 5));
assert!(!st.handle_key(test_event(b'K' as u32, 0, heme_terminal::KEY_PRESS, b'k' as u32), 20, 5));
assert!(!st.handle_key(test_event(b'J' as u32, 0, heme_terminal::KEY_PRESS, b'j' as u32), 20, 5));
assert!(!st.handle_key(test_event(b'u' as u32, heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'u' as u32), 20, 5));
assert!(!st.handle_key(test_event(b'd' as u32, heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'd' as u32), 20, 5));
assert!(!st.handle_key(test_event(heme_terminal::KEY_UP, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, heme_terminal::KEY_UP), 20, 5));
assert!(!st.handle_key(test_event(heme_terminal::KEY_DOWN, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, heme_terminal::KEY_DOWN), 20, 5));
assert!(!st.handle_key(test_event(heme_terminal::KEY_PAGE_UP, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_UP), 20, 5));
assert!(!st.handle_key(test_event(heme_terminal::KEY_PAGE_DOWN, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_DOWN), 20, 5));
assert!(!st.handle_key(test_event(heme_terminal::KEY_HOME, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, heme_terminal::KEY_HOME), 20, 5));
assert!(!st.handle_key(test_event(heme_terminal::KEY_END, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, heme_terminal::KEY_END), 20, 5));
assert_eq!(st.selected, 10);
Ok(())
});
}

#[test]
fn tui_table_header_row_cell_build() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let cols: Vec<TableCol> = test_cols();
let mut st: TableState = TableState::new();
assert!(st.toggle_sort(&cols, 1));
assert!(sort_is(st.sort, 1, true));
let mut v: View<TableAction> = View::<TableAction>::new(64, 80, 24, &pal);
test_build(&mut v, st, &cols);
assert_eq!(v.decl.len(), 18);
assert!(matches!(v.decl.kind[0], NodeKind::Col));
assert!(matches!(v.decl.kind[1], NodeKind::Row));
assert_eq!(v.decl.style[1].bg, pal.raised.raw());
assert!(matches!(v.decl.kind[2], NodeKind::Text));
assert_eq!(&*test_text(&v.decl, 2), "PID");
assert_eq!(v.decl.style[2].fg, pal.quiet.foreground.raw());
assert!((v.decl.style[2].attr & heme_ui_tokens::ATTR_BOLD) != 0);
assert!(matches!(v.decl.kind[3], NodeKind::Row) && v.decl.w[3] == Sizing::Fill);
assert_eq!(&*test_text(&v.decl, 4), "Name");
assert_eq!(v.decl.style[4].fg, pal.accent.foreground.raw());
assert!((v.decl.style[4].attr & heme_ui_tokens::ATTR_BOLD) != 0);
assert_eq!(&*test_text(&v.decl, 5), " ");
assert!(matches!(v.decl.kind[6], NodeKind::Box) && v.decl.min_w[6] == 1);
assert_eq!(&*test_text(&v.decl, 7), "↓");
assert_eq!(v.decl.style[7].fg, pal.accent.foreground.raw());
assert!((v.decl.style[7].attr & heme_ui_tokens::ATTR_BOLD) != 0);
assert_eq!(&*test_text(&v.decl, 8), "CPU");
assert_eq!(v.decl.style[8].fg, pal.quiet.foreground.raw());
assert!(v.decl.w[8] == Sizing::fixed(5));
assert!(matches!(v.decl.kind[9], NodeKind::Row));
assert!((v.decl.focus_flags[9] & FOCUS_CAN) != 0);
assert_eq!((v.decl.focus_flags[9] & FOCUS_SELECTED), 0);
assert!(matches!(v.decl.kind[12], NodeKind::Row));
assert!((v.decl.focus_flags[12] & FOCUS_CAN) != 0);
assert!((v.decl.focus_flags[12] & FOCUS_SELECTED) != 0);
assert!(matches!(v.decl.kind[15], NodeKind::Row));
assert_eq!((v.decl.focus_flags[15] & FOCUS_SELECTED), 0);
assert_eq!(v.decl.style[12].gap, 1);
assert!(matches!(v.decl.kind[10], NodeKind::Text));
assert_eq!(&*test_text(&v.decl, 10), "42");
assert!(v.decl.w[10] == Sizing::fixed(6));
assert_eq!((v.decl.style[10].flags & SFLAG_TEXT_RIGHT), 0);
assert_eq!(&*test_text(&v.decl, 11), "blood");
assert!(v.decl.w[11] == Sizing::Fill);
assert!((v.decl.style[11].flags & SFLAG_TEXT_RIGHT) != 0);
let mut asc: TableState = TableState::new();
assert!(asc.toggle_sort(&cols, 1));
assert!(asc.toggle_sort(&cols, 1));
assert!(sort_is(asc.sort, 1, false));
let mut v2: View<TableAction> = View::<TableAction>::new(32, 80, 24, &pal);
table_header(&mut v2, "hdr", &cols, asc, 1);
v2.finish_build();
assert_eq!(v2.decl.len(), 8);
assert_eq!(&*test_text(&v2.decl, 1), "PID");
assert!(matches!(v2.decl.kind[2], NodeKind::Row));
assert_eq!(&*test_text(&v2.decl, 3), "Name");
assert_eq!(&*test_text(&v2.decl, 6), "↑");
assert_eq!(&*test_text(&v2.decl, 7), "CPU");
// Even if sort points at non-sortable column 2, table_header neither arrows nor highlights it.
let unsort: TableState = TableState { selected: 0, offset: 0, sort: Some(TableSort { col: 2, desc: true }) };
let mut v3: View<TableAction> = View::<TableAction>::new(32, 80, 24, &pal);
table_header(&mut v3, "hdr", &cols, unsort, 1);
v3.finish_build();
assert_eq!(&*test_text(&v3.decl, 3), "CPU");
assert_eq!(v3.decl.style[3].fg, pal.quiet.foreground.raw());
Ok(())
});
}

#[test]
fn tui_table_resolve_widths_with_honors_width_method() {
rt::testing::check(|| {
let fam: Str = Str::lit("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}");
let u_w: u64 = heme_ui_tokens::str_width_with(&fam, heme_ui_tokens::WidthMethod::Unicode);
let wc_w: u64 = heme_ui_tokens::str_width_with(&fam, heme_ui_tokens::WidthMethod::Wcwidth);
assert!(u_w == 2 && wc_w == 8);
let cols: Vec<TableCol> = vec![TableCol { title: Str::lit("Icon"), width: Sizing::Hug, align: heme_ui_tokens::TextAlign::Start, sortable: true }, TableCol { title: fam.clone(), width: Sizing::Hug, align: heme_ui_tokens::TextAlign::Start, sortable: true }, TableCol { title: Str::lit("Fixed"), width: Sizing::fixed(3), align: heme_ui_tokens::TextAlign::Start, sortable: true }];
let rows: Vec<Vec<Str>> = vec![vec![fam.clone(), Str::lit("ok"), fam.clone()], vec![Str::lit("a"), Str::lit("b"), Str::lit("c")]];
let st: TableState = TableState { selected: 0, offset: 0, sort: Some(TableSort { col: 1, desc: true }) };
// Default Unicode: fam is 2 cols (col 0 keeps "Icon" = 4; sorted col 1 is 2 + 2 = 4).
let res_u: Vec<TableCol> = table_resolve_widths(&cols, &rows, st);
assert!(res_u[0].width == Sizing::fixed(4));
assert!(res_u[1].width == Sizing::fixed(4));
assert!(res_u[2].width == Sizing::fixed(3));
// Wcwidth (via View.width_method): widens Hug body cell to 8 and sorted Hug header to 10.
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let mut v: View<TableAction> = View::<TableAction>::new(32, 40, 4, &pal);
v.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
let res_wc: Vec<TableCol> = table_resolve_widths_with(&cols, &rows, st, v.width_method);
assert!(res_wc[0].width == Sizing::fixed(8));
assert!(res_wc[1].width == Sizing::fixed(10));
assert!(res_wc[2].width == Sizing::fixed(3));
v.col_keyed("root", Box::fill(), |v| {
table_header(v, "hdr", &res_wc, st, 1);
rt::sure(table_row(v, 0, false, 1, |rv| -> Result<_, std::convert::Infallible> {
let r0 = &rows[0];
table_cell(rv, &r0[0], &res_wc[0], pal.text.foreground, 0);
table_cell(rv, &r0[1], &res_wc[1], pal.text.foreground, 0);
table_cell(rv, &r0[2], &res_wc[2], pal.text.foreground, 0);
Ok(())
}));
});
v.finish_build();
let mut l: Laid = Laid::new(32);
l.width_method = v.width_method;
layout(&v.decl, 40, 4, &mut l);
// 0=root, 1=hdr, 2=col0("Icon"), 3=col1(Row: 4=title, 5=" ", 6=arrow Box, 7="↓"), 8=col2("Fixed"),
// 9=tr, 10=cell0, 11=cell1, 12=cell2.
assert!(l.rect[2].x == l.rect[10].x && l.rect[2].w == 8 && l.rect[10].w == 8);
assert!(l.rect[3].x == l.rect[11].x && l.rect[3].w == 10 && l.rect[11].w == 10);
assert!(l.rect[8].x == l.rect[12].x && l.rect[8].w == 3 && l.rect[12].w == 3);
Ok(())
});
}

#[test]
fn table_navigation_clamps_extreme_deltas_and_page_sizes() {
rt::testing::check(|| {
let mut st = TableState::new();
let rows = u64::MAX;
let last = rows - 1;
st.select(last, rows, 4);
assert_eq!(st.selected, last);
// i64.MIN moves back by exactly 2^63 without negating i64.MIN.
let min_mag = i64::MAX as u64 + 1;
assert!(st.move_by(i64::MIN, rows, 4));
assert_eq!(st.selected, last - min_mag);
assert!(st.move_by(i64::MIN, rows, 4));
assert!(st.selected == 0 && st.offset == 0);
// i64.MAX and u64.MAX view_rows clamp page steps cleanly without overflow.
assert!(st.move_by(i64::MAX, rows, 4));
assert_eq!(st.selected, i64::MAX as u64);
assert!(st.handle_key(test_event(heme_terminal::KEY_PAGE_UP, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_UP), rows, u64::MAX));
assert!(st.selected == 0 && st.offset == 0);
assert!(st.handle_key(test_event(b'd' as u32, heme_terminal::MOD_CTRL, heme_terminal::KEY_PRESS, b'd' as u32), rows, u64::MAX));
assert_eq!(st.selected, i64::MAX as u64);
assert!(st.handle_key(test_event(b'u' as u32, heme_terminal::MOD_CTRL, heme_terminal::KEY_PRESS, b'u' as u32), rows, u64::MAX));
assert!(st.selected == 0 && st.offset == 0);
assert!(st.handle_key(test_event(heme_terminal::KEY_PAGE_DOWN, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_DOWN), 20, u64::MAX));
assert!(st.selected == 19 && st.offset == 0);
// view_rows == 0 pages by 1; synthetic raw-code Ctrl+D (ev.key fallback) and Kitty Shift+G match.
st.select(0, 20, 5);
assert!(st.handle_key(test_event(heme_terminal::KEY_PAGE_DOWN, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_DOWN), 20, 0));
assert_eq!(st.selected, 1);
assert!(st.handle_key(test_event(heme_terminal::KEY_PAGE_UP, 0, heme_terminal::KEY_PRESS, heme_terminal::KEY_PAGE_UP), 20, 0));
assert_eq!(st.selected, 0);
assert!(st.handle_key(test_event(4, heme_terminal::MOD_CTRL, heme_terminal::KEY_PRESS, b'd' as u32), 20, 5));
assert_eq!(st.selected, 5);
assert!(st.handle_key(test_event(b'G' as u32, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'g' as u32), 20, 5));
assert_eq!(st.selected, 19);
// Unmodified and Shift-only Kitty associated text (e.g. CSI 103;1;285u) does not fall back to ev.key.
st.select(10, 20, 5);
assert!(!st.handle_key(test_event(285, 0, heme_terminal::KEY_PRESS, b'g' as u32), 20, 5));
assert_eq!(st.selected, 10);
assert!(!st.handle_key(test_event(284, heme_terminal::MOD_SHIFT, heme_terminal::KEY_PRESS, b'g' as u32), 20, 5));
assert_eq!(st.selected, 10);
Ok(())
});
}
