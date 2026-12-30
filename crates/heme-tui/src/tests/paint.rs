//! `pkg/tui/paint_tests.blood`.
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
use crate::tests_r10::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_runtime::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

pub(crate) fn paint_place(l: &mut Laid, idx: u64, rect: heme_ui_tokens::Area, inner: heme_ui_tokens::Area) {
l.rect[idx as usize] = rect;
l.inner[idx as usize] = inner;
l.pos_x[idx as usize] = rect.x as i64;
l.pos_y[idx as usize] = rect.y as i64;
l.in_x[idx as usize] = inner.x as i64;
l.in_y[idx as usize] = inner.y as i64;
}

pub(crate) fn paint_cells(g: &heme_terminal::Grid, row: u64, col0: u64, n: u64) -> Str {
let mut s: Str = Str::new();
for k in 0..n {
s.push_str(&heme_terminal::cell_text(g, col0 + k, row));
}
s
}

pub(crate) fn paint_cell_text(g: &heme_terminal::Grid, col: u64, row: u64) -> Str {
heme_terminal::cell_text(g, col, row)
}

pub(crate) fn paint_progress_style(permille: u16, width: u16) -> ProgressOptions {
ProgressOptions { width: Sizing::fixed(width), permille, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), track_color: heme_ui_tokens::PackedColor::default(), attributes: 0 }
}

pub(crate) fn paint_palette() -> Theme {
Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor)
}

pub(crate) fn paint_warm_loop(d: &Decl, l: &Laid, pal: &Theme, g: &mut heme_terminal::Grid) {
let _budget = AllocBudget::new(0);
for _i in 0..8u64 {
paint(d, l, pal, g);
}
}

#[test]
fn tui_paint_text_truncation_wrap_and_rich_spans() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(32, 20, 8, &pal);
v.reset(20, 8, 0, Id::none(), Id::none(), &pal);
v.text("Hello", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("abcdefghij", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("aaaa bbbb", TextOptions { wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("abc", Style { foreground: pal.danger.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("def", Style { foreground: pal.ok.foreground, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
assert_eq!(v.decl.len(), 4);
let mut l: Laid = Laid::new(16);
l.prepare(v.decl.len(), 20, 8);
paint_place(&mut l, 0, heme_ui_tokens::Area::new(1, 0, 5, 1), heme_ui_tokens::Area::new(1, 0, 5, 1));
paint_place(&mut l, 1, heme_ui_tokens::Area::new(0, 1, 5, 1), heme_ui_tokens::Area::new(0, 1, 5, 1));
paint_place(&mut l, 2, heme_ui_tokens::Area::new(0, 2, 4, 2), heme_ui_tokens::Area::new(0, 2, 4, 2));
paint_place(&mut l, 3, heme_ui_tokens::Area::new(0, 5, 10, 1), heme_ui_tokens::Area::new(0, 5, 10, 1));
let mut g: heme_terminal::Grid = heme_terminal::new_grid(20, 8);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 0, 1, 5), "Hello");
assert_eq!(&*paint_cells(&g, 1, 0, 5), "abcd…");
assert_eq!(&*paint_cells(&g, 2, 0, 4), "aaaa");
assert_eq!(&*paint_cells(&g, 3, 0, 4), "bbbb");
assert_eq!(&*paint_cells(&g, 5, 0, 6), "abcdef");
assert!(heme_terminal::cell_style(&g, 0, 5).fg == heme_terminal::unpack_color(pal.danger.foreground.raw()));
assert!(heme_terminal::cell_style(&g, 3, 5).fg == heme_terminal::unpack_color(pal.ok.foreground.raw()));
assert!((heme_terminal::cell_style(&g, 4, 5).attr.bits & heme_ui_tokens::ATTR_BOLD) != 0);
assert_eq!((heme_terminal::cell_style(&g, 0, 5).attr.bits & heme_ui_tokens::ATTR_BOLD), 0);
Ok(())
});
}

#[test]
fn tui_paint_dividers_and_ascii_border_fallback() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(32, 12, 6, &pal);
v.reset(12, 6, 0, Id::none(), Id::none(), &pal);
v.divider(DividerOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single, axis: Axis::Horizontal });
v.divider(DividerOptions { axis: Axis::Vertical, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single });
v.box_keyed("panel", Box { border: Border::Single, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| v.text("hi", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert_eq!(v.decl.len(), 4);
let mut l: Laid = Laid::new(16);
l.prepare(v.decl.len(), 12, 6);
paint_place(&mut l, 0, heme_ui_tokens::Area::new(1, 0, 6, 1), heme_ui_tokens::Area::new(1, 0, 6, 1));
paint_place(&mut l, 1, heme_ui_tokens::Area::new(0, 1, 1, 3), heme_ui_tokens::Area::new(0, 1, 1, 3));
paint_place(&mut l, 2, heme_ui_tokens::Area::new(2, 1, 8, 4), heme_ui_tokens::Area::new(3, 2, 6, 2));
paint_place(&mut l, 3, heme_ui_tokens::Area::new(3, 2, 6, 1), heme_ui_tokens::Area::new(3, 2, 6, 1));
let mut ga: heme_terminal::Grid = heme_terminal::new_grid(12, 6);
ga.glyphs = heme_terminal::Glyphs::Ascii;
paint(&v.decl, &l, &pal, &mut ga);
assert_eq!(&*paint_cell_text(&ga, 1, 0), "-");
assert_eq!(&*paint_cell_text(&ga, 5, 0), "-");
assert_eq!(&*paint_cell_text(&ga, 0, 2), "|");
assert_eq!(&*paint_cell_text(&ga, 2, 1), "+");
assert_eq!(&*paint_cell_text(&ga, 3, 1), "-");
assert_eq!(&*paint_cell_text(&ga, 2, 2), "|");
assert_eq!(&*paint_cell_text(&ga, 9, 4), "+");
assert_eq!(&*paint_cells(&ga, 2, 3, 2), "hi");
let mut gu: heme_terminal::Grid = heme_terminal::new_grid(12, 6);
paint(&v.decl, &l, &pal, &mut gu);
assert_eq!(&*paint_cell_text(&gu, 1, 0), "─");
assert_eq!(&*paint_cell_text(&gu, 0, 2), "│");
assert_eq!(&*paint_cell_text(&gu, 2, 1), "┌");
assert_eq!(&*paint_cell_text(&gu, 9, 4), "┘");
Ok(())
});
}

#[test]
fn tui_paint_progress_unicode_and_ascii() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(16, 12, 3, &pal);
v.reset(12, 3, 0, Id::none(), Id::none(), &pal);
v.progress(paint_progress_style(0, 10));
v.progress(paint_progress_style(500, 10));
v.progress(paint_progress_style(1000, 10));
let mut l: Laid = Laid::new(8);
l.prepare(v.decl.len(), 12, 3);
for i in 0..3u64 {
let a: heme_ui_tokens::Area = heme_ui_tokens::Area::new(0, i as u16, 10, 1);
paint_place(&mut l, i, a, a);
}
let mut g: heme_terminal::Grid = heme_terminal::new_grid(12, 3);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 0, 0, 10), "░░░░░░░░░░");
assert_eq!(&*paint_cells(&g, 1, 0, 5), "█████");
assert_eq!(&*paint_cells(&g, 1, 5, 5), "░░░░░");
assert_eq!(&*paint_cells(&g, 2, 0, 10), "██████████");
let mut va: View<i32> = View::<i32>::new(8, 6, 1, &pal);
va.reset(6, 1, 0, Id::none(), Id::none(), &pal);
va.progress(paint_progress_style(500, 4));
let mut la: Laid = Laid::new(4);
la.prepare(va.decl.len(), 6, 1);
let aa: heme_ui_tokens::Area = heme_ui_tokens::Area::new(0, 0, 4, 1);
paint_place(&mut la, 0, aa, aa);
let mut ga: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
ga.glyphs = heme_terminal::Glyphs::Ascii;
paint(&va.decl, &la, &pal, &mut ga);
assert_eq!(&*paint_cells(&ga, 0, 0, 4), "##--");
Ok(())
});
}

#[test]
fn tui_paint_button_focus_mono_reverse_and_primary_contrast() {
rt::testing::check(|| {
let mono: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let fid: Id = Id::root().child("go");
let mut v: View<i32> = View::<i32>::new(8, 12, 3, &mono);
v.reset(12, 3, 0, fid, Id::none(), &mono);
v.button("go", "Run", 1, ButtonOptions { emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
let mut l: Laid = Laid::new(4);
l.prepare(v.decl.len(), 12, 3);
let a: heme_ui_tokens::Area = heme_ui_tokens::Area::new(0, 0, 5, 1);
paint_place(&mut l, 0, a, a);
let mut gm: heme_terminal::Grid = heme_terminal::new_grid(12, 3);
paint(&v.decl, &l, &mono, &mut gm);
assert_eq!(&*paint_cells(&gm, 0, 1, 3), "Run");
let attr: u16 = heme_terminal::cell_style(&gm, 1, 0).attr.bits;
assert!((attr & heme_ui_tokens::ATTR_BOLD) != 0);
assert!((attr & heme_ui_tokens::ATTR_UNDERLINE) != 0);
assert!((attr & heme_ui_tokens::ATTR_REVERSE) != 0);
let pal: Theme = paint_palette();
let mut v2: View<i32> = View::<i32>::new(8, 12, 3, &pal);
v2.reset(12, 3, 0, fid, Id::none(), &pal);
v2.button("go", "Run", 2, ButtonOptions { emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
let mut l2: Laid = Laid::new(4);
l2.prepare(v2.decl.len(), 12, 3);
paint_place(&mut l2, 0, a, a);
let mut gt: heme_terminal::Grid = heme_terminal::new_grid(12, 3);
paint(&v2.decl, &l2, &pal, &mut gt);
assert_eq!(&*paint_cells(&gt, 0, 1, 3), "Run");
assert!(heme_terminal::cell_style(&gt, 1, 0).fg == heme_terminal::unpack_color(pal.base.raw()));
assert!(heme_terminal::cell_style(&gt, 1, 0).bg == heme_terminal::unpack_color(pal.accent.foreground.raw()));
let attr2: u16 = heme_terminal::cell_style(&gt, 1, 0).attr.bits;
assert_eq!((attr2 & heme_ui_tokens::ATTR_REVERSE), 0);
Ok(())
});
}

#[test]
fn tui_paint_input_cursor_placement_and_scrolling() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let fid: Id = Id::root().child("inp");
let mut v: View<i32> = View::<i32>::new(8, 10, 3, &pal);
v.reset(10, 3, 0, fid, Id::none(), &pal);
v.input_box("inp", "hello world", InputOptions { cursor_col: 4, scroll_x: 2, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_row: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
let mut l: Laid = Laid::new(4);
l.prepare(v.decl.len(), 10, 3);
let a: heme_ui_tokens::Area = heme_ui_tokens::Area::new(0, 0, 6, 1);
paint_place(&mut l, 0, a, a);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 3);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 0, 0, 6), "llo wo");
assert!(g.cursor_visible);
assert!(g.cursor_col == 2 && g.cursor_row == 0);
let fid2: Id = Id::root().child("ml");
let mut v2: View<i32> = View::<i32>::new(8, 10, 4, &pal);
v2.reset(10, 4, 0, fid2, Id::none(), &pal);
v2.input_box("ml", "one\ntwo\nthree", InputOptions { cursor_col: 1, cursor_row: 2, scroll_y: 1, multiline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, scroll_x: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
let mut l2: Laid = Laid::new(4);
l2.prepare(v2.decl.len(), 10, 4);
let a2: heme_ui_tokens::Area = heme_ui_tokens::Area::new(0, 0, 5, 2);
paint_place(&mut l2, 0, a2, a2);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v2.decl, &l2, &pal, &mut g2);
assert_eq!(&*paint_cells(&g2, 0, 0, 3), "two");
assert_eq!(&*paint_cells(&g2, 1, 0, 5), "three");
assert!(g2.cursor_visible);
assert!(g2.cursor_col == 1 && g2.cursor_row == 1);
Ok(())
});
}

#[test]
fn tui_paint_scroll_offset_clip_and_scrollbar() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(16, 10, 4, &pal);
v.reset(10, 4, 0, Id::none(), Id::none(), &pal);
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, offset_y: 1, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.text("0123456789", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("0123456789", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("ok", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
assert_eq!(v.decl.len(), 4);
let mut l: Laid = Laid::new(16);
l.prepare(v.decl.len(), 10, 4);
paint_place(&mut l, 0, heme_ui_tokens::Area::new(0, 0, 8, 3), heme_ui_tokens::Area::new(0, 0, 8, 3));
paint_place(&mut l, 1, heme_ui_tokens::Area::new(0, 0, 10, 1), heme_ui_tokens::Area::new(0, 0, 10, 1));
paint_place(&mut l, 2, heme_ui_tokens::Area::new(0, 1, 10, 1), heme_ui_tokens::Area::new(0, 1, 10, 1));
paint_place(&mut l, 3, heme_ui_tokens::Area::new(0, 2, 10, 1), heme_ui_tokens::Area::new(0, 2, 10, 1));
l.content_h[0] = 10;
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 0, 0, 7), "0123456");
assert_eq!(&*paint_cell_text(&g, 7, 0), "█");
assert_eq!(&*paint_cell_text(&g, 8, 0), " ");
assert_eq!(&*paint_cell_text(&g, 9, 0), " ");
assert_eq!(&*paint_cells(&g, 1, 0, 2), "ok");
assert_eq!(&*paint_cell_text(&g, 7, 1), "│");
assert_eq!(&*paint_cell_text(&g, 0, 2), " ");
assert_eq!(&*paint_cell_text(&g, 0, 3), " ");
Ok(())
});
}

#[test]
fn tui_paint_overlay_on_top_and_canvas_area_lookup() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(16, 10, 3, &pal);
v.reset(10, 3, 0, Id::none(), Id::none(), &pal);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("base", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("dlg", Overlay { backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.text("OVER", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
});
v.canvas("plot", CanvasOptions { tag: 7, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, height: Sizing::Fill, focusable: false });
let cid: Id = v.last_id();
assert_eq!(v.decl.len(), 5);
assert_eq!(v.decl.canvases.len() as u64, 1);
let mut l: Laid = Laid::new(16);
l.prepare(v.decl.len(), 10, 3);
paint_place(&mut l, 0, heme_ui_tokens::Area::new(0, 0, 10, 2), heme_ui_tokens::Area::new(0, 0, 10, 2));
paint_place(&mut l, 1, heme_ui_tokens::Area::new(0, 0, 4, 1), heme_ui_tokens::Area::new(0, 0, 4, 1));
paint_place(&mut l, 2, heme_ui_tokens::Area::new(0, 0, 4, 1), heme_ui_tokens::Area::new(0, 0, 4, 1));
paint_place(&mut l, 3, heme_ui_tokens::Area::new(0, 0, 4, 1), heme_ui_tokens::Area::new(0, 0, 4, 1));
paint_place(&mut l, 4, heme_ui_tokens::Area::new(2, 2, 3, 1), heme_ui_tokens::Area::new(2, 2, 3, 1));
l.overlays.push(2);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 3);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 0, 0, 4), "OVER");
assert!(heme_terminal::cell_style(&g, 0, 0).bg == heme_terminal::unpack_color(pal.overlay.raw()));
let found: bool = match canvas_area(&v.decl, &l, cid) {
Some(value) => value == heme_ui_tokens::Area::new(2, 2, 3, 1),
None => false,
};
assert!(found);
let by_tag: bool = match canvas_area_by_tag(&v.decl, &l, 7) {
Some(value) => value == heme_ui_tokens::Area::new(2, 2, 3, 1),
None => false,
};
assert!(by_tag);
assert!(matches!(canvas_area_by_tag(&v.decl, &l, 9), None));
assert!(matches!(canvas_area(&v.decl, &l, Id::none()), None));
Ok(())
});
}

#[test]
fn tui_paint_warm_zero_allocations() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(16, 12, 4, &pal);
v.reset(12, 4, 0, Id::none(), Id::none(), &pal);
v.box_keyed("panel", Box { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| {
v.text("warm paint", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.progress(paint_progress_style(250, 6));
});
let mut l: Laid = Laid::new(16);
l.prepare(v.decl.len(), 12, 4);
paint_place(&mut l, 0, heme_ui_tokens::Area::new(0, 0, 12, 4), heme_ui_tokens::Area::new(1, 1, 10, 2));
paint_place(&mut l, 1, heme_ui_tokens::Area::new(1, 1, 10, 1), heme_ui_tokens::Area::new(1, 1, 10, 1));
paint_place(&mut l, 2, heme_ui_tokens::Area::new(1, 2, 6, 1), heme_ui_tokens::Area::new(1, 2, 6, 1));
let mut g: heme_terminal::Grid = heme_terminal::new_grid(12, 4);
paint(&v.decl, &l, &pal, &mut g);
paint_warm_loop(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 1, 1, 10), "warm paint");
Ok(())
});
}

#[test]
fn tpnt_adjacent_ascii_and_cjk_in_shared_buffer_terminates() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let mut v: View<u8> = View::<u8>::new(8, 10, 2, &pal);
v.row_keyed("r", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("A", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("B", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("界", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
});
v.finish_build();
let mut l: Laid = Laid::new(8);
layout(&v.decl, 10, 2, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*heme_terminal::cell_text(&g, 0, 0), "A");
assert_eq!(&*heme_terminal::cell_text(&g, 1, 0), "界");
assert_eq!(&*heme_terminal::cell_text(&g, 3, 0), "B");
assert_eq!(&*heme_terminal::cell_text(&g, 4, 0), "界");
Ok(())
});
}

#[test]
fn tui_paint_per_side_borders_on_parent_bg_and_ascii_fallback() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let parent_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 20, 30);
let box_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(60, 70, 80);
let bar_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 0);
let lt_id: Id = Id::root().child("r").child("left_col").child("lt");
let mut v: View<u8> = View::<u8>::new(32, 12, 4, &pal);
v.reset(12, 4, 0, lt_id, Id::none(), &pal);
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: parent_bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.col_keyed("left_col", Box { width: Sizing::fixed(6), height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.box_keyed("lt", Box { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, border: Border::LeftThick, background: box_bg, border_color: bar_fg, hover_background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, selected: false }, |v| v.text("hi", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.box_keyed("sp", Box { width: Sizing::fixed(6), height: Sizing::fixed(1), border: Border::SplitThick, background: box_bg, border_color: bar_fg, hover_background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| v.text("ok", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.box_keyed("ln", Box { width: Sizing::fixed(6), height: Sizing::fixed(1), border: Border::LeftThin, background: box_bg, border_color: bar_fg, hover_background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| v.text("a", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
});
v.box_keyed("tt", Box { width: Sizing::fixed(5), height: Sizing::fixed(2), border: Border::TopThin, background: box_bg, border_color: bar_fg, hover_background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| v.text("top", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 12, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(12, 4);
paint(&v.decl, &l, &pal, &mut g);
// Border.LeftThick: ┃ on parent_bg, inner filled with box_bg, explicit border_fg preserved when focused.
assert!(paint_cell_text(&g, 0, 0) == "┃" && paint_cell_text(&g, 0, 1) == "┃");
let lt_st: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
assert!(lt_st.fg == heme_terminal::unpack_color(bar_fg.raw()));
assert!(lt_st.bg == heme_terminal::unpack_color(parent_bg.raw()));
assert_eq!((lt_st.attr.bits & heme_ui_tokens::ATTR_BOLD), 0);
assert_eq!(&*paint_cells(&g, 0, 1, 2), "hi");
assert!(heme_terminal::cell_style(&g, 1, 0).bg == heme_terminal::unpack_color(box_bg.raw()));
assert!(heme_terminal::cell_style(&g, 5, 1).bg == heme_terminal::unpack_color(box_bg.raw()));
// Border.SplitThick: ┃ on both left and right, inner filled with box_bg.
assert!(paint_cell_text(&g, 0, 2) == "┃" && paint_cell_text(&g, 5, 2) == "┃");
assert!(heme_terminal::cell_style(&g, 0, 2).bg == heme_terminal::unpack_color(parent_bg.raw()));
assert!(heme_terminal::cell_style(&g, 5, 2).bg == heme_terminal::unpack_color(parent_bg.raw()));
assert_eq!(&*paint_cells(&g, 2, 1, 2), "ok");
assert!(heme_terminal::cell_style(&g, 4, 2).bg == heme_terminal::unpack_color(box_bg.raw()));
// Border.LeftThin: │ on parent_bg.
assert_eq!(&*paint_cell_text(&g, 0, 3), "│");
assert!(heme_terminal::cell_style(&g, 0, 3).bg == heme_terminal::unpack_color(parent_bg.raw()));
assert_eq!(&*paint_cell_text(&g, 1, 3), "a");
// Border.TopThin: ─ on parent_bg, inner row filled with box_bg.
assert_eq!(&*paint_cells(&g, 0, 6, 5), "─────");
assert!(heme_terminal::cell_style(&g, 6, 0).bg == heme_terminal::unpack_color(parent_bg.raw()));
assert_eq!(&*paint_cells(&g, 1, 6, 3), "top");
assert!(heme_terminal::cell_style(&g, 10, 1).bg == heme_terminal::unpack_color(box_bg.raw()));
// ASCII fallback uses | and -.
let mut ga: heme_terminal::Grid = heme_terminal::new_grid(12, 4);
ga.glyphs = heme_terminal::Glyphs::Ascii;
paint(&v.decl, &l, &pal, &mut ga);
assert_eq!(&*paint_cell_text(&ga, 0, 0), "|");
assert!(paint_cell_text(&ga, 0, 2) == "|" && paint_cell_text(&ga, 5, 2) == "|");
assert_eq!(&*paint_cell_text(&ga, 0, 3), "|");
assert_eq!(&*paint_cells(&ga, 0, 6, 5), "-----");
Ok(())
});
}

#[test]
fn tui_paint_asymmetric_padding_overlay_anchors_backdrop_dim_and_color_tint() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<u8> = View::<u8>::new(32, 40, 20, &pal);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.box_keyed("padded", Box { padding: Insets { top: 1, right: 3, bottom: 2, left: 1 }, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("hi", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
v.overlay("tc", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(4), anchor: Anchor::TopCenter, offset_y: 5, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
v.overlay("tr", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), anchor: Anchor::TopRight, offset_x: 2, offset_y: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
v.overlay("rr", Overlay { width: Sizing::fixed(12), height: Sizing::fixed(20), anchor: Anchor::Right, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
v.overlay("ab", Overlay { width: Sizing::fixed(8), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: 35, offset_y: 25, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
v.overlay("ab_neg", Overlay { width: Sizing::fixed(8), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: -5, offset_y: -3, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
v.overlay("auto_ov", Overlay { width: Sizing::fixed(10), anchor: Anchor::Absolute, offset_x: 1, offset_y: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| {
v.text("aa", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("bb", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 40, 20, &mut l);
let pad_i: u64 = v.decl.find(Id::root().child("root").child("padded")) as u64;
assert!(l.rect[pad_i as usize].w == 6 && l.rect[pad_i as usize].h == 4);
assert!(l.inner[pad_i as usize].x == 1 && l.inner[pad_i as usize].y == 1);
assert!(l.inner[pad_i as usize].w == 2 && l.inner[pad_i as usize].h == 1);
let mut g_pad: heme_terminal::Grid = heme_terminal::new_grid(40, 20);
paint_base(&v.decl, &l, &pal, &mut g_pad);
assert_eq!(&*paint_cells(&g_pad, 1, 1, 2), "hi");
let tc_r: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("tc")) as u64 as usize];
let tr_r: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("tr")) as u64 as usize];
let rr_r: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("rr")) as u64 as usize];
let ab_r: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("ab")) as u64 as usize];
let an_r: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("ab_neg")) as u64 as usize];
let ao_r: heme_ui_tokens::Area = l.rect[v.decl.find(Id::root().child("auto_ov")) as u64 as usize];
assert!(tc_r.x == 15 && tc_r.y == 5);
assert!(tr_r.x == 28 && tr_r.y == 1);
assert!(rr_r.x == 28 && rr_r.y == 0);
assert!(ab_r.x == 32 && ab_r.y == 18);
assert!(an_r.x == 0 && an_r.y == 0);
assert!(ao_r.w == 10 && ao_r.h == 2);
// backdrop_alpha dims existing RGB fg/bg without erasing glyph or dimming the overlay itself.
let mut vd: View<u8> = View::<u8>::new(16, 10, 2, &pal);
let bg0: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(100, 200, 255);
let fg0: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 50);
let ov_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(40, 50, 60);
vd.box_keyed("base", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg0, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("X", TextOptions { foreground: fg0, bold: true, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
vd.overlay("dim", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), background: ov_bg, anchor: Anchor::Absolute, offset_x: 5, backdrop_alpha: 150, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("OK", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
vd.finish_build();
let mut ld: Laid = Laid::new(16);
layout(&vd.decl, 10, 2, &mut ld);
let mut gd: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint(&vd.decl, &ld, &pal, &mut gd);
assert_eq!(&*paint_cell_text(&gd, 0, 0), "X");
let ds: heme_terminal::Style = heme_terminal::cell_style(&gd, 0, 0);
assert!(ds.fg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(82, 41, 21).raw()));
assert!(ds.bg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(41, 82, 105).raw()));
assert!((ds.attr.bits & heme_ui_tokens::ATTR_BOLD) != 0);
assert!(heme_terminal::cell_style(&gd, 5, 0).bg == heme_terminal::unpack_color(ov_bg.raw()));
assert!(heme_terminal::is_row_damaged(&gd, 0));
// Color.tint endpoints, midpoint rounding, and non-RGB fallback snap.
let c0: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(100, 200, 50);
let c1: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 0, 150);
assert!(heme_ui_tokens::PackedColor::tint(c0, c1, 0) == c0);
assert!(heme_ui_tokens::PackedColor::tint(c0, c1, 255) == c1);
assert!(heme_ui_tokens::PackedColor::tint(c0, c1, 51) == heme_ui_tokens::PackedColor::rgb(120, 160, 70));
assert!(heme_ui_tokens::PackedColor::tint(c0, c1, 128) == heme_ui_tokens::PackedColor::rgb(150, 100, 100));
let pal_c: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::palette(10);
assert!(heme_ui_tokens::PackedColor::tint(c0, pal_c, 127) == c0);
assert!(heme_ui_tokens::PackedColor::tint(c0, pal_c, 128) == pal_c);
assert!(heme_ui_tokens::PackedColor::tint(heme_ui_tokens::PackedColor::default(), c1, 127) == heme_ui_tokens::PackedColor::default());
assert!(heme_ui_tokens::PackedColor::tint(heme_ui_tokens::PackedColor::default(), c1, 128) == c1);
Ok(())
});
}

#[test]
fn tui_paint_pooled_grapheme_does_not_trap_and_stays_zero_alloc_warm() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(16, 30, 4, &pal);
v.reset(30, 4, 0, Id::none(), Id::none(), &pal);
v.text("hi 👋🏽 ⚠ ▪", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
let mut l: Laid = Laid::new(8);
l.prepare(v.decl.len(), 30, 4);
paint_place(&mut l, 0, heme_ui_tokens::Area::new(0, 0, 20, 1), heme_ui_tokens::Area::new(0, 0, 20, 1));
let mut g: heme_terminal::Grid = heme_terminal::new_grid(30, 4);
// First paint interns new multi-scalar / width-uncertain clusters without trapping.
paint(&v.decl, &l, &pal, &mut g);
assert!(heme_terminal::pool_len(&g.pool) >= 2);
// Subsequent warm paints hit the intern pool with zero heap allocations.
paint_warm_loop(&v.decl, &l, &pal, &mut g);
Ok(())
});
}

#[test]
fn tui_paint_dimmed_overlay_stays_zero_alloc_warm() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<u8> = View::<u8>::new(16, 8, 2, &pal);
let bg0: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(100, 200, 255);
v.box_keyed("base", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg0, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("X", TextOptions { foreground: heme_ui_tokens::PackedColor::rgb(200, 100, 50), bold: true, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.overlay("dim", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::rgb(40, 50, 60), anchor: Anchor::Absolute, offset_x: 5, backdrop_alpha: 150, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("OK", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 8, 2, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(8, 2);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cell_text(&g, 0, 0), "X");
assert!(!(heme_terminal::cell_style(&g, 0, 0).bg == heme_terminal::unpack_color(bg0.raw())));
assert!(heme_terminal::cell_style(&g, 0, 0).bg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(41, 82, 105).raw()));
paint_warm_loop(&v.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_style(&g, 0, 0).bg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(41, 82, 105).raw()));
Ok(())
});
}

#[test]
fn tui_paint_input_span_styles_ranges_and_stays_zero_alloc_warm() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<u8> = View::<u8>::new(16, 16, 1, &pal);
let base_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(255, 255, 255);
let base_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(32, 32, 32);
let chip_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(8, 8, 8);
let chip_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(245, 167, 66);
v.input_box("inp", "ask @gen ok", InputOptions { width: Sizing::fixed(16), height: Sizing::fixed(1), foreground: base_fg, background: base_bg, scroll_x: 2, border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.input_span(4, 4, Style { foreground: chip_fg, background: chip_bg, bold: true, attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 16, 1, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 1);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cell_text(&g, 0, 0), "k");
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(base_fg.raw()));
assert_eq!(&*paint_cell_text(&g, 2, 0), "@");
assert!(heme_terminal::cell_style(&g, 2, 0).fg == heme_terminal::unpack_color(chip_fg.raw()));
assert!(heme_terminal::cell_style(&g, 2, 0).bg == heme_terminal::unpack_color(chip_bg.raw()));
assert!((heme_terminal::cell_style(&g, 2, 0).attr.bits & heme_ui_tokens::ATTR_BOLD) != 0);
assert_eq!(&*paint_cell_text(&g, 6, 0), " ");
assert!(heme_terminal::cell_style(&g, 6, 0).fg == heme_terminal::unpack_color(base_fg.raw()));
paint_warm_loop(&v.decl, &l, &pal, &mut g);
Ok(())
});
}

#[test]
fn tui_paint_divider_under_real_layout_preserves_custom_fg_and_orientation() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let h_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 200, 120);
let v_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(220, 80, 40);
let mut v: View<u8> = View::<u8>::new(16, 8, 4, &pal);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.divider(DividerOptions { foreground: h_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single, axis: Axis::Horizontal });
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.divider(DividerOptions { foreground: v_fg, axis: Axis::Vertical, background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single }));
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 8, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cell_text(&g, 0, 0), "─");
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(h_fg.raw()));
// 1x1 vertical divider must draw vertically (│), not horizontally, with v_fg (not aux_color == 1).
assert_eq!(&*paint_cell_text(&g, 0, 1), "│");
assert!(heme_terminal::cell_style(&g, 0, 1).fg == heme_terminal::unpack_color(v_fg.raw()));
Ok(())
});
}

#[test]
fn tui_paint_canvas_area_translates_scroll_offsets_and_clips_sibling_rows() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<u8> = View::<u8>::new(16, 10, 3, &pal);
let mut cid: Id = Id::none();
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), focusable: true, offset_y: 1, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.canvas("c", CanvasOptions { height: Sizing::fixed(1), tag: 42, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, focusable: false });
cid = v.last_id();
});
v.text("KEEP", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 10, 3, &mut l);
let a_ok: bool = match canvas_area(&v.decl, &l, cid) {
Some(value) => value == heme_ui_tokens::Area::new(0, 0, 9, 1),
None => false,
};
assert!(a_ok);
let t_ok: bool = match canvas_area_by_tag(&v.decl, &l, 42) {
Some(value) => value == heme_ui_tokens::Area::new(0, 0, 9, 1),
None => false,
};
assert!(t_ok);
let o_ok: bool = match canvas_origin(&v.decl, &l, cid) {
Some((ox, oy)) => ox == 0 && oy == 0,
None => false,
};
assert!(o_ok);
// paint_each_canvas clips overdraw to row 0 so row 1 ("KEEP") is untouched.
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 3);
paint_base(&v.decl, &l, &pal, &mut g);
paint_each_canvas(&v.decl, &l, &mut g, |_slot, _vis, g| heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(0, 0, 10, 2), rt::text::Char(67), heme_terminal::default_style()));
assert_eq!(&*paint_cell_text(&g, 0, 0), "C");
assert_eq!(&*paint_cells(&g, 1, 0, 4), "KEEP");
// When scrolled out of the 1-row scroll viewport (offset_y = 0), lookups return None.
let mut v2: View<u8> = View::<u8>::new(16, 10, 3, &pal);
let mut cid2: Id = Id::none();
v2.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.canvas("c", CanvasOptions { height: Sizing::fixed(1), tag: 42, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, focusable: false });
cid2 = v.last_id();
}));
v2.finish_build();
layout(&v2.decl, 10, 3, &mut l);
assert!(matches!(canvas_area(&v2.decl, &l, cid2), None));
assert!(matches!(canvas_area_by_tag(&v2.decl, &l, 42), None));
Ok(())
});
}

#[test]
fn tui_paint_empty_decl_fills_base_and_input_spans_sorted_and_overlapping() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut ve: View<u8> = View::<u8>::new(4, 4, 2, &pal);
ve.finish_build();
let mut le: Laid = Laid::new(4);
le.prepare(0, 4, 2);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(4, 2);
let _ = heme_terminal::put_str(&mut g, 0, 0, "OLD!", heme_terminal::default_style());
paint_base(&ve.decl, &le, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 0, 0, 4), "    ");
// Sorted disjoint spans and overlapping spans both apply exact fg/attr precedence.
let mut v: View<u8> = View::<u8>::new(8, 10, 2, &pal);
v.reset(10, 2, 0, Id::none(), Id::none(), &pal);
v.input_box("s", "abcdef", InputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.input_span(0, 2, Style { foreground: heme_ui_tokens::PackedColor::rgb(10, 20, 30), bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.input_span(4, 2, Style { foreground: heme_ui_tokens::PackedColor::rgb(40, 50, 60), italic: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
v.finish_build();
let mut l: Laid = Laid::new(4);
l.prepare(v.decl.len(), 10, 2);
let a: heme_ui_tokens::Area = heme_ui_tokens::Area::new(0, 0, 6, 1);
paint_place(&mut l, 0, a, a);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint(&v.decl, &l, &pal, &mut gs);
assert!((heme_terminal::cell_style(&gs, 0, 0).attr.bits & heme_ui_tokens::ATTR_BOLD) != 0);
assert_eq!((heme_terminal::cell_style(&gs, 2, 0).attr.bits & (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_ITALIC)), 0);
assert!((heme_terminal::cell_style(&gs, 4, 0).attr.bits & heme_ui_tokens::ATTR_ITALIC) != 0);
let mut vo: View<u8> = View::<u8>::new(8, 10, 2, &pal);
vo.reset(10, 2, 0, Id::none(), Id::none(), &pal);
vo.input_box("o", "abcd", InputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vo.input_span(0, 3, Style { foreground: heme_ui_tokens::PackedColor::rgb(10, 0, 0), bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
vo.input_span(1, 2, Style { foreground: heme_ui_tokens::PackedColor::rgb(0, 20, 0), italic: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
vo.finish_build();
let mut lo: Laid = Laid::new(4);
lo.prepare(vo.decl.len(), 10, 2);
paint_place(&mut lo, 0, a, a);
let mut go: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint(&vo.decl, &lo, &pal, &mut go);
assert_eq!((heme_terminal::cell_style(&go, 1, 0).attr.bits & (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_ITALIC)), (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_ITALIC));
assert!(heme_terminal::cell_style(&go, 1, 0).fg == (heme_terminal::Color::Rgb { r: 0, g: 20, b: 0 }));
Ok(())
});
}

#[test]
fn r2_rich_text_align_trim_wrap_wrapped_plain_align_overlay_cursor_occlusion_and_scroll_offset_x() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut l: Laid = Laid::new(32);
// #2: centered rich, right-aligned wrapped plain, wrapped centered rich, and Cut.Right/Left/Middle rich.
let mut v: View<i32> = View::<i32>::new(32, 10, 10, &pal);
v.col_keyed("root", Box { width: Sizing::fixed(8), height: Sizing::fixed(10), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.rich(TextOptions { width: Sizing::fixed(8), align: heme_ui_tokens::TextAlign::Center, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("ab", Style { foreground: pal.danger.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("cd", Style { foreground: pal.ok.foreground, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.text("aaa bb", TextOptions { width: Sizing::fixed(4), wrap: true, align: heme_ui_tokens::TextAlign::End, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.rich(TextOptions { width: Sizing::fixed(3), wrap: true, align: heme_ui_tokens::TextAlign::Center, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }, |v| {
v.span("aa ", Style { foreground: pal.danger.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("bb", Style { foreground: pal.ok.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.rich(TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("ab", Style { foreground: pal.danger.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("cdef", Style { foreground: pal.ok.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.rich(TextOptions { width: Sizing::fixed(4), cut: heme_ui_tokens::Cut::Left, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("ab", Style { foreground: pal.danger.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("cdef", Style { foreground: pal.ok.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.rich(TextOptions { width: Sizing::fixed(4), cut: heme_ui_tokens::Cut::Middle, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("ab", Style { foreground: pal.danger.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("cdef", Style { foreground: pal.ok.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
});
v.finish_build();
layout(&v.decl, 10, 10, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 10);
paint(&v.decl, &l, &pal, &mut g);
// Row 0: "  abcd  "
assert_eq!(&*paint_cells(&g, 0, 0, 8), "  abcd  ");
assert!(heme_terminal::cell_style(&g, 2, 0).fg == heme_terminal::unpack_color(pal.danger.foreground.raw()));
assert!(heme_terminal::cell_style(&g, 4, 0).fg == heme_terminal::unpack_color(pal.ok.foreground.raw()));
// Rows 1..2: wrapped right-aligned "aa" (cols 2..4) and "b" (col 3)
assert_eq!(&*paint_cells(&g, 1, 0, 4), " aaa");
assert_eq!(&*paint_cells(&g, 2, 0, 4), "  bb");
// Rows 3..4: wrapped rich "aa" and "bb" (height 2)
assert_eq!(&*paint_cells(&g, 3, 0, 2), "aa");
assert_eq!(&*paint_cells(&g, 4, 0, 2), "bb");
assert!(heme_terminal::cell_style(&g, 0, 4).fg == heme_terminal::unpack_color(pal.ok.foreground.raw()));
// Rows 5..7: Cut.Right / Cut.Left / Cut.Middle with ellipsis
assert_eq!(&*paint_cells(&g, 5, 0, 4), "abc…");
assert_eq!(&*paint_cells(&g, 6, 0, 4), "…def");
assert_eq!(&*paint_cells(&g, 7, 0, 4), "ab…f");
assert!(heme_terminal::cell_style(&g, 0, 7).fg == heme_terminal::unpack_color(pal.danger.foreground.raw()));
assert!(heme_terminal::cell_style(&g, 3, 7).fg == heme_terminal::unpack_color(pal.ok.foreground.raw()));
// #4: disjoint toast keeps hardware cursor; covering non-trapping overlay hides it; overlay input re-shows it.
let inp_id: Id = Id::root().child("root").child("in");
let mut vd: View<i32> = View::<i32>::new(16, 16, 4, &pal);
vd.reset(16, 4, 0, inp_id, Id::none(), &pal);
vd.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("in", "ab", InputOptions { width: Sizing::fixed(6), cursor_col: 1, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.overlay("toast", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), border: Border::Rounded, padding: Insets::x(1), anchor: Anchor::Absolute, offset_x: 10, offset_y: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("ok", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
});
vd.finish_build();
layout(&vd.decl, 16, 4, &mut l);
let mut gd: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
paint(&vd.decl, &l, &pal, &mut gd);
assert!(gd.cursor_visible && gd.cursor_col == 1 && gd.cursor_row == 0);
let mut vc: View<i32> = View::<i32>::new(16, 16, 4, &pal);
vc.reset(16, 4, 0, inp_id, Id::none(), &pal);
vc.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("in", "ab", InputOptions { width: Sizing::fixed(6), cursor_col: 1, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.overlay("cover", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), border: Border::Rounded, padding: Insets::x(1), anchor: Anchor::Absolute, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("COV", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
});
vc.finish_build();
layout(&vc.decl, 16, 4, &mut l);
let mut gc: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
paint(&vc.decl, &l, &pal, &mut gc);
assert!(!gc.cursor_visible);
// #13: Scroll.offset_x in a bordered scroll (6x4 -> inner 4x2 at (1,1)), wide child & canvas.
let mut vx: View<i32> = View::<i32>::new(16, 10, 6, &pal);
vx.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.scroll("sc", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(4), focusable: true, border: Border::Single, offset_x: 3, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, selected: false }, |v| {
v.text("0123456789", TextOptions { width: Sizing::fixed(10), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.canvas("cv", CanvasOptions { width: Sizing::fixed(10), height: Sizing::fixed(2), background: heme_ui_tokens::PackedColor::default(), tag: 0, focusable: false });
}));
vx.finish_build();
layout(&vx.decl, 10, 6, &mut l);
let mut gx: heme_terminal::Grid = heme_terminal::new_grid(10, 6);
paint(&vx.decl, &l, &pal, &mut gx);
assert_eq!(&*paint_cells(&gx, 1, 1, 4), "3456");
let hb: Option<Hit> = hit_test(&vx.decl, &l, 0, 1);
let hb_n: u32 = match hb {
Some(h) => h.node,
None => 999,
};
assert_eq!(hb_n, 1);
let hi: Option<Hit> = hit_test(&vx.decl, &l, 2, 1);
let hi_n: u32 = match hi {
Some(h) => h.node,
None => 999,
};
let hi_x: u16 = match hi {
Some(h) => h.local_x,
None => 999,
};
assert!(hi_n == 2 && hi_x == 4);
let cid: Id = Id::root().child("root").child("sc").child("cv");
assert!((match canvas_area(&vx.decl, &l, cid) {
Some(a) => a == heme_ui_tokens::Area::new(1, 2, 4, 1),
None => false,
}));
assert!((match canvas_origin(&vx.decl, &l, cid) {
Some(p) => p.0 == -2 && p.1 == 2,
None => false,
}));
Ok(())
});
}

#[test]
fn r3_low_color_selected_table_row_paint_base_clears_mono_c16_scroll_clips_cursor_off_bar_backdrop_ignores_huge_offset_y() {
rt::testing::check(|| {
for &depth in [ColorDepth::Mono, ColorDepth::C16].iter() {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, depth);
let mut ve: View<u8> = View::<u8>::new(4, 4, 2, &pal);
ve.finish_build();
let mut le: Laid = Laid::new(4);
le.prepare(0, 4, 2);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(4, 2);
let _ = heme_terminal::put_str(&mut g, 0, 0, "OLD!", heme_terminal::default_style());
paint_base(&ve.decl, &le, &pal, &mut g);
assert_eq!(&*paint_cells(&g, 0, 0, 4), "    ");
let mut vt: View<u8> = View::<u8>::new(16, 12, 4, &pal);
let cols: [TableCol; 1] = [TableCol { title: Str::lit("Name"), width: Sizing::fixed(6), align: heme_ui_tokens::TextAlign::Start, sortable: true }];
vt.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
rt::sure(table_row(v, 0, false, 0, |v| -> Result<_, std::convert::Infallible> { { table_cell(v, "plain", &cols[0], heme_ui_tokens::PackedColor::default(), 0); Ok(()) } }));
rt::sure(table_row(v, 1, true, 0, |v| -> Result<_, std::convert::Infallible> { { table_cell(v, "plain", &cols[0], heme_ui_tokens::PackedColor::default(), 0); Ok(()) } }));
});
vt.finish_build();
let mut lt: Laid = Laid::new(16);
layout(&vt.decl, 12, 4, &mut lt);
let mut gt: heme_terminal::Grid = heme_terminal::new_grid(12, 4);
paint(&vt.decl, &lt, &pal, &mut gt);
assert!(heme_terminal::cell_style(&gt, 0, 0).attr.bits != heme_terminal::cell_style(&gt, 0, 1).attr.bits);
}
let pal_rgb: Theme = paint_palette();
let mut vs: View<u8> = View::<u8>::new(16, 5, 2, &pal_rgb);
let iid: Id = Id::root().child("sc").child("in");
vs.reset(5, 2, 0, iid, Id::none(), &pal_rgb);
vs.scroll("sc", Scroll { width: Sizing::fixed(5), height: Sizing::fixed(2), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.input_box("in", "abcd", InputOptions { height: Sizing::fixed(1), cursor_col: 4, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.text("r1", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("r2", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
vs.finish_build();
let mut ls: Laid = Laid::new(16);
layout(&vs.decl, 5, 2, &mut ls);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(5, 2);
paint(&vs.decl, &ls, &pal_rgb, &mut gs);
assert!(!gs.cursor_visible);
let mut vb: View<u8> = View::<u8>::new(16, 10, 10, &pal_rgb);
let bg0: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(100, 200, 255);
vb.text("bg", TextOptions { background: bg0, foreground: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vb.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), padding: Insets::x(1), anchor: Anchor::TopRight, offset_y: 32767, backdrop_alpha: 128, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
vb.finish_build();
let mut lb: Laid = Laid::new(16);
layout(&vb.decl, 10, 10, &mut lb);
let mut gb: heme_terminal::Grid = heme_terminal::new_grid(10, 10);
paint(&vb.decl, &lb, &pal_rgb, &mut gb);
assert!(!(heme_terminal::cell_style(&gb, 0, 0).bg == heme_terminal::unpack_color(bg0.raw())));
Ok(())
});
}

#[test]
fn r5_wrapped_rich_text_advances_span_cursor_and_stops_at_clip_bottom() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut v: View<u8> = View::<u8>::new(16, 1, 5, &pal);
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.rich(TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }, |v| {
for k in 0u64..10000 {
let ch: Str = if k % 2 == 0 {
Str::lit("x")
} else {
Str::lit("y")
};
let fg: heme_ui_tokens::PackedColor = if k % 2 == 0 {
pal.danger.foreground
} else {
pal.ok.foreground
};
v.span(&ch, Style { foreground: fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}
}));
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 1, 5, &mut l);
assert_eq!(l.content_h[0], 10000);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(1, 5);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cell_text(&g, 0, 0), "x");
assert_eq!(&*paint_cell_text(&g, 0, 1), "y");
assert_eq!(&*paint_cell_text(&g, 0, 4), "x");
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(pal.danger.foreground.raw()));
assert!(heme_terminal::cell_style(&g, 0, 1).fg == heme_terminal::unpack_color(pal.ok.foreground.raw()));
let sl: ScrollSlot = v.decl.scrolls[0];
v.decl.scrolls[0] = ScrollSlot { id: sl.id, node: sl.node, offset_y: 9995, offset_x: sl.offset_x, scrollbar: sl.scrollbar };
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cell_text(&g, 0, 0), "y");
assert_eq!(&*paint_cell_text(&g, 0, 1), "x");
assert_eq!(&*paint_cell_text(&g, 0, 4), "y");
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(pal.ok.foreground.raw()));
assert!(heme_terminal::cell_style(&g, 0, 1).fg == heme_terminal::unpack_color(pal.danger.foreground.raw()));
Ok(())
});
}

#[test]
fn r5_rich_span_attrs_combine_with_inherited_selection_and_base_attrs() {
rt::testing::check(|| {
for &depth in [ColorDepth::Mono, ColorDepth::C16].iter() {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, depth);
let mut v: View<u8> = View::<u8>::new(16, 4, 3, &pal);
v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row_keyed("r0", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("x", Style { underline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false })));
v.row_keyed("r1", Box { width: Sizing::Fill, height: Sizing::fixed(1), selected: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false }, |v| v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("x", Style { underline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false })));
v.rich(TextOptions { bold: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("x", Style { underline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false }));
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 4, 3, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(4, 3);
paint(&v.decl, &l, &pal, &mut g);
let a0: u16 = heme_terminal::cell_style(&g, 0, 0).attr.bits;
let a1: u16 = heme_terminal::cell_style(&g, 0, 1).attr.bits;
let a2: u16 = heme_terminal::cell_style(&g, 0, 2).attr.bits;
assert_eq!(a0, heme_ui_tokens::ATTR_UNDERLINE);
assert_eq!((a1 & (heme_ui_tokens::ATTR_UNDERLINE | heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_REVERSE)), (heme_ui_tokens::ATTR_UNDERLINE | heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_REVERSE));
assert_eq!((a2 & (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_UNDERLINE)), (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_UNDERLINE));
}
Ok(())
});
}

#[test]
fn r5_backdrop_alpha_dims_non_rgb_c256_and_c16_cells_outside_overlay_with_attr_dim() {
rt::testing::check(|| {
// Semantic C256 tones and inks pack RGB (via terminal.tone_color/ink_pen), so backdrop_alpha
// darkens them via RGB blending without setting ATTR_DIM.
let pal_c256: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::C256);
assert_eq!((pal_c256.text.foreground.raw() >> 24u32), heme_ui_tokens::COLOR_TAG_RGB);
assert_eq!((pal_c256.raised.raw() >> 24u32), heme_ui_tokens::COLOR_TAG_RGB);
let alpha: u8 = 128;
let mut vs: View<u8> = View::<u8>::new(16, 10, 2, &pal_c256);
vs.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("X", TextOptions { foreground: pal_c256.text.foreground, background: pal_c256.raised, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("Y", TextOptions { foreground: pal_c256.text.foreground, background: pal_c256.raised, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
vs.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 5, backdrop_alpha: alpha, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("OK", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
vs.finish_build();
let mut ls: Laid = Laid::new(16);
layout(&vs.decl, 10, 2, &mut ls);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint_base(&vs.decl, &ls, &pal_c256, &mut gs);
heme_terminal::commit(&mut gs);
assert!(!heme_terminal::is_row_damaged(&gs, 1));
paint_overlays(&vs.decl, &ls, &pal_c256, &mut gs);
assert!(heme_terminal::is_row_damaged(&gs, 1));
assert_eq!(&*paint_cell_text(&gs, 0, 0), "X");
assert_eq!(&*paint_cell_text(&gs, 0, 1), "Y");
assert_eq!(&*paint_cell_text(&gs, 5, 0), "O");
let want_fg: u32 = heme_ui_tokens::PackedColor::tint(pal_c256.text.foreground, heme_ui_tokens::PackedColor::rgb(0, 0, 0), alpha).raw();
let want_bg: u32 = heme_ui_tokens::PackedColor::tint(pal_c256.raised, heme_ui_tokens::PackedColor::rgb(0, 0, 0), alpha).raw();
assert!(((want_fg >> 16u32) & 255) < ((pal_c256.text.foreground.raw() >> 16u32) & 255));
assert!(((want_bg >> 16u32) & 255) < ((pal_c256.raised.raw() >> 16u32) & 255));
let sx: heme_terminal::Style = heme_terminal::cell_style(&gs, 0, 0);
let sy: heme_terminal::Style = heme_terminal::cell_style(&gs, 0, 1);
let so: heme_terminal::Style = heme_terminal::cell_style(&gs, 5, 0);
assert!(heme_terminal::pack_color(sx.fg) == want_fg && heme_terminal::pack_color(sx.bg) == want_bg);
assert!(heme_terminal::pack_color(sy.fg) == want_fg && heme_terminal::pack_color(sy.bg) == want_bg);
assert_eq!((sx.attr.bits & heme_ui_tokens::ATTR_DIM), 0);
assert_eq!((sy.attr.bits & heme_ui_tokens::ATTR_DIM), 0);
assert_eq!((so.attr.bits & heme_ui_tokens::ATTR_DIM), 0);
// Literal-indexed C256 (Color.palette) and C16 ANSI cells still dim via ATTR_DIM with fg preserved.
let lit_pal: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::palette(214);
for &depth in [ColorDepth::C256, ColorDepth::C16].iter() {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, depth);
let fg: heme_ui_tokens::PackedColor = if depth == ColorDepth::C16 {
pal.accent.foreground
} else {
lit_pal
};
let mut v: View<u8> = View::<u8>::new(16, 10, 2, &pal);
v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("X", TextOptions { foreground: fg, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("Y", TextOptions { foreground: fg, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 5, backdrop_alpha: 255, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("OK", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 10, 2, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint_base(&v.decl, &l, &pal, &mut g);
heme_terminal::commit(&mut g);
assert!(!heme_terminal::is_row_damaged(&g, 1));
paint_overlays(&v.decl, &l, &pal, &mut g);
assert!(heme_terminal::is_row_damaged(&g, 1));
assert_eq!(&*paint_cell_text(&g, 0, 0), "X");
assert_eq!(&*paint_cell_text(&g, 0, 1), "Y");
assert_eq!(&*paint_cell_text(&g, 5, 0), "O");
let cx: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
let cy: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 1);
assert!(heme_terminal::pack_color(cx.fg) == fg.raw() && (cx.attr.bits & heme_ui_tokens::ATTR_DIM) != 0);
assert!(heme_terminal::pack_color(cy.fg) == fg.raw() && (cy.attr.bits & heme_ui_tokens::ATTR_DIM) != 0);
assert_eq!((heme_terminal::cell_style(&g, 5, 0).attr.bits & heme_ui_tokens::ATTR_DIM), 0);
}
Ok(())
});
}

#[test]
fn r6_low_color_selected_row_propagates_reverse_and_bold_to_all_leaves_and_fills_but_stops_at_overlay() {
rt::testing::check(|| {
let want_leaf: u16 = heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_REVERSE;
for &depth in [ColorDepth::Mono, ColorDepth::C16].iter() {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, depth);
let mut v: View<i32> = View::<i32>::new(32, 16, 2, &pal);
v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row_keyed("sel", Box { width: Sizing::Fill, height: Sizing::fixed(1), selected: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false }, |v| {
v.text("A", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.badge("B", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.divider(DividerOptions { axis: Axis::Vertical, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single });
v.button("btn", "C", 1, ButtonOptions { padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.progress(ProgressOptions { width: Sizing::fixed(2), permille: 500, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), track_color: heme_ui_tokens::PackedColor::default(), attributes: 0 });
v.input_box("inp", "D", InputOptions { width: Sizing::fixed(3), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.badge("E", Style { background: heme_ui_tokens::PackedColor::ansi(4), foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.overlay("ov", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_y: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.row_keyed("or", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("O", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.badge("P", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}));
}));
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 16, 2, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 2);
paint(&v.decl, &l, &pal, &mut g);
// Row 0: A(0), B(1), |(2), C(3), prog(4,5), D(6), inp_bg(7,8), pad(9), E(10), pad(11).
let leaf_cols: [u64; 8] = [0, 1, 2, 3, 4, 5, 6, 10];
for k in 0u64..8 {
assert_eq!((heme_terminal::cell_style(&g, leaf_cols[k as usize], 0).attr.bits & want_leaf), want_leaf);
}
let fill_cols: [u64; 4] = [7, 8, 9, 11];
for k in 0u64..4 {
assert_eq!((heme_terminal::cell_style(&g, fill_cols[k as usize], 0).attr.bits & heme_ui_tokens::ATTR_REVERSE), heme_ui_tokens::ATTR_REVERSE);
}
// Row 1 overlay declared inside selected row must not inherit low-color selection.
assert!(paint_cell_text(&g, 0, 1) == "O" && paint_cell_text(&g, 1, 1) == "P");
assert_eq!((heme_terminal::cell_style(&g, 0, 1).attr.bits & heme_ui_tokens::ATTR_REVERSE), 0);
assert_eq!((heme_terminal::cell_style(&g, 1, 1).attr.bits & heme_ui_tokens::ATTR_REVERSE), 0);
}
Ok(())
});
}

#[test]
fn r6_rich_line_ellipsis_at_width_one_stays_within_line_span() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let red: heme_ui_tokens::PackedColor = pal.danger.foreground;
let green: heme_ui_tokens::PackedColor = pal.ok.foreground;
for &cut in [heme_ui_tokens::Cut::Right, heme_ui_tokens::Cut::Left, heme_ui_tokens::Cut::Middle].iter() {
let mut v: View<u8> = View::<u8>::new(8, 1, 2, &pal);
v.rich(TextOptions { width: Sizing::fixed(1), cut, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("AB", Style { foreground: red, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("\nZ", Style { foreground: green, underline: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
});
v.finish_build();
let mut l: Laid = Laid::new(8);
layout(&v.decl, 1, 2, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(1, 2);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*paint_cell_text(&g, 0, 0), "…");
let s0: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
assert!(s0.fg == heme_terminal::unpack_color(red.raw()));
assert_eq!((s0.attr.bits & heme_ui_tokens::ATTR_UNDERLINE), 0);
assert_eq!(&*paint_cell_text(&g, 0, 1), "Z");
let s1: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 1);
assert!(s1.fg == heme_terminal::unpack_color(green.raw()));
assert_eq!((s1.attr.bits & heme_ui_tokens::ATTR_UNDERLINE), heme_ui_tokens::ATTR_UNDERLINE);
}
Ok(())
});
}

#[test]
fn r7_backdrop_alpha_picks_attr_dim_from_foreground_tag_independently_of_background_tag() {
rt::testing::check(|| {
let mut l: Laid = Laid::new(16);
// C16 default foreground + RGB background -> scales RGB bg and sets ATTR_DIM on the glyph.
let pal16: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::C16);
let mut v1: View<u8> = View::<u8>::new(16, 10, 2, &pal16);
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("X", TextOptions { background: heme_ui_tokens::PackedColor::rgb(100, 200, 255), foreground: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v1.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 5, backdrop_alpha: 150, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("OK", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v1.finish_build();
layout(&v1.decl, 10, 2, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint_base(&v1.decl, &l, &pal16, &mut g1);
assert_eq!((heme_terminal::cell_style(&g1, 0, 0).attr.bits & heme_ui_tokens::ATTR_DIM), 0);
heme_terminal::commit(&mut g1);
paint_overlays(&v1.decl, &l, &pal16, &mut g1);
assert!(heme_terminal::is_row_damaged(&g1, 0));
assert_eq!(&*paint_cell_text(&g1, 0, 0), "X");
let s1: heme_terminal::Style = heme_terminal::cell_style(&g1, 0, 0);
assert!(s1.fg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::default().raw()));
assert!(s1.bg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(41, 82, 105).raw()));
assert!((s1.attr.bits & heme_ui_tokens::ATTR_DIM) != 0);
assert_eq!((heme_terminal::cell_style(&g1, 5, 0).attr.bits & heme_ui_tokens::ATTR_DIM), 0);
// RGB foreground + C256 palette background -> scales RGB fg, keeps palette bg, omits ATTR_DIM.
let pal256: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::C256);
let mut v2: View<u8> = View::<u8>::new(16, 10, 2, &pal256);
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("X", TextOptions { foreground: heme_ui_tokens::PackedColor::rgb(200, 100, 50), background: heme_ui_tokens::PackedColor::palette(24), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v2.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 5, backdrop_alpha: 150, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("OK", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v2.finish_build();
layout(&v2.decl, 10, 2, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint_base(&v2.decl, &l, &pal256, &mut g2);
assert_eq!((heme_terminal::cell_style(&g2, 0, 0).attr.bits & heme_ui_tokens::ATTR_DIM), 0);
paint_overlays(&v2.decl, &l, &pal256, &mut g2);
let s2: heme_terminal::Style = heme_terminal::cell_style(&g2, 0, 0);
assert!(s2.fg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(82, 41, 21).raw()));
assert!(s2.bg == heme_terminal::unpack_color(heme_ui_tokens::PackedColor::palette(24).raw()));
assert_eq!((s2.attr.bits & heme_ui_tokens::ATTR_DIM), 0);
Ok(())
});
}

#[test]
fn r7_single_line_input_paints_at_most_one_visible_row_when_taller_than_one_cell() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut l: Laid = Laid::new(16);
let mut v1: View<u8> = View::<u8>::new(8, 12, 2, &pal);
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.input_box("q", "a\nXYZ", InputOptions { width: Sizing::Hug, height: Sizing::fixed(2), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v1.finish_build();
layout(&v1.decl, 12, 2, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(12, 2);
paint(&v1.decl, &l, &pal, &mut g1);
assert_eq!(&*paint_cell_text(&g1, 0, 0), "a");
assert_eq!(&*paint_cells(&g1, 0, 1, 11), "           ");
assert_eq!(&*paint_cells(&g1, 1, 0, 12), "            ");
// Skipping scroll_y paints only that single line and leaves subsequent rows blank.
let mut v2: View<u8> = View::<u8>::new(8, 12, 3, &pal);
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.input_box("q2", "a\nXYZ\n999", InputOptions { width: Sizing::Hug, height: Sizing::fixed(3), scroll_y: 1, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v2.finish_build();
layout(&v2.decl, 12, 3, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(12, 3);
paint(&v2.decl, &l, &pal, &mut g2);
assert_eq!(&*paint_cells(&g2, 0, 0, 3), "XYZ");
assert_eq!(&*paint_cells(&g2, 0, 3, 9), "         ");
assert_eq!(&*paint_cells(&g2, 1, 0, 12), "            ");
assert_eq!(&*paint_cells(&g2, 2, 0, 12), "            ");
Ok(())
});
}

#[test]
fn r8_single_line_input_hides_hardware_cursor_when_cursor_row_differs_from_scroll_y() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let mut l: Laid = Laid::new(16);
let qid: Id = Id::root().child("c").child("q");
// Hidden second line: cursor must not be shown on row 1.
let mut v1: View<u8> = View::<u8>::new(8, 12, 2, &pal);
v1.reset(12, 2, 0, qid, Id::none(), &pal);
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.input_box("q", "a\nXYZ", InputOptions { width: Sizing::Hug, height: Sizing::fixed(2), cursor_col: 1, cursor_row: 1, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v1.finish_build();
layout(&v1.decl, 12, 2, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(12, 2);
paint(&v1.decl, &l, &pal, &mut g1);
assert!(!g1.cursor_visible);
// Cursor on visible scroll_y row is shown at the expected cell.
let mut v2: View<u8> = View::<u8>::new(8, 12, 3, &pal);
v2.reset(12, 3, 0, qid, Id::none(), &pal);
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.input_box("q", "a\nXYZ\n999", InputOptions { width: Sizing::Hug, height: Sizing::fixed(3), cursor_col: 2, cursor_row: 1, scroll_y: 1, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, scroll_x: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v2.finish_build();
layout(&v2.decl, 12, 3, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(12, 3);
paint(&v2.decl, &l, &pal, &mut g2);
assert!(g2.cursor_visible && g2.cursor_col == 2 && g2.cursor_row == 0);
// Cursor above or below scroll_y is hidden for single-line input.
let mut v3: View<u8> = View::<u8>::new(8, 12, 3, &pal);
v3.reset(12, 3, 0, qid, Id::none(), &pal);
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.input_box("q", "a\nXYZ\n999", InputOptions { width: Sizing::Hug, height: Sizing::fixed(3), cursor_col: 1, cursor_row: 2, scroll_y: 1, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, scroll_x: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v3.finish_build();
layout(&v3.decl, 12, 3, &mut l);
let mut g3: heme_terminal::Grid = heme_terminal::new_grid(12, 3);
paint(&v3.decl, &l, &pal, &mut g3);
assert!(!g3.cursor_visible);
// Multiline input still displays the cursor on row 1.
let mut v4: View<u8> = View::<u8>::new(8, 12, 2, &pal);
v4.reset(12, 2, 0, qid, Id::none(), &pal);
v4.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.input_box("q", "a\nXYZ", InputOptions { width: Sizing::Hug, height: Sizing::fixed(2), cursor_col: 1, cursor_row: 1, multiline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false }));
v4.finish_build();
layout(&v4.decl, 12, 2, &mut l);
let mut g4: heme_terminal::Grid = heme_terminal::new_grid(12, 2);
paint(&v4.decl, &l, &pal, &mut g4);
assert!(g4.cursor_visible && g4.cursor_col == 1 && g4.cursor_row == 1);
Ok(())
});
}

#[test]
fn r8_view_input_span_targets_most_recently_declared_input_across_sibling_nodes() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let base_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(220, 220, 220);
let chip_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 200, 30);
let chip_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(40, 50, 60);
let rich_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 20);
let mut v: View<u8> = View::<u8>::new(16, 16, 3, &pal);
let mut qid: Id = Id::none();
let mut rid: u32 = NO_NODE;
v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("q", "hello", InputOptions { width: Sizing::fixed(10), foreground: base_fg, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
qid = v.last_id();
v.text("suffix", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.input_span(0, 2, Style { foreground: chip_fg, background: chip_bg, bold: true, attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("R", Style { foreground: rich_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
rid = match v.last_node_index() {
Some(n) => n,
None => NO_NODE,
};
v.input_span(3, 2, Style { foreground: chip_fg, background: chip_bg, italic: true, attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
});
v.finish_build();
let qn: u32 = v.decl.find(qid);
assert!(qn != NO_NODE && v.decl.span_len[qn as u64 as usize] == 2);
assert!(rid != NO_NODE && v.decl.span_len[rid as u64 as usize] == 1);
let mut l: Laid = Laid::new(16);
layout(&v.decl, 16, 3, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 3);
paint(&v.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(chip_fg.raw()));
assert!(heme_terminal::cell_style(&g, 1, 0).fg == heme_terminal::unpack_color(chip_fg.raw()));
assert!(heme_terminal::cell_style(&g, 2, 0).fg == heme_terminal::unpack_color(base_fg.raw()));
assert!(heme_terminal::cell_style(&g, 3, 0).fg == heme_terminal::unpack_color(chip_fg.raw()));
assert!((heme_terminal::cell_style(&g, 3, 0).attr.bits & heme_ui_tokens::ATTR_ITALIC) != 0);
assert_eq!(&*paint_cell_text(&g, 0, 2), "R");
assert!(heme_terminal::cell_style(&g, 0, 2).fg == heme_terminal::unpack_color(rich_fg.raw()));
// Reset clears last_input_slot; two inputs target the most recently declared one.
v.reset(16, 2, 1, Id::none(), Id::none(), &pal);
v.input_span(0, 1, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
assert_eq!(v.decl.spans.len() as u64, 0);
v.input_box("a", "first", InputOptions { width: Sizing::fixed(8), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
let a_id: Id = v.last_id();
v.input_box("b", "second", InputOptions { width: Sizing::fixed(8), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
let b_id: Id = v.last_id();
v.text("tail", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.input_span(0, 2, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.finish_build();
assert_eq!(v.decl.span_len[v.decl.find(a_id) as u64 as usize], 0);
assert_eq!(v.decl.span_len[v.decl.find(b_id) as u64 as usize], 1);
Ok(())
});
}

pub(crate) fn paint_interleaved_inputs(v: &mut View<u8>, txt: &str, n: u64, fg_a: heme_ui_tokens::PackedColor, bg_a: heme_ui_tokens::PackedColor, fg_b: heme_ui_tokens::PackedColor, rich_fg: heme_ui_tokens::PackedColor) -> Id {
v.input_box("q", txt, InputOptions { width: Sizing::fixed(16), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
let qid: Id = v.last_id();
for i in 0..n {
let even: bool = (i & 1) == 0;
let fg: heme_ui_tokens::PackedColor = if even {
fg_a
} else {
fg_b
};
let bg: heme_ui_tokens::PackedColor = if even {
bg_a
} else {
heme_ui_tokens::PackedColor::default()
};
let attr: u16 = if even {
heme_ui_tokens::ATTR_BOLD
} else {
heme_ui_tokens::ATTR_ITALIC
};
v.input_span(i as u32, 1, Style { foreground: fg, background: bg, attributes: attr, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("R", Style { foreground: rich_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
}
v.finish_build();
qid
}

pub(crate) fn paint_rebuild_interleaved_warm(v: &mut View<u8>, pal: &Theme, txt: &str, n: u64, fg_a: heme_ui_tokens::PackedColor, bg_a: heme_ui_tokens::PackedColor, fg_b: heme_ui_tokens::PackedColor, rich_fg: heme_ui_tokens::PackedColor) {
let _budget = AllocBudget::new(0);
for _frame in 0..3u64 {
v.reset(16, 4, 1, Id::none(), Id::none(), pal);
let _ = paint_interleaved_inputs(v, txt, n, fg_a, bg_a, fg_b, rich_fg);
}
}

#[test]
fn r9_view_input_span_stages_linearly_across_interleaved_richtext_and_flushes_on_next_input_or_finish_build() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let fg_a: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 200, 30);
let bg_a: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(40, 50, 60);
let fg_b: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(90, 120, 240);
let rich_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(220, 110, 20);
let n: u64 = 1000;
let mut txt: Str = Str::with_capacity(n as usize);
for _i in 0..n {
txt.push_str("a");
}
let mut v: View<u8> = View::<u8>::new(1024, 16, 4, &pal);
let qid: Id = paint_interleaved_inputs(&mut v, &txt, n, fg_a, bg_a, fg_b, rich_fg);
assert_eq!(v.decl.spans.len() as u64, 2 * n);
assert_eq!(v.decl.span_attr.len() as u64, 2 * n);
assert_eq!(v.pending_input_spans.len() as u64, 0);
assert_eq!(v.pending_input_attrs.len() as u64, 0);
let qn: u64 = v.decl.find(qid) as u64;
assert!(v.decl.span_off[qn as usize] == n as u32 && v.decl.span_len[qn as usize] == n as u32);
assert!(v.decl.spans[n as usize].off == 0 && v.decl.spans[n as usize].fg == fg_a.raw() && v.decl.span_attr[n as usize] == heme_ui_tokens::ATTR_BOLD);
assert!(v.decl.spans[(n + 1) as usize].off == 1 && v.decl.spans[(n + 1) as usize].fg == fg_b.raw() && v.decl.span_attr[(n + 1) as usize] == heme_ui_tokens::ATTR_ITALIC);
assert!(v.decl.spans[(2 * n - 1) as usize].off == (n - 1) as u32 && v.decl.spans[(2 * n - 1) as usize].fg == fg_b.raw());
// Warm interleaved rebuilds reuse staging and tui.engine.Decl.spans with zero allocations.
paint_rebuild_interleaved_warm(&mut v, &pal, &txt, n, fg_a, bg_a, fg_b, rich_fg);
assert!(v.decl.spans.len() as u64 == 2 * n && v.decl.span_attr.len() as u64 == 2 * n);
// Unflushed staged spans are cleared by View.reset without leaking into the next frame.
v.reset(16, 4, 2, Id::none(), Id::none(), &pal);
v.input_box("drop", "abc", InputOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.input_span(0, 2, Style { foreground: fg_a, background: bg_a, bold: true, attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.reset(16, 4, 3, Id::none(), Id::none(), &pal);
v.finish_build();
assert!(v.decl.spans.is_empty() && v.pending_input_spans.is_empty());
// Two inputs interleaved with RichText both render exact styles with linear span count (6 total).
let mut vr: View<u8> = View::<u8>::new(16, 16, 4, &pal);
let mut a_id: Id = Id::none();
let mut b_id: Id = Id::none();
vr.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("a", "ab", InputOptions { width: Sizing::fixed(8), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
a_id = v.last_id();
v.input_span(0, 1, Style { foreground: fg_a, background: bg_a, bold: true, attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("R", Style { foreground: rich_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v.input_span(1, 1, Style { foreground: fg_b, italic: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
v.input_box("b", "xy", InputOptions { width: Sizing::fixed(8), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
b_id = v.last_id();
v.input_span(0, 1, Style { foreground: fg_b, italic: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("S", Style { foreground: rich_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v.input_span(1, 1, Style { foreground: fg_a, background: bg_a, bold: true, attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
vr.finish_build();
assert!(vr.decl.spans.len() == 6 && vr.decl.span_attr.len() == 6);
assert_eq!(vr.decl.span_len[vr.decl.find(a_id) as u64 as usize], 2);
assert_eq!(vr.decl.span_len[vr.decl.find(b_id) as u64 as usize], 2);
let mut l: Laid = Laid::new(16);
layout(&vr.decl, 16, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
paint(&vr.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(fg_a.raw()));
assert!(heme_terminal::cell_style(&g, 0, 0).bg == heme_terminal::unpack_color(bg_a.raw()));
assert!((heme_terminal::cell_style(&g, 0, 0).attr.bits & heme_ui_tokens::ATTR_BOLD) != 0);
assert!(heme_terminal::cell_style(&g, 1, 0).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!((heme_terminal::cell_style(&g, 1, 0).attr.bits & heme_ui_tokens::ATTR_ITALIC) != 0);
assert!(paint_cell_text(&g, 0, 1) == "R" && heme_terminal::cell_style(&g, 0, 1).fg == heme_terminal::unpack_color(rich_fg.raw()));
assert!(heme_terminal::cell_style(&g, 0, 2).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!(heme_terminal::cell_style(&g, 1, 2).fg == heme_terminal::unpack_color(fg_a.raw()));
assert!(paint_cell_text(&g, 0, 3) == "S" && heme_terminal::cell_style(&g, 0, 3).fg == heme_terminal::unpack_color(rich_fg.raw()));
Ok(())
});
}

pub(crate) fn paint_want_pen(theme: heme_ui_tokens::Theme, depth: ColorDepth, ink: heme_ui_tokens::Ink) -> InkPen {
let pen: heme_terminal::Pen = heme_terminal::ink_pen(heme_terminal::Look { theme, depth, undercurl: false, links: false, bce: true, glyphs: heme_terminal::Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: heme_terminal::Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, ink, 0);
InkPen { foreground: heme_ui_tokens::PackedColor::from_raw(heme_terminal::pack_color(pen.fg)), attributes: pen.attr.bits }
}

pub(crate) fn paint_want_tone(theme: heme_ui_tokens::Theme, depth: ColorDepth, ground: heme_terminal::Ground, tone: heme_ui_tokens::Tone) -> heme_ui_tokens::PackedColor {
heme_ui_tokens::PackedColor::from_raw(heme_terminal::pack_color(heme_terminal::tone_color(heme_terminal::Look { theme, depth, ground, undercurl: false, links: false, bce: true, glyphs: heme_terminal::Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None }, tone)))
}

#[test]
fn r11_theme_delegates_tones_and_inks_to_term_across_depths_themes_and_c256_backdrop_dim() {
rt::testing::check(|| {
let themes: [heme_ui_tokens::Theme; 2] = [heme_ui_tokens::Theme::Dark, heme_ui_tokens::Theme::Light];
let depths: [ColorDepth; 4] = [ColorDepth::Mono, ColorDepth::C16, ColorDepth::C256, ColorDepth::Truecolor];
let inks: [heme_ui_tokens::Ink; 15] = [heme_ui_tokens::Ink::Title, heme_ui_tokens::Ink::Text, heme_ui_tokens::Ink::Quiet, heme_ui_tokens::Ink::Faint, heme_ui_tokens::Ink::Accent, heme_ui_tokens::Ink::Link, heme_ui_tokens::Ink::Ok, heme_ui_tokens::Ink::Warn, heme_ui_tokens::Ink::Danger, heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Plain), heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Keyword), heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Type), heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Literal), heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Str), heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Comment)];
let own_g: heme_terminal::Ground = heme_terminal::Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] };
let fol_g: heme_terminal::Ground = heme_terminal::Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] };
let grounds: [heme_terminal::Ground; 2] = [own_g, fol_g];
for ti in 0u64..2 {
let th: heme_ui_tokens::Theme = themes[ti as usize];
for di in 0u64..4 {
let depth: ColorDepth = depths[di as usize];
for gi in 0u64..2 {
let g: heme_terminal::Ground = grounds[gi as usize];
let pal: Theme = Theme::from_ground(th, depth, g);
assert!(pal.sunken == paint_want_tone(th, depth, g, heme_ui_tokens::Tone::Sunken));
assert!(pal.base == paint_want_tone(th, depth, g, heme_ui_tokens::Tone::Base));
assert!(pal.raised == paint_want_tone(th, depth, g, heme_ui_tokens::Tone::Raised));
assert!(pal.overlay == paint_want_tone(th, depth, g, heme_ui_tokens::Tone::Overlay));
assert!(pal.selected == paint_want_tone(th, depth, g, heme_ui_tokens::Tone::Selected));
assert!(pal.tone(heme_ui_tokens::Tone::Inherit) == heme_ui_tokens::PackedColor::default());
assert!(pal.text == paint_want_pen(th, depth, heme_ui_tokens::Ink::Text));
assert!(pal.title == paint_want_pen(th, depth, heme_ui_tokens::Ink::Title));
assert!(pal.quiet == paint_want_pen(th, depth, heme_ui_tokens::Ink::Quiet));
assert!(pal.faint == paint_want_pen(th, depth, heme_ui_tokens::Ink::Faint));
assert!(pal.accent == paint_want_pen(th, depth, heme_ui_tokens::Ink::Accent));
assert!(pal.link == paint_want_pen(th, depth, heme_ui_tokens::Ink::Link));
assert!(pal.ok == paint_want_pen(th, depth, heme_ui_tokens::Ink::Ok));
assert!(pal.warn == paint_want_pen(th, depth, heme_ui_tokens::Ink::Warn));
assert!(pal.danger == paint_want_pen(th, depth, heme_ui_tokens::Ink::Danger));
assert!(pal.border == pal.faint.foreground && pal.border_focus == pal.accent.foreground);
for ii in 0u64..15 {
let ink: heme_ui_tokens::Ink = inks[ii as usize];
assert!(pal.ink(ink) == paint_want_pen(th, depth, ink));
}
}
}
}
// At C256, follow == false returns the same RGB-tagged packed colors as follow == true
// (never a literal Color.palette index), while follow == true leaves base as PackedColor.default().
let p_own: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::C256);
let p_fol: Theme = Theme::from_ground(heme_ui_tokens::Theme::Dark, ColorDepth::C256, fol_g);
assert_eq!((p_own.base.raw() >> 24u32), heme_ui_tokens::COLOR_TAG_RGB);
assert!(p_own.base != heme_ui_tokens::PackedColor::palette(heme_ui_tokens::Theme::Dark.tone(heme_ui_tokens::Tone::Base).c256));
assert!(p_fol.base == heme_ui_tokens::PackedColor::default());
assert!(p_own.sunken == p_fol.sunken && (p_own.sunken.raw() >> 24u32) == heme_ui_tokens::COLOR_TAG_RGB);
assert!(p_own.raised == p_fol.raised && (p_own.raised.raw() >> 24u32) == heme_ui_tokens::COLOR_TAG_RGB);
assert!(p_own.overlay == p_fol.overlay && (p_own.overlay.raw() >> 24u32) == heme_ui_tokens::COLOR_TAG_RGB);
assert!(p_own.selected == p_fol.selected && (p_own.selected.raw() >> 24u32) == heme_ui_tokens::COLOR_TAG_RGB);
assert_eq!((p_own.text.foreground.raw() >> 24u32), heme_ui_tokens::COLOR_TAG_RGB);
assert!(p_own.text.foreground != heme_ui_tokens::PackedColor::palette(heme_ui_tokens::Theme::Dark.ink(heme_ui_tokens::Ink::Text).c256));
// C16 and Mono preserve ANSI/default/attr behavior (Bold, Italic, Dim).
let p_c16: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::C16);
assert!(p_c16.base == heme_ui_tokens::PackedColor::default() && p_c16.raised == heme_ui_tokens::PackedColor::default());
assert!(p_c16.ok.foreground == heme_ui_tokens::PackedColor::ansi(2) && (p_c16.ok.attributes & heme_ui_tokens::ATTR_BOLD) != 0);
assert!(p_c16.quiet.foreground == heme_ui_tokens::PackedColor::default() && (p_c16.quiet.attributes & heme_ui_tokens::ATTR_DIM) != 0);
assert!((p_c16.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Comment)).attributes & heme_ui_tokens::ATTR_ITALIC) != 0);
let p_mono: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
assert!(p_mono.base == heme_ui_tokens::PackedColor::default() && p_mono.ok.foreground == heme_ui_tokens::PackedColor::default());
assert!((p_mono.ok.attributes & heme_ui_tokens::ATTR_BOLD) != 0 && (p_mono.quiet.attributes & heme_ui_tokens::ATTR_DIM) != 0);
// Backdrop dimming scales C256 follow == false base and raised tones consistently via RGB tag.
let mut l: Laid = Laid::new(16);
let mut v: View<u8> = View::<u8>::new(16, 10, 2, &p_own);
v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("X", TextOptions { foreground: p_own.text.foreground, background: p_own.raised, width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 5, backdrop_alpha: 150, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("OK", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.finish_build();
layout(&v.decl, 10, 2, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint_base(&v.decl, &l, &p_own, &mut g);
let before: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
assert!(heme_terminal::pack_color(before.bg) == p_own.raised.raw() && heme_terminal::pack_color(before.fg) == p_own.text.foreground.raw());
paint_overlays(&v.decl, &l, &p_own, &mut g);
let after: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
let after_bg: u32 = heme_terminal::pack_color(after.bg);
let after_fg: u32 = heme_terminal::pack_color(after.fg);
assert!((after_bg >> 24u32) == heme_ui_tokens::COLOR_TAG_RGB && after_bg != p_own.raised.raw());
assert!((after_fg >> 24u32) == heme_ui_tokens::COLOR_TAG_RGB && after_fg != p_own.text.foreground.raw());
assert_eq!((after.attr.bits & heme_ui_tokens::ATTR_DIM), 0);
Ok(())
});
}

#[test]
fn tpnt_ascii_run_end_and_rich_ascii_fast_path_preserve_combining_marks_clipping_and_alignment() {
rt::testing::check(|| {
let s1: Str = Str::lit("hi a\u{0301}z");
let b1 = s1.as_bytes();
assert_eq!(ascii_run_end(b1, 0, b1.len() as u64, b1.len() as u64), 3);
assert_eq!(ascii_run_end(b1, 3, b1.len() as u64, b1.len() as u64), 3);
assert_eq!(ascii_run_end(b1, 6, b1.len() as u64, b1.len() as u64), 7);
// Cross-span combining mark: span ends at 4 ("hi a"), combining accent starts at 4 inside lim=7.
assert_eq!(ascii_run_end(b1, 0, 4, 7), 3);
assert_eq!(ascii_run_end(b1, 3, 4, 7), 3);
// Truncated right before combining mark (lim=4): 'a' is standalone.
assert_eq!(ascii_run_end(b1, 0, 4, 4), 4);
// Span end beyond lim is clamped to lim.
assert_eq!(ascii_run_end(b1, 0, b1.len() as u64, 2), 2);
// Control bytes and DEL stop the printable-ASCII run without backing up.
let s2: Str = Str::lit("ab\tcd\x7f");
let b2 = s2.as_bytes();
assert_eq!(ascii_run_end(b2, 0, b2.len() as u64, b2.len() as u64), 2);
assert_eq!(ascii_run_end(b2, 2, b2.len() as u64, b2.len() as u64), 2);
assert!(!tui_is_printable_ascii(b2, 0, 3));
assert!(tui_is_printable_ascii(b2, 0, 2));
// Render cross-span combining mark, clipped ASCII span, and right-aligned ASCII line.
let pal: Theme = paint_palette();
let mut v: View<i32> = View::<i32>::new(16, 12, 3, &pal);
let c_a: heme_ui_tokens::PackedColor = pal.danger.foreground;
let c_b: heme_ui_tokens::PackedColor = pal.ok.foreground;
v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.rich(TextOptions { width: Sizing::Fill, height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("hi a", Style { foreground: c_a, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("\u{0301}z", Style { foreground: c_b, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.rich(TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("abcdef", Style { foreground: c_a, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("gh", Style { foreground: c_b, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
v.text("ok", TextOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), align: heme_ui_tokens::TextAlign::End, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 12, 3, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(12, 3);
paint(&v.decl, &l, &pal, &mut g);
// Column 3 holds combined `a\u0301` styled with span 0 (c_a); column 4 holds `z` with c_b.
assert_eq!(&*heme_terminal::cell_text(&g, 3, 0), "a\u{0301}");
assert!(heme_terminal::cell_style(&g, 3, 0).fg == heme_terminal::unpack_color(c_a.raw()));
assert_eq!(&*heme_terminal::cell_text(&g, 4, 0), "z");
assert!(heme_terminal::cell_style(&g, 4, 0).fg == heme_terminal::unpack_color(c_b.raw()));
// Truncated row 1 wrote "abc…" and did not spill into column 4.
assert_eq!(&*paint_cells(&g, 1, 0, 4), "abc…");
assert_eq!(&*heme_terminal::cell_text(&g, 4, 1), " ");
// Right-aligned row 2 placed "ok" at columns 4..6.
assert_eq!(&*heme_terminal::cell_text(&g, 4, 2), "o");
assert_eq!(&*heme_terminal::cell_text(&g, 5, 2), "k");
// Hard clip at inner width 4 (without ellipsis) via manual 4-col grid on wide rich line.
let mut v2: View<i32> = View::<i32>::new(8, 8, 1, &pal);
v2.rich(TextOptions { width: Sizing::fixed(8), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("abcdef", Style { foreground: c_a, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("gh", Style { foreground: c_b, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
let mut l2: Laid = Laid::new(8);
l2.prepare(v2.decl.len(), 8, 1);
paint_place(&mut l2, 0, heme_ui_tokens::Area::new(0, 0, 8, 1), heme_ui_tokens::Area::new(0, 0, 4, 1));
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(4, 1);
paint(&v2.decl, &l2, &pal, &mut g2);
assert_eq!(&*paint_cells(&g2, 0, 0, 4), "abc…");
Ok(())
});
}

#[test]
fn overlay_partial_vertical_borders_preserve_split_wide_neighbor_background() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x112233);
let bfg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 0);
let bg_c: heme_terminal::Color = heme_terminal::unpack_color(bg.raw());
let bfg_c: heme_terminal::Color = heme_terminal::unpack_color(bfg.raw());
let mut l: Laid = Laid::new(16);
// Left thin border at x=1 splits "界" on [0, 1]; uncovered col 0 must keep bg 0x112233.
let mut v1: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(2), border: Border::LeftThin, border_color: bfg, anchor: Anchor::Absolute, offset_x: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v1.finish_build();
layout(&v1.decl, 8, 4, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v1.decl, &l, &pal, &mut g1);
let s1_0: heme_terminal::Style = heme_terminal::cell_style(&g1, 0, 0);
let s1_1: heme_terminal::Style = heme_terminal::cell_style(&g1, 1, 0);
assert!(heme_terminal::cell_text(&g1, 0, 0) == " " && heme_terminal::cell_width(&g1, 0, 0) == 1 && s1_0.bg == bg_c);
assert!(heme_terminal::cell_text(&g1, 1, 0) == "│" && s1_1.fg == bfg_c && s1_1.bg == bg_c);
// Split-thick right border at x=1 splits "界" on [1, 2]; uncovered col 2 must keep bg 0x112233.
let mut v2: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("a界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(2), border: Border::SplitThick, border_color: bfg, anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v2.finish_build();
layout(&v2.decl, 8, 4, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v2.decl, &l, &pal, &mut g2);
let s2_1: heme_terminal::Style = heme_terminal::cell_style(&g2, 1, 0);
let s2_2: heme_terminal::Style = heme_terminal::cell_style(&g2, 2, 0);
assert!(heme_terminal::cell_text(&g2, 1, 0) == "┃" && s2_1.fg == bfg_c && s2_1.bg == bg_c);
assert!(heme_terminal::cell_text(&g2, 2, 0) == " " && heme_terminal::cell_width(&g2, 2, 0) == 1 && s2_2.bg == bg_c);
// Left border at x=1 over "界" spanning [1, 2] with opaque overlay interior at x=2..3:
// border cell at x=1 must keep underlying bg 0x112233 after interior clear_rect.
let ov_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x223344);
let ov_bg_c: heme_terminal::Color = heme_terminal::unpack_color(ov_bg.raw());
let mut v3: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("a界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(2), border: Border::LeftThin, background: ov_bg, border_color: bfg, anchor: Anchor::Absolute, offset_x: 1, backdrop: false, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v3.finish_build();
layout(&v3.decl, 8, 4, &mut l);
let mut g3: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v3.decl, &l, &pal, &mut g3);
assert!(heme_terminal::cell_text(&g3, 1, 0) == "│" && heme_terminal::cell_style(&g3, 1, 0).bg == bg_c);
assert!(heme_terminal::cell_style(&g3, 2, 0).bg == ov_bg_c);
// Mirrored right border at x=2 over "界" spanning [1, 2] with opaque interior at x=1.
let mut v4: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v4.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("a界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(2), border: Border::SplitThick, background: ov_bg, border_color: bfg, anchor: Anchor::Absolute, backdrop: false, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v4.finish_build();
layout(&v4.decl, 8, 4, &mut l);
let mut g4: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v4.decl, &l, &pal, &mut g4);
assert!(heme_terminal::cell_style(&g4, 1, 0).bg == ov_bg_c);
assert!(heme_terminal::cell_text(&g4, 2, 0) == "┃" && heme_terminal::cell_style(&g4, 2, 0).bg == bg_c);
// Unbordered right edge of a Border.LeftThin overlay at (0,0) w=3 splits "aa界" at col 2;
// uncovered col 3 outside the overlay must retain root bg 0x112233.
let mut v5: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v5.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("aa界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(2), border: Border::LeftThin, background: ov_bg, border_color: bfg, anchor: Anchor::Absolute, backdrop: false, padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v5.finish_build();
layout(&v5.decl, 8, 4, &mut l);
let mut g5: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v5.decl, &l, &pal, &mut g5);
assert!(heme_terminal::cell_text(&g5, 0, 0) == "│" && heme_terminal::cell_style(&g5, 0, 0).bg == bg_c);
assert!(heme_terminal::cell_style(&g5, 2, 0).bg == ov_bg_c);
assert!(heme_terminal::cell_text(&g5, 3, 0) == " " && heme_terminal::cell_width(&g5, 3, 0) == 1 && heme_terminal::cell_style(&g5, 3, 0).bg == bg_c);
// Unbordered left edge of a Border.None overlay at (1,0) w=2 splits "界" at col 1 and "界" at col 2;
// both uncovered cols 0 and 3 must retain root bg 0x112233.
let mut v6: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v6.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("界界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(2), background: ov_bg, anchor: Anchor::Absolute, offset_x: 1, backdrop: false, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v6.finish_build();
layout(&v6.decl, 8, 4, &mut l);
let mut g6: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v6.decl, &l, &pal, &mut g6);
assert!(heme_terminal::cell_text(&g6, 0, 0) == " " && heme_terminal::cell_width(&g6, 0, 0) == 1 && heme_terminal::cell_style(&g6, 0, 0).bg == bg_c);
assert!(heme_terminal::cell_text(&g6, 3, 0) == " " && heme_terminal::cell_width(&g6, 3, 0) == 1 && heme_terminal::cell_style(&g6, 3, 0).bg == bg_c);
Ok(())
});
}

#[test]
fn r16_horizontal_scroll_keeps_trailing_wcwidth_nozwj_pieces_backdrop_flag_gates_dim_and_cr_eof_stays_intact() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let fam: Str = Str::lit("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}");
let methods: [heme_ui_tokens::WidthMethod; 2] = [heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::NoZwj];
let mut l: Laid = Laid::new(16);
let chip_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 220, 80);
for mi in 0u64..2 {
let wm: heme_ui_tokens::WidthMethod = methods[mi as usize];
// Plain scrolled input (width 3, scroll_x 4): trailing 2-cell glyph remains visible at col 0.
let mut v: View<u8> = View::<u8>::new(8, 6, 1, &pal);
v.width_method = wm;
v.input_box("inp", &fam, InputOptions { width: Sizing::fixed(3), height: Sizing::fixed(1), scroll_x: 4, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.finish_build();
l.width_method = wm;
layout(&v.decl, 6, 1, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
g.width_method = wm;
paint(&v.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_text(&g, 0, 0) == "\u{1F467}" && heme_terminal::cell_width(&g, 0, 0) == 2);
// Scrolled input with span covering the trailing glyph preserves the glyph and style.
let mut vs: View<u8> = View::<u8>::new(8, 6, 1, &pal);
vs.width_method = wm;
vs.input_box("inp", &fam, InputOptions { width: Sizing::fixed(3), height: Sizing::fixed(1), scroll_x: 4, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vs.input_span(14, 4, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
vs.finish_build();
layout(&vs.decl, 6, 1, &mut l);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
gs.width_method = wm;
paint(&vs.decl, &l, &pal, &mut gs);
assert!(heme_terminal::cell_text(&gs, 0, 0) == "\u{1F467}" && heme_terminal::cell_width(&gs, 0, 0) == 2);
assert!(heme_terminal::cell_style(&gs, 0, 0).fg == heme_terminal::unpack_color(chip_fg.raw()));
}
// backdrop_alpha does not dim when backdrop is false; dims when backdrop is true.
let bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(100, 120, 140);
let bg_c: heme_terminal::Color = heme_terminal::unpack_color(bg.raw());
let mut vb: View<u8> = View::<u8>::new(16, 6, 2, &pal);
vb.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("nb", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 3, backdrop: false, backdrop_alpha: 150, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, trap_focus: true }, |_| {}));
vb.finish_build();
l.width_method = heme_ui_tokens::WidthMethod::Unicode;
layout(&vb.decl, 6, 2, &mut l);
let mut gb: heme_terminal::Grid = heme_terminal::new_grid(6, 2);
paint(&vb.decl, &l, &pal, &mut gb);
assert!(heme_terminal::cell_style(&gb, 0, 0).bg == bg_c);
// tui.engine.line_bounds preserves bare trailing CR at EOF while stripping CR before LF.
let (ce_eof, nl_eof) = line_bounds("ab\r", 0, 3);
assert!(ce_eof == 3 && nl_eof == 3);
let (ce_crlf, nl_crlf) = line_bounds("ab\r\nc", 0, 5);
assert!(ce_crlf == 2 && nl_crlf == 3);
let mut vt: View<u8> = View::<u8>::new(8, 6, 2, &pal);
vt.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("ab\r", TextOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("ab\r", TextOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
vt.finish_build();
layout(&vt.decl, 6, 2, &mut l);
let mut gt: heme_terminal::Grid = heme_terminal::new_grid(6, 2);
paint(&vt.decl, &l, &pal, &mut gt);
assert_eq!(&*paint_cells(&gt, 0, 0, 6), &*paint_cells(&gt, 1, 0, 6));
Ok(())
});
}

#[test]
fn r18_tui_engine_tpnt_put_range_blanks_straddling_wide_glyph_cell_when_sx_0() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let hi_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(40, 80, 120);
let hi_c: heme_terminal::Color = heme_terminal::unpack_color(hi_bg.raw());
// (a) RichText span "中" with explicit bg scrolled left by 1 (sx = -1, i >= to exit) fills col 0 bg.
let mut vr: View<u8> = View::<u8>::new(16, 4, 1, &pal);
vr.scroll("sc", Scroll { width: Sizing::fixed(4), height: Sizing::fixed(1), focusable: true, offset_x: 1, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.rich(TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("中", Style { background: hi_bg, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false })));
vr.finish_build();
let mut l: Laid = Laid::new(16);
l.width_method = heme_ui_tokens::WidthMethod::Unicode;
layout(&vr.decl, 4, 1, &mut l);
let mut gr: heme_terminal::Grid = heme_terminal::new_grid(4, 1);
paint(&vr.decl, &l, &pal, &mut gr);
assert!(heme_terminal::cell_style(&gr, 0, 0).bg == hi_c);
// (b) Layered Box: "中a" (default bg) over "XXXX" at sx = -1 blanks stale 'X' at col 0.
let mut vl: View<u8> = View::<u8>::new(16, 4, 1, &pal);
vl.scroll("sc", Scroll { width: Sizing::fixed(4), height: Sizing::fixed(1), focusable: true, offset_x: 1, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.box_keyed("b", Box { width: Sizing::fixed(4), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("XXXX", TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("中a", TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}));
vl.finish_build();
layout(&vl.decl, 4, 1, &mut l);
let mut gl: heme_terminal::Grid = heme_terminal::new_grid(4, 1);
paint(&vl.decl, &l, &pal, &mut gl);
assert_eq!(&*paint_cells(&gl, 0, 0, 3), " aX");
// (c) max_cols == 2 exit (consumed_u >= max_cols with i < to, via noncontiguous untrimmed rich span)
//     still blanks col 0 with ts bg.
let mut vc: View<u8> = View::<u8>::new(16, 4, 1, &pal);
vc.scroll("sc", Scroll { width: Sizing::fixed(4), height: Sizing::fixed(1), focusable: true, offset_x: 1, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.rich(TextOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("中a", Style { background: hi_bg, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("z", Style { background: hi_bg, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}));
vc.finish_build();
vc.decl.spans[1].off = 0;
layout(&vc.decl, 4, 1, &mut l);
let mut gc: heme_terminal::Grid = heme_terminal::new_grid(4, 1);
paint(&vc.decl, &l, &pal, &mut gc);
assert!(heme_terminal::cell_style(&gc, 0, 0).bg == hi_c && paint_cells(&gc, 0, 0, 2) == "  ");
Ok(())
});
}

pub(crate) fn r19_nest_canvas(v: &mut View<u8>, rem: u64) -> Id {
if rem == 0 {
v.canvas("cv", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), tag: 0, focusable: false });
return v.last_id();
}
let mut cid: Id = Id::none();
v.box_keyed(&rt::text(&[&"b_", &rem]), Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
cid = r19_nest_canvas(v, rem - 1);
});
cid
}

#[test]
fn r19_scrolled_wide_input_span_style_depth_128_overlay_bounds_oob_and_next_cluster_piece_parity() {
rt::testing::check(|| {
let pal: Theme = paint_palette();
let base_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 200, 200);
let base_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(16, 16, 16);
let hi_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 240, 10);
let hi_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(180, 40, 140);
let hi_c: heme_terminal::Color = heme_terminal::unpack_color(hi_bg.raw());
let hi_fc: heme_terminal::Color = heme_terminal::unpack_color(hi_fg.raw());
let mut l: Laid = Laid::new(256);
// (a) Sorted-disjoint input_span keeps style on trailing half of scrolled wide glyph "漢a".
let mut vs: View<u8> = View::<u8>::new(16, 4, 1, &pal);
vs.input_box("inp", "漢a", InputOptions { width: Sizing::fixed(3), height: Sizing::fixed(1), foreground: base_fg, background: base_bg, scroll_x: 1, border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vs.input_span(0, 4, Style { foreground: hi_fg, background: hi_bg, underline: true, attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
vs.finish_build();
layout(&vs.decl, 4, 1, &mut l);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(4, 1);
paint(&vs.decl, &l, &pal, &mut gs);
assert_eq!(&*paint_cells(&gs, 0, 0, 2), " a");
assert!(heme_terminal::cell_style(&gs, 0, 0).bg == hi_c && heme_terminal::cell_style(&gs, 0, 0).fg == hi_fc);
assert!((heme_terminal::cell_style(&gs, 0, 0).attr.bits & heme_ui_tokens::ATTR_UNDERLINE) != 0);
// (b) Overlapping input_spans (flattened sweep-line path) also style the straddling blank cell.
let mut vo: View<u8> = View::<u8>::new(16, 4, 1, &pal);
vo.input_box("inp", "漢a", InputOptions { width: Sizing::fixed(3), height: Sizing::fixed(1), foreground: base_fg, background: base_bg, scroll_x: 1, border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vo.input_span(0, 4, Style { foreground: hi_fg, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
vo.input_span(0, 3, Style { background: hi_bg, underline: true, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
vo.finish_build();
layout(&vo.decl, 4, 1, &mut l);
let mut go: heme_terminal::Grid = heme_terminal::new_grid(4, 1);
paint(&vo.decl, &l, &pal, &mut go);
assert_eq!(&*paint_cells(&go, 0, 0, 2), " a");
assert!(heme_terminal::cell_style(&go, 0, 0).bg == hi_c);
assert!((heme_terminal::cell_style(&go, 0, 0).attr.bits & heme_ui_tokens::ATTR_UNDERLINE) != 0);
// (c) Depth-128 Overlay ancestor is rejected (127 accepted) and OOB parent does not panic.
let ov_flat: Overlay = Overlay { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true };
let mut v128: View<u8> = View::<u8>::new(256, 20, 20, &pal);
let mut sc128_idx: u64 = 0;
let mut cid128: Id = Id::none();
let mut cv128_idx: u64 = 0;
v128.overlay("ov", ov_flat, |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, offset_x: 5, offset_y: 10, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| {
sc128_idx = v.last_node as u64;
cid128 = r19_nest_canvas(v, 126);
cv128_idx = v.last_node as u64;
}));
v128.finish_build();
layout(&v128.decl, 20, 20, &mut l);
l.rect[cv128_idx as usize] = heme_ui_tokens::Area::new(0, 0, 2, 1);
l.inner[cv128_idx as usize] = heme_ui_tokens::Area::new(0, 0, 2, 1);
assert!((match canvas_origin(&v128.decl, &l, cid128) {
Some(p) => p.0 == 0 && p.1 == 0,
None => false,
}));
assert!(node_visible_rect(&v128.decl, &l, cv128_idx).is_empty());
v128.decl.parent[sc128_idx as usize] = 999999;
assert!((match canvas_origin(&v128.decl, &l, cid128) {
Some(p) => p.0 == 0 && p.1 == 0,
None => false,
}));
let mut v127: View<u8> = View::<u8>::new(256, 20, 20, &pal);
let mut cid127: Id = Id::none();
v127.overlay("ov", ov_flat, |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, offset_x: 5, offset_y: 10, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| {
cid127 = r19_nest_canvas(v, 125);
}));
v127.finish_build();
layout(&v127.decl, 20, 20, &mut l);
assert!((match canvas_origin(&v127.decl, &l, cid127) {
Some(p) => p.0 == -5 && p.1 == -10,
None => false,
}));
// (d) Scrolled ZWJ/combining text matches terminal.put_str_signed under Wcwidth and NoZwj.
let sample: Str = Str::lit("a\u{0301}👩\u{200D}🔬Z");
let ts: heme_terminal::Style = to_term_style(base_fg, base_bg, 0);
let methods: [heme_ui_tokens::WidthMethod; 2] = [heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::NoZwj];
for mi in 0u64..2 {
let m: heme_ui_tokens::WidthMethod = methods[mi as usize];
for sk in 1u64..6 {
let mut vp: View<u8> = View::<u8>::new(16, 8, 1, &pal);
vp.width_method = m;
vp.scroll("sc", Scroll { width: Sizing::fixed(8), height: Sizing::fixed(1), focusable: true, offset_x: sk as u32, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.text(&sample, TextOptions { width: Sizing::fixed(16), foreground: base_fg, background: base_bg, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
vp.finish_build();
layout(&vp.decl, 8, 1, &mut l);
let mut gp: heme_terminal::Grid = heme_terminal::new_grid(8, 1);
gp.width_method = m;
paint(&vp.decl, &l, &pal, &mut gp);
let mut gr: heme_terminal::Grid = heme_terminal::new_grid(8, 1);
gr.width_method = m;
let _ = heme_terminal::put_str_signed(&mut gr, 0 - sk as i64, 0, &sample, ts);
for cx in 0u64..8 {
assert_eq!(&*paint_cell_text(&gp, cx, 0), &*paint_cell_text(&gr, cx, 0));
}
}
}
Ok(())
});
}

#[test]
fn r20_disabled_primary_active_button_bg_falls_back_and_scrolled_zwj_input_spans_match_across_scroll_x() {
rt::testing::check(|| {
let mut l: Laid = Laid::new(16);
let parent_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(20, 24, 30);
let explicit_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(60, 70, 80);
let parent_c: heme_terminal::Color = heme_terminal::unpack_color(parent_bg.raw());
let explicit_c: heme_terminal::Color = heme_terminal::unpack_color(explicit_bg.raw());
// (a) Disabled primary/active buttons stay on parent_bg (unless st.bg is set) across Dark, Light, and C16.
let modes: [heme_ui_tokens::Theme; 3] = [heme_ui_tokens::Theme::Dark, heme_ui_tokens::Theme::Light, heme_ui_tokens::Theme::Dark];
let depths: [ColorDepth; 3] = [ColorDepth::Truecolor, ColorDepth::Truecolor, ColorDepth::C16];
for pi in 0u64..3 {
let pal: Theme = Theme::from(modes[pi as usize], depths[pi as usize]);
let mut v: View<u8> = View::<u8>::new(16, 24, 4, &pal);
let mut act_n: u32 = 0;
v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: parent_bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("dp", "OK", 1, ButtonOptions { emphasis: Emphasis::Primary, disabled: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.button("da", "OK", 2, ButtonOptions { disabled: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary });
act_n = match v.last_node_index() {
Some(n) => n,
None => 0,
};
v.button("de", "OK", 3, ButtonOptions { background: explicit_bg, padding: Insets::x(1), emphasis: Emphasis::Primary, disabled: true, foreground: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.button("ep", "OK", 4, ButtonOptions { emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
});
v.decl.focus_flags[act_n as u64 as usize] = v.decl.focus_flags[act_n as u64 as usize] | FOCUS_ACTIVE;
v.finish_build();
layout(&v.decl, 24, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(24, 4);
paint(&v.decl, &l, &pal, &mut g);
let s_dp: heme_terminal::Style = heme_terminal::cell_style(&g, 1, 0);
assert!(s_dp.bg == parent_c && s_dp.fg == heme_terminal::unpack_color(pal.faint.foreground.raw()) && (s_dp.attr.bits & heme_ui_tokens::ATTR_DIM) != 0);
let s_da: heme_terminal::Style = heme_terminal::cell_style(&g, 1, 1);
assert!(s_da.bg == parent_c && (s_da.attr.bits & heme_ui_tokens::ATTR_DIM) != 0);
let s_de: heme_terminal::Style = heme_terminal::cell_style(&g, 1, 2);
assert!(s_de.bg == explicit_c && (s_de.attr.bits & heme_ui_tokens::ATTR_DIM) != 0);
let s_ep: heme_terminal::Style = heme_terminal::cell_style(&g, 1, 3);
assert!(s_ep.bg == heme_terminal::unpack_color(pal.accent.foreground.raw()));
if !pal.base.is_default() {
assert!(s_ep.fg == heme_terminal::unpack_color(pal.base.raw()));
}
}
// (b) ZWJ family emoji with span on trailing piece [14..18) keeps chip_fg at scroll_x=0, 1, and 4
//     under Wcwidth and NoZwj, ignores ZWJ-only spans [4..7), and stays intact under Unicode/UnicodeWide.
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let fam: Str = Str::lit("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}");
let chip_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 220, 80);
let chip_c: heme_terminal::Color = heme_terminal::unpack_color(chip_fg.raw());
let base_c: heme_terminal::Color = heme_terminal::unpack_color(pal.text.foreground.raw());
let split_ms: [heme_ui_tokens::WidthMethod; 2] = [heme_ui_tokens::WidthMethod::Wcwidth, heme_ui_tokens::WidthMethod::NoZwj];
for mi in 0u64..2 {
let wm: heme_ui_tokens::WidthMethod = split_ms[mi as usize];
// scroll_x = 0: man at 0..2 (base), woman at 2..4 (base), girl at 4..6 (chip_fg).
let mut v0: View<u8> = View::<u8>::new(8, 6, 1, &pal);
v0.width_method = wm;
v0.input_box("inp", &fam, InputOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v0.input_span(14, 4, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v0.finish_build();
l.width_method = wm;
layout(&v0.decl, 6, 1, &mut l);
let mut g0: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
g0.width_method = wm;
paint(&v0.decl, &l, &pal, &mut g0);
assert!(heme_terminal::cell_text(&g0, 0, 0) == "\u{1F468}" && heme_terminal::cell_style(&g0, 0, 0).fg == base_c);
assert!(heme_terminal::cell_text(&g0, 2, 0) == "\u{1F469}" && heme_terminal::cell_style(&g0, 2, 0).fg == base_c);
assert!(heme_terminal::cell_text(&g0, 4, 0) == "\u{1F467}" && heme_terminal::cell_style(&g0, 4, 0).fg == chip_c);
// scroll_x = 1: pad blank at 0, woman at 1..3 (base), girl at 3..5 (chip_fg).
let mut v1: View<u8> = View::<u8>::new(8, 6, 1, &pal);
v1.width_method = wm;
v1.input_box("inp", &fam, InputOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), scroll_x: 1, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v1.input_span(14, 4, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v1.finish_build();
layout(&v1.decl, 6, 1, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
g1.width_method = wm;
paint(&v1.decl, &l, &pal, &mut g1);
assert!(heme_terminal::cell_text(&g1, 3, 0) == "\u{1F467}" && heme_terminal::cell_style(&g1, 3, 0).fg == chip_c);
// scroll_x = 4: girl at 0..2 (chip_fg), matching scroll_x = 0.
let mut v4: View<u8> = View::<u8>::new(8, 6, 1, &pal);
v4.width_method = wm;
v4.input_box("inp", &fam, InputOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), scroll_x: 4, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v4.input_span(14, 4, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v4.finish_build();
layout(&v4.decl, 6, 1, &mut l);
let mut g4: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
g4.width_method = wm;
paint(&v4.decl, &l, &pal, &mut g4);
assert!(heme_terminal::cell_text(&g4, 0, 0) == "\u{1F467}" && heme_terminal::cell_style(&g4, 0, 0).fg == chip_c);
// ZWJ-only span [4..7) does not tint the adjacent woman piece [7..11).
let mut vz: View<u8> = View::<u8>::new(8, 6, 1, &pal);
vz.width_method = wm;
vz.input_box("inp", &fam, InputOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vz.input_span(4, 3, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
vz.finish_build();
layout(&vz.decl, 6, 1, &mut l);
let mut gz: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
gz.width_method = wm;
paint(&vz.decl, &l, &pal, &mut gz);
assert!(heme_terminal::cell_text(&gz, 2, 0) == "\u{1F469}" && heme_terminal::cell_style(&gz, 2, 0).fg == base_c);
}
let intact_ms: [heme_ui_tokens::WidthMethod; 2] = [heme_ui_tokens::WidthMethod::Unicode, heme_ui_tokens::WidthMethod::UnicodeWide];
for mi in 0u64..2 {
let wm: heme_ui_tokens::WidthMethod = intact_ms[mi as usize];
let mut vu: View<u8> = View::<u8>::new(8, 6, 1, &pal);
vu.width_method = wm;
vu.input_box("inp", &fam, InputOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vu.input_span(14, 4, Style { foreground: chip_fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
vu.finish_build();
l.width_method = wm;
layout(&vu.decl, 6, 1, &mut l);
let mut gu: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
gu.width_method = wm;
paint(&vu.decl, &l, &pal, &mut gu);
assert!(heme_terminal::cell_text(&gu, 0, 0) == fam && heme_terminal::cell_style(&gu, 0, 0).fg == base_c);
}
Ok(())
});
}

#[test]
fn r21_primary_button_contrast_under_ground_follow_and_focused_primary_full_border_visibility() {
rt::testing::check(|| {
let mut l: Laid = Laid::new(16);
let follow_plain: heme_terminal::Ground = heme_terminal::Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] };
let enc_cp: heme_terminal::Encoder = heme_terminal::new_encoder(false);
let follow_dark: heme_terminal::Ground = follow_plain.heard(0x101216, heme_ui_tokens::Theme::Dark, &enc_cp.palette);
let follow_light: heme_terminal::Ground = follow_plain.heard(0xf5f5f5, heme_ui_tokens::Theme::Light, &enc_cp.palette);
let follow_modes: [heme_ui_tokens::Theme; 6] = [heme_ui_tokens::Theme::Dark, heme_ui_tokens::Theme::Light, heme_ui_tokens::Theme::Dark, heme_ui_tokens::Theme::Light, heme_ui_tokens::Theme::Dark, heme_ui_tokens::Theme::Light];
let follow_depths: [ColorDepth; 6] = [ColorDepth::Truecolor, ColorDepth::Truecolor, ColorDepth::C256, ColorDepth::C256, ColorDepth::Truecolor, ColorDepth::Truecolor];
let follow_grounds: [heme_terminal::Ground; 6] = [follow_plain, follow_plain, follow_plain, follow_plain, follow_dark, follow_light];
for pi in 0u64..6 {
let pal: Theme = Theme::from_ground(follow_modes[pi as usize], follow_depths[pi as usize], follow_grounds[pi as usize]);
assert!(pal.base.is_default() && !pal.sunken.is_default() && !pal.accent.foreground.is_default());
let mut v: View<u8> = View::<u8>::new(8, 16, 4, &pal);
let mut bn: u32 = 0;
v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("ok", "OK", 1, ButtonOptions { border: Border::Single, padding: Insets::x(1), emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
bn = match v.last_node_index() {
Some(n) => n,
None => 0,
};
});
v.decl.focus_flags[bn as u64 as usize] = v.decl.focus_flags[bn as u64 as usize] | FOCUS_ACTIVE;
v.finish_build();
layout(&v.decl, 16, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
paint(&v.decl, &l, &pal, &mut g);
let corner: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
let edge: heme_terminal::Style = heme_terminal::cell_style(&g, 1, 0);
let lbl: heme_terminal::Style = heme_terminal::cell_style(&g, 2, 1);
assert!(lbl.bg == heme_terminal::unpack_color(pal.accent.foreground.raw()));
assert!(lbl.fg == heme_terminal::unpack_color(pal.sunken.raw()));
assert!(corner.bg == heme_terminal::unpack_color(pal.accent.foreground.raw()) && !(corner.fg == corner.bg));
assert!(edge.bg == heme_terminal::unpack_color(pal.accent.foreground.raw()) && !(edge.fg == edge.bg));
}
// Stock Dark/Light/C16 focused primary full borders stay distinct from their accent fill.
let modes: [heme_ui_tokens::Theme; 3] = [heme_ui_tokens::Theme::Dark, heme_ui_tokens::Theme::Light, heme_ui_tokens::Theme::Dark];
let depths: [ColorDepth; 3] = [ColorDepth::Truecolor, ColorDepth::Truecolor, ColorDepth::C16];
for pi in 0u64..3 {
let pal: Theme = Theme::from(modes[pi as usize], depths[pi as usize]);
let mut v: View<u8> = View::<u8>::new(8, 16, 4, &pal);
let mut bn: u32 = 0;
v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, align: Align::Start, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("ok", "OK", 1, ButtonOptions { border: Border::Single, padding: Insets::x(1), emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
bn = match v.last_node_index() {
Some(n) => n,
None => 0,
};
});
v.decl.focus_flags[bn as u64 as usize] = v.decl.focus_flags[bn as u64 as usize] | FOCUS_ACTIVE;
v.finish_build();
layout(&v.decl, 16, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(16, 4);
paint(&v.decl, &l, &pal, &mut g);
let corner: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
let edge: heme_terminal::Style = heme_terminal::cell_style(&g, 1, 0);
assert!(corner.bg == heme_terminal::unpack_color(pal.accent.foreground.raw()) && !(corner.fg == corner.bg));
assert!(edge.bg == heme_terminal::unpack_color(pal.accent.foreground.raw()) && !(edge.fg == edge.bg));
if !pal.base.is_default() {
assert!(corner.fg == heme_terminal::unpack_color(pal.base.raw()));
}
}
Ok(())
});
}

#[test]
fn r22_disabled_input_paints_faint_dimmed_suppresses_inline_spans_and_blocks_cursor() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let mut v: View<u8> = View::<u8>::new(8, 12, 2, &pal);
v.input_box("inp", "hello", InputOptions { width: Sizing::fixed(10), height: Sizing::fixed(1), cursor_col: 2, disabled: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false });
v.input_span(0, 5, Style { foreground: heme_ui_tokens::PackedColor::rgb(255, 0, 0), bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 12, 2, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(12, 2);
paint(&v.decl, &l, &pal, &mut g);
let st: heme_terminal::Style = heme_terminal::cell_style(&g, 0, 0);
assert!(st.fg == heme_terminal::unpack_color(pal.faint.foreground.raw()));
assert!((st.attr.bits & heme_ui_tokens::ATTR_DIM) != 0);
assert_eq!((st.attr.bits & heme_ui_tokens::ATTR_BOLD), 0);
assert!(!g.cursor_visible);
let mut f: FocusState = FocusState::new();
f.sync_with_layout(&v.decl, &l);
assert!(f.current.is_none());
Ok(())
});
}

#[test]
fn tui_paint_bg_clean_preserves_box_root_and_overflow_overpaint() {
rt::testing::check(|| {
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(16, 18, 22);
let red: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 40, 40);
let fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(240, 240, 240);
let mut pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
pal.base = base;
// 1. Box second child with explicit st.bg == parent_bg still erases first child.
let mut v1: View<u8> = View::<u8>::new(8, 10, 2, &pal);
v1.box_keyed("bx", Box { width: Sizing::fixed(10), height: Sizing::fixed(2), background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("XXXXX", TextOptions { width: Sizing::fixed(5), foreground: fg, background: red, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.box_keyed("cover", Box { width: Sizing::fixed(3), height: Sizing::fixed(1), background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v1.finish_build();
let mut l1: Laid = Laid::new(16);
layout(&v1.decl, 10, 2, &mut l1);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint(&v1.decl, &l1, &pal, &mut g1);
assert_eq!(&*paint_cells(&g1, 0, 0, 5), "   XX");
assert!(heme_terminal::cell_style(&g1, 0, 0).bg == heme_terminal::unpack_color(base.raw()));
// 2. Second root node with st.bg == pal.base still erases first root node.
let mut v2: View<u8> = View::<u8>::new(8, 10, 1, &pal);
v2.text("YYYYY", TextOptions { width: Sizing::fixed(5), foreground: fg, background: red, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v2.box_keyed("r2", Box { width: Sizing::fixed(2), height: Sizing::fixed(1), background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v2.finish_build();
let mut l2: Laid = Laid::new(16);
layout(&v2.decl, 10, 1, &mut l2);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(10, 1);
paint(&v2.decl, &l2, &pal, &mut g2);
assert_eq!(&*paint_cells(&g2, 0, 0, 5), "     ");
assert!(heme_terminal::cell_style(&g2, 0, 0).bg == heme_terminal::unpack_color(base.raw()));
// 3. Unclipped overflowing Row child followed by sibling with st.bg == parent_bg still erases overflow.
let mut v4: View<u8> = View::<u8>::new(8, 10, 1, &pal);
v4.row_keyed("row", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.box_keyed("l", Box { width: Sizing::fixed(3), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("ZZZZZZ", TextOptions { width: Sizing::fixed(6), foreground: fg, background: red, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.box_keyed("r", Box { width: Sizing::fixed(7), height: Sizing::fixed(1), background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v4.finish_build();
let mut l4: Laid = Laid::new(16);
layout(&v4.decl, 10, 1, &mut l4);
// Simulate an unclipped grandchild wider than its parent box (e.g. direct tui.engine.Laid overflow).
l4.rect[2] = heme_ui_tokens::Area::new(l4.rect[2].x, l4.rect[2].y, 6, 1);
l4.inner[2] = heme_ui_tokens::Area::new(l4.inner[2].x, l4.inner[2].y, 6, 1);
let mut g4: heme_terminal::Grid = heme_terminal::new_grid(10, 1);
paint(&v4.decl, &l4, &pal, &mut g4);
assert_eq!(&*paint_cells(&g4, 0, 0, 6), "ZZZ   ");
// 4. Disjoint Col with matching bg + mixed non-ASCII/ASCII rich span (including combining mark).
let mut v3: View<u8> = View::<u8>::new(8, 20, 2, &pal);
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.rich(TextOptions { width: Sizing::Fill, background: base, foreground: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("• a\u{0301} hi", Style { foreground: fg, background: base, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v.text("ok", TextOptions { width: Sizing::Fill, foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v3.finish_build();
let mut l3: Laid = Laid::new(16);
layout(&v3.decl, 20, 2, &mut l3);
let mut g3: heme_terminal::Grid = heme_terminal::new_grid(20, 2);
paint(&v3.decl, &l3, &pal, &mut g3);
assert_eq!(&*paint_cells(&g3, 0, 4, 2), "hi");
assert_eq!(&*paint_cells(&g3, 1, 0, 2), "ok");
// 5. Scrolled Scroll container: off-top sibling does not corrupt visible sibling or skip clear on overlap.
let mut v5: View<u8> = View::<u8>::new(8, 10, 2, &pal);
v5.scroll("s", Scroll { width: Sizing::fixed(10), height: Sizing::fixed(2), focusable: true, background: base, offset_y: 1, scrollbar: false, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| {
v.text("TOP", TextOptions { width: Sizing::fixed(10), foreground: fg, background: red, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("MID", TextOptions { width: Sizing::fixed(10), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("BOT", TextOptions { width: Sizing::fixed(10), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v5.finish_build();
let mut l5: Laid = Laid::new(16);
layout(&v5.decl, 10, 2, &mut l5);
let mut g5: heme_terminal::Grid = heme_terminal::new_grid(10, 2);
paint(&v5.decl, &l5, &pal, &mut g5);
assert!(paint_cells(&g5, 0, 0, 3) == "MID" && paint_cells(&g5, 1, 0, 3) == "BOT");
assert!(heme_terminal::cell_style(&g5, 0, 0).bg == heme_terminal::unpack_color(base.raw()));
Ok(())
});
}

#[test]
fn tui_paint_bg_clean_respects_border_insets_and_i64_max_scroll_bounds() {
rt::testing::check(|| {
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(16, 18, 22);
let blue: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(30, 80, 200);
let fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(240, 240, 240);
let mut pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
pal.base = base;
pal.border = fg;
// 1. Partial-border container with manually expanded tui.engine.Laid.inner over the left border strip:
//    first child with explicit st.bg == parent eff_bg must still erase the border glyph and bg.
let mut v1: View<u8> = View::<u8>::new(8, 6, 1, &pal);
v1.box_keyed("p", Box { width: Sizing::fixed(4), height: Sizing::fixed(1), border: Border::LeftThin, background: blue, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| v.box_keyed("c", Box { width: Sizing::fixed(1), height: Sizing::fixed(1), background: blue, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {}));
v1.finish_build();
let mut l1: Laid = Laid::new(16);
layout(&v1.decl, 6, 1, &mut l1);
paint_place(&mut l1, 0, heme_ui_tokens::Area::new(0, 0, 4, 1), heme_ui_tokens::Area::new(0, 0, 4, 1));
paint_place(&mut l1, 1, heme_ui_tokens::Area::new(0, 0, 1, 1), heme_ui_tokens::Area::new(0, 0, 1, 1));
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(6, 1);
paint(&v1.decl, &l1, &pal, &mut g1);
assert_eq!(&*paint_cell_text(&g1, 0, 0), " ");
assert!(heme_terminal::cell_style(&g1, 0, 0).bg == heme_terminal::unpack_color(blue.raw()));
// 2. Full-border container with manually expanded tui.engine.Laid.inner over the top-left corner.
let mut v2: View<u8> = View::<u8>::new(8, 6, 3, &pal);
v2.box_keyed("p", Box { width: Sizing::fixed(6), height: Sizing::fixed(3), border: Border::Single, background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| v.box_keyed("c", Box { width: Sizing::fixed(2), height: Sizing::fixed(1), background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {}));
v2.finish_build();
let mut l2: Laid = Laid::new(16);
layout(&v2.decl, 6, 3, &mut l2);
paint_place(&mut l2, 0, heme_ui_tokens::Area::new(0, 0, 6, 3), heme_ui_tokens::Area::new(0, 0, 6, 3));
paint_place(&mut l2, 1, heme_ui_tokens::Area::new(0, 0, 2, 1), heme_ui_tokens::Area::new(0, 0, 2, 1));
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(6, 3);
paint(&v2.decl, &l2, &pal, &mut g2);
assert_eq!(&*paint_cells(&g2, 0, 0, 2), "  ");
// 3. Scrolled container with manually mutated child pos_y == i64.MAX does not trap before scroll culling.
let mut v3: View<u8> = View::<u8>::new(8, 6, 2, &pal);
v3.scroll("s", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, background: base, offset_y: 1, scrollbar: false, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| {
v.text("X", TextOptions { width: Sizing::fixed(1), foreground: fg, background: blue, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("Y", TextOptions { width: Sizing::fixed(1), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v3.finish_build();
let mut l3: Laid = Laid::new(16);
layout(&v3.decl, 6, 2, &mut l3);
l3.pos_y[1] = i64::MAX;
l3.in_y[1] = i64::MAX;
let mut g3: heme_terminal::Grid = heme_terminal::new_grid(6, 2);
paint(&v3.decl, &l3, &pal, &mut g3);
assert_eq!(&*paint_cell_text(&g3, 0, 0), "Y");
Ok(())
});
}

#[test]
fn paint_guards_i64_max_child_coordinates_without_scroll_offset_and_missing_content_h_scrollbar() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(16, 16, 16);
let fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(238, 238, 238);
// 1. offset_y == 0, child pos_y == i64.MAX and pos_x == i64.MAX do not trap on raw + size.
let mut v1: View<u8> = View::<u8>::new(8, 6, 2, &pal);
v1.scroll("s", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, background: base, scrollbar: false, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| {
v.text("X", TextOptions { width: Sizing::fixed(1), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("Y", TextOptions { width: Sizing::fixed(1), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v1.finish_build();
let mut l1: Laid = Laid::new(16);
layout(&v1.decl, 6, 2, &mut l1);
l1.pos_y[1] = i64::MAX;
l1.pos_x[2] = i64::MAX;
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(6, 2);
paint(&v1.decl, &l1, &pal, &mut g1);
assert!(paint_cell_text(&g1, 0, 0) == " " && heme_terminal::verify_invariants(&g1));
// 2. Visible child with in_y == i64.MAX does not trap in tpnt_shifted_clip.
let mut l2: Laid = Laid::new(16);
layout(&v1.decl, 6, 2, &mut l2);
l2.in_y[1] = i64::MAX;
l2.in_x[1] = i64::MAX;
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(6, 2);
paint(&v1.decl, &l2, &pal, &mut g2);
assert!(paint_cell_text(&g2, 0, 0) == " " && heme_terminal::verify_invariants(&g2));
// 3. Visible Scroll node with cleared l.content_h does not trap in tui.engine.tpnt_paint_scrollbar.
let mut v3: View<u8> = View::<u8>::new(16, 10, 4, &pal);
v3.scroll("s", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, background: base, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
for i in 0u64..5 {
v.text("line", TextOptions { width: Sizing::fixed(4), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}
});
v3.finish_build();
let mut l3: Laid = Laid::new(16);
layout(&v3.decl, 10, 4, &mut l3);
l3.content_h.clear();
let mut g3: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v3.decl, &l3, &pal, &mut g3);
assert!(paint_cell_text(&g3, 0, 0) == "l" && paint_cell_text(&g3, 5, 0) == " " && heme_terminal::verify_invariants(&g3));
Ok(())
});
}

pub(crate) fn paint_all_blank(g: &heme_terminal::Grid) -> bool {
for r in 0u64..g.rows {
for c in 0u64..g.cols {
if heme_terminal::cell_text(g, c, r) != " " {
return false;
}
}
}
true
}

pub(crate) fn paint_assert_leaf_blank_at(d: &Decl, pal: &Theme, node: u64, ix: i64, iy: i64) {
let mut l: Laid = Laid::new(16);
layout(d, 8, 4, &mut l);
l.in_x[node as usize] = ix;
l.in_y[node as usize] = iy;
let mut g: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(d, &l, pal, &mut g);
assert!(paint_all_blank(&g) && heme_terminal::verify_invariants(&g));
}

#[test]
fn paint_guards_independent_i64_max_and_i64_min_inner_coordinates_across_leaf_painters() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(16, 16, 16);
let fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(238, 238, 238);
// 1. Unwrapped Text inside a Scroll: in_x == i64.MAX with in_y == 0 (left and right aligned).
let mut vt: View<u8> = View::<u8>::new(8, 8, 4, &pal);
vt.scroll("s", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, background: base, scrollbar: false, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.text("X", TextOptions { width: Sizing::fixed(4), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
vt.finish_build();
paint_assert_leaf_blank_at(&vt.decl, &pal, 1, i64::MAX, 0);
paint_assert_leaf_blank_at(&vt.decl, &pal, 1, i64::MIN, 0);
let mut vta: View<u8> = View::<u8>::new(8, 8, 4, &pal);
vta.col_keyed("c", Box { width: Sizing::fixed(8), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("X", TextOptions { width: Sizing::fixed(4), foreground: fg, background: base, align: heme_ui_tokens::TextAlign::End, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
vta.finish_build();
paint_assert_leaf_blank_at(&vta.decl, &pal, 1, i64::MAX, 0);
// 2. Wrapped aligned Text with in_x == i64.MAX and in_y == 0.
let mut vtw: View<u8> = View::<u8>::new(8, 8, 4, &pal);
vtw.col_keyed("c", Box { width: Sizing::fixed(8), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("aa bb", TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(2), foreground: fg, background: base, wrap: true, align: heme_ui_tokens::TextAlign::End, attributes: 0, cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
vtw.finish_build();
paint_assert_leaf_blank_at(&vtw.decl, &pal, 1, i64::MAX, 0);
// 3. RichText (contiguous and non-contiguous) with in_x == i64.MAX and in_y == 0.
let mut vr: View<u8> = View::<u8>::new(8, 8, 4, &pal);
let mut rn: u32 = 0;
vr.col_keyed("c", Box { width: Sizing::fixed(8), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.rich(TextOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), align: heme_ui_tokens::TextAlign::End, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("ab", Style { foreground: fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("cd", Style { foreground: fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
rn = match v.last_node_index() {
Some(n) => n,
None => NO_NODE,
};
});
vr.finish_build();
paint_assert_leaf_blank_at(&vr.decl, &pal, rn as u64, i64::MAX, 0);
let sp0: u64 = vr.decl.span_off[rn as u64 as usize] as u64;
let sp_tmp: RichSpan = vr.decl.spans[sp0 as usize];
vr.decl.spans[sp0 as usize] = vr.decl.spans[(sp0 + 1) as usize];
vr.decl.spans[(sp0 + 1) as usize] = sp_tmp;
let (nc_contig, _nc_a, _nc_b) = tui_rich_text_span(&vr.decl, rn as u64);
assert!(!nc_contig);
paint_assert_leaf_blank_at(&vr.decl, &pal, rn as u64, i64::MAX, 0);
// 4. Progress with in_x == i64.MAX, in_y == 0 (and verify inner_h == 0 still paints when visible).
let mut vp: View<u8> = View::<u8>::new(8, 8, 4, &pal);
let mut pn: u32 = 0;
vp.col_keyed("c", Box { width: Sizing::fixed(8), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.progress(ProgressOptions { width: Sizing::fixed(4), permille: 1000, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), track_color: heme_ui_tokens::PackedColor::default(), attributes: 0 });
pn = match v.last_node_index() {
Some(n) => n,
None => 0,
};
});
vp.finish_build();
paint_assert_leaf_blank_at(&vp.decl, &pal, pn as u64, i64::MAX, 0);
let mut lp0: Laid = Laid::new(16);
layout(&vp.decl, 8, 4, &mut lp0);
paint_place(&mut lp0, pn as u64, heme_ui_tokens::Area::new(0, 0, 4, 1), heme_ui_tokens::Area::new(0, 0, 4, 0));
let mut gp0: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&vp.decl, &lp0, &pal, &mut gp0);
assert!(paint_cell_text(&gp0, 0, 0) == "█" && heme_terminal::verify_invariants(&gp0));
// 5. Button with pad_x >= 1 and pad_y >= 1 at extreme in_x and in_y.
let mut vb: View<u8> = View::<u8>::new(8, 8, 4, &pal);
let mut bn: u32 = 0;
vb.col_keyed("c", Box { width: Sizing::fixed(8), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("go", "OK", 1, ButtonOptions { width: Sizing::fixed(6), padding: Insets::x(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
bn = match v.last_node_index() {
Some(n) => n,
None => 0,
};
});
vb.finish_build();
let mut lb: Laid = Laid::new(16);
layout(&vb.decl, 8, 4, &mut lb);
paint_place(&mut lb, bn as u64, heme_ui_tokens::Area::new(0, 0, 6, 3), heme_ui_tokens::Area::new(0, 0, 6, 3));
lb.in_x[bn as u64 as usize] = i64::MAX;
lb.in_y[bn as u64 as usize] = 0;
let mut gb1: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&vb.decl, &lb, &pal, &mut gb1);
assert!(paint_all_blank(&gb1) && heme_terminal::verify_invariants(&gb1));
lb.in_x[bn as u64 as usize] = 0;
lb.in_y[bn as u64 as usize] = i64::MAX;
let mut gb2: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&vb.decl, &lb, &pal, &mut gb2);
assert!(paint_all_blank(&gb2) && heme_terminal::verify_invariants(&gb2));
// 6. Multiline Input with in_y == i64.MAX and in_x == i64.MAX.
let mut vi: View<u8> = View::<u8>::new(8, 8, 4, &pal);
let mut in_node: u64 = 0;
vi.col_keyed("c", Box { width: Sizing::fixed(8), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.input_box("ed", "ab\ncd", InputOptions { width: Sizing::fixed(6), height: Sizing::fixed(2), multiline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
in_node = v.last_node as u64;
});
vi.finish_build();
paint_assert_leaf_blank_at(&vi.decl, &pal, in_node, 0, i64::MAX);
paint_assert_leaf_blank_at(&vi.decl, &pal, in_node, i64::MAX, 0);
// 7. Badge at in_x == i64.MIN (including saturation under scroll offset) and direct tpnt_put_range(i64.MIN).
let mut vbg: View<u8> = View::<u8>::new(8, 8, 4, &pal);
let mut bgn: u32 = 0;
vbg.scroll("sb", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, offset_x: 1, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| {
v.badge("TAG", Style { foreground: fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
bgn = match v.last_node_index() {
Some(n) => n,
None => 0,
};
});
vbg.finish_build();
paint_assert_leaf_blank_at(&vbg.decl, &pal, bgn as u64, i64::MIN, 0);
paint_assert_leaf_blank_at(&vbg.decl, &pal, bgn as u64, i64::MAX, 0);
let mut lbg0: Laid = Laid::new(16);
layout(&vbg.decl, 8, 4, &mut lbg0);
paint_place(&mut lbg0, bgn as u64, heme_ui_tokens::Area::new(1, 0, 3, 1), heme_ui_tokens::Area::new(1, 0, 3, 0));
let mut gbg0: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&vbg.decl, &lbg0, &pal, &mut gbg0);
assert!(paint_cells(&gbg0, 0, 0, 3) == "TAG" && heme_terminal::verify_invariants(&gbg0));
let mut gpr: heme_terminal::Grid = heme_terminal::new_grid(8, 2);
let end_short: i64 = put_range(&mut gpr, i64::MIN, 0, 10, "abc", 0, 3, heme_terminal::default_style());
let end_cap: i64 = put_range(&mut gpr, i64::MIN, 0, 2, "abc", 0, 3, heme_terminal::default_style());
assert!(end_short == i64::MIN + 3 && end_cap == i64::MIN + 2);
assert!(paint_all_blank(&gpr) && heme_terminal::verify_invariants(&gpr));
Ok(())
});
}

#[test]
fn paint_guards_scrollbar_i64_max_bounds_and_cleared_scroll_slot() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(16, 16, 16);
let fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(238, 238, 238);
// 1. Active 2-row Scroll scrollbar with in_y == i64.MAX at both ix = 0 and ix = i64.MAX (plus ix = i64.MAX, iy = 0).
let mut vs: View<u8> = View::<u8>::new(16, 10, 4, &pal);
vs.scroll("s", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, background: base, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
for _i in 0u64..5 {
v.text("line", TextOptions { width: Sizing::fixed(4), foreground: fg, background: base, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}
});
vs.finish_build();
let mut ls: Laid = Laid::new(16);
layout(&vs.decl, 10, 4, &mut ls);
assert!(tui_scroll_has_bar(&vs.decl, &ls, 0, 6, 2));
let slot: ScrollSlot = vs.decl.scrolls[0];
paint_assert_leaf_blank_at(&vs.decl, &pal, 0, 0, i64::MAX);
paint_assert_leaf_blank_at(&vs.decl, &pal, 0, i64::MAX, i64::MAX);
paint_assert_leaf_blank_at(&vs.decl, &pal, 0, i64::MAX, 0);
paint_assert_leaf_blank_at(&vs.decl, &pal, 0, 0, i64::MIN);
// Direct tui.engine.tpnt_paint_scrollbar checks with non-empty clip and partial/empty clips.
let mut gd: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint_scrollbar(&vs.decl, &mut gd, &pal, &ls, 0, slot, base.raw(), 0, 0, i64::MAX, 6, 2);
paint_scrollbar(&vs.decl, &mut gd, &pal, &ls, 0, slot, base.raw(), 0, i64::MAX, i64::MAX, 6, 2);
paint_scrollbar(&vs.decl, &mut gd, &pal, &ls, 0, slot, base.raw(), 0, i64::MAX, 0, 6, 2);
paint_scrollbar(&vs.decl, &mut gd, &pal, &ls, 0, slot, base.raw(), 0, 0, i64::MIN, 6, 2);
assert!(paint_all_blank(&gd) && heme_terminal::verify_invariants(&gd));
heme_terminal::push_clip(&mut gd, heme_ui_tokens::Area::new(0, 0, 6, 1));
paint_scrollbar(&vs.decl, &mut gd, &pal, &ls, 0, slot, base.raw(), 0, 0, -1, 6, 2);
assert!(paint_cell_text(&gd, 5, 0) != " " && paint_cell_text(&gd, 5, 1) == " " && heme_terminal::verify_invariants(&gd));
let mut ge: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
heme_terminal::push_clip(&mut ge, heme_ui_tokens::Area::zero());
paint_scrollbar(&vs.decl, &mut ge, &pal, &ls, 0, slot, base.raw(), 0, 0, 0, 6, 2);
assert!(paint_all_blank(&ge) && heme_terminal::verify_invariants(&ge));
// 2. Visible Scroll with missing metadata (cleared slot or scrolls) agrees across paint, bounds, and hit_test:
// zero scroll offset and no scrollbar.
let mut vc: View<u8> = View::<u8>::new(16, 10, 4, &pal);
let mut c0: u32 = 0;
vc.scroll("sc", Scroll { width: Sizing::fixed(6), height: Sizing::fixed(2), focusable: true, background: base, offset_y: 1, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.text("TOP!", TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), foreground: fg, background: base, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
c0 = match v.last_node_index() {
Some(n) => n,
None => 0,
};
v.text("MID!", TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), foreground: fg, background: base, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("BOT!", TextOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), foreground: fg, background: base, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
vc.finish_build();
let mut lc: Laid = Laid::new(16);
layout(&vc.decl, 10, 4, &mut lc);
assert!(node_visible_rect(&vc.decl, &lc, c0 as u64).is_empty());
vc.decl.slot.clear();
let mut gc: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&vc.decl, &lc, &pal, &mut gc);
assert_eq!(&*paint_cells(&gc, 0, 0, 4), "TOP!");
assert_eq!(&*paint_cells(&gc, 1, 0, 4), "MID!");
assert!(paint_cell_text(&gc, 5, 0) == " " && heme_terminal::verify_invariants(&gc));
let vis_c0: heme_ui_tokens::Area = node_visible_rect(&vc.decl, &lc, c0 as u64);
assert!(vis_c0.x == 0 && vis_c0.y == 0 && vis_c0.w == 4 && vis_c0.h == 1);
assert!((match hit_test(&vc.decl, &lc, 0, 0) {
Some(h) => h.node == c0,
None => false,
}));
// 3. tpnt_node_bounds (node_visible_rect and canvas_origin) saturates i64.MIN under nonzero scroll offsets.
let mut vm: View<u8> = View::<u8>::new(16, 10, 4, &pal);
let mut cid: Id = Id::none();
let mut cn: u64 = 0;
vm.scroll("sm", Scroll { width: Sizing::fixed(8), height: Sizing::fixed(4), focusable: true, offset_x: 1, offset_y: 2, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.col_keyed("ic", Box { width: Sizing::fixed(6), height: Sizing::fixed(2), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.canvas("cv", CanvasOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), tag: 0, focusable: false });
cid = v.last_id();
cn = v.last_node as u64;
}));
vm.finish_build();
let mut lm: Laid = Laid::new(16);
layout(&vm.decl, 10, 4, &mut lm);
lm.pos_x[cn as usize] = i64::MIN;
lm.pos_y[cn as usize] = i64::MIN;
lm.in_x[cn as usize] = i64::MIN;
lm.in_y[cn as usize] = i64::MIN;
assert!(node_visible_rect(&vm.decl, &lm, cn).is_empty());
assert!((match canvas_origin(&vm.decl, &lm, cid) {
Some(p) => p.0 == i64::MIN && p.1 == i64::MIN,
None => false,
}));
let an: u64 = 1;
lm.pos_x[an as usize] = i64::MIN;
lm.in_y[an as usize] = i64::MIN;
assert!(node_visible_rect(&vm.decl, &lm, cn).is_empty());
// 4. Progress and Input stay safe with cleared d.slot.
let mut vp: View<u8> = View::<u8>::new(8, 8, 4, &pal);
vp.col_keyed("cp", Box { width: Sizing::fixed(8), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.progress(ProgressOptions { width: Sizing::fixed(6), permille: 500, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), track_color: heme_ui_tokens::PackedColor::default(), attributes: 0 });
v.input_box("ip", "hi", InputOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
});
vp.finish_build();
let mut lp: Laid = Laid::new(8);
layout(&vp.decl, 8, 4, &mut lp);
vp.decl.slot.clear();
let mut gp: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&vp.decl, &lp, &pal, &mut gp);
assert!(paint_all_blank(&gp) && heme_terminal::verify_invariants(&gp));
Ok(())
});
}

#[test]
fn overlay_backdrop_dimming_preserves_kitty_placeholder_foreground_and_attributes() {
rt::testing::check(|| {
let pal = paint_palette();
let mut v = View::<u8>::new(8, 12, 2, &pal);
v.overlay("ov", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(1), backdrop: true, backdrop_alpha: 150, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, focusable: false, selected: false, trap_focus: true }, |_v| {});
v.finish_build();
let mut l = Laid::new(8);
layout(&v.decl, 12, 2, &mut l);
let ov = l.overlays[0];
// Park the overlay box on row 1 so row 0 cells only experience backdrop dimming.
let ov_area = heme_ui_tokens::Area::new(10, 1, 2, 1);
paint_place(&mut l, ov as u64, ov_area, ov_area);
let mut g = heme_terminal::new_grid(12, 2);
let img_fg = heme_terminal::rgb(0x12, 0x34, 0x56);
let bg = heme_terminal::rgb(200, 100, 50);
let rgb_st = heme_terminal::style_fg_bg(img_fg, bg);
let pal_st = heme_terminal::style_fg_bg(heme_terminal::palette(42), bg);
heme_terminal::put_char(&mut g, 0, 0, rt::text::Char(heme_ui_tokens::KITTY_PLACEHOLDER), rgb_st);
heme_terminal::put_grapheme(&mut g, 1, 0, "\u{10EEEE}\u{0305}\u{0305}", rgb_st);
heme_terminal::put_char(&mut g, 2, 0, rt::text::Char(heme_ui_tokens::KITTY_PLACEHOLDER), pal_st);
heme_terminal::put_grapheme(&mut g, 3, 0, "\u{10EEEE}\u{0305}", pal_st);
heme_terminal::put_char(&mut g, 4, 0, rt::text::Char(b'A' as u32), rgb_st);
heme_terminal::put_char(&mut g, 5, 0, rt::text::Char(b'B' as u32), pal_st);
heme_terminal::put_grapheme(&mut g, 6, 0, "\u{10EEEE}\u{0305}\u{0305}\u{0305}\u{0305}", rgb_st);
let ph = rt::text::Char(heme_ui_tokens::KITTY_PLACEHOLDER);
heme_terminal::put_char(&mut g, 7, 0, ph, heme_terminal::default_style());
// 3rd diacritic MSB boundary: U+A8E5 is index 255 (valid), U+A8E6 is index 256 (invalid).
heme_terminal::put_grapheme(&mut g, 8, 0, "\u{10EEEE}\u{0305}\u{0305}\u{A8E5}", rgb_st);
heme_terminal::put_grapheme(&mut g, 9, 0, "\u{10EEEE}\u{0305}\u{0305}\u{A8E6}", rgb_st);
// Non-Kitty diacritic U+0308 and a stale pooled glyph index are dimmed normally.
heme_terminal::put_grapheme(&mut g, 10, 0, "\u{10EEEE}\u{0308}", rgb_st);
g.next_a[11] = heme_terminal::pack_cell_a(heme_ui_tokens::CELL_POOLED | 999, heme_terminal::ATTR_NONE, 1);
g.next_b[11] = heme_terminal::pack_cell_b(img_fg, bg);
heme_terminal::commit(&mut g);
paint_overlay_node(&v.decl, &l, &pal, &mut g, ov);
let want_bg = heme_terminal::rgb(82, 41, 21);
let want_fg = heme_terminal::rgb(7, 21, 35);
assert!(heme_terminal::cell_style(&g, 0, 0).fg == img_fg);
assert!(heme_terminal::cell_style(&g, 0, 0).bg == want_bg);
assert!(heme_terminal::cell_style(&g, 1, 0).fg == img_fg);
assert!(heme_terminal::cell_style(&g, 1, 0).bg == want_bg);
assert!(heme_terminal::cell_style(&g, 2, 0).fg == heme_terminal::palette(42));
assert!(!heme_terminal::attr_has(heme_terminal::cell_style(&g, 2, 0).attr, heme_terminal::ATTR_DIM));
assert!(heme_terminal::cell_style(&g, 2, 0).bg == want_bg);
assert!(!heme_terminal::attr_has(heme_terminal::cell_style(&g, 3, 0).attr, heme_terminal::ATTR_DIM));
assert!(heme_terminal::cell_style(&g, 4, 0).fg == want_fg);
assert!(heme_terminal::cell_style(&g, 4, 0).bg == want_bg);
assert!(heme_terminal::attr_has(heme_terminal::cell_style(&g, 5, 0).attr, heme_terminal::ATTR_DIM));
assert!(heme_terminal::cell_style(&g, 6, 0).fg == want_fg);
assert!(heme_terminal::cell_style(&g, 6, 0).bg == want_bg);
assert!(!heme_terminal::attr_has(heme_terminal::cell_style(&g, 7, 0).attr, heme_terminal::ATTR_DIM));
assert!(heme_terminal::cell_style(&g, 8, 0).fg == img_fg);
assert!(heme_terminal::cell_style(&g, 8, 0).bg == want_bg);
assert!(heme_terminal::cell_style(&g, 9, 0).fg == want_fg);
assert!(heme_terminal::cell_style(&g, 10, 0).fg == want_fg);
assert!(heme_terminal::cell_style(&g, 11, 0).fg == want_fg);
assert!(heme_terminal::is_row_damaged(&g, 0));
assert!(heme_terminal::verify_invariants(&g));
Ok(())
});
}
