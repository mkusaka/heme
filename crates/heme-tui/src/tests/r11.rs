//! `pkg/tui/r11_tests.blood`.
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
use crate::tests_runtime::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

pub(crate) fn r11_last<Msg>(v: &View<Msg>) -> u64 {
match v.last_node_index() {
Some(n) => n as u64,
None => 0,
}
}

pub(crate) fn r11_pal() -> Theme {
Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor)
}

pub(crate) fn r11_cells(g: &heme_terminal::Grid, row: u64, col0: u64, n: u64) -> Str {
let mut s: Str = Str::new();
for k in 0u64..n {
s.push_str(&heme_terminal::cell_text(g, col0 + k, row));
}
s
}

pub(crate) fn r11_repeat(unit: &str, count: u64) -> Str {
let mut out: Str = Str::with_capacity((unit.len() as u64 * count) as usize);
for _i in 0u64..count {
out.push_str(unit);
}
out
}

pub(crate) fn r11_ref_span_style(d: &Decl, span_off: u64, limit: u64, rel: u64, base_fg: heme_ui_tokens::PackedColor, base_bg: heme_ui_tokens::PackedColor, base_attr: u16) -> (heme_ui_tokens::PackedColor, heme_ui_tokens::PackedColor, u16) {
let mut fg: u32 = base_fg.raw();
let mut bg: u32 = base_bg.raw();
let mut attr: u16 = base_attr;
for k in span_off..limit {
let sp: RichSpan = d.spans[k as usize];
let a: u64 = sp.off as u64;
let b: u64 = a + sp.len as u64;
if rel >= a && rel < b {
if sp.fg != 0 {
fg = sp.fg;
}
if sp.bg != 0 {
bg = sp.bg;
}
if k < d.span_attr.len() as u64 {
attr |= d.span_attr[k as usize];
}
}
}
(heme_ui_tokens::PackedColor::from_raw(fg), heme_ui_tokens::PackedColor::from_raw(bg), attr)
}

pub(crate) fn r11_decode_one(bytes: &[u8]) -> (bool, u32, u8, u8) {
let mut dec: heme_terminal::Decoder = heme_terminal::decoder();
let ev: heme_terminal::Event = heme_terminal::next_event(bytes, &mut dec, true);
match ev {
heme_terminal::Event::Key { code, mods, kind, key: _, us_key: _ } => (true, code, mods, kind),
_ => (false, 0, 0, 0),
}
}

pub(crate) fn r11_decode_stream(bytes: &[u8]) -> (bool, u32, u8, u8) {
let mut st: heme_terminal::InputStream = heme_terminal::input_stream();
let ev: heme_terminal::Event = heme_terminal::decode(&mut st, bytes, 0);
match ev {
heme_terminal::Event::Key { code, mods, kind, key: _, us_key: _ } => (true, code, mods, kind),
_ => (false, 0, 0, 0),
}
}

#[test]
fn r11_fill_width_scroll_inside_auto_width_overlay_reserves_scrollbar_column() {
rt::testing::check(|| {
let pal: Theme = r11_pal();
let mut l: Laid = Laid::new(16);
// 80x24 viewport, Hug-width 1-row borderless overlay, fill-sized focusable scroll (`width: .Fill, height: .Fill, focusable: true`),
// two unwrapped 4-char lines -> width 5 (4 content cols + 1 scrollbar col).
let mut v: View<u32> = View::<u32>::new(16, 80, 24, &pal);
let mut sc: u64 = 0;
v.overlay("ov", Overlay { height: Sizing::fixed(1), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcd\nefgh", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
sc = r11_last(v);
});
let ov: u64 = r11_last(&v);
v.finish_build();
layout(&v.decl, 80, 24, &mut l);
assert!(l.rect[ov as usize].w == 5 && l.rect[ov as usize].h == 1);
assert!(l.rect[sc as usize].w == 5 && l.rect[sc as usize].h == 1);
assert!(tui_scroll_has_bar(&v.decl, &l, sc, 5, 1));
assert_eq!(tui_scroll_content_w(&v.decl, &l, sc, 5, 1), 4);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(80, 24);
paint(&v.decl, &l, &pal, &mut g);
assert_eq!(&*r11_cells(&g, 0, 0, 4), "abcd");
assert!(heme_terminal::cell_text(&g, 4, 0) != " ");
// Fixed-width overlay Sizing.fixed(4) stays clamped to 4.
let mut vf: View<u32> = View::<u32>::new(16, 80, 24, &pal);
vf.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcd\nefgh", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
let ovf: u64 = r11_last(&vf);
vf.finish_build();
layout(&vf.decl, 80, 24, &mut l);
assert_eq!(l.rect[ovf as usize].w, 4);
// Auto-width overlay with max_w: 4 stays clamped to 4.
let mut vm: View<u32> = View::<u32>::new(16, 80, 24, &pal);
vm.overlay("ov", Overlay { height: Sizing::fixed(1), max_width: 4, anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcd\nefgh", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
let ovm: u64 = r11_last(&vm);
vm.finish_build();
layout(&vm.decl, 80, 24, &mut l);
assert_eq!(l.rect[ovm as usize].w, 4);
// Scroll with scrollbar: false stays width 4.
let mut vn: View<u32> = View::<u32>::new(16, 80, 24, &pal);
vn.overlay("ov", Overlay { height: Sizing::fixed(1), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.text("abcd\nefgh", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
let ovn: u64 = r11_last(&vn);
vn.finish_build();
layout(&vn.decl, 80, 24, &mut l);
assert_eq!(l.rect[ovn as usize].w, 4);
// Non-overflowing 2-row overlay stays width 4 without adding an unneeded scrollbar column.
let mut v2: View<u32> = View::<u32>::new(16, 80, 24, &pal);
let mut sc2: u64 = 0;
v2.overlay("ov", Overlay { height: Sizing::fixed(2), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcd\nefgh", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
sc2 = r11_last(v);
});
let ov2: u64 = r11_last(&v2);
v2.finish_build();
layout(&v2.decl, 80, 24, &mut l);
assert!(l.rect[ov2 as usize].w == 4 && !tui_scroll_has_bar(&v2.decl, &l, sc2, 4, 2));
// Auto-height overlay clamped by an 80x1 viewport also re-probes width to 5.
let mut va: View<u32> = View::<u32>::new(16, 80, 1, &pal);
va.overlay("ov", Overlay { anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcd\nefgh", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
let ova: u64 = r11_last(&va);
va.finish_build();
layout(&va.decl, 80, 1, &mut l);
assert!(l.rect[ova as usize].w == 5 && l.rect[ova as usize].h == 1);
Ok(())
});
}

#[test]
fn r11_confirm_dialog_keeps_action_buttons_visible_and_reachable_at_44x8() {
rt::testing::check(|| {
let prompt: Str = Str::lit("L1\nL2\nL3\nL4\nL5\nL6\nL7\nL8\nL9");
let mut app: TestApp<u8> = TestApp::<u8>::new(44, 8);
let _ = app.draw(|v| confirm_dialog(v, "dlg", "Delete?", &prompt, 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug }));
let cancel_id: Id = Id::root().child("dlg").child("actions").child("cancel");
let ok_id: Id = Id::root().child("dlg").child("actions").child("ok");
let cancel_n: u64 = app.rt.view.decl.find(cancel_id) as u64;
let ok_n: u64 = app.rt.view.decl.find(ok_id) as u64;
assert!(app.rt.laid.rect[cancel_n as usize].h >= 1 && app.rt.laid.rect[ok_n as usize].h >= 1);
assert!(node_visible_rect(&app.rt.view.decl, &app.rt.laid, cancel_n).h >= 1);
assert!(node_visible_rect(&app.rt.view.decl, &app.rt.laid, ok_n).h >= 1);
// Painted text contains both buttons on the action row.
let btn_row: u64 = app.rt.laid.rect[ok_n as usize].y as u64;
let line: Str = r11_cells(&app.rt.grid, btn_row, 0, 44);
assert!(line.contains("Cancel") && line.contains("OK"));
// Both buttons are reachable and activatable via keyboard focus.
let first: Option<u32> = app.press(heme_terminal::KEY_ENTER, 0);
assert!(matches!(first, Some(_)));
let _ = app.press(heme_terminal::KEY_TAB, 0);
let second: Option<u32> = app.press(heme_terminal::KEY_ENTER, 0);
assert!(matches!(second, Some(_)));
let first_idx: u32 = match first {
Some(i) => i,
None => 99,
};
let second_idx: u32 = match second {
Some(i) => i,
None => 99,
};
assert!(first_idx != second_idx);
// At 44x5 (compact pad_y/gap), buttons keep height 1.
app.resize(44, 5);
let _ = app.draw(|v| confirm_dialog(v, "dlg", "Delete?", &prompt, 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug }));
let c5: u64 = app.rt.view.decl.find(cancel_id) as u64;
let o5: u64 = app.rt.view.decl.find(ok_id) as u64;
assert!(app.rt.laid.rect[c5 as usize].h >= 1 && app.rt.laid.rect[o5 as usize].h >= 1);
Ok(())
});
}

#[test]
fn r11_confirm_dialog_keeps_action_buttons_visible_and_focusable_at_44x4_and_44x3() {
rt::testing::check(|| {
let prompt: Str = Str::lit("L1\nL2\nL3\nL4\nL5");
let cancel_id: Id = Id::root().child("dlg").child("actions").child("cancel");
let ok_id: Id = Id::root().child("dlg").child("actions").child("ok");
// 44x4: border=2, pad_y=0, gap=0, interior=2 -> both buttons visible, focusable, Tab toggles.
let mut a4: TestApp<u8> = TestApp::<u8>::new(44, 4);
let _ = a4.draw(|v| confirm_dialog(v, "dlg", "Delete?", &prompt, 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug }));
assert!(a4.rt.view.reads_viewport);
let c4: u64 = a4.rt.view.decl.find(cancel_id) as u64;
let o4: u64 = a4.rt.view.decl.find(ok_id) as u64;
assert!(a4.rt.laid.rect[c4 as usize].h >= 1 && a4.rt.laid.rect[o4 as usize].h >= 1);
assert!(node_visible_rect(&a4.rt.view.decl, &a4.rt.laid, c4).h >= 1);
assert!(node_visible_rect(&a4.rt.view.decl, &a4.rt.laid, o4).h >= 1);
let f4a: Id = a4.rt.focus.current;
assert!((f4a == cancel_id || f4a == ok_id));
let _ = a4.press(heme_terminal::KEY_TAB, 0);
let f4b: Id = a4.rt.focus.current;
assert!((f4b == cancel_id || f4b == ok_id) && f4b != f4a);
// 44x3: border=2, pad_y=0, gap=0, title omitted, interior=1 -> buttons still reachable.
let mut a3: TestApp<u8> = TestApp::<u8>::new(44, 3);
let _ = a3.draw(|v| confirm_dialog(v, "dlg", "Delete?", &prompt, 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug }));
let c3: u64 = a3.rt.view.decl.find(cancel_id) as u64;
let o3: u64 = a3.rt.view.decl.find(ok_id) as u64;
assert!(a3.rt.laid.rect[c3 as usize].h >= 1 && a3.rt.laid.rect[o3 as usize].h >= 1);
assert!(node_visible_rect(&a3.rt.view.decl, &a3.rt.laid, c3).h >= 1);
assert!(node_visible_rect(&a3.rt.view.decl, &a3.rt.laid, o3).h >= 1);
let f3a: Id = a3.rt.focus.current;
assert!((f3a == cancel_id || f3a == ok_id));
let _ = a3.press(heme_terminal::KEY_TAB, 0);
let f3b: Id = a3.rt.focus.current;
assert!((f3b == cancel_id || f3b == ok_id) && f3b != f3a);
// 44x2 and 1x1: zero interior rows -> both buttons collapse to height 0 and are unfocused.
a3.resize(44, 2);
let _ = a3.draw(|v| confirm_dialog(v, "dlg", "Delete?", &prompt, 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug }));
let c2: u64 = a3.rt.view.decl.find(cancel_id) as u64;
let o2: u64 = a3.rt.view.decl.find(ok_id) as u64;
assert!(a3.rt.laid.rect[c2 as usize].h == 0 && a3.rt.laid.rect[o2 as usize].h == 0);
assert!(a3.rt.focus.current.is_none());
a3.resize(1, 1);
let _ = a3.draw(|v| confirm_dialog(v, "dlg", "Delete?", &prompt, 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug }));
let c1: u64 = a3.rt.view.decl.find(cancel_id) as u64;
let o1: u64 = a3.rt.view.decl.find(ok_id) as u64;
assert!(a3.rt.laid.rect[c1 as usize].h == 0 && a3.rt.laid.rect[o1 as usize].h == 0);
assert!(a3.rt.focus.current.is_none());
Ok(())
});
}

pub(crate) fn r11_render_header(pal: &Theme, width: Sizing, total_w: u16, desc: bool, align: heme_ui_tokens::TextAlign) -> Str {
let cols: Vec<TableCol> = vec![TableCol { title: Str::lit("Name"), width, align, sortable: true }];
let st = TableState { selected: 0, offset: 0, sort: Some(TableSort { col: 0, desc }) };
let mut v: View<u8> = View::<u8>::new(32, total_w, 1, pal);
table_header(&mut v, "hdr", &cols, st, 0);
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, total_w, 1, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(total_w as u64, 1);
paint(&v.decl, &l, pal, &mut g);
r11_cells(&g, 0, 0, total_w as u64)
}

#[test]
fn r11_table_header_preserves_distinct_sort_arrow_at_narrow_widths_and_resolves_auto_columns() {
rt::testing::check(|| {
let pal: Theme = r11_pal();
// Fixed 4-cell column keeps arrow visible and distinct for desc vs asc.
let d4: Str = r11_render_header(&pal, Sizing::fixed(4), 4, true, heme_ui_tokens::TextAlign::Start);
let a4: Str = r11_render_header(&pal, Sizing::fixed(4), 4, false, heme_ui_tokens::TextAlign::Start);
assert!(d4 != a4 && d4.contains("↓") && a4.contains("↑"));
assert!(d4 == "N… ↓" && a4 == "N… ↑");
// Fill column squeezed to 4 cells also keeps the sort arrow visible.
let df4: Str = r11_render_header(&pal, Sizing::Fill, 4, true, heme_ui_tokens::TextAlign::End);
let af4: Str = r11_render_header(&pal, Sizing::Fill, 4, false, heme_ui_tokens::TextAlign::End);
assert!(df4 != af4 && df4.contains("↓") && af4.contains("↑"));
// Width 2 and width 1 still show distinct arrows.
let d2: Str = r11_render_header(&pal, Sizing::fixed(2), 2, true, heme_ui_tokens::TextAlign::Start);
let a2: Str = r11_render_header(&pal, Sizing::fixed(2), 2, false, heme_ui_tokens::TextAlign::Start);
assert!(d2 == "…↓" && a2 == "…↑");
let d1: Str = r11_render_header(&pal, Sizing::fixed(1), 1, true, heme_ui_tokens::TextAlign::Start);
let a1: Str = r11_render_header(&pal, Sizing::fixed(1), 1, false, heme_ui_tokens::TextAlign::Start);
assert!(d1 == "↓" && a1 == "↑");
// Wide column preserves full title and space before arrow.
let d8: Str = r11_render_header(&pal, Sizing::fixed(8), 8, true, heme_ui_tokens::TextAlign::End);
assert_eq!(&*d8, "  Name ↓");
// table_resolve_widths converts Auto columns using max(header_with_sort, body) and keeps explicit widths.
let raw: Vec<TableCol> = vec![TableCol { title: Str::lit("Name"), width: Sizing::Hug, align: heme_ui_tokens::TextAlign::Start, sortable: true }, TableCol { title: Str::lit("ID"), width: Sizing::Hug, align: heme_ui_tokens::TextAlign::Start, sortable: true }, TableCol { title: Str::lit("Fixed"), width: Sizing::fixed(3), align: heme_ui_tokens::TextAlign::Start, sortable: true }];
let rows: Vec<Vec<Str>> = vec![vec![Str::lit("Al"), Str::lit("12345"), Str::lit("abcdef")], vec![Str::lit("Bob"), Str::lit("7"), Str::lit("z")]];
let st = TableState { selected: 0, offset: 0, sort: Some(TableSort { col: 0, desc: true }) };
let resolved: Vec<TableCol> = table_resolve_widths(&raw, &rows, st);
assert_eq!(resolved.len() as u64, 3);
assert!(resolved[0].width == Sizing::fixed(6));
assert!(resolved[1].width == Sizing::fixed(5));
assert!(resolved[2].width == Sizing::fixed(3));
// Header and body cells align to identical x/w coordinates.
let mut vt: View<u8> = View::<u8>::new(64, 30, 4, &pal);
vt.col_keyed("root", Box::fill(), |v| {
table_header(v, "hdr", &resolved, st, 1);
for r in 0u64..2 {
rt::sure(table_row(v, r, false, 1, |rv| -> Result<_, std::convert::Infallible> {
let row = &rows[r as usize];
table_cell(rv, &row[0], &resolved[0], pal.text.foreground, 0);
table_cell(rv, &row[1], &resolved[1], pal.text.foreground, 0);
table_cell(rv, &row[2], &resolved[2], pal.text.foreground, 0);
Ok(())
}));
}
});
vt.finish_build();
let mut lt: Laid = Laid::new(64);
layout(&vt.decl, 30, 4, &mut lt);
// Header children: col0 = idx 2 (Row, 5 nodes 2..6), col1 = idx 7, col2 = idx 8.
// Row 0: idx 9, cells 10, 11, 12.
assert!(lt.rect[2].x == lt.rect[10].x && lt.rect[2].w == 6 && lt.rect[10].w == 6);
assert!(lt.rect[7].x == lt.rect[11].x && lt.rect[7].w == 5 && lt.rect[11].w == 5);
assert!(lt.rect[8].x == lt.rect[12].x && lt.rect[8].w == 3 && lt.rect[12].w == 3);
Ok(())
});
}

#[test]
fn r11_text_input_handles_kitty_ctrl_j_newline_and_rejects_high_kitty_modifiers() {
rt::testing::check(|| {
// Kitty CSI 106;5u decodes as Ctrl-J ('j', MOD_CTRL) via next_event and InputStream.
let (ok_j, code_j, mods_j, kind_j) = r11_decode_one(b"\x1b[106;5u");
assert!(ok_j && code_j == b'j' as u32 && mods_j == heme_terminal::MOD_CTRL && kind_j == heme_terminal::KEY_PRESS);
let (ok_js, code_js, mods_js, kind_js) = r11_decode_stream(b"\x1b[106;5u");
assert!(ok_js && code_js == b'j' as u32 && mods_js == heme_terminal::MOD_CTRL && kind_js == heme_terminal::KEY_PRESS);
let mut ml: TextInputState = TextInputState::multiline().with_text(Str::lit("ab"));
assert!(ml.handle_key(KeyEvent { code: code_j, mods: mods_j, kind: kind_j }) == InputAction::Changed);
assert!(ml.text() == "ab\n" && ml.caret() == 3);
// Numeric LF fallback and release handling remain intact.
assert!(ml.handle_key(KeyEvent { code: 10, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*ml.text(), "ab\n\n");
assert!(ml.handle_key(KeyEvent { code: code_js, mods: mods_js, kind: heme_terminal::KEY_RELEASE }) == InputAction::None);
assert_eq!(&*ml.text(), "ab\n\n");
// Ctrl+Alt+J does not insert a newline.
assert!(ml.handle_key(KeyEvent { code: b'j' as u32, mods: heme_terminal::MOD_CTRL | heme_terminal::MOD_ALT, kind: heme_terminal::KEY_PRESS }) == InputAction::None);
assert_eq!(&*ml.text(), "ab\n\n");
// Single-line Ctrl-J does not insert 'j' or a newline.
let mut sl: TextInputState = TextInputState::single_line().with_text(Str::lit("xy"));
assert!(sl.handle_key(KeyEvent { code: code_j, mods: mods_j, kind: kind_j }) == InputAction::None);
assert_eq!(&*sl.text(), "xy");
// Kitty CSI 120;33u (Meta, mods = 32) and CSI 120;17u (Hyper, mods = 16) must not insert 'x'.
let (ok_m, code_m, mods_m, kind_m) = r11_decode_one(b"\x1b[120;33u");
assert!(ok_m && code_m == b'x' as u32 && mods_m == 32);
let (ok_h, code_h, mods_h, kind_h) = r11_decode_one(b"\x1b[120;17u");
assert!(ok_h && code_h == b'x' as u32 && mods_h == 16);
assert!(sl.handle_key(KeyEvent { code: code_m, mods: mods_m, kind: kind_m }) == InputAction::None);
assert!(sl.handle_key(KeyEvent { code: code_m, mods: mods_m | heme_terminal::MOD_SHIFT, kind: kind_m }) == InputAction::None);
assert!(sl.handle_key(KeyEvent { code: code_h, mods: mods_h, kind: kind_h }) == InputAction::None);
assert_eq!(&*sl.text(), "xy");
// Plain, Shift, and Lock-only (CapsLock=64) bits still insert ordinary text.
assert!(sl.handle_key(KeyEvent { code: b'z' as u32, mods: 0, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(sl.handle_key(KeyEvent { code: b'Z' as u32, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert!(sl.handle_key(KeyEvent { code: b'q' as u32, mods: 64, kind: heme_terminal::KEY_PRESS }) == InputAction::Changed);
assert_eq!(&*sl.text(), "xyzZq");
Ok(())
});
}

#[test]
fn r11_overlapping_input_spans_use_sweep_line_precedence_across_4000_spans_and_scroll() {
rt::testing::check(|| {
let pal: Theme = r11_pal();
let fg_a: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(20, 210, 40);
let fg_b: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(220, 90, 30);
let fg_c: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(80, 140, 250);
let bg_sel: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(40, 55, 90);
let bg_hi: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(90, 40, 40);
let mut l: Laid = Laid::new(8);
// (a) 4000 single-char syntax spans + 1 full-line selection span (bg + underline, fg=0 fallthrough).
let n: u64 = 4000;
let body: Str = r11_repeat("a", n);
let mut v: View<u32> = View::<u32>::new(8, 4000, 1, &pal);
v.input_box("ed", &body, InputOptions { width: Sizing::fixed(4000), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
for k in 0u64..n {
let fg: heme_ui_tokens::PackedColor = if (k & 1) == 0 {
fg_a
} else {
fg_b
};
v.input_span(k as u32, 1, Style { foreground: fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}
v.input_span(0, n as u32, Style { background: bg_sel, underline: true, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
v.finish_build();
layout(&v.decl, 4000, 1, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(4000, 1);
paint(&v.decl, &l, &pal, &mut g);
let mut ok_4k: bool = true;
for k in 0u64..n {
let cs: heme_terminal::Style = heme_terminal::cell_style(&g, k, 0);
let want_fg: heme_ui_tokens::PackedColor = if (k & 1) == 0 {
fg_a
} else {
fg_b
};
if !(cs.fg == heme_terminal::unpack_color(want_fg.raw())) || !(cs.bg == heme_terminal::unpack_color(bg_sel.raw())) || (cs.attr.bits & heme_ui_tokens::ATTR_UNDERLINE) != heme_ui_tokens::ATTR_UNDERLINE {
ok_4k = false;
}
}
assert!(ok_4k);
// (b) & (c) Unsorted overlapping spans with partial fg/bg fallthrough, OR'd attrs,
// plus raw zero-length and out-of-bounds spans verified against reference semantics.
let txt: Str = Str::lit("0123456789ab");
let base_fg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 200, 200);
let base_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(10, 12, 14);
let mut vo: View<u32> = View::<u32>::new(8, 12, 1, &pal);
vo.input_box("ed", &txt, InputOptions { width: Sizing::fixed(12), height: Sizing::fixed(1), foreground: base_fg, background: base_bg, border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vo.input_span(4, 6, Style { foreground: fg_b, background: bg_hi, italic: true, attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
vo.input_span(1, 7, Style { foreground: fg_a, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
vo.input_span(2, 4, Style { background: bg_sel, underline: true, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
vo.input_span(5, 2, Style { foreground: fg_c, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
vo.finish_build();
// Append a zero-length span and an out-of-bounds span directly to Decl to bypass input_span filtering.
vo.decl.spans.push(RichSpan { off: 3, len: 0, fg: fg_c.raw(), bg: bg_hi.raw() });
vo.decl.span_attr.push(heme_ui_tokens::ATTR_REVERSE);
vo.decl.spans.push(RichSpan { off: 99, len: 10, fg: fg_c.raw(), bg: bg_hi.raw() });
vo.decl.span_attr.push(heme_ui_tokens::ATTR_REVERSE);
vo.decl.spans.push(RichSpan { off: 10, len: 50, fg: fg_c.raw(), bg: 0 });
vo.decl.span_attr.push(heme_ui_tokens::ATTR_BOLD);
vo.decl.span_len[0] = vo.decl.span_len[0] + 3;
layout(&vo.decl, 12, 1, &mut l);
let mut go: heme_terminal::Grid = heme_terminal::new_grid(12, 1);
paint(&vo.decl, &l, &pal, &mut go);
// Independent unflattened reference copy so flattening in `finish_build` is also verified.
let mut raw_d: Decl = Decl::new(1);
raw_d.spans.push(RichSpan { off: 4, len: 6, fg: fg_b.raw(), bg: bg_hi.raw() });
raw_d.span_attr.push(heme_ui_tokens::ATTR_ITALIC);
raw_d.spans.push(RichSpan { off: 1, len: 7, fg: fg_a.raw(), bg: 0 });
raw_d.span_attr.push(heme_ui_tokens::ATTR_BOLD);
raw_d.spans.push(RichSpan { off: 2, len: 4, fg: 0, bg: bg_sel.raw() });
raw_d.span_attr.push(heme_ui_tokens::ATTR_UNDERLINE);
raw_d.spans.push(RichSpan { off: 5, len: 2, fg: fg_c.raw(), bg: 0 });
raw_d.span_attr.push(0);
raw_d.spans.push(RichSpan { off: 3, len: 0, fg: fg_c.raw(), bg: bg_hi.raw() });
raw_d.span_attr.push(heme_ui_tokens::ATTR_REVERSE);
raw_d.spans.push(RichSpan { off: 99, len: 10, fg: fg_c.raw(), bg: bg_hi.raw() });
raw_d.span_attr.push(heme_ui_tokens::ATTR_REVERSE);
raw_d.spans.push(RichSpan { off: 10, len: 50, fg: fg_c.raw(), bg: 0 });
raw_d.span_attr.push(heme_ui_tokens::ATTR_BOLD);
let mut ok_ref: bool = true;
for k in 0u64..12 {
let (rfg, rbg, rat) = r11_ref_span_style(&raw_d, 0, 7, k, base_fg, base_bg, 0);
let cs: heme_terminal::Style = heme_terminal::cell_style(&go, k, 0);
if !(cs.fg == heme_terminal::unpack_color(rfg.raw())) || !(cs.bg == heme_terminal::unpack_color(rbg.raw())) || cs.attr.bits != rat {
ok_ref = false;
}
}
assert!(ok_ref);
// (d) Scrolled (skip_cols > 0) line with overlapping spans matches shifted reference cells.
let mut vs: View<u32> = View::<u32>::new(8, 5, 1, &pal);
vs.input_box("ed", &txt, InputOptions { width: Sizing::fixed(5), height: Sizing::fixed(1), foreground: base_fg, background: base_bg, scroll_x: 3, border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vs.input_span(4, 6, Style { foreground: fg_b, background: bg_hi, italic: true, attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
vs.input_span(1, 7, Style { foreground: fg_a, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
vs.input_span(2, 4, Style { background: bg_sel, underline: true, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
vs.input_span(5, 2, Style { foreground: fg_c, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
vs.finish_build();
layout(&vs.decl, 5, 1, &mut l);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(5, 1);
paint(&vs.decl, &l, &pal, &mut gs);
assert_eq!(&*r11_cells(&gs, 0, 0, 5), "34567");
let mut ok_sc: bool = true;
for k in 0u64..5 {
let (rfg, rbg, rat) = r11_ref_span_style(&raw_d, 0, 4, k + 3, base_fg, base_bg, 0);
let cs: heme_terminal::Style = heme_terminal::cell_style(&gs, k, 0);
if !(cs.fg == heme_terminal::unpack_color(rfg.raw())) || !(cs.bg == heme_terminal::unpack_color(rbg.raw())) || cs.attr.bits != rat {
ok_sc = false;
}
}
assert!(ok_sc);
Ok(())
});
}

pub(crate) fn r11_build_overlap_view(v: &mut View<u32>, txt: &str, fg_a: heme_ui_tokens::PackedColor, fg_b: heme_ui_tokens::PackedColor, bg_sel: heme_ui_tokens::PackedColor) {
v.input_box("ed", txt, InputOptions { width: Sizing::fixed(128), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
for k in 0u64..128 {
let off: u64 = 127 - k;
let len: u64 = if k % 3 == 0 {
4
} else {
2
};
let fg: heme_ui_tokens::PackedColor = if (k & 1) == 0 {
fg_a
} else {
fg_b
};
let bg: heme_ui_tokens::PackedColor = if (k & 3) == 0 {
bg_sel
} else {
heme_ui_tokens::PackedColor::default()
};
let attr: u16 = if (k & 1) == 0 {
heme_ui_tokens::ATTR_BOLD
} else {
heme_ui_tokens::ATTR_ITALIC
};
v.input_span(off as u32, len as u32, Style { foreground: fg, background: bg, attributes: attr, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}
v.input_span(0, 128, Style { background: bg_sel, underline: true, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
v.finish_build();
}

pub(crate) fn r11_warm_overlap_view(v: &mut View<u32>, l: &mut Laid, pal: &Theme, g: &mut heme_terminal::Grid, txt: &str, fg_a: heme_ui_tokens::PackedColor, fg_b: heme_ui_tokens::PackedColor, bg_sel: heme_ui_tokens::PackedColor) {
let _budget = AllocBudget::new(0);
for frame in 1u64..5 {
v.reset(128, 1, frame, Id::none(), Id::none(), pal);
r11_build_overlap_view(v, txt, fg_a, fg_b, bg_sel);
layout(&v.decl, 128, 1, l);
paint(&v.decl, l, pal, g);
}
}

pub(crate) fn r11_warm_paint_scratch(d: &Decl, l: &Laid, pal: &Theme, g: &mut heme_terminal::Grid, sc: &mut PaintScratch) {
let _budget = AllocBudget::new(0);
for _frame in 0u64..4 {
paint_with_scratch(d, l, pal, g, sc);
}
}

#[test]
fn r11_overlapping_input_spans_are_zero_alloc_warm_via_view_and_paint_with_scratch() {
rt::testing::check(|| {
let pal: Theme = r11_pal();
let fg_a: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(20, 210, 40);
let fg_b: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(220, 90, 30);
let bg_sel: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(40, 55, 90);
let txt: Str = r11_repeat("a", 128);
// (a) View reset + overlapping/unsorted input_span + finish_build + layout + paint is zero-alloc warm.
let mut v: View<u32> = View::<u32>::new(8, 128, 1, &pal);
let mut l: Laid = Laid::new(8);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(128, 1);
r11_build_overlap_view(&mut v, &txt, fg_a, fg_b, bg_sel);
layout(&v.decl, 128, 1, &mut l);
paint(&v.decl, &l, &pal, &mut g);
r11_warm_overlap_view(&mut v, &mut l, &pal, &mut g, &txt, fg_a, fg_b, bg_sel);
assert!(v.decl.span_len[0] > 0);
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!(heme_terminal::cell_style(&g, 0, 0).bg == heme_terminal::unpack_color(bg_sel.raw()));
assert!((heme_terminal::cell_style(&g, 0, 0).attr.bits & heme_ui_tokens::ATTR_UNDERLINE) != 0);
// (b) Manually-mutated Decl with 128 overlapping/unsorted spans is zero-alloc warm via paint_with_scratch.
let mut vd: View<u32> = View::<u32>::new(8, 128, 1, &pal);
vd.input_box("ed", &txt, InputOptions { width: Sizing::fixed(128), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
vd.finish_build();
for k in 0u64..128 {
let off: u64 = 127 - k;
let len: u64 = if k % 3 == 0 {
4
} else {
2
};
let fg: heme_ui_tokens::PackedColor = if (k & 1) == 0 {
fg_a
} else {
fg_b
};
let bg: heme_ui_tokens::PackedColor = if (k & 3) == 0 {
bg_sel
} else {
heme_ui_tokens::PackedColor::default()
};
let attr: u16 = if (k & 1) == 0 {
heme_ui_tokens::ATTR_BOLD
} else {
heme_ui_tokens::ATTR_ITALIC
};
vd.decl.spans.push(RichSpan { off: off as u32, len: len as u32, fg: fg.raw(), bg: bg.raw() });
vd.decl.span_attr.push(attr);
}
vd.decl.span_off[0] = 0;
vd.decl.span_len[0] = 128;
layout(&vd.decl, 128, 1, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(128, 1);
let mut sc: PaintScratch = PaintScratch::new();
paint_with_scratch(&vd.decl, &l, &pal, &mut g2, &mut sc);
r11_warm_paint_scratch(&vd.decl, &l, &pal, &mut g2, &mut sc);
assert_eq!(vd.decl.span_len[0], 128);
assert!(heme_terminal::cell_style(&g2, 0, 0).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!((heme_terminal::cell_style(&g2, 0, 0).attr.bits & heme_ui_tokens::ATTR_ITALIC) != 0);
assert!(heme_terminal::cell_style(&g2, 127, 0).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!(heme_terminal::cell_style(&g2, 127, 0).bg == heme_terminal::unpack_color(bg_sel.raw()));
Ok(())
});
}

#[test]
fn r13_table_handle_key_rejects_kitty_hyper_and_meta_modifiers() {
rt::testing::check(|| {
let mut ts: TableState = TableState::new();
ts.select(10, 20, 5);
// Ctrl|Meta+u (mods = 4 | 32 = 36) and Hyper+j (mods = 16) must not move selection.
let ev_cm_u: heme_terminal::Event = heme_terminal::Event::Key { code: 117, mods: heme_terminal::MOD_CTRL | 32, kind: heme_terminal::KEY_PRESS, key: 117, us_key: None };
let ev_h_j: heme_terminal::Event = heme_terminal::Event::Key { code: 106, mods: 16, kind: heme_terminal::KEY_PRESS, key: 106, us_key: None };
let ev_m_k: heme_terminal::Event = heme_terminal::Event::Key { code: 107, mods: 32, kind: heme_terminal::KEY_PRESS, key: 107, us_key: None };
let ev_ch_d: heme_terminal::Event = heme_terminal::Event::Key { code: 100, mods: heme_terminal::MOD_CTRL | 16, kind: heme_terminal::KEY_PRESS, key: 100, us_key: None };
assert!(!ts.handle_key(ev_cm_u, 20, 5) && ts.selected == 10);
assert!(!ts.handle_key(ev_h_j, 20, 5) && ts.selected == 10);
assert!(!ts.handle_key(ev_m_k, 20, 5) && ts.selected == 10);
assert!(!ts.handle_key(ev_ch_d, 20, 5) && ts.selected == 10);
// Plain Ctrl+u and j continue to work.
let ev_cu: heme_terminal::Event = heme_terminal::Event::Key { code: 117, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: 117, us_key: None };
assert!(ts.handle_key(ev_cu, 20, 5) && ts.selected == 5);
let ev_j: heme_terminal::Event = heme_terminal::Event::Key { code: 106, mods: 0, kind: heme_terminal::KEY_PRESS, key: 106, us_key: None };
assert!(ts.handle_key(ev_j, 20, 5) && ts.selected == 6);
Ok(())
});
}

#[test]
fn r13_narrow_confirm_dialog_keeps_both_cancel_and_ok_visible_and_focusable() {
rt::testing::check(|| {
let pal: Theme = r11_pal();
let mut l: Laid = Laid::new(32);
let widths: [u16; 3] = [20, 10, 6];
for &w in widths.iter() {
let mut v: View<u32> = View::<u32>::new(32, w, 8, &pal);
confirm_dialog(&mut v, "del", "Delete?", "Sure?", 1, 2, &ConfirmOptions { ok_label: Str::lit("Permanently delete files"), cancel_label: Str::lit("No"), width: Sizing::Fixed(44), height: Sizing::Hug });
v.finish_build();
layout(&v.decl, w, 8, &mut l);
let mut f_ids: Vec<Id> = Vec::new();
let mut ok_w: u16 = 0;
let mut can_w: u16 = 0;
for i in 0u64..v.decl.len() {
if matches!(v.decl.kind[i as usize], NodeKind::Button) {
let iw: u16 = l.inner[i as usize].w;
if (v.decl.focus_flags[i as usize] & FOCUS_PRIMARY) != 0 {
ok_w = iw;
} else {
can_w = iw;
}
if iw > 0 && l.inner[i as usize].h > 0 {
f_ids.push(v.decl.id[i as usize]);
}
}
}
assert!(can_w >= 1 && ok_w >= 1 && f_ids.len() == 2);
if w == 20 {
assert_eq!(can_w, 2);
}
}
// Reversed asymmetry (long Cancel, short OK) also keeps both visible with inner.w >= 1.
let mut v2: View<u32> = View::<u32>::new(32, 20, 8, &pal);
confirm_dialog(&mut v2, "del2", "Delete?", "Sure?", 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel this entire operation"), width: Sizing::Fixed(44), height: Sizing::Hug });
v2.finish_build();
layout(&v2.decl, 20, 8, &mut l);
let mut ok2: u16 = 0;
let mut can2: u16 = 0;
for i in 0u64..v2.decl.len() {
if matches!(v2.decl.kind[i as usize], NodeKind::Button) {
if (v2.decl.focus_flags[i as usize] & FOCUS_PRIMARY) != 0 {
ok2 = l.inner[i as usize].w;
} else {
can2 = l.inner[i as usize].w;
}
}
}
assert!(can2 >= 1 && ok2 == 2);
// Wide CJK labels: at 12 cols ("否"/"是", 2 cells each), drop gap to 0 instead of clipping 否 to 1 cell.
let mut v3: View<u32> = View::<u32>::new(32, 12, 8, &pal);
confirm_dialog(&mut v3, "del3", "删?", "确认?", 1, 2, &ConfirmOptions { ok_label: Str::lit("是"), cancel_label: Str::lit("否"), width: Sizing::Fixed(44), height: Sizing::Hug });
v3.finish_build();
layout(&v3.decl, 12, 8, &mut l);
let mut ok3: u16 = 0;
let mut can3: u16 = 0;
for i in 0u64..v3.decl.len() {
if matches!(v3.decl.kind[i as usize], NodeKind::Button) {
if (v3.decl.focus_flags[i as usize] & FOCUS_PRIMARY) != 0 {
ok3 = l.inner[i as usize].w;
} else {
can3 = l.inner[i as usize].w;
}
}
}
assert!(can3 == 2 && ok3 == 2);
// At 6 cols (avail = 4), drop pad_x and gap so both wide first graphemes remain >= 2 cells.
let mut v4: View<u32> = View::<u32>::new(32, 6, 8, &pal);
confirm_dialog(&mut v4, "del4", "删?", "?", 1, 2, &ConfirmOptions { ok_label: Str::lit("确认"), cancel_label: Str::lit("否"), width: Sizing::Fixed(44), height: Sizing::Hug });
v4.finish_build();
layout(&v4.decl, 6, 8, &mut l);
let mut ok4: u16 = 0;
let mut can4: u16 = 0;
for i in 0u64..v4.decl.len() {
if matches!(v4.decl.kind[i as usize], NodeKind::Button) {
if (v4.decl.focus_flags[i as usize] & FOCUS_PRIMARY) != 0 {
ok4 = l.inner[i as usize].w;
} else {
can4 = l.inner[i as usize].w;
}
}
}
assert!(can4 == 2 && ok4 == 2);
// At 5 cols (avail = 3) in Unicode mode, ZWJ emoji "👩‍💻" is 2 cells (not 4 under Wcwidth),
// so both first graphemes fit (2 + 1 = 3) without falling back to 1 + 2.
let mut v5: View<u32> = View::<u32>::new(32, 5, 8, &pal);
confirm_dialog(&mut v5, "del5", "?", "?", 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("\u{1F469}\u{200D}\u{1F4BB}"), width: Sizing::Fixed(44), height: Sizing::Hug });
v5.finish_build();
layout(&v5.decl, 5, 8, &mut l);
let mut ok5: u16 = 0;
let mut can5: u16 = 0;
for i in 0u64..v5.decl.len() {
if matches!(v5.decl.kind[i as usize], NodeKind::Button) {
if (v5.decl.focus_flags[i as usize] & FOCUS_PRIMARY) != 0 {
ok5 = l.inner[i as usize].w;
} else {
can5 = l.inner[i as usize].w;
}
}
}
assert!(can5 == 2 && ok5 == 1);
// Narrow 4x8 with wide CJK labels ("否"/"是"): stacks vertically so both 2-cell glyphs render in Mono.
let mono_pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut vm: View<u32> = View::<u32>::new(32, 4, 8, &mono_pal);
confirm_dialog(&mut vm, "del6", "删?", "确认?", 1, 2, &ConfirmOptions { ok_label: Str::lit("是"), cancel_label: Str::lit("否"), width: Sizing::Fixed(44), height: Sizing::Hug });
vm.finish_build();
layout(&vm.decl, 4, 8, &mut l);
let mut gm: heme_terminal::Grid = heme_terminal::new_grid(4, 8);
paint(&vm.decl, &l, &mono_pal, &mut gm);
let mut saw_no: bool = false;
let mut saw_yes: bool = false;
for r in 0u64..8 {
for c in 0u64..4 {
let t: Str = heme_terminal::cell_text(&gm, c, r);
if t == "否" {
saw_no = true;
}
if t == "是" {
saw_yes = true;
}
}
}
assert!(saw_no && saw_yes);
let mut fm: FocusState = FocusState::new();
fm.sync_with_layout(&vm.decl, &l);
let first_f: Id = fm.current;
assert!(!first_f.is_none());
assert!(fm.next(&vm.decl) && fm.current != first_f);
// 4x3 with wide CJK labels cannot stack: falls back to distinct 1-cell "N"/"Y".
let mut vs: View<u32> = View::<u32>::new(32, 4, 3, &mono_pal);
confirm_dialog(&mut vs, "del7", "删?", "?", 1, 2, &ConfirmOptions { ok_label: Str::lit("是"), cancel_label: Str::lit("否"), width: Sizing::Fixed(44), height: Sizing::Hug });
vs.finish_build();
layout(&vs.decl, 4, 3, &mut l);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(4, 3);
paint(&vs.decl, &l, &mono_pal, &mut gs);
let mut saw_n: bool = false;
let mut saw_y: bool = false;
for r in 0u64..3 {
for c in 0u64..4 {
let t: Str = heme_terminal::cell_text(&gs, c, r);
if t == "N" {
saw_n = true;
}
if t == "Y" {
saw_y = true;
}
}
}
assert!(saw_n && saw_y);
Ok(())
});
}
