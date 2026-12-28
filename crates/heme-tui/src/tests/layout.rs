//! `pkg/tui/layout_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_focus::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum LayoutTestMsg {
Go,
}

pub(crate) fn test_pal() -> Theme {
Theme::from(heme_ui_tokens::Theme::Dark, heme_terminal::ColorDepth::Truecolor)
}

pub(crate) fn test_box(v: &mut View<LayoutTestMsg>, key: &str, w: Sizing, h: Sizing) {
v.box_keyed(key, Box { width: w, height: h, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
}

#[test]
fn tui_layout_three_way_fill_sums_to_ten_columns() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 10, 1, &pal);
v.row_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
test_box(v, "a", Sizing::Fill, Sizing::fixed(1));
test_box(v, "b", Sizing::Fill, Sizing::fixed(1));
test_box(v, "c", Sizing::Fill, Sizing::fixed(1));
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 10, 1, &mut l);
let ri: u32 = v.decl.find(Id::root().child("root"));
let ai: u32 = v.decl.find(Id::root().child("root").child("a"));
let bi: u32 = v.decl.find(Id::root().child("root").child("b"));
let ci: u32 = v.decl.find(Id::root().child("root").child("c"));
assert!(ri != NO_NODE && ai != NO_NODE && bi != NO_NODE && ci != NO_NODE);
let riu: u64 = ri as u64;
let aiu: u64 = ai as u64;
let biu: u64 = bi as u64;
let ciu: u64 = ci as u64;
assert!(l.rect[riu as usize].w == 10 && l.rect[riu as usize].h == 1);
assert!(l.rect[aiu as usize].w == 4 && l.rect[biu as usize].w == 3 && l.rect[ciu as usize].w == 3);
assert_eq!(l.rect[aiu as usize].w as u64 + l.rect[biu as usize].w as u64 + l.rect[ciu as usize].w as u64, 10);
assert!(l.rect[aiu as usize].x == 0 && l.rect[biu as usize].x == 4 && l.rect[ciu as usize].x == 7);
Ok(())
});
}

#[test]
fn tui_layout_cells_fill_gap_border_and_pad_x() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 20, 4, &pal);
v.row_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 1, border: Border::Single, padding: Insets::x(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| {
test_box(v, "a", Sizing::fixed(4), Sizing::fixed(1));
test_box(v, "b", Sizing::Fill, Sizing::fixed(1));
test_box(v, "c", Sizing::fixed(2), Sizing::fixed(1));
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 20, 4, &mut l);
let ri: u32 = v.decl.find(Id::root().child("root"));
let ai: u32 = v.decl.find(Id::root().child("root").child("a"));
let bi: u32 = v.decl.find(Id::root().child("root").child("b"));
let ci: u32 = v.decl.find(Id::root().child("root").child("c"));
assert!(ri != NO_NODE && ai != NO_NODE && bi != NO_NODE && ci != NO_NODE);
let riu: u64 = ri as u64;
let aiu: u64 = ai as u64;
let biu: u64 = bi as u64;
let ciu: u64 = ci as u64;
assert!(l.rect[riu as usize].x == 0 && l.rect[riu as usize].y == 0 && l.rect[riu as usize].w == 20 && l.rect[riu as usize].h == 4);
let inner: heme_ui_tokens::Area = l.inner[riu as usize];
assert!(inner.x == 2 && inner.y == 1 && inner.w == 16 && inner.h == 2);
assert!(l.rect[aiu as usize].x == 2 && l.rect[aiu as usize].w == 4);
assert!(l.rect[biu as usize].x == 7 && l.rect[biu as usize].w == 8);
assert!(l.rect[ciu as usize].x == 16 && l.rect[ciu as usize].w == 2);
assert!(l.rect[aiu as usize].y == 1 && l.rect[aiu as usize].h == 1);
Ok(())
});
}

#[test]
fn tui_layout_pct_min_and_max_constraints() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 20, 1, &pal);
v.row_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.box_keyed("p", Box { width: Sizing::percent(25), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v.box_keyed("mx", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), max_width: 4, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v.box_keyed("mn", Box { width: Sizing::fixed(2), height: Sizing::fixed(1), min_width: 6, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 20, 1, &mut l);
let pi: u32 = v.decl.find(Id::root().child("root").child("p"));
let mxi: u32 = v.decl.find(Id::root().child("root").child("mx"));
let mni: u32 = v.decl.find(Id::root().child("root").child("mn"));
assert!(pi != NO_NODE && mxi != NO_NODE && mni != NO_NODE);
let piu: u64 = pi as u64;
let mxiu: u64 = mxi as u64;
let mniu: u64 = mni as u64;
assert_eq!(l.rect[piu as usize].w, 5);
assert!(l.rect[mxiu as usize].w == 4 && l.pref_w[mxiu as usize] == 4);
assert!(l.rect[mniu as usize].w == 6 && l.pref_w[mniu as usize] == 6);
assert!(l.rect[piu as usize].x == 0 && l.rect[mxiu as usize].x == 5 && l.rect[mniu as usize].x == 9);
Ok(())
});
}

#[test]
fn tui_layout_zero_and_one_cell_viewports_never_underflow() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 8, 4, &pal);
v.row_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 1, border: Border::Single, padding: Insets::x(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| {
test_box(v, "a", Sizing::fixed(4), Sizing::fixed(1));
test_box(v, "b", Sizing::Fill, Sizing::fixed(1));
test_box(v, "c", Sizing::fixed(4), Sizing::fixed(1));
});
v.finish_build();
let ri: u32 = v.decl.find(Id::root().child("root"));
let ai: u32 = v.decl.find(Id::root().child("root").child("a"));
let bi: u32 = v.decl.find(Id::root().child("root").child("b"));
let ci: u32 = v.decl.find(Id::root().child("root").child("c"));
assert!(ri != NO_NODE && ai != NO_NODE && bi != NO_NODE && ci != NO_NODE);
let riu: u64 = ri as u64;
let aiu: u64 = ai as u64;
let biu: u64 = bi as u64;
let ciu: u64 = ci as u64;
let mut l: Laid = Laid::new(32);
layout(&v.decl, 0, 0, &mut l);
assert!(l.rect[riu as usize].w == 0 && l.rect[riu as usize].h == 0);
assert!(l.inner[riu as usize].w == 0 && l.inner[riu as usize].h == 0);
assert!(l.rect[aiu as usize].w == 0 && l.rect[biu as usize].w == 0 && l.rect[ciu as usize].w == 0);
layout(&v.decl, 1, 1, &mut l);
assert!(l.rect[riu as usize].w == 1 && l.rect[riu as usize].h == 1);
assert!(l.rect[aiu as usize].w == 0 && l.rect[biu as usize].w == 0 && l.rect[ciu as usize].w == 0);
assert!(l.rect[aiu as usize].h == 0 && l.rect[biu as usize].h == 0 && l.rect[ciu as usize].h == 0);
assert!((l.rect[riu as usize].w as u64) <= 1);
Ok(())
});
}

#[test]
fn tui_layout_justify_center_and_between() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 10, 2, &pal);
v.row_keyed("center", Box { width: Sizing::Fill, height: Sizing::Fill, justify: Justify::Center, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
test_box(v, "a", Sizing::fixed(2), Sizing::fixed(1));
test_box(v, "b", Sizing::fixed(2), Sizing::fixed(1));
});
v.row_keyed("between", Box { width: Sizing::Fill, height: Sizing::Fill, justify: Justify::SpaceBetween, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
test_box(v, "c", Sizing::fixed(2), Sizing::fixed(1));
test_box(v, "d", Sizing::fixed(2), Sizing::fixed(1));
});
v.finish_build();
// Two roots each receive the full viewport; give the second root its own view.
let mut l: Laid = Laid::new(32);
layout(&v.decl, 10, 2, &mut l);
let ac: u32 = v.decl.find(Id::root().child("center").child("a"));
let bc: u32 = v.decl.find(Id::root().child("center").child("b"));
assert!(ac != NO_NODE && bc != NO_NODE);
assert!(l.rect[ac as u64 as usize].x == 3 && l.rect[bc as u64 as usize].x == 5);
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 10, 1, &pal);
v2.row_keyed("between", Box { width: Sizing::Fill, height: Sizing::Fill, justify: Justify::SpaceBetween, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
test_box(v2, "c", Sizing::fixed(2), Sizing::fixed(1));
test_box(v2, "d", Sizing::fixed(2), Sizing::fixed(1));
});
v2.finish_build();
let mut l2: Laid = Laid::new(32);
layout(&v2.decl, 10, 1, &mut l2);
let cc: u32 = v2.decl.find(Id::root().child("between").child("c"));
let dc: u32 = v2.decl.find(Id::root().child("between").child("d"));
assert!(cc != NO_NODE && dc != NO_NODE);
assert!(l2.rect[cc as u64 as usize].x == 0 && l2.rect[dc as u64 as usize].x == 8);
Ok(())
});
}

#[test]
fn tui_layout_align_end_and_center() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 10, 6, &pal);
v.row_keyed("endrow", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::End, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| test_box(v, "a", Sizing::fixed(2), Sizing::fixed(2)));
v.row_keyed("centerrow", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Center, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| test_box(v, "b", Sizing::fixed(2), Sizing::fixed(2)));
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 10, 6, &mut l);
let ae: u32 = v.decl.find(Id::root().child("endrow").child("a"));
let bc: u32 = v.decl.find(Id::root().child("centerrow").child("b"));
assert!(ae != NO_NODE && bc != NO_NODE);
assert_eq!(l.rect[ae as u64 as usize].y, 4);
assert_eq!(l.rect[bc as u64 as usize].y, 2);
// Horizontal cross alignment on a column.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 10, 3, &pal);
v2.col_keyed("centercol", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Center, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| test_box(v2, "x", Sizing::fixed(4), Sizing::fixed(1)));
v2.col_keyed("endcol", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::End, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| test_box(v2, "y", Sizing::fixed(4), Sizing::fixed(1)));
v2.finish_build();
let mut l2: Laid = Laid::new(32);
layout(&v2.decl, 10, 3, &mut l2);
let xc: u32 = v2.decl.find(Id::root().child("centercol").child("x"));
let ye: u32 = v2.decl.find(Id::root().child("endcol").child("y"));
assert!(xc != NO_NODE && ye != NO_NODE);
assert_eq!(l2.rect[xc as u64 as usize].x, 3);
assert_eq!(l2.rect[ye as u64 as usize].x, 6);
Ok(())
});
}

#[test]
fn tui_layout_wrapped_text_height_in_col_and_crlf_lines() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 10, 8, &pal);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("aaaa bbbb cccc", TextOptions { wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.text("ab\r\ncd", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 10, 8, &mut l);
let ri: u32 = v.decl.find(Id::root().child("root"));
assert!(ri != NO_NODE);
let riu: u64 = ri as u64;
let ti: u64 = v.decl.first_child[riu as usize] as u64;
let ni: u64 = v.decl.next_sibling[ti as usize] as u64;
assert!(matches!(v.decl.kind[ti as usize], NodeKind::Text) && matches!(v.decl.kind[ni as usize], NodeKind::Text));
assert!(l.pref_w[ti as usize] == 14 && l.pref_h[ti as usize] == 1);
assert!(l.rect[ti as usize].w == 10 && l.rect[ti as usize].h == 2);
assert!(l.pref_w[ni as usize] == 2 && l.pref_h[ni as usize] == 2);
assert!(l.rect[ni as usize].x == 0 && l.rect[ni as usize].y == 2 && l.rect[ni as usize].h == 2);
Ok(())
});
}

#[test]
fn tui_layout_scroll_content_height_exceeds_viewport_and_hit_offsets() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 10, 4, &pal);
v.scroll("list", Scroll { width: Sizing::Fill, height: Sizing::Fill, gap: 1, focusable: true, offset_y: 3, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
test_box(v, "s0", Sizing::Fill, Sizing::fixed(2));
test_box(v, "s1", Sizing::Fill, Sizing::fixed(2));
test_box(v, "s2", Sizing::Fill, Sizing::fixed(2));
test_box(v, "s3", Sizing::Fill, Sizing::fixed(2));
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 10, 4, &mut l);
let li: u32 = v.decl.find(Id::root().child("list"));
let s0: u32 = v.decl.find(Id::root().child("list").child("s0"));
let s1: u32 = v.decl.find(Id::root().child("list").child("s1"));
let s3: u32 = v.decl.find(Id::root().child("list").child("s3"));
assert!(li != NO_NODE && s0 != NO_NODE && s1 != NO_NODE && s3 != NO_NODE);
let liu: u64 = li as u64;
assert!(l.rect[liu as usize].h == 4 && l.inner[liu as usize].h == 4);
assert!(l.content_h[liu as usize] == 11 && l.content_h[liu as usize] > l.inner[liu as usize].h as u64);
assert!(l.rect[s0 as u64 as usize].y == 0 && l.rect[s1 as u64 as usize].y == 3 && l.rect[s3 as u64 as usize].y == 9);
assert_eq!(l.rect[s3 as u64 as usize].h, 2);
// With offset_y = 3, clicking the first viewport row addresses scroll content row 3 (s1).
let hit: Option<Hit> = hit_test(&v.decl, &l, 0, 0);
match hit {
Some(h) => {
assert!(h.node == s1 && h.id == Id::root().child("list").child("s1"));
assert!(h.local_y == 0 && h.local_x == 0);
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn tui_layout_overlay_centering_z_order_and_backdrop() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(48, 20, 10, &pal);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("base", "BASE", LayoutTestMsg::Go, ButtonOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
v.overlay("m1", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(3), border: Border::Rounded, padding: Insets::x(1), backdrop: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.button("one", "ONE", LayoutTestMsg::Go, ButtonOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
v.overlay("m2", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(3), border: Border::Rounded, padding: Insets::x(1), backdrop: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.button("two", "TWO", LayoutTestMsg::Go, ButtonOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
v.finish_build();
let mut l: Laid = Laid::new(48);
layout(&v.decl, 20, 10, &mut l);
let m1i: u32 = v.decl.find(Id::root().child("m1"));
let m2i: u32 = v.decl.find(Id::root().child("m2"));
let twoi: u32 = v.decl.find(Id::root().child("m2").child("two"));
let basei: u32 = v.decl.find(Id::root().child("root").child("base"));
assert!(m1i != NO_NODE && m2i != NO_NODE && twoi != NO_NODE && basei != NO_NODE);
assert_eq!(l.overlays.len() as u64, 2);
assert!(l.rect[m1i as u64 as usize].x == 7 && l.rect[m1i as u64 as usize].y == 3);
assert!(l.rect[m1i as u64 as usize].w == 6 && l.rect[m1i as u64 as usize].h == 3);
assert!(l.rect[m2i as u64 as usize].x == 7 && l.rect[m2i as u64 as usize].y == 3);
assert!(l.rect[twoi as u64 as usize].x == 9 && l.rect[twoi as u64 as usize].y == 4);
// Last-declared overlay wins at the shared child cell.
let hit: Option<Hit> = hit_test(&v.decl, &l, 9, 4);
match hit {
Some(h) => {
assert!(h.node == twoi && h.id == Id::root().child("m2").child("two"));
},
None => { assert!(false); },
}
// Overlay chrome/padding falls back to the overlay node itself.
let phit: Option<Hit> = hit_test(&v.decl, &l, 7, 3);
match phit {
Some(h) => { assert_eq!(h.node, m2i); },
None => { assert!(false); },
}
// No backdrop: clicking outside the overlay hits the base button.
let bhit: Option<Hit> = hit_test(&v.decl, &l, 0, 0);
match bhit {
Some(h) => { assert_eq!(h.node, basei); },
None => { assert!(false); },
}
// With backdrop enabled, clicking outside the overlay rect is blocked.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(48, 20, 10, &pal);
v2.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| v2.button("base", "BASE", LayoutTestMsg::Go, ButtonOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
v2.overlay("dlg", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(3), border: Border::Rounded, padding: Insets::x(1), background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v2| v2.button("ok", "OK", LayoutTestMsg::Go, ButtonOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
v2.finish_build();
let mut l2: Laid = Laid::new(48);
layout(&v2.decl, 20, 10, &mut l2);
let blocked: Option<Hit> = hit_test(&v2.decl, &l2, 0, 0);
assert!(matches!(blocked, None));
let inside: Option<Hit> = hit_test(&v2.decl, &l2, 9, 4);
match inside {
Some(h) => { { assert!(h.id == Id::root().child("dlg").child("ok")); }; Ok(()) },
None => { { assert!(false); }; Ok(()) },
}
});
}

pub(crate) fn test_warm_loop(d: &Decl, l: &mut Laid, cols: u16, rows: u16) {
let _budget = AllocBudget::new(0);
for _k in 0..50u64 {
layout(d, cols, rows, l);
}
}

#[test]
fn tui_layout_warm_frames_do_zero_heap_allocations() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(64, 40, 12, &pal);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 1, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row_keyed("bar", Box { width: Sizing::Fill, gap: 1, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("hello world", TextOptions { wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.button("go", "Go", LayoutTestMsg::Go, ButtonOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.spacer(Sizing::Fill, Sizing::fixed(1));
});
v.rich(TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("ab", Style { foreground: Color { raw: 0 }, background: Color { raw: 0 }, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("cd", Style { foreground: Color { raw: 0 }, background: Color { raw: 0 }, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.badge("NEW", Style { foreground: Color { raw: 0 }, background: Color { raw: 0 }, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.progress(ProgressOptions { permille: 500, foreground: Color { raw: 0 }, background: Color { raw: 0 }, track_color: Color { raw: 0 }, width: Sizing::Fill, attributes: 0 });
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(3), gap: 1, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.text("one", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("two", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
});
v.overlay("modal", Overlay { width: Sizing::fixed(8), height: Sizing::fixed(3), border: Border::Rounded, padding: Insets::x(1), background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("hi", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.finish_build();
assert!(v.decl.len() >= 10);
let mut l: Laid = Laid::new(64);
layout(&v.decl, 40, 12, &mut l);
let first_nodes: u64 = l.rect.len() as u64;
assert!(first_nodes == v.decl.len() && l.overlays.len() == 1);
let root_i: u32 = v.decl.find(Id::root().child("root"));
assert!(root_i != NO_NODE && l.rect[root_i as u64 as usize].w == 40);
test_warm_loop(&v.decl, &mut l, 40, 12);
assert!(l.rect.len() as u64 == first_nodes && l.overlays.len() == 1);
Ok(())
});
}

#[test]
fn tui_layout_fill_min_max_freeze_and_largest_remainder() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 10, 1, &pal);
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.box_keyed("a", Box { width: Sizing::Fill, height: Sizing::fixed(1), min_width: 8, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v.box_keyed("b", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 10, 1, &mut l);
let ai: u64 = v.decl.find(Id::root().child("r").child("a")) as u64;
let bi: u64 = v.decl.find(Id::root().child("r").child("b")) as u64;
assert!(l.rect[ai as usize].w == 8 && l.rect[bi as usize].w == 2);
// 1 column with weights [1, 2] -> [0, 1] by largest remainder.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 1, 1, &pal);
v2.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.box_keyed("x", Box { width: Sizing::fill_weight(1), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v2.box_keyed("y", Box { width: Sizing::fill_weight(2), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v2.finish_build();
layout(&v2.decl, 1, 1, &mut l);
assert_eq!(l.rect[v2.decl.find(Id::root().child("r").child("x")) as u64 as usize].w, 0);
assert_eq!(l.rect[v2.decl.find(Id::root().child("r").child("y")) as u64 as usize].w, 1);
// 1 column overflow with two 1-cell fixed children -> [1, 0].
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 1, 1, &pal);
v3.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
test_box(v3, "p", Sizing::fixed(1), Sizing::fixed(1));
test_box(v3, "q", Sizing::fixed(1), Sizing::fixed(1));
});
v3.finish_build();
layout(&v3.decl, 1, 1, &mut l);
assert_eq!(l.rect[v3.decl.find(Id::root().child("r").child("p")) as u64 as usize].w, 1);
assert_eq!(l.rect[v3.decl.find(Id::root().child("r").child("q")) as u64 as usize].w, 0);
// Scroll content past 65535 retains exact distinct logical coordinates.
let mut v4: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 10, 4, &pal);
v4.scroll("s", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, offset_y: 65535, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v4| {
v4.spacer(Sizing::Fill, Sizing::fixed(65535));
test_box(v4, "b1", Sizing::Fill, Sizing::fixed(1));
test_box(v4, "b2", Sizing::Fill, Sizing::fixed(1));
});
v4.finish_build();
layout(&v4.decl, 10, 4, &mut l);
let si: u64 = v4.decl.find(Id::root().child("s")) as u64;
let b1: u64 = v4.decl.find(Id::root().child("s").child("b1")) as u64;
let b2: u64 = v4.decl.find(Id::root().child("s").child("b2")) as u64;
assert_eq!(l.content_h[si as usize], 65537);
assert!(l.pos_y[b1 as usize] == 65535 && l.pos_y[b2 as usize] == 65536);
Ok(())
});
}

#[test]
fn tui_layout_row_auto_height_wraps_text_and_propagates_to_col() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, heme_terminal::ColorDepth::Mono);
let mut l: Laid = Laid::new(16);
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 10, 10, &pal);
let mut t_node: u32 = NO_NODE;
v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row_keyed("r", Box { width: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("TAG:", TextOptions { width: Sizing::fixed(7), foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("abcdef", TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
t_node = match v.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
v.text("AFTER", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.finish_build();
layout(&v.decl, 10, 10, &mut l);
let ri: u64 = v.decl.find(Id::root().child("c").child("r")) as u64;
assert_eq!(l.rect[t_node as u64 as usize].w, 3);
assert_eq!(l.rect[t_node as u64 as usize].h, 2);
assert_eq!(l.rect[ri as usize].h, 2);
// Fill max-bound freeze redistributes leftover space to unconstrained sibling.
let mut vm: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 2, &pal);
let mut a_id: Id = Id::none();
let mut b_id: Id = Id::none();
vm.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.box_keyed("a", Box { width: Sizing::Fill, max_width: 3, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v.box_keyed("b", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
vm.finish_build();
a_id = Id::root().child("r").child("a");
b_id = Id::root().child("r").child("b");
layout(&vm.decl, 10, 2, &mut l);
assert_eq!(l.rect[vm.decl.find(a_id) as u64 as usize].w, 3);
assert_eq!(l.rect[vm.decl.find(b_id) as u64 as usize].w, 7);
Ok(())
});
}

#[test]
fn r2_gap_shrink_before_overflow_scrollbar_hit_focus_exclusion_and_inputoptions_h_hug() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, heme_terminal::ColorDepth::Mono);
let mut l: Laid = Laid::new(16);
// #0a: width 1, 3 fills, gap 1 -> gap_eff shrinks to 0, 1 cell distributed to fills (not all 0).
let mut v0: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 1, 1, &pal);
v0.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), gap: 1, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
});
v0.finish_build();
layout(&v0.decl, 1, 1, &mut l);
let sum0: u16 = l.rect[1].w + l.rect[2].w + l.rect[3].w;
assert_eq!(sum0, 1);
// #0b: width 2, Cells(1) + 3 fills, gap 1 -> gap_eff=0, fixed child stays 1 (not stretched to 2).
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 2, 1, &pal);
v1.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), gap: 1, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.spacer(Sizing::fixed(1), Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
});
v1.finish_build();
layout(&v1.decl, 2, 1, &mut l);
assert_eq!(l.rect[1].w, 1);
assert_eq!(l.rect[2].w + l.rect[3].w + l.rect[4].w, 1);
// #1a: Scroll active scrollbar track excluded from child hit-testing and visible bounds.
let mut vs: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 5, 2, &pal);
vs.scroll("sc", Scroll { width: Sizing::fixed(5), height: Sizing::fixed(2), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vs| {
vs.button("btn", "GO", LayoutTestMsg::Go, ButtonOptions { width: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
vs.text("r1", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vs.text("r2", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vs.text("r3", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
vs.finish_build();
layout(&vs.decl, 5, 2, &mut l);
let bid: Id = Id::root().child("sc").child("btn");
let bnode: u32 = vs.decl.find(bid);
assert!(bnode != NO_NODE);
assert_eq!(node_visible_rect(&vs.decl, &l, bnode as u64).w, 4);
let h_btn: Option<Hit> = hit_test(&vs.decl, &l, 3, 0);
let h_bar: Option<Hit> = hit_test(&vs.decl, &l, 4, 0);
let hb_node: u32 = match h_btn {
Some(h) => h.node,
None => 999,
};
let hbar_node: u32 = match h_bar {
Some(h) => h.node,
None => 999,
};
assert_eq!(hb_node, bnode);
assert!(hbar_node != bnode);
// #1b: 1-column viewport with active scrollbar hides button completely -> FOCUS_COLLAPSED, unfocusable.
let mut vn: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 1, 2, &pal);
vn.scroll("sc", Scroll { width: Sizing::fixed(1), height: Sizing::fixed(2), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vn| {
vn.button("btn1", "X", LayoutTestMsg::Go, ButtonOptions { width: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
vn.text("a", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vn.text("b", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
vn.finish_build();
layout(&vn.decl, 1, 2, &mut l);
sync_collapsed_focus(&mut vn.decl, &l);
let b1_id: Id = Id::root().child("sc").child("btn1");
let b1: u32 = vn.decl.find(b1_id);
assert_eq!(node_visible_rect(&vn.decl, &l, b1 as u64).w, 0);
assert_eq!((vn.decl.focus_flags[b1 as u64 as usize] & FOCUS_COLLAPSED), FOCUS_COLLAPSED);
let mut fs: FocusState = FocusState::new();
fs.sync(&vn.decl);
assert!(fs.current != b1_id);
// #3: InputOptions.h defaults to tui.Sizing.Hug honoring full & top-only border chrome; explicit h retained.
let mut vi: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 12, &pal);
vi.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("full", "hi", InputOptions { border: Border::Single, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.input_box("top", "hi", InputOptions { border: Border::TopThin, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.input_box("exp", "hi", InputOptions { height: Sizing::fixed(5), border: Border::Single, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
});
vi.finish_build();
layout(&vi.decl, 20, 12, &mut l);
let nf: u64 = vi.decl.find(Id::root().child("root").child("full")) as u64;
let nt: u64 = vi.decl.find(Id::root().child("root").child("top")) as u64;
let ne: u64 = vi.decl.find(Id::root().child("root").child("exp")) as u64;
assert!(l.rect[nf as usize].h == 3 && l.inner[nf as usize].h == 1);
assert!(l.rect[nt as usize].h == 2 && l.inner[nt as usize].h == 1);
assert!(l.rect[ne as usize].h == 5 && l.inner[ne as usize].h == 3);
Ok(())
});
}

#[test]
fn r3_gap_budget_preserves_fixed_child_at_width_3_and_centered_overlays_honor_signed_offsets() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, heme_terminal::ColorDepth::Mono);
let mut l: Laid = Laid::new(16);
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 3, 1, &pal);
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), gap: 1, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.spacer(Sizing::fixed(1), Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.spacer(Sizing::Fill, Sizing::fixed(1));
});
v.finish_build();
layout(&v.decl, 3, 1, &mut l);
assert!(l.rect[1].w == 1 && l.rect[2].w + l.rect[3].w + l.rect[4].w == 2);
let mut vo: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 40, 20, &pal);
vo.overlay("tc", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(2), padding: Insets::x(1), anchor: Anchor::TopCenter, offset_x: 3, offset_y: 1, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
vo.overlay("tc_neg", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(2), padding: Insets::x(1), anchor: Anchor::TopCenter, offset_x: -50, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
vo.overlay("cc", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(4), padding: Insets::x(1), offset_x: -4, offset_y: 3, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
vo.finish_build();
layout(&vo.decl, 40, 20, &mut l);
assert_eq!(l.rect[vo.decl.find(Id::root().child("tc")) as u64 as usize].x, 18);
assert_eq!(l.rect[vo.decl.find(Id::root().child("tc_neg")) as u64 as usize].x, 0);
let cr: heme_ui_tokens::Area = l.rect[vo.decl.find(Id::root().child("cc")) as u64 as usize];
assert!(cr.x == 11 && cr.y == 11);
Ok(())
});
}

#[test]
fn tui_layout_right_and_top_right_short_overlays_honor_offsets_and_clamping() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 40, 20, &pal);
// 10x3 overlays in 40x20: max_ox = 30, max_oy = 17, floor(max_oy / 2) = 8.
// tui.Anchor.Right is right-aligned and vertically centered; tui.Anchor.TopRight is top-aligned.
v.overlay("r0", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::Right, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("tr0", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::TopRight, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("r2", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::Right, offset_x: 2, offset_y: 2, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("tr2", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::TopRight, offset_x: 2, offset_y: 2, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("rn", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::Right, offset_x: -4, offset_y: -3, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("trn", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::TopRight, offset_x: -4, offset_y: -3, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("rh", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::Right, offset_x: 50, offset_y: 50, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("trh", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), padding: Insets::x(1), anchor: Anchor::TopRight, offset_x: 50, offset_y: 50, background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.finish_build();
layout(&v.decl, 40, 20, &mut l);
let ar0: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("r0")) as u64 as usize];
assert!(ar0.x == 30 && ar0.y == 8 && ar0.w == 10 && ar0.h == 3);
let atr0: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("tr0")) as u64 as usize];
assert!(atr0.x == 30 && atr0.y == 0 && atr0.w == 10 && atr0.h == 3);
let ar2: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("r2")) as u64 as usize];
assert!(ar2.x == 28 && ar2.y == 10 && ar2.w == 10 && ar2.h == 3);
let atr2: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("tr2")) as u64 as usize];
assert!(atr2.x == 28 && atr2.y == 2 && atr2.w == 10 && atr2.h == 3);
let arn: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("rn")) as u64 as usize];
assert!(arn.x == 30 && arn.y == 5 && arn.w == 10 && arn.h == 3);
let atrn: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("trn")) as u64 as usize];
assert!(atrn.x == 30 && atrn.y == 0 && atrn.w == 10 && atrn.h == 3);
let arh: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("rh")) as u64 as usize];
assert!(arh.x == 0 && arh.y == 17 && arh.w == 10 && arh.h == 3);
let atrh: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("trh")) as u64 as usize];
assert!(atrh.x == 0 && atrh.y == 17 && atrh.w == 10 && atrh.h == 3);
Ok(())
});
}

pub(crate) fn nest_scrolls(v: &mut View<LayoutTestMsg>, rem: u64, scroll_nodes: &mut Vec<u32>) -> u32 {
let mut leaf: u32 = 0;
v.scroll("s", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
scroll_nodes.push((v.decl.len() - 1) as u32);
leaf = if rem <= 1 {
v.spacer(Sizing::Fill, Sizing::fixed(2));
match v.last_node_index() {
Some(i) => i,
None => NO_NODE,
}
} else {
let inner_leaf: u32 = nest_scrolls(v, rem - 1, scroll_nodes);
v.spacer(Sizing::Fill, Sizing::fixed(1));
inner_leaf
};
});
leaf
}

#[test]
fn r5_nested_30_level_overflowing_scrolls_place_each_node_once() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(64, 80, 1, &pal);
let mut scroll_nodes: Vec<u32> = Vec::new();
let leaf: u32 = nest_scrolls(&mut v, 30, &mut scroll_nodes);
v.finish_build();
assert_eq!(v.decl.len(), 60);
assert_eq!(scroll_nodes.len() as u64, 30);
let mut l: Laid = Laid::new(64);
layout(&v.decl, 80, 1, &mut l);
assert_eq!(l.place_visits, 60);
for k in 0u64..30 {
let sn: u64 = scroll_nodes[k as usize] as u64;
assert_eq!(l.rect[sn as usize].w, (80 - k) as u16);
assert_eq!(l.rect[sn as usize].h, 1);
assert_eq!(l.content_h[sn as usize], 2);
}
assert_eq!(l.rect[leaf as u64 as usize].w, 50);
assert_eq!(l.rect[leaf as u64 as usize].h, 2);
Ok(())
});
}

#[test]
fn r5_zero_width_wrapped_text_and_rich_text_do_not_inflate_auto_row_height() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let s100: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
let mut l: Laid = Laid::new(16);
let mut vt: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 1, 10, &pal);
let mut wt: u32 = 0;
let mut row_t: u32 = 0;
let mut sib_t: u32 = 0;
vt.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vt| {
vt.row_keyed("r", Box { width: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vt| {
vt.text("X", TextOptions { width: Sizing::fixed(1), foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vt.text(&s100, TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
wt = match vt.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
row_t = vt.last_node;
vt.text("S", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
sib_t = match vt.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
vt.finish_build();
layout(&vt.decl, 1, 10, &mut l);
assert_eq!(l.pref_h[wt as u64 as usize], 1);
assert!(l.rect[wt as u64 as usize].w == 0 && l.rect[wt as u64 as usize].h == 0);
assert_eq!(l.rect[row_t as u64 as usize].h, 1);
assert!(l.rect[sib_t as u64 as usize].y == 1 && l.rect[sib_t as u64 as usize].h == 1);
let mut vr: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 1, 10, &pal);
let mut wr: u32 = 0;
let mut row_r: u32 = 0;
let mut sib_r: u32 = 0;
vr.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| {
vr.row_keyed("r", Box { width: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| {
vr.text("X", TextOptions { width: Sizing::fixed(1), foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vr.rich(TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }, |vr| vr.span(&s100, Style { foreground: Color { raw: 0 }, background: Color { raw: 0 }, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
wr = match vr.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
row_r = vr.last_node;
vr.text("S", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
sib_r = match vr.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
vr.finish_build();
layout(&vr.decl, 1, 10, &mut l);
assert_eq!(l.pref_h[wr as u64 as usize], 1);
assert!(l.rect[wr as u64 as usize].w == 0 && l.rect[wr as u64 as usize].h == 0);
assert_eq!(l.rect[row_r as u64 as usize].h, 1);
assert!(l.rect[sib_r as u64 as usize].y == 1 && l.rect[sib_r as u64 as usize].h == 1);
Ok(())
});
}

#[test]
fn r5_input_intrinsic_auto_width_and_multiline_auto_height() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 12, &pal);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("q", "hello", InputOptions { width: Sizing::Hug, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.input_box("empty", "", InputOptions { width: Sizing::Hug, border: Border::Single, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.input_box("ml", "a\nb\nc", InputOptions { multiline: true, border: Border::Single, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
v.input_box("sl", "a\nb", InputOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 20, 12, &mut l);
let nq: u64 = v.decl.find(Id::root().child("root").child("q")) as u64;
let ne: u64 = v.decl.find(Id::root().child("root").child("empty")) as u64;
let nml: u64 = v.decl.find(Id::root().child("root").child("ml")) as u64;
let nsl: u64 = v.decl.find(Id::root().child("root").child("sl")) as u64;
assert!(l.rect[nq as usize].w == 6 && l.rect[nq as usize].h == 1);
assert!(l.rect[ne as usize].w == 3 && l.rect[ne as usize].h == 3);
assert!(l.rect[nml as usize].w == 20 && l.inner[nml as usize].h == 3 && l.rect[nml as usize].h == 5);
assert_eq!(l.inner[nsl as usize].h, 1);
Ok(())
});
}

#[test]
fn r5_auto_height_scroll_wraps_children_using_unclamped_cross_widths_and_row_dependency() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
let s20: Str = Str::lit("01234567890123456789");
// No scrollbar: 20 chars at width 10 -> height 2, content_h 2.
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 5, &pal);
let mut nsc1: u64 = 0;
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
v1.scroll("sc", Scroll { width: Sizing::Fill, focusable: true, scrollbar: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v1| v1.text(&s20, TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
nsc1 = v1.last_node as u64;
});
v1.finish_build();
layout(&v1.decl, 10, 5, &mut l);
assert!(l.rect[nsc1 as usize].h == 2 && l.content_h[nsc1 as usize] == 2);
// Default scrollbar: fits in 10x5 without triggering a bar; in 10x1 triggers bar -> width 9 -> 3 rows.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 5, &pal);
let mut nsc2: u64 = 0;
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.scroll("sc", Scroll { width: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v2| v2.text(&s20, TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
nsc2 = v2.last_node as u64;
});
v2.finish_build();
layout(&v2.decl, 10, 5, &mut l);
assert!(l.rect[nsc2 as usize].h == 2 && l.content_h[nsc2 as usize] == 2);
layout(&v2.decl, 10, 1, &mut l);
assert!(l.rect[nsc2 as usize].h == 1 && l.content_h[nsc2 as usize] == 3);
// Unclamped auto-width child inside Scroll retains logical width 20 and stays 1 row tall.
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 5, &pal);
let mut nsc3: u64 = 0;
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.scroll("sc", Scroll { width: Sizing::Fill, focusable: true, scrollbar: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v3| v3.text(&s20, TextOptions { wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
nsc3 = v3.last_node as u64;
});
v3.finish_build();
layout(&v3.decl, 10, 5, &mut l);
assert!(l.rect[nsc3 as usize].h == 1 && l.content_w[nsc3 as usize] == 20 && l.content_h[nsc3 as usize] == 1);
// Auto-height Row enclosing auto-height Scroll propagates wrapped height.
let mut v4: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 5, &pal);
let mut nr4: u64 = 0;
v4.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v4| {
v4.row_keyed("r", Box { width: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v4| v4.scroll("sc", Scroll { width: Sizing::Fill, focusable: true, scrollbar: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v4| v4.text(&s20, TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false })));
nr4 = v4.last_node as u64;
});
v4.finish_build();
layout(&v4.decl, 10, 5, &mut l);
assert_eq!(l.rect[nr4 as usize].h, 2);
Ok(())
});
}

#[test]
fn r5_largest_remainder_distributes_10000_equal_fills_and_overflow_ties_stably() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut vr: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(10008, 19999, 1, &pal);
vr.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| {
for _i in 0u64..10000 {
vr.spacer(Sizing::Fill, Sizing::fixed(1));
}
});
vr.finish_build();
let mut lr: Laid = Laid::new(10008);
layout(&vr.decl, 19999, 1, &mut lr);
for i in 0u64..9999 {
assert_eq!(lr.rect[(1 + i) as usize].w, 2);
}
assert_eq!(lr.rect[10000].w, 1);
// Overflow: [2, 3, 2] into 5 -> base [1, 2, 1], remainders [3, 1, 3] mod 7 -> [2, 2, 1].
let mut vo: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 5, 1, &pal);
vo.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vo| {
vo.spacer(Sizing::fixed(2), Sizing::fixed(1));
vo.spacer(Sizing::fixed(3), Sizing::fixed(1));
vo.spacer(Sizing::fixed(2), Sizing::fixed(1));
});
vo.finish_build();
layout(&vo.decl, 5, 1, &mut lr);
assert!(lr.rect[1].w == 2 && lr.rect[2].w == 2 && lr.rect[3].w == 1);
// Warm pass stays zero-alloc after remainder scratch warms up.
test_warm_loop(&vo.decl, &mut lr, 5, 1);
Ok(())
});
}

pub(crate) fn test_layout_once(d: &Decl, l: &mut Laid, cols: u16, rows: u16) {
let _budget = AllocBudget::new(0);
layout(d, cols, rows, l);
}

#[test]
fn r6_fill_violation_sign_avoids_i64_overflow_at_750000_max_weight_children() {
rt::testing::check(|| {
let rem_left: u64 = 80;
let count: u64 = 750_000;
let weight: u64 = 255;
let minv: u64 = 65535;
let w_left: u64 = count * weight;
let neg_bound: u64 = rem_left.saturating_mul(w_left);
let pos_cap: u64 = neg_bound.saturating_add(1);
let share_num: u64 = rem_left * weight;
let min_num: u64 = minv * w_left;
let mut pos: u64 = 0;
let mut neg: u64 = 0;
let mut any: bool = false;
for _i in 0u64..count {
let (np, nn, hv) = tui_viol_step(pos, neg, pos_cap, share_num, min_num, min_num);
pos = np;
neg = nn;
if hv {
any = true;
}
}
assert!(any && pos == pos_cap && neg == 0 && pos > neg);
// Exact cancellation (pos == neg), negative dominance, and saturation at u64.MAX.
let (p1, n1, h1) = tui_viol_step(0, 0, 21, 10, 14, 200);
let (p2, n2, h2) = tui_viol_step(p1, n1, 21, 10, 0, 6);
assert!(h1 && h2 && p2 == 4 && n2 == 4);
let (p3, n3, h3) = tui_viol_step(0, u64::MAX - 1, u64::MAX, 100, 0, 0);
assert!(h3 && p3 == 0 && n3 == u64::MAX);
let (p4, n4, h4) = tui_viol_step(3, 5, 21, 10, 0, 20);
assert!(!h4 && p4 == 3 && n4 == 5);
// End-to-end: tied min/max violations freeze both sides, leaving the remainder for the third fill.
let pal: Theme = test_pal();
let mut vt: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 15, 1, &pal);
vt.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vt| {
vt.box_keyed("a", Box { width: Sizing::Fill, height: Sizing::fixed(1), min_width: 7, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
vt.box_keyed("b", Box { width: Sizing::Fill, height: Sizing::fixed(1), max_width: 3, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
vt.box_keyed("c", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
vt.finish_build();
let mut lt: Laid = Laid::new(8);
layout(&vt.decl, 15, 1, &mut lt);
assert!(lt.rect[1].w == 7 && lt.rect[2].w == 3 && lt.rect[3].w == 5);
// End-to-end: 100 max-weight max-min children freeze greedily at 80 then 0.
let mut vm: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(128, 80, 1, &pal);
vm.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vm| {
for i in 0u64..100 {
vm.indexed(i, |v| v.box_keyed("b", Box { width: Sizing::fill_weight(255), min_width: 65535, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {}));
}
});
vm.finish_build();
let mut lm: Laid = Laid::new(128);
layout(&vm.decl, 80, 1, &mut lm);
assert!(lm.rect[1].w == 80 && lm.rect[2].w == 0 && lm.rect[100].w == 0);
Ok(())
});
}

#[test]
fn r6_overflow_freezes_feasible_min_floors_and_falls_back_deterministically() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
// Feasible single floor: A {8, min 8} + B {8, min 0} in 10 -> 8, 2.
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v1.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
v1.box_keyed("a", Box { width: Sizing::fixed(8), min_width: 8, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v1.box_keyed("b", Box { width: Sizing::fixed(8), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v1.finish_build();
layout(&v1.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 8 && l.rect[2].w == 2);
assert!(l.rect[1].x == 0 && l.rect[2].x == 8);
// Cascading freeze: A {8, min 8} + B {8, min 2} + C {8, min 0} in 10 -> 8, 2, 0.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v2.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.box_keyed("a", Box { width: Sizing::fixed(8), min_width: 8, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v2.box_keyed("b", Box { width: Sizing::fixed(8), min_width: 2, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v2.box_keyed("c", Box { width: Sizing::fixed(8), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v2.finish_build();
layout(&v2.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 8 && l.rect[2].w == 2 && l.rect[3].w == 0);
// Infeasible minima: A {8, min 8} + B {8, min 8} in 10 -> deterministic proportional 5, 5.
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v3.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.box_keyed("a", Box { width: Sizing::fixed(8), min_width: 8, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v3.box_keyed("b", Box { width: Sizing::fixed(8), min_width: 8, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v3.finish_build();
layout(&v3.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 5 && l.rect[2].w == 5);
Ok(())
});
}

#[test]
fn r6_scroll_suppresses_scrollbar_when_narrowing_collapses_overflow() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
// 10x1 Scroll: spacer(9, 1) + wrapped fill text("AB") needs 2 rows at width 10, 1 row at width 9.
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
let mut t1: u32 = 0;
v1.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v1| v1.row_keyed("r", Box { width: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
v1.spacer(Sizing::fixed(9), Sizing::fixed(1));
v1.text("AB", TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
t1 = match v1.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
}));
let sn1: u64 = v1.last_node as u64;
v1.finish_build();
layout(&v1.decl, 10, 1, &mut l);
assert_eq!(l.content_h[sn1 as usize], 2);
assert!(l.rect[t1 as u64 as usize].x == 9 && l.rect[t1 as u64 as usize].w == 1 && l.rect[t1 as u64 as usize].h == 2);
assert!(!tui_scroll_has_bar(&v1.decl, &l, sn1, 10, 1));
assert_eq!(tui_scroll_content_w(&v1.decl, &l, sn1, 10, 1), 10);
assert_eq!(node_visible_rect(&v1.decl, &l, t1 as u64).w, 1);
let h1: u32 = match hit_test(&v1.decl, &l, 9, 0) {
Some(h) => h.node,
None => NO_NODE,
};
assert_eq!(h1, t1);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(10, 1);
paint(&v1.decl, &l, &pal, &mut g1);
assert_eq!(&*heme_terminal::cell_text(&g1, 9, 0), "A");
let sl1: ScrollSlot = v1.decl.scrolls[0];
v1.decl.scrolls[0] = ScrollSlot { id: sl1.id, node: sl1.node, offset_y: 1, offset_x: 0, scrollbar: true };
paint(&v1.decl, &l, &pal, &mut g1);
assert_eq!(&*heme_terminal::cell_text(&g1, 9, 0), "B");
// 1x1 Scroll: wrapped fill text("AB") needs 2 rows at width 1, 0 rows at width 0.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 1, 1, &pal);
let mut t2: u32 = 0;
v2.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v2| {
v2.text("AB", TextOptions { width: Sizing::Fill, wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
t2 = match v2.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
let sn2: u64 = v2.last_node as u64;
v2.finish_build();
layout(&v2.decl, 1, 1, &mut l);
assert_eq!(l.content_h[sn2 as usize], 2);
assert!(l.rect[t2 as u64 as usize].w == 1 && l.rect[t2 as u64 as usize].h == 2);
assert!(!tui_scroll_has_bar(&v2.decl, &l, sn2, 1, 1));
assert_eq!(tui_scroll_content_w(&v2.decl, &l, sn2, 1, 1), 1);
let h2: u32 = match hit_test(&v2.decl, &l, 0, 0) {
Some(h) => h.node,
None => NO_NODE,
};
assert_eq!(h2, t2);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(1, 1);
paint(&v2.decl, &l, &pal, &mut g2);
assert_eq!(&*heme_terminal::cell_text(&g2, 0, 0), "A");
Ok(())
});
}

#[test]
fn r6_justify_between_distributes_remainder_gaps_to_the_far_edge() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 16, 1, &pal);
let mut nodes: Vec<u32> = Vec::new();
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, justify: Justify::SpaceBetween, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
nodes = Vec::with_capacity(9);
for i in 0u64..9 {
v.spacer(Sizing::fixed(1), Sizing::fixed(1));
nodes.push(match v.last_node_index() {
Some(i) => i,
None => NO_NODE,
});
if i == 2 {
v.overlay("ov", Overlay { width: Sizing::fixed(1), height: Sizing::fixed(1), background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
}
}
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 16, 1, &mut l);
let expected: [u16; 9] = [0, 2, 4, 6, 8, 10, 12, 14, 15];
for i in 0u64..9 {
assert_eq!(l.rect[nodes[i as usize] as u64 as usize].x, expected[i as usize]);
}
Ok(())
});
}

#[test]
fn r6_first_overflow_after_warm_non_overflowing_frame_does_zero_heap_allocs() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(104, 100, 1, &pal);
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
for _i in 0u64..100 {
v.spacer(Sizing::fixed(1), Sizing::fixed(1));
}
});
v.finish_build();
assert_eq!(v.decl.len(), 101);
// Pre-sized via Laid.new(101): warm at 100x1 (no overflow), then first overflow at 50x1.
let mut l1: Laid = Laid::new(101);
test_layout_once(&v.decl, &mut l1, 100, 1);
test_layout_once(&v.decl, &mut l1, 50, 1);
for i in 0u64..100 {
assert_eq!(l1.rect[(1 + i) as usize].w, (if i < 50 {
1
} else {
0
}));
}
// Grown via Laid.prepare from a smaller initial cap: warm at 100x1, then first overflow at 50x1.
let mut l2: Laid = Laid::new(4);
layout(&v.decl, 100, 1, &mut l2);
test_layout_once(&v.decl, &mut l2, 50, 1);
for i in 0u64..100 {
assert_eq!(l2.rect[(1 + i) as usize].w, (if i < 50 {
1
} else {
0
}));
}
Ok(())
});
}

#[test]
fn r6_single_line_input_auto_width_measures_only_the_displayed_line() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 12, 1, &pal);
let mut qid: Id = Id::none();
let mut xnode: u32 = 0;
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("q", "a\n0123456789", InputOptions { width: Sizing::Hug, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
qid = v.last_id();
v.text("X", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
xnode = match v.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
v.finish_build();
layout(&v.decl, 12, 1, &mut l);
let nq: u64 = v.decl.find(qid) as u64;
assert!(l.rect[nq as usize].w == 2 && l.rect[xnode as u64 as usize].x == 2);
// CRLF, bordered single-line, scrolled single-line, and multiline auto width.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 10, &pal);
let mut cr_id: Id = Id::none();
let mut bd_id: Id = Id::none();
let mut sy_id: Id = Id::none();
let mut ml_id: Id = Id::none();
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.input_box("cr", "a\r\n0123456789", InputOptions { width: Sizing::Hug, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
cr_id = v2.last_id();
v2.input_box("bd", "a\n0123456789", InputOptions { width: Sizing::Hug, border: Border::Single, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
bd_id = v2.last_id();
v2.input_box("sy", "a\n0123456789", InputOptions { width: Sizing::Hug, scroll_y: 1, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
sy_id = v2.last_id();
v2.input_box("ml", "a\n0123", InputOptions { width: Sizing::Hug, multiline: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, border_color: Color { raw: 0 }, placeholder_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
ml_id = v2.last_id();
});
v2.finish_build();
layout(&v2.decl, 20, 10, &mut l);
assert_eq!(l.rect[v2.decl.find(cr_id) as u64 as usize].w, 2);
assert!(l.rect[v2.decl.find(bd_id) as u64 as usize].w == 4 && l.rect[v2.decl.find(bd_id) as u64 as usize].h == 3);
assert_eq!(l.rect[v2.decl.find(sy_id) as u64 as usize].w, 11);
assert!(l.rect[v2.decl.find(ml_id) as u64 as usize].w == 5 && l.rect[v2.decl.find(ml_id) as u64 as usize].h == 2);
Ok(())
});
}

#[test]
fn r7_overflow_budgets_feasible_fill_minima_across_gap_shrink_and_fixed_scaling() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
// Overfull fixed sibling: [12, fill(min 3)] in 10 -> [7, 3].
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v1.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
v1.box_keyed("a", Box { width: Sizing::fixed(12), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v1.box_keyed("b", Box { width: Sizing::Fill, min_width: 3, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v1.finish_build();
layout(&v1.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 7 && l.rect[2].w == 3 && l.rect[2].x == 7);
// Exactly full fixed sibling: [10, fill(min 3)] in 10 -> [7, 3].
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v2.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.box_keyed("a", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v2.box_keyed("b", Box { width: Sizing::Fill, min_width: 3, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v2.finish_build();
layout(&v2.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 7 && l.rect[2].w == 3 && l.rect[2].x == 7);
// Gap shrinks before fixed child scales when feasible fill floor fits: [6, fill(min 3)], gap 2 in 10 -> gap 1, [6, 3].
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v3.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 2, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.box_keyed("a", Box { width: Sizing::fixed(6), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v3.box_keyed("b", Box { width: Sizing::Fill, min_width: 3, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v3.finish_build();
layout(&v3.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 6 && l.rect[2].w == 3 && l.rect[2].x == 7);
// Gap drops to 0 and fixed scales when fixed + fill_min exceeds width: [8, fill(min 3)], gap 2 in 10 -> [7, 3].
let mut v4: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v4.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 2, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v4| {
v4.box_keyed("a", Box { width: Sizing::fixed(8), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v4.box_keyed("b", Box { width: Sizing::Fill, min_width: 3, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v4.finish_build();
layout(&v4.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 7 && l.rect[2].w == 3 && l.rect[2].x == 7);
// Combined feasible fixed + fill minima: [8 min 6, 8 min 0, fill(min 3)] in 10 -> [6, 1, 3].
let mut v5: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v5.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v5| {
v5.box_keyed("a", Box { width: Sizing::fixed(8), min_width: 6, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v5.box_keyed("b", Box { width: Sizing::fixed(8), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v5.box_keyed("c", Box { width: Sizing::Fill, min_width: 3, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v5.finish_build();
layout(&v5.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 6 && l.rect[2].w == 1 && l.rect[3].w == 3);
// Infeasible combined minima fall back to proportional fixed scaling and zero fills: [8 min 8, 8, fill(min 5)] in 10 -> [5, 5, 0].
let mut v6: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v6.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v6| {
v6.box_keyed("a", Box { width: Sizing::fixed(8), min_width: 8, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v6.box_keyed("b", Box { width: Sizing::fixed(8), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v6.box_keyed("c", Box { width: Sizing::Fill, min_width: 5, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v6.finish_build();
layout(&v6.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 5 && l.rect[2].w == 5 && l.rect[3].w == 0);
// Non-overflowing row still distributes remaining space by weight after feasible fill floor.
let mut v7: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 1, &pal);
v7.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v7| {
v7.box_keyed("a", Box { width: Sizing::fixed(5), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v7.box_keyed("b", Box { width: Sizing::fill_weight(1), min_width: 3, height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v7.box_keyed("c", Box { width: Sizing::fill_weight(2), height: Sizing::fixed(1), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v7.finish_build();
layout(&v7.decl, 10, 1, &mut l);
assert!(l.rect[1].w == 5 && l.rect[2].w == 3 && l.rect[3].w == 2);
Ok(())
});
}

#[test]
fn r7_auto_height_scroll_uses_intrinsic_height_for_relative_children_while_constrained_scroll_stays_viewport_relative() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
// Two fill-height children inside auto-height scroll (scrollbar off) -> height 2, content_h 2.
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut a1: u32 = 0;
let mut b1: u32 = 0;
let mut nsc1: u64 = 0;
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
v1.scroll("sc", Scroll { width: Sizing::Fill, focusable: true, scrollbar: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v1| {
v1.text("A", TextOptions { height: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
a1 = match v1.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
v1.text("B", TextOptions { height: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
b1 = match v1.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
nsc1 = v1.last_node as u64;
});
v1.finish_build();
layout(&v1.decl, 20, 10, &mut l);
assert!(l.rect[nsc1 as usize].h == 2 && l.content_h[nsc1 as usize] == 2);
assert!(l.rect[a1 as u64 as usize].y == 0 && l.rect[a1 as u64 as usize].h == 1);
assert!(l.rect[b1 as u64 as usize].y == 1 && l.rect[b1 as u64 as usize].h == 1);
// Same with scrollbar enabled: no bar at 20x10; activates bar when shrunk to 20x1.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut a2: u32 = 0;
let mut b2: u32 = 0;
let mut nsc2: u64 = 0;
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.scroll("sc", Scroll { width: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v2| {
v2.text("A", TextOptions { height: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
a2 = match v2.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
v2.text("B", TextOptions { height: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
b2 = match v2.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
nsc2 = v2.last_node as u64;
});
v2.finish_build();
layout(&v2.decl, 20, 10, &mut l);
assert!(l.rect[nsc2 as usize].h == 2 && l.content_h[nsc2 as usize] == 2);
assert!(!tui_scroll_has_bar(&v2.decl, &l, nsc2, 20, 2));
assert!(l.rect[a2 as u64 as usize].y == 0 && l.rect[a2 as u64 as usize].h == 1);
assert!(l.rect[b2 as u64 as usize].y == 1 && l.rect[b2 as u64 as usize].h == 1);
layout(&v2.decl, 20, 1, &mut l);
assert!(l.rect[nsc2 as usize].h == 1 && l.content_h[nsc2 as usize] == 2);
assert!(tui_scroll_has_bar(&v2.decl, &l, nsc2, 20, 1));
// Two tui.Sizing.percent(100) children inside auto-height scroll -> height 2, content_h 2, no bar.
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut a3: u32 = 0;
let mut b3: u32 = 0;
let mut nsc3: u64 = 0;
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.scroll("sc", Scroll { width: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v3| {
v3.text("A", TextOptions { height: Sizing::percent(100), foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
a3 = match v3.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
v3.text("B", TextOptions { height: Sizing::percent(100), foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
b3 = match v3.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
nsc3 = v3.last_node as u64;
});
v3.finish_build();
layout(&v3.decl, 20, 10, &mut l);
assert!(l.rect[nsc3 as usize].h == 2 && l.content_h[nsc3 as usize] == 2);
assert!(!tui_scroll_has_bar(&v3.decl, &l, nsc3, 20, 2));
assert!(l.rect[a3 as u64 as usize].y == 0 && l.rect[a3 as u64 as usize].h == 1);
assert!(l.rect[b3 as u64 as usize].y == 1 && l.rect[b3 as u64 as usize].h == 1);
// Explicitly constrained scroll retains viewport-relative sizing for fill and pct children.
let mut v4: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut a4: u32 = 0;
let mut b4: u32 = 0;
let mut nsc4: u64 = 0;
v4.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v4| {
v4.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(4), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v4| {
v4.text("A", TextOptions { height: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
a4 = match v4.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
v4.text("B", TextOptions { height: Sizing::percent(50), foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
b4 = match v4.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
nsc4 = v4.last_node as u64;
});
v4.finish_build();
layout(&v4.decl, 20, 10, &mut l);
assert!(l.rect[nsc4 as usize].h == 4 && l.content_h[nsc4 as usize] == 6);
assert!(l.rect[a4 as u64 as usize].y == 0 && l.rect[a4 as u64 as usize].h == 4);
assert!(l.rect[b4 as u64 as usize].y == 4 && l.rect[b4 as u64 as usize].h == 2);
assert!(tui_scroll_has_bar(&v4.decl, &l, nsc4, 20, 4));
// Fill-height scroll also retains viewport-relative sizing.
let mut v5: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 6, &pal);
let mut a5: u32 = 0;
let mut nsc5: u64 = 0;
v5.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v5| {
v5.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, scrollbar: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v5| {
v5.text("A", TextOptions { height: Sizing::Fill, foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
a5 = match v5.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
nsc5 = v5.last_node as u64;
});
v5.finish_build();
layout(&v5.decl, 20, 6, &mut l);
assert!(l.rect[nsc5 as usize].h == 6 && l.content_h[nsc5 as usize] == 6 && l.rect[a5 as u64 as usize].h == 6);
Ok(())
});
}

#[test]
fn r7_auto_width_scroll_includes_active_vertical_scrollbar_column_when_height_overflows() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
// Overflowing constrained scroll gets 6 + 1 = 7 columns when parent has space; clamps to 5 when not.
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut nsc1: u64 = 0;
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
v1.scroll("sc", Scroll { height: Sizing::fixed(2), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v1| v1.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc1 = v1.last_node as u64;
});
v1.finish_build();
layout(&v1.decl, 20, 10, &mut l);
assert!(l.rect[nsc1 as usize].w == 7 && l.rect[nsc1 as usize].h == 2);
assert!(tui_scroll_has_bar(&v1.decl, &l, nsc1, 7, 2));
assert_eq!(tui_scroll_content_w(&v1.decl, &l, nsc1, 7, 2), 6);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(20, 10);
paint(&v1.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_text(&g, 0, 0) == "a" && heme_terminal::cell_text(&g, 5, 0) == "f");
assert!(heme_terminal::cell_text(&g, 6, 0) == "█" && heme_terminal::cell_text(&g, 6, 1) == "│");
assert_eq!(&*heme_terminal::cell_text(&g, 7, 0), " ");
layout(&v1.decl, 5, 10, &mut l);
assert!(l.rect[nsc1 as usize].w == 5 && l.rect[nsc1 as usize].h == 2);
assert!(tui_scroll_has_bar(&v1.decl, &l, nsc1, 5, 2));
assert_eq!(tui_scroll_content_w(&v1.decl, &l, nsc1, 5, 2), 4);
// No overflow (fit): width stays 6 without extra scrollbar column.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut nsc2: u64 = 0;
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.scroll("sc", Scroll { height: Sizing::fixed(3), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v2| v2.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc2 = v2.last_node as u64;
});
v2.finish_build();
layout(&v2.decl, 20, 10, &mut l);
assert!(l.rect[nsc2 as usize].w == 6 && l.rect[nsc2 as usize].h == 3);
assert!(!tui_scroll_has_bar(&v2.decl, &l, nsc2, 6, 3));
// Scrollbar disabled: width stays 6.
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut nsc3: u64 = 0;
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.scroll("sc", Scroll { height: Sizing::fixed(2), focusable: true, scrollbar: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v3| v3.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc3 = v3.last_node as u64;
});
v3.finish_build();
layout(&v3.decl, 20, 10, &mut l);
assert!(l.rect[nsc3 as usize].w == 6 && l.rect[nsc3 as usize].h == 2);
assert!(!tui_scroll_has_bar(&v3.decl, &l, nsc3, 6, 2));
// Bordered: inner_h 2 adds bar (6 + 2 + 1 = 9); inner_h 0 omits bar (6 + 2 = 8).
let mut v4: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut nsc4: u64 = 0;
v4.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v4| {
v4.scroll("sc", Scroll { height: Sizing::fixed(4), focusable: true, border: Border::Single, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, selected: false, scrollbar: true }, |v4| v4.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc4 = v4.last_node as u64;
});
v4.finish_build();
layout(&v4.decl, 20, 10, &mut l);
assert!(l.rect[nsc4 as usize].w == 9 && l.rect[nsc4 as usize].h == 4);
assert_eq!(tui_scroll_content_w(&v4.decl, &l, nsc4, 7, 2), 6);
let mut v5: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut nsc5: u64 = 0;
v5.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v5| {
v5.scroll("sc", Scroll { height: Sizing::fixed(2), focusable: true, border: Border::Single, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, selected: false, scrollbar: true }, |v5| v5.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc5 = v5.last_node as u64;
});
v5.finish_build();
layout(&v5.decl, 20, 10, &mut l);
assert!(l.rect[nsc5 as usize].w == 8 && l.rect[nsc5 as usize].h == 2);
Ok(())
});
}

#[test]
fn r7_justify_around_distributes_fractional_spacing_via_rounded_cumulative_offsets() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
// Nine 1x1 spacers in 17x1 (extra 8, interleaved overlay ignored) -> [0, 2, 4, 6, 8, 10, 12, 14, 16].
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 17, 1, &pal);
let mut nodes: Vec<u32> = Vec::new();
v1.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, justify: Justify::SpaceAround, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
nodes = Vec::with_capacity(9);
for i in 0u64..9 {
v1.spacer(Sizing::fixed(1), Sizing::fixed(1));
nodes.push(match v1.last_node_index() {
Some(i) => i,
None => NO_NODE,
});
if i == 2 {
v1.overlay("ov", Overlay { width: Sizing::fixed(1), height: Sizing::fixed(1), background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
}
}
});
v1.finish_build();
layout(&v1.decl, 17, 1, &mut l);
let expected: [u16; 9] = [0, 2, 4, 6, 8, 10, 12, 14, 16];
for i in 0u64..9 {
assert_eq!(l.rect[nodes[i as usize] as u64 as usize].x, expected[i as usize]);
}
// Exact even spacing: two 1x1 spacers in 6x1 -> [1, 4].
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 6, 1, &pal);
let mut n0: u32 = 0;
let mut n1: u32 = 0;
v2.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, justify: Justify::SpaceAround, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.spacer(Sizing::fixed(1), Sizing::fixed(1));
n0 = match v2.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
v2.spacer(Sizing::fixed(1), Sizing::fixed(1));
n1 = match v2.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
v2.finish_build();
layout(&v2.decl, 6, 1, &mut l);
assert!(l.rect[n0 as u64 as usize].x == 1 && l.rect[n1 as u64 as usize].x == 4);
// Preserves non-zero gap alongside cumulative around offsets: three 1x1 spacers, gap 1 in 11x1 -> [1, 5, 9].
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 11, 1, &pal);
let mut m0: u32 = 0;
let mut m1: u32 = 0;
let mut m2: u32 = 0;
v3.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 1, justify: Justify::SpaceAround, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.spacer(Sizing::fixed(1), Sizing::fixed(1));
m0 = match v3.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
v3.spacer(Sizing::fixed(1), Sizing::fixed(1));
m1 = match v3.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
v3.spacer(Sizing::fixed(1), Sizing::fixed(1));
m2 = match v3.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
v3.finish_build();
layout(&v3.decl, 11, 1, &mut l);
assert!(l.rect[m0 as u64 as usize].x == 1 && l.rect[m1 as u64 as usize].x == 5 && l.rect[m2 as u64 as usize].x == 9);
Ok(())
});
}

#[test]
fn r8_auto_width_scroll_accounts_for_allocated_height_and_parent_shrinkage() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(16);
// tui.Sizing.Fill height in 20x2 Col with tui.Align.Start gets 6 + 1 = 7; clamps to 5; drops bar at 20x3.
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 2, &pal);
let mut nsc1: u64 = 0;
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
v1.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v1| v1.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc1 = v1.last_node as u64;
});
v1.finish_build();
layout(&v1.decl, 20, 2, &mut l);
assert!(l.rect[nsc1 as usize].w == 7 && l.rect[nsc1 as usize].h == 2);
assert!(tui_scroll_has_bar(&v1.decl, &l, nsc1, 7, 2));
assert_eq!(tui_scroll_content_w(&v1.decl, &l, nsc1, 7, 2), 6);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(20, 2);
paint(&v1.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_text(&g, 0, 0) == "a" && heme_terminal::cell_text(&g, 5, 0) == "f");
assert!(heme_terminal::cell_text(&g, 6, 0) == "█" && heme_terminal::cell_text(&g, 6, 1) == "│");
assert_eq!(&*heme_terminal::cell_text(&g, 7, 0), " ");
layout(&v1.decl, 5, 2, &mut l);
assert!(l.rect[nsc1 as usize].w == 5 && l.rect[nsc1 as usize].h == 2);
assert!(tui_scroll_has_bar(&v1.decl, &l, nsc1, 5, 2));
assert_eq!(tui_scroll_content_w(&v1.decl, &l, nsc1, 5, 2), 4);
layout(&v1.decl, 20, 3, &mut l);
assert!(l.rect[nsc1 as usize].w == 6 && l.rect[nsc1 as usize].h == 3);
assert!(!tui_scroll_has_bar(&v1.decl, &l, nsc1, 6, 3));
// tui.Sizing.percent(100), tui.Sizing.fixed(10), and tui.Sizing.Hug shrunk to 2 all reserve the bar column when space permits.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 2, &pal);
let mut nsc2: u64 = 0;
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
v2.scroll("sc", Scroll { height: Sizing::percent(100), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v2| v2.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc2 = v2.last_node as u64;
});
v2.finish_build();
layout(&v2.decl, 20, 2, &mut l);
assert!(l.rect[nsc2 as usize].w == 7 && l.rect[nsc2 as usize].h == 2);
layout(&v2.decl, 5, 2, &mut l);
assert!(l.rect[nsc2 as usize].w == 5 && l.rect[nsc2 as usize].h == 2);
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 10, &pal);
let mut nsc3: u64 = 0;
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.scroll("sc", Scroll { height: Sizing::fixed(10), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v3| v3.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc3 = v3.last_node as u64;
});
v3.finish_build();
layout(&v3.decl, 20, 10, &mut l);
assert!(l.rect[nsc3 as usize].w == 6 && l.rect[nsc3 as usize].h == 10);
layout(&v3.decl, 20, 2, &mut l);
assert!(l.rect[nsc3 as usize].w == 7 && l.rect[nsc3 as usize].h == 2);
let mut v4: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 2, &pal);
let mut nsc4: u64 = 0;
v4.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::End, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v4| {
v4.scroll("sc", Scroll { focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v4| v4.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc4 = v4.last_node as u64;
});
v4.finish_build();
layout(&v4.decl, 20, 2, &mut l);
assert!(l.rect[nsc4 as usize].w == 7 && l.rect[nsc4 as usize].x == 13);
layout(&v4.decl, 20, 3, &mut l);
assert!(l.rect[nsc4 as usize].w == 6 && l.rect[nsc4 as usize].x == 14);
// Row and Box parents also reflect allocated height (and bordered scroll drops phantom bar when inner_h == 0).
let mut v5: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 2, &pal);
let mut nsc5: u64 = 0;
let mut sib5: u32 = 0;
v5.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v5| {
v5.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v5| v5.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc5 = v5.last_node as u64;
v5.text("ok", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
sib5 = match v5.last_node_index() {
Some(i) => i,
None => NO_NODE,
};
});
v5.finish_build();
layout(&v5.decl, 20, 2, &mut l);
assert!(l.rect[nsc5 as usize].w == 7 && l.rect[sib5 as u64 as usize].x == 7);
let mut v6: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 4, &pal);
let mut nsc6: u64 = 0;
v6.box_keyed("b", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v6| {
v6.scroll("sc", Scroll { height: Sizing::fixed(4), focusable: true, border: Border::Single, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, selected: false, scrollbar: true }, |v6| v6.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc6 = v6.last_node as u64;
});
v6.finish_build();
layout(&v6.decl, 20, 4, &mut l);
assert!(l.rect[nsc6 as usize].w == 9 && l.rect[nsc6 as usize].h == 4);
layout(&v6.decl, 20, 2, &mut l);
assert!(l.rect[nsc6 as usize].w == 8 && l.rect[nsc6 as usize].h == 2);
Ok(())
});
}

#[test]
fn r9_auto_width_scroll_propagates_constrained_scrollbar_width_through_auto_width_wrappers() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(32);
// Unwrapped Scroll(w: tui.Sizing.Hug, h: tui.Sizing.Fill, scrollbar: true) at heights 2, 3 and narrow width 5.
let mut vu: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 20, 2, &pal);
let mut nscu: u64 = 0;
vu.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vu| {
vu.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vu| vu.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nscu = vu.last_node as u64;
});
vu.finish_build();
layout(&vu.decl, 20, 2, &mut l);
assert!(l.rect[nscu as usize].w == 7 && l.rect[nscu as usize].h == 2);
layout(&vu.decl, 20, 3, &mut l);
assert!(l.rect[nscu as usize].w == 6 && l.rect[nscu as usize].h == 3);
layout(&vu.decl, 5, 2, &mut l);
assert!(l.rect[nscu as usize].w == 5 && l.rect[nscu as usize].h == 2);
// Borderless Box(w: tui.Sizing.Hug, h: tui.Sizing.Fill) wrapping Scroll(w: tui.Sizing.Hug, h: tui.Sizing.Fill, scrollbar: true).
let mut vb: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 2, &pal);
let mut nscb: u64 = 0;
let mut nbb: u64 = 0;
vb.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vb| {
vb.box_keyed("b", Box { height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vb| {
vb.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vb| vb.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nscb = vb.last_node as u64;
});
nbb = vb.last_node as u64;
});
vb.finish_build();
layout(&vb.decl, 20, 2, &mut l);
assert!(l.rect[nbb as usize].w == 7 && l.rect[nbb as usize].h == 2);
assert!(l.rect[nscb as usize].w == 7 && l.rect[nscb as usize].h == 2);
assert!(tui_scroll_has_bar(&vb.decl, &l, nscb, 7, 2));
assert_eq!(tui_scroll_content_w(&vb.decl, &l, nscb, 7, 2), 6);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(20, 2);
paint(&vb.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_text(&g, 0, 0) == "a" && heme_terminal::cell_text(&g, 5, 0) == "f");
assert!(heme_terminal::cell_text(&g, 6, 0) == "█" && heme_terminal::cell_text(&g, 6, 1) == "│");
layout(&vb.decl, 20, 3, &mut l);
assert!(l.rect[nbb as usize].w == 6 && l.rect[nbb as usize].h == 3);
assert!(l.rect[nscb as usize].w == 6 && l.rect[nscb as usize].h == 3);
assert!(!tui_scroll_has_bar(&vb.decl, &l, nscb, 6, 3));
layout(&vb.decl, 5, 2, &mut l);
assert!(l.rect[nbb as usize].w == 5 && l.rect[nscb as usize].w == 5);
assert!(tui_scroll_has_bar(&vb.decl, &l, nscb, 5, 2));
// Bordered Box(w: tui.Sizing.Hug, h: tui.Sizing.Fill, tui.Border.Single) wrapping Scroll: inner_h 0/1/2/3 + narrow clamp.
let mut vbd: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 4, &pal);
let mut nscbd: u64 = 0;
let mut nbbd: u64 = 0;
vbd.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vbd| {
vbd.box_keyed("b", Box { height: Sizing::Fill, border: Border::Single, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |vbd| {
vbd.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vbd| vbd.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nscbd = vbd.last_node as u64;
});
nbbd = vbd.last_node as u64;
});
vbd.finish_build();
layout(&vbd.decl, 20, 4, &mut l);
assert!(l.rect[nbbd as usize].w == 9 && l.rect[nscbd as usize].w == 7 && l.rect[nscbd as usize].h == 2);
layout(&vbd.decl, 20, 5, &mut l);
assert!(l.rect[nbbd as usize].w == 8 && l.rect[nscbd as usize].w == 6 && l.rect[nscbd as usize].h == 3);
layout(&vbd.decl, 20, 3, &mut l);
assert!(l.rect[nbbd as usize].w == 9 && l.rect[nscbd as usize].w == 7 && l.rect[nscbd as usize].h == 1);
layout(&vbd.decl, 20, 2, &mut l);
assert!(l.rect[nbbd as usize].w == 8 && l.rect[nscbd as usize].w == 6 && l.rect[nscbd as usize].h == 0);
layout(&vbd.decl, 5, 4, &mut l);
assert!(l.rect[nbbd as usize].w == 5 && l.rect[nscbd as usize].w == 3 && l.rect[nscbd as usize].h == 2);
// Col wrapper (with nested Box), Row wrapper (both as wrapper and parent of wrapped Scroll),
// and auto-width Overlay wrapper propagate constrained height into Scroll width.
let mut vc: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 2, &pal);
let mut nscc: u64 = 0;
let mut nib: u64 = 0;
let mut nic: u64 = 0;
vc.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vc| {
vc.col_keyed("inner", Box { height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vc| {
vc.box_keyed("b", Box { height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vc| {
vc.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vc| vc.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nscc = vc.last_node as u64;
});
nib = vc.last_node as u64;
});
nic = vc.last_node as u64;
});
vc.finish_build();
layout(&vc.decl, 20, 2, &mut l);
assert!(l.rect[nic as usize].w == 7 && l.rect[nib as usize].w == 7 && l.rect[nscc as usize].w == 7);
layout(&vc.decl, 20, 3, &mut l);
assert!(l.rect[nic as usize].w == 6 && l.rect[nib as usize].w == 6 && l.rect[nscc as usize].w == 6);
let mut vr: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 2, &pal);
let mut nbr: u64 = 0;
let mut sib: u64 = 0;
let mut nrr: u64 = 0;
vr.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| {
vr.row_keyed("r", Box { height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| {
vr.box_keyed("b", Box { height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| vr.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vr| vr.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
nbr = vr.last_node as u64;
vr.text("ok", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
sib = match vr.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
nrr = vr.last_node as u64;
});
vr.finish_build();
layout(&vr.decl, 20, 2, &mut l);
assert!(l.rect[nrr as usize].w == 9 && l.rect[nbr as usize].w == 7 && l.rect[sib as usize].x == 7);
layout(&vr.decl, 20, 3, &mut l);
assert!(l.rect[nrr as usize].w == 8 && l.rect[nbr as usize].w == 6 && l.rect[sib as usize].x == 6);
// Explicit tui.Sizing.fixed(2) cap on wrapper resolves during tlay_measure; Overlay re-resolves width for height.
let mut vm: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 20, 10, &pal);
vm.box_keyed("b", Box { height: Sizing::fixed(2), background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vm| vm.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vm| vm.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
let nbm: u64 = vm.last_node as u64;
let mut nscv: u64 = 0;
vm.overlay("ov", Overlay { height: Sizing::Fill, backdrop: false, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |vm| {
vm.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vm| vm.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nscv = vm.last_node as u64;
});
let nov: u64 = vm.last_node as u64;
vm.finish_build();
layout(&vm.decl, 20, 2, &mut l);
assert_eq!(l.pref_w[nbm as usize], 7);
assert!(l.rect[nov as usize].w == 7 && l.rect[nscv as usize].w == 7);
layout(&vm.decl, 20, 3, &mut l);
assert!(l.rect[nov as usize].w == 6 && l.rect[nscv as usize].w == 6);
Ok(())
});
}

pub(crate) fn test_wrap_scroll_col(v: &mut View<LayoutTestMsg>, key: &str, align: Align, w: Sizing) -> (u64, u64) {
let mut nsc: u64 = 0;
v.col_keyed(key, Box { width: w, align, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("abcdef", TextOptions { width: Sizing::fixed(3), wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcdef\nx\ny", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
nsc = v.last_node as u64;
});
let nc: u64 = v.last_node as u64;
(nc, nsc)
}

pub(crate) fn test_assert_row_wrap_probe(pal: &Theme, l: &mut Laid, row_align: Align, col_align: Align) {
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 7, 5, pal);
let mut sib: u64 = 0;
let mut nc: u64 = 0;
let mut nsc: u64 = 0;
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, align: row_align, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
let _tup_1725: (u64, u64) = test_wrap_scroll_col(v, "c", col_align, Sizing::Hug);
nc = _tup_1725.0;
nsc = _tup_1725.1;
v.spacer(Sizing::Fill, Sizing::Fill);
sib = match v.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
v.finish_build();
layout(&v.decl, 7, 5, l);
assert!(l.rect[nc as usize].w == 6 && l.rect[nc as usize].h == 5);
assert!(l.rect[nsc as usize].w == 6 && l.rect[nsc as usize].h == 3);
assert!(!tui_scroll_has_bar(&v.decl, l, nsc, 6, 3));
assert!(l.rect[sib as usize].x == 6 && l.rect[sib as usize].w == 1);
layout(&v.decl, 7, 4, l);
assert!(l.rect[nc as usize].w == 7 && l.rect[nc as usize].h == 4);
assert!(l.rect[nsc as usize].w == 7 && l.rect[nsc as usize].h == 2);
assert!(tui_scroll_has_bar(&v.decl, l, nsc, 7, 2));
assert_eq!(tui_scroll_content_w(&v.decl, l, nsc, 7, 2), 6);
assert_eq!(l.rect[sib as usize].w, 0);
}

#[test]
fn r9_row_width_probe_uses_wrapped_height_for_auto_height_children() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(32);
// 7x5 Row with auto Col (wrapped "abcdef" at width 3 -> 2 rows + fill Scroll of 3 lines):
// Col expands to 5 rows so Scroll needs no bar (width 6) and fill sibling keeps 1 column;
// at 7x4 Col stays at 4 rows so Scroll gets 2 rows, needs a bar (width 7), sibling gets 0.
test_assert_row_wrap_probe(&pal, &mut l, Align::Start, Align::Stretch);
test_assert_row_wrap_probe(&pal, &mut l, Align::Start, Align::Start);
test_assert_row_wrap_probe(&pal, &mut l, Align::Center, Align::Start);
test_assert_row_wrap_probe(&pal, &mut l, Align::End, Align::Start);
test_assert_row_wrap_probe(&pal, &mut l, Align::Stretch, Align::Start);
// Bordered auto Box wrapping the Col inside an tui.Align.Start Row.
let mut vb: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 9, 7, &pal);
let mut nbb: u64 = 0;
let mut sibb: u64 = 0;
let mut ncb: u64 = 0;
let mut nscb: u64 = 0;
vb.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vb| {
vb.box_keyed("b", Box { border: Border::Single, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |vb| {
let _tup_1762: (u64, u64) = test_wrap_scroll_col(vb, "c", Align::Start, Sizing::Hug);
ncb = _tup_1762.0;
nscb = _tup_1762.1;
});
nbb = vb.last_node as u64;
vb.spacer(Sizing::Fill, Sizing::Fill);
sibb = match vb.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
vb.finish_build();
layout(&vb.decl, 9, 7, &mut l);
assert!(l.rect[nbb as usize].w == 8 && l.rect[nbb as usize].h == 7);
assert!(l.rect[ncb as usize].w == 6 && l.rect[ncb as usize].h == 5);
assert!(l.rect[nscb as usize].w == 6 && l.rect[nscb as usize].h == 3);
assert!(!tui_scroll_has_bar(&vb.decl, &l, nscb, 6, 3));
assert!(l.rect[sibb as usize].x == 8 && l.rect[sibb as usize].w == 1);
layout(&vb.decl, 9, 6, &mut l);
assert!(l.rect[nbb as usize].w == 9 && l.rect[nbb as usize].h == 6);
assert!(l.rect[ncb as usize].w == 7 && l.rect[ncb as usize].h == 4);
assert!(l.rect[nscb as usize].w == 7 && l.rect[nscb as usize].h == 2);
assert!(tui_scroll_has_bar(&vb.decl, &l, nscb, 7, 2));
assert_eq!(l.rect[sibb as usize].w, 0);
// Auto-width tui.Align.Start Row inside an tui.Align.Start Col (exercises tlay_width_for_height Row).
let mut vc: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 20, 5, &pal);
let mut okc: u64 = 0;
let mut nrc: u64 = 0;
let mut ncc: u64 = 0;
let mut nscc: u64 = 0;
vc.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vc| {
vc.row_keyed("r", Box { height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vc| {
let _tup_1786: (u64, u64) = test_wrap_scroll_col(vc, "ic", Align::Start, Sizing::Hug);
ncc = _tup_1786.0;
nscc = _tup_1786.1;
vc.text("ok", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
okc = match vc.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
nrc = vc.last_node as u64;
});
vc.finish_build();
layout(&vc.decl, 20, 5, &mut l);
assert!(l.rect[nrc as usize].w == 8 && l.rect[ncc as usize].w == 6 && l.rect[ncc as usize].h == 5);
assert!(!tui_scroll_has_bar(&vc.decl, &l, nscc, 6, 3) && l.rect[okc as usize].x == 6);
layout(&vc.decl, 20, 4, &mut l);
assert!(l.rect[nrc as usize].w == 9 && l.rect[ncc as usize].w == 7 && l.rect[ncc as usize].h == 4);
assert!(tui_scroll_has_bar(&vc.decl, &l, nscc, 7, 2) && l.rect[okc as usize].x == 7);
// Nested auto-height tui.Align.Start Row inside an outer tui.Align.Start Row with a fill sibling.
let mut vr: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 9, 5, &pal);
let mut okr: u64 = 0;
let mut nir: u64 = 0;
let mut sibr: u64 = 0;
let mut ncr: u64 = 0;
let mut nscr: u64 = 0;
vr.row_keyed("or", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| {
vr.row_keyed("ir", Box { align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vr| {
let _tup_1804: (u64, u64) = test_wrap_scroll_col(vr, "ic", Align::Start, Sizing::Hug);
ncr = _tup_1804.0;
nscr = _tup_1804.1;
vr.text("ok", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
okr = match vr.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
nir = vr.last_node as u64;
vr.spacer(Sizing::Fill, Sizing::Fill);
sibr = match vr.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
vr.finish_build();
layout(&vr.decl, 9, 5, &mut l);
assert!(l.rect[nir as usize].w == 8 && l.rect[nir as usize].h == 5 && l.rect[ncr as usize].w == 6);
assert!(!tui_scroll_has_bar(&vr.decl, &l, nscr, 6, 3) && l.rect[okr as usize].x == 6);
assert!(l.rect[sibr as usize].x == 8 && l.rect[sibr as usize].w == 1);
layout(&vr.decl, 9, 4, &mut l);
assert!(l.rect[nir as usize].w == 9 && l.rect[nir as usize].h == 4 && l.rect[ncr as usize].w == 7);
assert!(tui_scroll_has_bar(&vr.decl, &l, nscr, 7, 2) && l.rect[okr as usize].x == 7);
assert_eq!(l.rect[sibr as usize].w, 0);
// Fill-width Col child inside auto-width tui.Align.Start Row solves main-axis width before wrap probe.
let mut vf: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 20, 5, &pal);
let mut okf: u64 = 0;
let mut nrf: u64 = 0;
let mut ncf: u64 = 0;
let mut nscf: u64 = 0;
vf.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vf| {
vf.row_keyed("r", Box { height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vf| {
let _tup_1826: (u64, u64) = test_wrap_scroll_col(vf, "ic", Align::Start, Sizing::Fill);
ncf = _tup_1826.0;
nscf = _tup_1826.1;
vf.text("ok", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
okf = match vf.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
nrf = vf.last_node as u64;
});
vf.finish_build();
layout(&vf.decl, 20, 5, &mut l);
assert!(l.rect[nrf as usize].w == 8 && l.rect[ncf as usize].w == 6 && !tui_scroll_has_bar(&vf.decl, &l, nscf, 6, 3));
assert_eq!(l.rect[okf as usize].x, 6);
layout(&vf.decl, 20, 4, &mut l);
assert!(l.rect[nrf as usize].w == 9 && l.rect[ncf as usize].w == 7 && tui_scroll_has_bar(&vf.decl, &l, nscf, 7, 2));
assert_eq!(l.rect[okf as usize].x, 7);
// Direct auto-height Scroll with wrapped text inside an tui.Align.Start Row.
let mut vs: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(16, 7, 3, &pal);
let mut nscs: u64 = 0;
let mut sibs: u64 = 0;
vs.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vs| {
vs.scroll("sc", Scroll { focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |vs| {
vs.text("abcdef", TextOptions { width: Sizing::fixed(3), wrap: true, foreground: Color { raw: 0 }, background: Color { raw: 0 }, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
vs.text("abcdef", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
nscs = vs.last_node as u64;
vs.spacer(Sizing::Fill, Sizing::Fill);
sibs = match vs.last_node_index() {
Some(i) => i as u64,
None => NO_NODE as u64,
};
});
vs.finish_build();
layout(&vs.decl, 7, 3, &mut l);
assert!(l.rect[nscs as usize].w == 6 && l.rect[nscs as usize].h == 3 && !tui_scroll_has_bar(&vs.decl, &l, nscs, 6, 3));
assert!(l.rect[sibs as usize].x == 6 && l.rect[sibs as usize].w == 1);
layout(&vs.decl, 7, 2, &mut l);
assert!(l.rect[nscs as usize].w == 7 && l.rect[nscs as usize].h == 2 && tui_scroll_has_bar(&vs.decl, &l, nscs, 7, 2));
assert_eq!(l.rect[sibs as usize].w, 0);
// Explicit tui.Sizing.fixed(5) vs tui.Sizing.fixed(4) height cap on auto-width tui.Align.Start Row during tlay_measure.
let mut vm: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 20, 10, &pal);
vm.row_keyed("r5", Box { height: Sizing::fixed(5), align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vm| {
let (_nc5, _nsc5) = test_wrap_scroll_col(vm, "c5", Align::Start, Sizing::Hug);
});
let nr5: u64 = vm.last_node as u64;
vm.row_keyed("r4", Box { height: Sizing::fixed(4), align: Align::Start, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |vm| {
let (_nc4, _nsc4) = test_wrap_scroll_col(vm, "c4", Align::Start, Sizing::Hug);
});
let nr4: u64 = vm.last_node as u64;
vm.finish_build();
layout(&vm.decl, 20, 10, &mut l);
assert!(l.pref_w[nr5 as usize] == 6 && l.pref_w[nr4 as usize] == 7);
Ok(())
});
}

pub(crate) fn r16_nest_boxes_then_overlay(v: &mut View<LayoutTestMsg>, rem: u64) -> u32 {
if rem == 0 {
v.overlay("ov", Overlay { background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("hello", TextOptions { foreground: Color { raw: 0 }, background: Color { raw: 0 }, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
return v.last_node;
}
let mut node: u32 = 0;
v.box_keyed("b", Box { background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
node = r16_nest_boxes_then_overlay(v, rem - 1);
});
node
}

#[test]
fn r16_tlay_measure_resets_depth_at_overlay_and_preserves_dfs_overlay_order() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut l: Laid = Laid::new(256);
// Overlay at depth 127 (root=0 + 126 boxes) is reached and its child is measured from depth 0.
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(256, 20, 5, &pal);
let mut ov1: u32 = 0;
v1.box_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v1| {
ov1 = r16_nest_boxes_then_overlay(v1, 126);
});
v1.finish_build();
layout(&v1.decl, 20, 5, &mut l);
assert!(l.overlays.len() == 1 && l.overlays[0] == ov1);
assert!(l.pref_w[ov1 as u64 as usize] == 5 && l.pref_h[ov1 as u64 as usize] == 1);
assert!(l.rect[ov1 as u64 as usize].w == 5 && l.rect[ov1 as u64 as usize].h == 1);
// Overlay at depth 128 (root=0 + 127 boxes) remains skipped.
let mut v2: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(256, 20, 5, &pal);
v2.box_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v2| {
let _ = r16_nest_boxes_then_overlay(v2, 127);
});
v2.finish_build();
layout(&v2.decl, 20, 5, &mut l);
assert_eq!(l.overlays.len() as u64, 0);
// Nested overlays stay in exact DFS declaration order: [a, a1, b].
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(32, 20, 5, &pal);
let mut na1: u32 = 0;
let mut na: u32 = 0;
let mut nb: u32 = 0;
v3.box_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
v3.overlay("a", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), padding: Insets::x(1), background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v3| {
v3.overlay("a1", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(1), padding: Insets::x(1), background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
na1 = v3.last_node;
});
na = v3.last_node;
v3.overlay("b", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(1), padding: Insets::x(1), background: Color { raw: 0 }, border_color: Color { raw: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
nb = v3.last_node;
});
v3.finish_build();
layout(&v3.decl, 20, 5, &mut l);
assert!(l.overlays.len() == 3 && l.overlays[0] == na && l.overlays[1] == na1 && l.overlays[2] == nb);
Ok(())
});
}

pub(crate) fn test_probe_update(l: &mut Laid, key: u64, val: u64) {
let _budget = AllocBudget::new(0);
probe_put(l, key, val);
}

#[test]
fn tui_hit_test_returns_none_on_mismatched_laid_and_skips_stale_overlay_indices() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v1: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 4, &pal);
test_box(&mut v1, "only", Sizing::fixed(10), Sizing::fixed(4));
let n1: u32 = v1.last_node;
v1.finish_build();
let mut v3: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 4, &pal);
v3.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: Color { raw: 0 }, hover_background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v3| {
test_box(v3, "a", Sizing::fixed(4), Sizing::fixed(2));
test_box(v3, "b", Sizing::fixed(4), Sizing::fixed(2));
});
v3.finish_build();
let l_empty: Laid = Laid::new(8);
assert!(matches!(hit_test(&v1.decl, &l_empty, 0, 0), None));
let mut l3: Laid = Laid::new(8);
layout(&v3.decl, 10, 4, &mut l3);
assert!(matches!(hit_test(&v1.decl, &l3, 0, 0), None));
let mut l1: Laid = Laid::new(8);
layout(&v1.decl, 10, 4, &mut l1);
assert!(matches!(hit_test(&v3.decl, &l1, 0, 0), None));
let mut l_px: Laid = Laid::new(8);
layout(&v1.decl, 10, 4, &mut l_px);
l_px.pos_x.clear();
assert!(matches!(hit_test(&v1.decl, &l_px, 0, 0), None));
let mut l_py: Laid = Laid::new(8);
layout(&v1.decl, 10, 4, &mut l_py);
l_py.pos_y.clear();
assert!(matches!(hit_test(&v1.decl, &l_py, 0, 0), None));
let mut l_in: Laid = Laid::new(8);
layout(&v1.decl, 10, 4, &mut l_in);
l_in.inner.clear();
assert!(matches!(hit_test(&v1.decl, &l_in, 0, 0), None));
let mut l_ix: Laid = Laid::new(8);
layout(&v1.decl, 10, 4, &mut l_ix);
l_ix.in_x.clear();
assert!(matches!(hit_test(&v1.decl, &l_ix, 0, 0), None));
let mut l_iy: Laid = Laid::new(8);
layout(&v1.decl, 10, 4, &mut l_iy);
l_iy.in_y.clear();
assert!(matches!(hit_test(&v1.decl, &l_iy, 0, 0), None));
l1.overlays.push(99);
let hit_ok: u32 = match hit_test(&v1.decl, &l1, 1, 1) {
Some(h) => h.node,
None => NO_NODE,
};
assert_eq!(hit_ok, n1);
Ok(())
});
}

#[test]
fn tui_scroll_has_bar_returns_false_when_content_h_or_slot_is_out_of_bounds() {
rt::testing::check(|| {
let pal: Theme = test_pal();
let mut v: View<LayoutTestMsg> = View::<LayoutTestMsg>::new(8, 10, 4, &pal);
v.scroll("sc", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, background: Color { raw: 0 }, border_color: Color { raw: 0 }, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| test_box(v, "tall", Sizing::fixed(4), Sizing::fixed(5)));
let sn: u64 = v.last_node as u64;
v.finish_build();
let mut l: Laid = Laid::new(8);
layout(&v.decl, 10, 4, &mut l);
assert!(tui_scroll_has_bar(&v.decl, &l, sn, 6, 2));
// Exercise scroll_bar states and out-of-bounds idx while content_h and slot are populated.
l.scroll_bar[sn as usize] = SCROLL_BAR_ON;
assert!(tui_scroll_has_bar(&v.decl, &l, sn, 6, 2));
assert!(!tui_scroll_has_bar(&v.decl, &l, sn, 6, 5));
l.scroll_bar[sn as usize] = SCROLL_BAR_OFF;
assert!(!tui_scroll_has_bar(&v.decl, &l, sn, 6, 2));
l.scroll_bar[sn as usize] = SCROLL_BAR_AUTO;
assert!(tui_scroll_has_bar(&v.decl, &l, sn, 6, 2));
assert!(!tui_scroll_has_bar(&v.decl, &l, 99, 6, 2));
l.scroll_bar.clear();
assert!(tui_scroll_has_bar(&v.decl, &l, sn, 6, 2));
let mut l1: Laid = Laid::new(8);
layout(&v.decl, 10, 4, &mut l1);
l1.scroll_bar[sn as usize] = SCROLL_BAR_ON;
l1.content_h.clear();
assert!(!tui_scroll_has_bar(&v.decl, &l1, sn, 6, 2));
l1.scroll_bar[sn as usize] = SCROLL_BAR_AUTO;
assert!(!tui_scroll_has_bar(&v.decl, &l1, sn, 6, 2));
l1.scroll_bar.clear();
assert!(!tui_scroll_has_bar(&v.decl, &l1, sn, 6, 2));
assert!(!tui_scroll_has_bar(&v.decl, &l1, 99, 6, 2));
// With l.content_h populated and d.slot cleared, scrollbar, hit_test, paint, and bounds stay safe.
let mut l2: Laid = Laid::new(8);
layout(&v.decl, 10, 4, &mut l2);
let child_n: u64 = v.decl.first_child[sn as usize] as u64;
v.decl.slot.clear();
assert!(!tui_scroll_has_bar(&v.decl, &l2, sn, 6, 2));
let _ = hit_test(&v.decl, &l2, 1, 1);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v.decl, &l2, &pal, &mut g2);
assert!(heme_terminal::cell_text(&g2, 5, 0) == " " && heme_terminal::verify_invariants(&g2));
let vis_child: heme_ui_tokens::Area = node_visible_rect(&v.decl, &l2, child_n);
assert!(vis_child.x == 0 && vis_child.y == 0 && vis_child.w == 4 && vis_child.h == l2.inner[sn as usize].h && l2.inner[sn as usize].h == 4);
Ok(())
});
}

#[test]
fn tlay_probe_put_updates_existing_key_at_half_load_without_growing() {
rt::testing::check(|| {
let mut l: Laid = Laid::new(0);
for k in 0u64..128 {
probe_put(&mut l, k + 1, k * 10);
}
assert!(l.probe_keys.len() == 256 && l.probe_len == 128);
test_probe_update(&mut l, 43, 9999);
assert!(l.probe_keys.len() == 256 && l.probe_len == 128);
let got_updated: u64 = match probe_get(&l, 43) {
Some(v) => v,
None => 0,
};
assert_eq!(got_updated, 9999);
probe_put(&mut l, 129, 1290);
assert!(l.probe_keys.len() == 512 && l.probe_len == 129);
let got_after: u64 = match probe_get(&l, 43) {
Some(v) => v,
None => 0,
};
let got_new: u64 = match probe_get(&l, 129) {
Some(v) => v,
None => 0,
};
assert!(got_after == 9999 && got_new == 1290);
Ok(())
});
}

#[test]
fn decl_text_cap_saturating_multiply() {
rt::testing::check(|| {
let half: u64 = u64::MAX / 32;
assert_eq!(decl_text_cap(0), 256);
assert_eq!(decl_text_cap(10), 320);
assert_eq!(decl_text_cap(half), half * 32);
assert_eq!(decl_text_cap(half + 1), u64::MAX);
assert_eq!(decl_text_cap(u64::MAX), u64::MAX);
Ok(())
});
}

pub(crate) fn test_laid_clear_nodes(l: &mut Laid) {
let _budget = AllocBudget::new(0);
laid_clear_nodes(l);
}

#[test]
fn laid_clear_nodes_allocates_zero_heap_bytes() {
rt::testing::check(|| {
let mut l = Laid::new(8);
l.place_visits = 3;
test_laid_clear_nodes(&mut l);
assert_eq!(l.place_visits, 0);
Ok(())
});
}
