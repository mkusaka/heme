//! `pkg/tui/r10_tests.blood`.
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

pub(crate) fn r10_last<Msg>(v: &View<Msg>) -> u64 {
match v.last_node_index() {
Some(n) => n as u64,
None => 0,
}
}

pub(crate) fn r10_pal() -> Theme {
Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor)
}

pub(crate) fn r10_cells(g: &heme_terminal::Grid, row: u64, col0: u64, n: u64) -> Str {
let mut s: Str = Str::new();
for k in 0u64..n {
s.push_str(&heme_terminal::cell_text(g, col0 + k, row));
}
s
}

pub(crate) fn r10_has_rule(issues: &Vec<AuditIssue>, rule: &str) -> bool {
for i in 0u64..issues.len() as u64 {
if issues[i as usize].rule == *rule {
return true;
}
}
false
}

pub(crate) fn r10_set_scroll_y(d: &mut Decl, slot_idx: u64, offset_y: u32) {
let sl: ScrollSlot = d.scrolls[slot_idx as usize];
d.scrolls[slot_idx as usize] = ScrollSlot { id: sl.id, node: sl.node, offset_y, offset_x: sl.offset_x, scrollbar: sl.scrollbar };
}

pub(crate) fn r10_no_damage_from(g: &heme_terminal::Grid, start_row: u64) -> bool {
for r in start_row..g.rows {
if heme_terminal::is_row_damaged(g, r) {
return false;
}
}
true
}

pub(crate) fn r10_repeat_str(unit: &str, count: u64) -> Str {
let mut out: Str = Str::with_capacity((unit.len() as u64 * count) as usize);
for _i in 0u64..count {
out.push_str(unit);
}
out
}

#[test]
fn r10_auto_height_row_re_probes_scrollbar_width_for_wrapped_text_sibling() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let mut l: Laid = Laid::new(16);
// Scroll(height: .percent(50)) reserves a scrollbar once row height is known, narrowing Text to 3 cols (4 rows).
let mut v: View<u32> = View::<u32>::new(16, 10, 6, &pal);
let mut sc: u64 = 0;
let mut txt: u64 = 0;
let mut row: u64 = 0;
v.col_keyed("root", Box::fill(), |v| {
v.row_keyed("row", Box { width: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { height: Sizing::percent(50), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcdef\nx\ny", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
sc = r10_last(v);
v.text("abcdefghijkl", TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
txt = r10_last(v);
});
row = r10_last(v);
});
v.finish_build();
layout(&v.decl, 10, 6, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 6);
paint(&v.decl, &l, &pal, &mut g);
assert!(l.rect[row as usize].w == 10 && l.rect[row as usize].h == 4);
assert!(l.rect[sc as usize].w == 7 && l.rect[sc as usize].h == 2);
assert!(tui_scroll_has_bar(&v.decl, &l, sc, 7, 2));
assert!(l.rect[txt as usize].w == 3 && l.rect[txt as usize].h == 4);
assert_eq!(&*r10_cells(&g, 0, 0, 6), "abcdef");
assert_eq!(&*r10_cells(&g, 0, 7, 3), "abc");
assert_eq!(&*r10_cells(&g, 1, 7, 3), "def");
assert_eq!(&*r10_cells(&g, 2, 7, 3), "ghi");
assert_eq!(&*r10_cells(&g, 3, 7, 3), "jkl");
// Scroll(height: .percent(75)) toggles bar off at height 4; monotone probe keeps height 4 instead of clipping at 3.
let mut v2: View<u32> = View::<u32>::new(16, 10, 6, &pal);
let mut sc2: u64 = 0;
let mut txt2: u64 = 0;
let mut row2: u64 = 0;
v2.col_keyed("root", Box::fill(), |v| {
v.row_keyed("row", Box { width: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { height: Sizing::percent(75), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcdef\nx\ny", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
sc2 = r10_last(v);
v.text("abcdefghijkl", TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
txt2 = r10_last(v);
});
row2 = r10_last(v);
});
v2.finish_build();
layout(&v2.decl, 10, 6, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(10, 6);
paint(&v2.decl, &l, &pal, &mut g2);
assert!(l.rect[row2 as usize].h == 4 && l.rect[sc2 as usize].w == 6 && l.rect[sc2 as usize].h == 3);
assert!(!tui_scroll_has_bar(&v2.decl, &l, sc2, 6, 3));
assert!(l.rect[txt2 as usize].w == 4 && l.rect[txt2 as usize].h == 3);
assert_eq!(&*r10_cells(&g2, 0, 6, 4), "abcd");
assert_eq!(&*r10_cells(&g2, 1, 6, 4), "efgh");
assert_eq!(&*r10_cells(&g2, 2, 6, 4), "ijkl");
Ok(())
});
}

#[test]
fn r10_auto_width_col_reprobe_keeps_expanded_width_without_clipping() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let mut v: View<u32> = View::<u32>::new(16, 10, 4, &pal);
let mut txt: u64 = 0;
let mut sc: u64 = 0;
let mut col: u64 = 0;
v.row_keyed("root", Box::fill(), |v| {
v.col_keyed("col", Box { height: Sizing::fixed(4), align: Align::Start, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("abcdef", TextOptions { width: Sizing::percent(86), wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
txt = r10_last(v);
v.scroll("sc", Scroll { height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcdef\nx\ny", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
sc = r10_last(v);
});
col = r10_last(v);
});
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 10, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v.decl, &l, &pal, &mut g);
assert!(l.pref_w[col as usize] == 7 && l.rect[col as usize].w == 7 && l.rect[col as usize].h == 4);
assert!(l.rect[txt as usize].w == 6 && l.rect[txt as usize].h == 1);
assert!(l.rect[sc as usize].w == 6 && l.rect[sc as usize].h == 3);
assert!(!tui_scroll_has_bar(&v.decl, &l, sc, 6, 3));
assert_eq!(&*r10_cells(&g, 0, 0, 6), "abcdef");
assert_eq!(&*r10_cells(&g, 1, 0, 6), "abcdef");
Ok(())
});
}

pub(crate) fn r10_build_untrusted(v: &mut View<u32>, raw: &str) -> (u64, u64, u64, u64) {
v.text_untrusted(raw, TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
let n0: u64 = r10_last(v);
toast(v, "t", ToastKind::Info, raw);
let trow: u64 = r10_last(v);
let nt: u64 = v.decl.first_child[trow as usize] as u64;
v.text_untrusted("\u{1b}[31m", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
let ne: u64 = r10_last(v);
v.text_untrusted("plain text", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
let nc: u64 = r10_last(v);
v.finish_build();
(n0, nt, ne, nc)
}

pub(crate) fn r10_rebuild_untrusted_warm(v: &mut View<u32>, pal: &Theme, raw: &str) {
let _budget = AllocBudget::new(0);
for _i in 0u64..5 {
v.reset(80, 4, 1, Id::none(), Id::none(), pal);
let _ = r10_build_untrusted(v, raw);
}
}

#[test]
fn r10_text_untrusted_and_toast_sanitize_hazards_with_zero_warm_allocs() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
// 22 ASCII bytes + 2-byte UTF-8 'é' straddling the 23-byte SSO chunk boundary + 21 bytes.
let raw: Str = Str::lit("\u{1b}[31mabcdefghijklmnopqrstuvé01234567890123456789\u{1b}[0m\u{202e}!");
let want: Str = Str::lit("abcdefghijklmnopqrstuvé01234567890123456789!");
let mut v: View<u32> = View::<u32>::new(16, 80, 4, &pal);
let (n0, nt, ne, nc) = r10_build_untrusted(&mut v, &raw);
let o0: u64 = v.decl.text_off[n0 as usize] as u64;
let l0: u64 = v.decl.text_len[n0 as usize] as u64;
let ot: u64 = v.decl.text_off[nt as usize] as u64;
let lt: u64 = v.decl.text_len[nt as usize] as u64;
let oc: u64 = v.decl.text_off[nc as usize] as u64;
let lc: u64 = v.decl.text_len[nc as usize] as u64;
assert!(*&v.decl.text[o0 as usize..(o0 + l0) as usize] == want);
assert!(*&v.decl.text[ot as usize..(ot + lt) as usize] == want);
assert_eq!(v.decl.text_len[ne as usize], 0);
assert!(&v.decl.text[oc as usize..(oc + lc) as usize] == "plain text");
r10_rebuild_untrusted_warm(&mut v, &pal, &raw);
assert!(*&v.decl.text[o0 as usize..(o0 + l0) as usize] == want);
assert!(*&v.decl.text[ot as usize..(ot + lt) as usize] == want);
Ok(())
});
}

#[test]
fn r10_noop_input_editing_keys_clear_stale_last_edit() {
rt::testing::check(|| {
let mut s: TextInputState = TextInputState::single_line();
assert!(s.insert("x"));
let a_k: InputAction = s.handle_key(KeyEvent { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS });
assert!(a_k == InputAction::None && matches!(s.take_last_edit(), None));
assert!(s.insert("y"));
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS });
let a_bs: InputAction = s.handle_key(KeyEvent { code: heme_terminal::KEY_BACKSPACE, mods: 0, kind: heme_terminal::KEY_PRESS });
assert!(a_bs == InputAction::None && matches!(s.take_last_edit(), None));
assert!(s.insert("a"));
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS });
let a_u: InputAction = s.handle_key(KeyEvent { code: b'u' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS });
assert!(a_u == InputAction::None && matches!(s.take_last_edit(), None));
assert!(s.insert("b"));
let _ = s.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS });
let a_w: InputAction = s.handle_key(KeyEvent { code: b'w' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS });
assert!(a_w == InputAction::None && matches!(s.take_last_edit(), None));
// Multiline Ctrl-U at start of line 2 (non-zero byte offset) is also a no-op that clears last_edit.
let mut m: TextInputState = TextInputState::multiline();
assert!(m.insert("a\nb"));
let _ = m.handle_key(KeyEvent { code: heme_terminal::KEY_HOME, mods: 0, kind: heme_terminal::KEY_PRESS });
let a_mu: InputAction = m.handle_key(KeyEvent { code: b'u' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS });
assert!(a_mu == InputAction::None && matches!(m.take_last_edit(), None) && m.text() == "a\nb");
Ok(())
});
}

#[test]
fn r10_harness_scroll_ancestor_stops_at_overlay_boundary() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(80, 24);
let _ = app.draw(|v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| {
v.text("x", TextOptions { width: Sizing::fixed(0), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.on_click(1);
})));
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "zero_size_interactive"));
let _ = app.draw(|v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.text("ok", TextOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }))));
let ov_n: u64 = app.rt.view.decl.find(Id::root().child("sc").child("ov")) as u64;
let ch_n: u64 = app.rt.view.decl.first_child[ov_n as usize] as u64;
let a0: Vec<AuditIssue> = audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid);
assert!(!r10_has_rule(&a0, "parent_overflow") && !r10_has_rule(&a0, "overlay_out_of_bounds"));
app.rt.laid.rect[ch_n as usize] = heme_ui_tokens::Area::new(0, 0, 10, 1);
app.rt.laid.inner[ch_n as usize] = heme_ui_tokens::Area::new(0, 0, 10, 1);
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "parent_overflow"));
let oob: heme_ui_tokens::Area = heme_ui_tokens::Area::new(79, 0, 4, 1);
app.rt.laid.rect[ov_n as usize] = oob;
app.rt.laid.inner[ov_n as usize] = oob;
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "overlay_out_of_bounds"));
assert!(lint_layout(&app.rt.view.decl, &app.rt.laid).len() >= 1);
Ok(())
});
}

#[test]
fn r10_harness_flags_collapsed_focusable_scroll_canvas_and_box() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(80, 24);
let _ = app.draw(|v| v.col_keyed("c", Box::fill(), |v| v.scroll("sc", Scroll { width: Sizing::fixed(0), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |_| {})));
assert!(lint_layout(&app.rt.view.decl, &app.rt.laid).len() >= 1);
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "zero_size_interactive"));
let _ = app.draw(|v| v.col_keyed("c", Box::fill(), |v| v.canvas("cv", CanvasOptions { width: Sizing::fixed(0), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), tag: 0 })));
assert!(lint_layout(&app.rt.view.decl, &app.rt.laid).len() >= 1);
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "zero_size_interactive"));
let _ = app.draw(|v| v.col_keyed("c", Box::fill(), |v| v.box_keyed("bx", Box { width: Sizing::fixed(0), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |_| {})));
assert!(lint_layout(&app.rt.view.decl, &app.rt.laid).len() >= 1);
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "zero_size_interactive"));
let _ = app.draw(|v| v.col_keyed("c", Box::fill(), |v| {
v.scroll("sc", Scroll { width: Sizing::fixed(0), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, scrollbar: true }, |_| {});
v.canvas("cv", CanvasOptions { width: Sizing::fixed(0), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), tag: 0, focusable: false });
v.box_keyed("bx", Box { width: Sizing::fixed(0), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
}));
assert_eq!(lint_layout(&app.rt.view.decl, &app.rt.laid).len() as u64, 0);
assert!(!r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "zero_size_interactive"));
Ok(())
});
}

#[test]
fn r10_audit_frame_rejects_extra_continuation_after_width_2_and_allows_width_3() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(8, 1);
let _ = app.draw(|v| v.text(" ", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let w2: u64 = heme_terminal::pack_cell_a(0x58, heme_terminal::ATTR_NONE, 2);
let w1: u64 = heme_terminal::pack_cell_a(0x59, heme_terminal::ATTR_NONE, 1);
app.rt.grid.next_a[0] = w2;
app.rt.grid.next_a[1] = 0;
app.rt.grid.next_a[2] = w1;
let ok2: Vec<AuditIssue> = audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid);
assert!(!r10_has_rule(&ok2, "grid_orphan_cont") && !r10_has_rule(&ok2, "grid_split_wide"));
// Extra width-0 continuation right after the width-2 cluster's single continuation is an orphan.
app.rt.grid.next_a[2] = 0;
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "grid_orphan_cont"));
// Valid width-3 Devanagari cluster (2 continuations) passes; truncating or adding a 3rd fails.
let _ = app.draw(|v| v.text("\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}X", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let ok3: Vec<AuditIssue> = audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid);
assert!(!r10_has_rule(&ok3, "grid_orphan_cont") && !r10_has_rule(&ok3, "grid_split_wide"));
app.rt.grid.next_a[2] = w1;
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "grid_split_wide"));
app.rt.grid.next_a[2] = 0;
app.rt.grid.next_a[3] = 0;
assert!(r10_has_rule(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid), "grid_orphan_cont"));
Ok(())
});
}

pub(crate) fn r10_paint_sel_row(depth: ColorDepth, selected: bool, focus_inp: bool, with_overlay: bool) -> heme_terminal::Grid {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, depth);
let mut v: View<u32> = View::<u32>::new(32, 8, 4, &pal);
let fid: Id = if focus_inp {
Id::root().child("c").child("r").child("inp")
} else {
Id::none()
};
v.reset(8, 4, 0, fid, Id::none(), &pal);
v.col_keyed("c", Box::fill(), |v| v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(3), selected, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false }, |v| {
v.input_box("inp", "a", InputOptions { width: Sizing::fixed(4), height: Sizing::fixed(3), border: Border::Single, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.scroll("sc", Scroll { width: Sizing::fixed(4), height: Sizing::fixed(3), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("1\n2\n3\n4", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
if with_overlay {
v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), border: Border::TopThin, anchor: Anchor::Absolute, offset_y: 3, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
}
}));
v.finish_build();
let mut l: Laid = Laid::new(32);
layout(&v.decl, 8, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v.decl, &l, &pal, &mut g);
g
}

pub(crate) fn r10_check_low_sel(depth: ColorDepth) -> bool {
let rev: u16 = heme_ui_tokens::ATTR_REVERSE;
let bold: u16 = heme_ui_tokens::ATTR_BOLD;
let g: heme_terminal::Grid = r10_paint_sel_row(depth, true, false, true);
let bx: [u64; 10] = [0, 1, 2, 3, 0, 3, 0, 1, 2, 3];
let by: [u64; 10] = [0, 0, 0, 0, 1, 1, 2, 2, 2, 2];
for k in 0u64..10 {
let a: u16 = heme_terminal::cell_style(&g, bx[k as usize], by[k as usize]).attr.bits;
if (a & rev) != rev || (a & bold) != 0 {
return false;
}
}
for r in 0u64..3 {
if (heme_terminal::cell_style(&g, 7, r).attr.bits & rev) != rev {
return false;
}
}
if (heme_terminal::cell_style(&g, 0, 3).attr.bits & rev) != 0 {
return false;
}
let gf: heme_terminal::Grid = r10_paint_sel_row(depth, true, true, false);
let af: u16 = heme_terminal::cell_style(&gf, 0, 0).attr.bits;
if (af & (rev | bold)) != (rev | bold) {
return false;
}
let gu: heme_terminal::Grid = r10_paint_sel_row(depth, false, false, false);
if (heme_terminal::cell_style(&gu, 0, 0).attr.bits & rev) != 0 {
return false;
}
(heme_terminal::cell_style(&gu, 7, 0).attr.bits & rev) == 0
}

#[test]
fn r10_low_color_selection_propagates_to_borders_and_scrollbars() {
rt::testing::check(|| {
assert!(r10_check_low_sel(ColorDepth::Mono));
assert!(r10_check_low_sel(ColorDepth::C16));
Ok(())
});
}

#[test]
fn r10_overlay_partial_top_border_preserves_underlying_and_dimmed_backdrop_bg() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let base_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(100, 200, 255);
let bfg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 0);
let base_c: heme_terminal::Color = heme_terminal::unpack_color(base_bg.raw());
let pal_base_c: heme_terminal::Color = heme_terminal::unpack_color(pal.base.raw());
let bfg_c: heme_terminal::Color = heme_terminal::unpack_color(bfg.raw());
let mut l: Laid = Laid::new(16);
let mut v1: View<u32> = View::<u32>::new(16, 10, 4, &pal);
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: base_bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), border: Border::TopThin, border_color: bfg, anchor: Anchor::Absolute, offset_x: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.text("hi", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
v1.finish_build();
layout(&v1.decl, 10, 4, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v1.decl, &l, &pal, &mut g1);
let mut top_ok: bool = true;
for x in 1u64..5 {
let st: heme_terminal::Style = heme_terminal::cell_style(&g1, x, 0);
if heme_terminal::cell_text(&g1, x, 0) != "─" || !(st.fg == bfg_c) || !(st.bg == base_c) {
top_ok = false;
}
}
assert!(!(base_c == pal_base_c) && top_ok);
let mut v2: View<u32> = View::<u32>::new(16, 10, 4, &pal);
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: base_bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), border: Border::TopThin, border_color: bfg, anchor: Anchor::Absolute, offset_x: 1, backdrop_alpha: 128, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {}));
v2.finish_build();
layout(&v2.decl, 10, 4, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v2.decl, &l, &pal, &mut g2);
let dim_bg: heme_terminal::Color = heme_terminal::cell_style(&g2, 0, 0).bg;
let mut dim_ok: bool = !(dim_bg == base_c) && !(dim_bg == pal_base_c);
for x in 1u64..5 {
if !(heme_terminal::cell_style(&g2, x, 0).bg == dim_bg) {
dim_ok = false;
}
}
assert!(dim_ok);
// Parity with Border.LeftThin overlay under the same backdrop alpha.
let mut v3: View<u32> = View::<u32>::new(16, 10, 4, &pal);
v3.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: base_bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), border: Border::LeftThin, border_color: bfg, anchor: Anchor::Absolute, offset_x: 1, backdrop_alpha: 128, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {}));
v3.finish_build();
layout(&v3.decl, 10, 4, &mut l);
let mut g3: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v3.decl, &l, &pal, &mut g3);
assert!(heme_terminal::cell_style(&g3, 1, 0).bg == dim_bg);
Ok(())
});
}

pub(crate) fn r10_paint_warm(d: &Decl, l: &Laid, pal: &Theme, g: &mut heme_terminal::Grid) {
let _budget = AllocBudget::new(0);
for _i in 0u64..3 {
paint(d, l, pal, g);
}
}

#[test]
fn r10_multiline_input_spans_stay_exact_across_newlines_overlap_and_scroll() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let fg_a: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(20, 210, 40);
let fg_b: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(220, 90, 30);
let mut l: Laid = Laid::new(16);
// Sorted disjoint spans across a newline and empty line: "ab\n\ncd\nef".
let mut v: View<u32> = View::<u32>::new(8, 4, 4, &pal);
v.input_box("ed", "ab\n\ncd\nef", InputOptions { width: Sizing::fixed(4), height: Sizing::fixed(4), multiline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
v.input_span(0, 2, Style { foreground: fg_a, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.input_span(2, 4, Style { foreground: fg_b, italic: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
v.input_span(7, 2, Style { foreground: fg_a, underline: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
v.finish_build();
layout(&v.decl, 4, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(4, 4);
paint(&v.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(fg_a.raw()));
assert!((heme_terminal::cell_style(&g, 0, 0).attr.bits & heme_ui_tokens::ATTR_BOLD) != 0);
assert!(heme_terminal::cell_style(&g, 0, 2).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!(heme_terminal::cell_style(&g, 1, 2).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!((heme_terminal::cell_style(&g, 0, 2).attr.bits & heme_ui_tokens::ATTR_ITALIC) != 0);
assert!(heme_terminal::cell_style(&g, 0, 3).fg == heme_terminal::unpack_color(fg_a.raw()));
assert!((heme_terminal::cell_style(&g, 1, 3).attr.bits & heme_ui_tokens::ATTR_UNDERLINE) != 0);
// Same text scrolled horizontally and vertically.
let mut vs: View<u32> = View::<u32>::new(8, 4, 2, &pal);
vs.input_box("ed", "ab\n\ncd\nef", InputOptions { width: Sizing::fixed(4), height: Sizing::fixed(2), multiline: true, scroll_x: 1, scroll_y: 2, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
vs.input_span(0, 2, Style { foreground: fg_a, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
vs.input_span(2, 4, Style { foreground: fg_b, italic: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
vs.input_span(7, 2, Style { foreground: fg_a, underline: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, reverse: false, strike: false });
vs.finish_build();
layout(&vs.decl, 4, 2, &mut l);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(4, 2);
paint(&vs.decl, &l, &pal, &mut gs);
assert!(heme_terminal::cell_text(&gs, 0, 0) == "d" && heme_terminal::cell_style(&gs, 0, 0).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!(heme_terminal::cell_text(&gs, 0, 1) == "f" && heme_terminal::cell_style(&gs, 0, 1).fg == heme_terminal::unpack_color(fg_a.raw()));
// Unsorted and overlapping spans across lines keep fallback semantics.
let mut vo: View<u32> = View::<u32>::new(8, 4, 2, &pal);
vo.input_box("ed", "ab\ncd", InputOptions { width: Sizing::fixed(4), height: Sizing::fixed(2), multiline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
vo.input_span(3, 2, Style { foreground: fg_b, italic: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, underline: false, reverse: false, strike: false });
vo.input_span(0, 4, Style { foreground: fg_a, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
vo.finish_build();
layout(&vo.decl, 4, 2, &mut l);
let mut go: heme_terminal::Grid = heme_terminal::new_grid(4, 2);
paint(&vo.decl, &l, &pal, &mut go);
assert!(heme_terminal::cell_style(&go, 0, 0).fg == heme_terminal::unpack_color(fg_a.raw()));
assert!(heme_terminal::cell_style(&go, 0, 1).fg == heme_terminal::unpack_color(fg_a.raw()));
assert_eq!((heme_terminal::cell_style(&go, 0, 1).attr.bits & (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_ITALIC)), (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_ITALIC));
assert!(heme_terminal::cell_style(&go, 1, 1).fg == heme_terminal::unpack_color(fg_b.raw()));
Ok(())
});
}

#[test]
fn r10_multiline_input_4000_sorted_spans_scrolled_near_end_paints_zero_alloc() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let fg_a: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(20, 210, 40);
let fg_b: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(220, 90, 30);
let lines: u64 = 4000;
let body: Str = r10_repeat_str("x\n", lines);
let mut v: View<u32> = View::<u32>::new(8, 2, 50, &pal);
v.input_box("ed", &body, InputOptions { width: Sizing::fixed(2), height: Sizing::fixed(50), multiline: true, scroll_y: 3950, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, is_placeholder: false, disabled: false });
for k in 0u64..lines {
let fg: heme_ui_tokens::PackedColor = if (k & 1) == 0 {
fg_a
} else {
fg_b
};
v.input_span((k * 2) as u32, 1, Style { foreground: fg, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}
v.finish_build();
let mut l: Laid = Laid::new(8);
layout(&v.decl, 2, 50, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(2, 50);
paint(&v.decl, &l, &pal, &mut g);
r10_paint_warm(&v.decl, &l, &pal, &mut g);
assert!(heme_terminal::cell_style(&g, 0, 0).fg == heme_terminal::unpack_color(fg_a.raw()));
assert!(heme_terminal::cell_style(&g, 0, 1).fg == heme_terminal::unpack_color(fg_b.raw()));
assert!(heme_terminal::cell_style(&g, 0, 49).fg == heme_terminal::unpack_color(fg_b.raw()));
Ok(())
});
}

#[test]
fn r10_plain_wrapped_and_unwrapped_text_respects_clip_bottom() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let mut l: Laid = Laid::new(16);
let wrapped: Str = r10_repeat_str("xy", 5000);
let mut vw: View<u32> = View::<u32>::new(8, 1, 10, &pal);
let mut scw: u64 = 0;
vw.col_keyed("c", Box::fill(), |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(5), focusable: true, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.text(&wrapped, TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
scw = r10_last(v);
});
vw.finish_build();
layout(&vw.decl, 1, 10, &mut l);
let mut gw: heme_terminal::Grid = heme_terminal::new_grid(1, 10);
paint(&vw.decl, &l, &pal, &mut gw);
assert_eq!(l.content_h[scw as usize], 10000);
assert!(heme_terminal::cell_text(&gw, 0, 0) == "x" && heme_terminal::cell_text(&gw, 0, 1) == "y" && heme_terminal::cell_text(&gw, 0, 4) == "x");
heme_terminal::commit(&mut gw);
r10_set_scroll_y(&mut vw.decl, 0, 9995);
paint(&vw.decl, &l, &pal, &mut gw);
assert!(heme_terminal::cell_text(&gw, 0, 0) == "y" && heme_terminal::cell_text(&gw, 0, 1) == "x" && heme_terminal::cell_text(&gw, 0, 4) == "y");
assert!(r10_no_damage_from(&gw, 5));
let unwrapped: Str = r10_repeat_str("a\nb\n", 1000);
let mut vu: View<u32> = View::<u32>::new(8, 1, 10, &pal);
vu.col_keyed("c", Box::fill(), |v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(5), focusable: true, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.text(&unwrapped, TextOptions { width: Sizing::Fill, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
vu.finish_build();
layout(&vu.decl, 1, 10, &mut l);
let mut gu: heme_terminal::Grid = heme_terminal::new_grid(1, 10);
paint(&vu.decl, &l, &pal, &mut gu);
assert!(heme_terminal::cell_text(&gu, 0, 0) == "a" && heme_terminal::cell_text(&gu, 0, 1) == "b" && heme_terminal::cell_text(&gu, 0, 4) == "a");
heme_terminal::commit(&mut gu);
r10_set_scroll_y(&mut vu.decl, 0, 1995);
paint(&vu.decl, &l, &pal, &mut gu);
assert!(heme_terminal::cell_text(&gu, 0, 0) == "b" && heme_terminal::cell_text(&gu, 0, 1) == "a" && heme_terminal::cell_text(&gu, 0, 4) == "b");
assert!(r10_no_damage_from(&gu, 5));
Ok(())
});
}

#[test]
fn r10_runtime_new_copies_caps_rep_when_probes_are_disabled() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = heme_terminal::caps_for_env("ghostty", "truecolor", &None, &Some(Str::lit("ghostty")), false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(64, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { probes: false, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt.caps.rep && rt.enc.rep);
let run60: Str = Str::lit("XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX");
let _ = rt.render(0, |v| v.text(&run60, TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert!(rt::text::from_utf8_lossy(&rt.out).contains("\u{1b}[59b"));
let dumb: heme_terminal::Caps = heme_terminal::caps_for_env("dumb", "", &None, &None, true);
let rt2: Runtime<u32> = Runtime::<u32>::new(64, 2, heme_ui_tokens::Theme::Dark, &dumb, &RunConfig { probes: false, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(!rt2.caps.rep && !rt2.enc.rep);
Ok(())
});
}

pub(crate) fn r10_build_nested_rows(v: &mut View<u32>, scroll_text: &str, depth: u64, leaf_text: &str) -> (u64, u64) {
let mut leaf: u64 = 0;
v.row_keyed("r", Box { width: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { height: Sizing::percent(50), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text(scroll_text, TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
leaf = if depth <= 1 {
v.text(leaf_text, TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
r10_last(v)
} else {
let (_inner_row, inner_leaf) = r10_build_nested_rows(v, scroll_text, depth - 1, leaf_text);
inner_leaf
};
});
let row: u64 = r10_last(v);
(row, leaf)
}

pub(crate) fn r10_layout_warm(d: &Decl, cols: u16, rows: u16, l: &mut Laid) {
let _budget = AllocBudget::new(0);
layout(d, cols, rows, l);
}

#[test]
fn r10_nested_auto_rows_with_auto_scrollbar_memoize_unchanged_re_probes() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let mut v: View<u32> = View::<u32>::new(128, 100, 20, &pal);
let mut row0: u64 = 0;
let mut leaf: u64 = 0;
v.col_keyed("root", Box::fill(), |v| {
let (r0_in, leaf_in) = r10_build_nested_rows(v, "a", 35, "abcd\nefgh\nijkl\nmnop");
row0 = r0_in;
leaf = leaf_in;
});
v.finish_build();
let mut l: Laid = Laid::new(128);
layout(&v.decl, 100, 20, &mut l);
let h1: u16 = l.rect[row0 as usize].h;
let lw1: u16 = l.rect[leaf as usize].w;
let lh1: u16 = l.rect[leaf as usize].h;
let steps1: u64 = l.reprobe_steps;
let gen1: u32 = l.probe_gen;
assert!(h1 == 4 && lh1 == 4 && lw1 == 65);
assert!(steps1 > 0 && steps1 < 2000 && gen1 == 2 && !l.probe_on);
// Second layout on the same Laid stays zero-alloc, bumps probe_gen, and matches.
r10_layout_warm(&v.decl, 100, 20, &mut l);
assert!(l.rect[row0 as usize].h == h1 && l.rect[leaf as usize].w == lw1 && l.rect[leaf as usize].h == lh1);
assert!(l.probe_gen == gen1 + 1 && l.reprobe_steps < 2000 && !l.probe_on);
// Same-shape tree with a different leaf height avoids stale memo entries.
let mut v2: View<u32> = View::<u32>::new(128, 100, 20, &pal);
let mut row2: u64 = 0;
v2.col_keyed("root", Box::fill(), |v| {
let (r2_in, _leaf2) = r10_build_nested_rows(v, "a", 35, "1\n2\n3\n4\n5");
row2 = r2_in;
});
v2.finish_build();
r10_layout_warm(&v2.decl, 100, 20, &mut l);
assert!(l.rect[row2 as usize].h == 5 && l.probe_gen == gen1 + 2 && l.reprobe_steps < 2000);
Ok(())
});
}

#[test]
fn r10_nested_auto_rows_with_shrinking_scrollbars_keep_exact_height() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let mut v: View<u32> = View::<u32>::new(96, 44, 20, &pal);
let mut row0: u64 = 0;
let mut leaf: u64 = 0;
v.col_keyed("root", Box::fill(), |v| {
let (r0_in, leaf_in) = r10_build_nested_rows(v, "x\ny\nz\na\nb", 20, "abcdefghijklmnopqrstuvwx");
row0 = r0_in;
leaf = leaf_in;
});
v.finish_build();
let mut l: Laid = Laid::new(96);
layout(&v.decl, 44, 20, &mut l);
assert!(l.rect[row0 as usize].w == 44 && l.rect[row0 as usize].h == 6);
assert!(l.rect[leaf as usize].w == 4 && l.rect[leaf as usize].h == 6);
assert!(l.reprobe_steps > 0 && l.reprobe_steps < 2000 && !l.probe_on);
Ok(())
});
}

#[test]
fn r10_overlay_partial_top_border_over_wide_glyph_preserves_continuation_bg() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let base_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(100, 200, 255);
let bfg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 0);
let base_c: heme_terminal::Color = heme_terminal::unpack_color(base_bg.raw());
let bfg_c: heme_terminal::Color = heme_terminal::unpack_color(bfg.raw());
let mut l: Laid = Laid::new(16);
// Overlay starts at col 0 covering both the head (col 0) and continuation (col 1) of "界".
let mut v1: View<u32> = View::<u32>::new(16, 10, 4, &pal);
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: base_bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), border: Border::TopThin, border_color: bfg, anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v1.finish_build();
layout(&v1.decl, 10, 4, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v1.decl, &l, &pal, &mut g1);
let s1_0: heme_terminal::Style = heme_terminal::cell_style(&g1, 0, 0);
let s1_1: heme_terminal::Style = heme_terminal::cell_style(&g1, 1, 0);
assert!(heme_terminal::cell_text(&g1, 0, 0) == "─" && s1_0.fg == bfg_c && s1_0.bg == base_c);
assert!(heme_terminal::cell_text(&g1, 1, 0) == "─" && s1_1.fg == bfg_c && s1_1.bg == base_c);
// Overlay starts on col 1, the continuation cell of "界".
let mut v2: View<u32> = View::<u32>::new(16, 10, 4, &pal);
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: base_bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(2), border: Border::TopThin, border_color: bfg, anchor: Anchor::Absolute, offset_x: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v2.finish_build();
layout(&v2.decl, 10, 4, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(10, 4);
paint(&v2.decl, &l, &pal, &mut g2);
let s2_1: heme_terminal::Style = heme_terminal::cell_style(&g2, 1, 0);
let s2_2: heme_terminal::Style = heme_terminal::cell_style(&g2, 2, 0);
assert!(heme_terminal::cell_text(&g2, 1, 0) == "─" && s2_1.fg == bfg_c && s2_1.bg == base_c);
assert!(heme_terminal::cell_text(&g2, 2, 0) == "─" && s2_2.fg == bfg_c && s2_2.bg == base_c);
Ok(())
});
}

#[test]
fn r10_overlay_partial_top_border_preserves_split_wide_neighbor_bg() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x112233);
let bfg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 0);
let bg_c: heme_terminal::Color = heme_terminal::unpack_color(bg.raw());
let bfg_c: heme_terminal::Color = heme_terminal::unpack_color(bfg.raw());
let mut l: Laid = Laid::new(16);
// Overlay starts at x=1 (continuation cell of "界" on [0, 1]).
let mut v1: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v1.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(2), border: Border::TopThin, border_color: bfg, anchor: Anchor::Absolute, offset_x: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v1.finish_build();
layout(&v1.decl, 8, 4, &mut l);
let mut g1: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v1.decl, &l, &pal, &mut g1);
r10_paint_warm(&v1.decl, &l, &pal, &mut g1);
let s1_0: heme_terminal::Style = heme_terminal::cell_style(&g1, 0, 0);
let s1_1: heme_terminal::Style = heme_terminal::cell_style(&g1, 1, 0);
assert!(heme_terminal::cell_text(&g1, 0, 0) == " " && heme_terminal::cell_width(&g1, 0, 0) == 1 && s1_0.bg == bg_c);
assert!(heme_terminal::cell_text(&g1, 1, 0) == "─" && s1_1.fg == bfg_c && s1_1.bg == bg_c);
// Overlay covers [0, 1), ending on the head cell of "界" on [0, 1].
let mut v2: View<u32> = View::<u32>::new(16, 8, 4, &pal);
v2.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: bg, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("界", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("ov", Overlay { width: Sizing::fixed(1), height: Sizing::fixed(2), border: Border::TopThin, border_color: bfg, anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {});
});
v2.finish_build();
layout(&v2.decl, 8, 4, &mut l);
let mut g2: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint(&v2.decl, &l, &pal, &mut g2);
r10_paint_warm(&v2.decl, &l, &pal, &mut g2);
let s2_0: heme_terminal::Style = heme_terminal::cell_style(&g2, 0, 0);
let s2_1: heme_terminal::Style = heme_terminal::cell_style(&g2, 1, 0);
assert!(heme_terminal::cell_text(&g2, 0, 0) == "─" && s2_0.fg == bfg_c && s2_0.bg == bg_c);
assert!(heme_terminal::cell_text(&g2, 1, 0) == " " && heme_terminal::cell_width(&g2, 1, 0) == 1 && s2_1.bg == bg_c);
Ok(())
});
}

#[test]
fn r10_laid_clear_retains_probe_memo_backing_and_bumps_generation() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let mut v: View<u32> = View::<u32>::new(128, 100, 20, &pal);
let mut row0: u64 = 0;
v.col_keyed("root", Box::fill(), |v| {
let (r0_in, _leaf) = r10_build_nested_rows(v, "a", 20, "1\n2\n3\n4");
row0 = r0_in;
});
v.finish_build();
let mut l: Laid = Laid::new(128);
layout(&v.decl, 100, 20, &mut l);
let cap1: u64 = l.probe_keys.len() as u64;
let gen1: u32 = l.probe_gen;
assert!(cap1 > 0 && l.rect[row0 as usize].h == 4 && !l.probe_truncated);
l.clear();
assert!(l.probe_keys.len() as u64 == cap1 && l.probe_vals.len() as u64 == cap1 && l.probe_gens.len() as u64 == cap1);
assert!(l.probe_gen == gen1 + 1 && l.probe_len == 0 && !l.probe_on && !l.probe_truncated);
assert!(l.reprobe_steps == 0 && l.rect.is_empty());
r10_layout_warm(&v.decl, 100, 20, &mut l);
assert!(l.probe_keys.len() as u64 == cap1 && l.probe_gen == gen1 + 2 && l.rect[row0 as usize].h == 4);
assert!(!l.probe_on && !l.probe_truncated);
Ok(())
});
}

pub(crate) fn r10_nest_boxes_overlay(v: &mut View<u32>, rem: u64) -> (u64, u64) {
if rem == 0 {
let mut bx: u64 = 0;
v.overlay("ov", Overlay { max_height: 10, anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.row_keyed("r", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |_| {});
v.box_keyed("bx", Box { width: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("abcdefgh", TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
bx = r10_last(v);
}));
let ov: u64 = r10_last(v);
(ov, bx)
} else {
let mut res: (u64, u64) = (0, 0);
v.box_keyed("w", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
res = r10_nest_boxes_overlay(v, rem - 1);
});
res
}
}

pub(crate) fn r10_nest_boxes_row(v: &mut View<u32>, rem: u64) -> u64 {
if rem == 0 {
let mut bx: u64 = 0;
v.row_keyed("r", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |_| {});
v.box_keyed("bx", Box { width: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("abcdefgh", TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
bx = r10_last(v);
});
bx
} else {
let mut bx: u64 = 0;
v.box_keyed("w", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
bx = r10_nest_boxes_row(v, rem - 1);
});
bx
}
}

#[test]
fn r10_probe_memo_key_isolates_depth_near_max_depth() {
rt::testing::check(|| {
// 1. An overlay nested at depth 125 restarts measurement at depth 0 (matching placement), so its
//    child box is probed only at depth 2 (not clipped at depth 127) and resolves to 4x2.
let pal: Theme = r10_pal();
let mut v: View<u32> = View::<u32>::new(160, 20, 20, &pal);
let (ov, bx) = r10_nest_boxes_overlay(&mut v, 125);
v.finish_build();
let mut l: Laid = Laid::new(160);
layout(&v.decl, 20, 20, &mut l);
let k_deep: u64 = (127u64 << 56u64) | (bx << 16u64) | 4;
let k_shallow: u64 = (2u64 << 56u64) | (bx << 16u64) | 4;
let mut saw_deep: bool = false;
let mut saw_shallow: bool = false;
let mut shallow_val: u64 = 99;
for i in 0u64..l.probe_keys.len() as u64 {
if l.probe_gens[i as usize] == l.probe_gen {
if l.probe_keys[i as usize] == k_deep {
saw_deep = true;
} else if l.probe_keys[i as usize] == k_shallow {
saw_shallow = true;
shallow_val = l.probe_vals[i as usize];
}
}
}
assert!(l.rect[ov as usize].w == 4 && l.rect[ov as usize].h == 2);
assert!(!saw_deep && saw_shallow && shallow_val == 2);
// 2. Without an overlay reset, the same row at depth 126 still tags its depth-127 probe key
//    separately from depth 2 (recording 0 when the text child hits MAX_TREE_DEPTH = 128).
let mut vd: View<u32> = View::<u32>::new(160, 20, 20, &pal);
let bx2: u64 = r10_nest_boxes_row(&mut vd, 126);
vd.finish_build();
let mut ld: Laid = Laid::new(160);
layout(&vd.decl, 20, 20, &mut ld);
let k_deep2: u64 = (127u64 << 56u64) | (bx2 << 16u64) | 4;
let mut saw_deep2: bool = false;
let mut deep_val2: u64 = 99;
for i in 0u64..ld.probe_keys.len() as u64 {
if ld.probe_gens[i as usize] == ld.probe_gen && ld.probe_keys[i as usize] == k_deep2 {
saw_deep2 = true;
deep_val2 = ld.probe_vals[i as usize];
}
}
assert!(saw_deep2 && deep_val2 == 0);
Ok(())
});
}

#[test]
fn r10_two_sibling_40_deep_shrinking_row_chains_stay_untruncated() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let mut v: View<u32> = View::<u32>::new(320, 84, 20, &pal);
let mut row_a: u64 = 0;
let mut leaf_a: u64 = 0;
let mut row_b: u64 = 0;
let mut leaf_b: u64 = 0;
v.col_keyed("root", Box::fill(), |v| {
let (ra_in, la_in) = r10_build_nested_rows(v, "x\ny\nz\na\nb", 40, "abcdefghijklmnopqrstuvwx");
row_a = ra_in;
leaf_a = la_in;
let (rb_in, lb_in) = r10_build_nested_rows(v, "x\ny\nz\na\nb", 40, "abcdefghijklmnopqrstuvwx");
row_b = rb_in;
leaf_b = lb_in;
});
v.finish_build();
let mut l: Laid = Laid::new(320);
layout(&v.decl, 84, 20, &mut l);
assert!(l.rect[row_a as usize].w == 84 && l.rect[row_a as usize].h == 6);
assert!(l.rect[leaf_a as usize].w == 4 && l.rect[leaf_a as usize].h == 6);
assert!(l.rect[row_b as usize].w == 84 && l.rect[row_b as usize].h == 6);
assert!(l.rect[leaf_b as usize].w == 4 && l.rect[leaf_b as usize].h == 6);
assert!(l.reprobe_steps > 0 && !l.probe_on && !l.probe_truncated);
Ok(())
});
}

pub(crate) fn r10_paint_overlays_once(d: &Decl, l: &Laid, pal: &Theme, g: &mut heme_terminal::Grid) {
let _budget = AllocBudget::new(0);
paint_overlays(d, l, pal, g);
}

pub(crate) fn r10_paint_wide3_overlay(pal: &Theme, off_x: i16, width: u16, bfg: heme_ui_tokens::PackedColor, bgs: [heme_terminal::Color; 3]) -> heme_terminal::Grid {
let mut v: View<u32> = View::<u32>::new(16, 8, 4, pal);
v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::rgb(1, 2, 3), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(width), height: Sizing::fixed(2), border: Border::TopThin, border_color: bfg, anchor: Anchor::Absolute, offset_x: off_x, backdrop: false, background: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |_| {}));
v.finish_build();
let mut l: Laid = Laid::new(16);
layout(&v.decl, 8, 4, &mut l);
let mut g: heme_terminal::Grid = heme_terminal::new_grid(8, 4);
paint_base(&v.decl, &l, pal, &mut g);
let end_col: u64 = heme_terminal::put_str(&mut g, 1, 0, "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}", heme_terminal::default_style());
assert_eq!(end_col, 4);
let fg: heme_terminal::Color = heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(240, 240, 240).raw());
let la: [u64; 3] = [heme_terminal::cell(&g, 1, 0).a, heme_terminal::cell(&g, 2, 0).a, heme_terminal::cell(&g, 3, 0).a];
let lb: [u64; 3] = [heme_terminal::pack_cell_b(fg, bgs[0]), heme_terminal::pack_cell_b(fg, bgs[1]), heme_terminal::pack_cell_b(fg, bgs[2])];
assert!(heme_terminal::put_lanes(&mut g, 0, 1, &la, &lb) == 3 && heme_terminal::verify_invariants(&g));
r10_paint_overlays_once(&v.decl, &l, pal, &mut g);
g
}

#[test]
fn r10_overlay_partial_top_border_preserves_distinct_per_cell_bgs_across_wide_3_cluster() {
rt::testing::check(|| {
let pal: Theme = r10_pal();
let bfg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(200, 100, 0);
let bfg_c: heme_terminal::Color = heme_terminal::unpack_color(bfg.raw());
let bg_a: heme_terminal::Color = heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(10, 20, 30).raw());
let bg_b: heme_terminal::Color = heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(40, 50, 60).raw());
let bg_c: heme_terminal::Color = heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(70, 80, 90).raw());
let base_c: heme_terminal::Color = heme_terminal::unpack_color(heme_ui_tokens::PackedColor::rgb(1, 2, 3).raw());
let bgs: [heme_terminal::Color; 3] = [bg_a, bg_b, bg_c];
// Middle cell only [2, 3): uncovered head and tail keep A and C (not A/B/B).
let gm: heme_terminal::Grid = r10_paint_wide3_overlay(&pal, 2, 1, bfg, bgs);
let sm1: heme_terminal::Style = heme_terminal::cell_style(&gm, 1, 0);
let sm2: heme_terminal::Style = heme_terminal::cell_style(&gm, 2, 0);
let sm3: heme_terminal::Style = heme_terminal::cell_style(&gm, 3, 0);
assert!(heme_terminal::verify_invariants(&gm));
assert!(heme_terminal::cell_text(&gm, 1, 0) == " " && heme_terminal::cell_width(&gm, 1, 0) == 1 && sm1.fg == heme_terminal::Color::Default && sm1.bg == bg_a && sm1.attr.bits == 0);
assert!(heme_terminal::cell_text(&gm, 2, 0) == "─" && heme_terminal::cell_width(&gm, 2, 0) == 1 && sm2.fg == bfg_c && sm2.bg == bg_b);
assert!(heme_terminal::cell_text(&gm, 3, 0) == " " && heme_terminal::cell_width(&gm, 3, 0) == 1 && sm3.fg == heme_terminal::Color::Default && sm3.bg == bg_c && sm3.attr.bits == 0);
assert!(heme_terminal::cell_style(&gm, 0, 0).bg == base_c && heme_terminal::cell_style(&gm, 4, 0).bg == base_c);
// All three cells [1, 4): each covered cell keeps its own bg A/B/C (not A/A/A).
let ga: heme_terminal::Grid = r10_paint_wide3_overlay(&pal, 1, 3, bfg, bgs);
let sa1: heme_terminal::Style = heme_terminal::cell_style(&ga, 1, 0);
let sa2: heme_terminal::Style = heme_terminal::cell_style(&ga, 2, 0);
let sa3: heme_terminal::Style = heme_terminal::cell_style(&ga, 3, 0);
assert!(heme_terminal::verify_invariants(&ga));
assert!(heme_terminal::cell_text(&ga, 1, 0) == "─" && heme_terminal::cell_width(&ga, 1, 0) == 1 && sa1.fg == bfg_c && sa1.bg == bg_a);
assert!(heme_terminal::cell_text(&ga, 2, 0) == "─" && heme_terminal::cell_width(&ga, 2, 0) == 1 && sa2.fg == bfg_c && sa2.bg == bg_b);
assert!(heme_terminal::cell_text(&ga, 3, 0) == "─" && heme_terminal::cell_width(&ga, 3, 0) == 1 && sa3.fg == bfg_c && sa3.bg == bg_c);
// Head only [1, 2): both uncovered right continuations keep B and C.
let gh: heme_terminal::Grid = r10_paint_wide3_overlay(&pal, 1, 1, bfg, bgs);
let sh1: heme_terminal::Style = heme_terminal::cell_style(&gh, 1, 0);
let sh2: heme_terminal::Style = heme_terminal::cell_style(&gh, 2, 0);
let sh3: heme_terminal::Style = heme_terminal::cell_style(&gh, 3, 0);
assert!(heme_terminal::verify_invariants(&gh));
assert!(heme_terminal::cell_text(&gh, 1, 0) == "─" && heme_terminal::cell_width(&gh, 1, 0) == 1 && sh1.fg == bfg_c && sh1.bg == bg_a);
assert!(heme_terminal::cell_text(&gh, 2, 0) == " " && heme_terminal::cell_width(&gh, 2, 0) == 1 && sh2.fg == heme_terminal::Color::Default && sh2.bg == bg_b && sh2.attr.bits == 0);
assert!(heme_terminal::cell_text(&gh, 3, 0) == " " && heme_terminal::cell_width(&gh, 3, 0) == 1 && sh3.fg == heme_terminal::Color::Default && sh3.bg == bg_c && sh3.attr.bits == 0);
// Tail only [3, 4): both uncovered left cells (head and middle) keep A and B.
let gt: heme_terminal::Grid = r10_paint_wide3_overlay(&pal, 3, 1, bfg, bgs);
let st1: heme_terminal::Style = heme_terminal::cell_style(&gt, 1, 0);
let st2: heme_terminal::Style = heme_terminal::cell_style(&gt, 2, 0);
let st3: heme_terminal::Style = heme_terminal::cell_style(&gt, 3, 0);
assert!(heme_terminal::verify_invariants(&gt));
assert!(heme_terminal::cell_text(&gt, 1, 0) == " " && heme_terminal::cell_width(&gt, 1, 0) == 1 && st1.fg == heme_terminal::Color::Default && st1.bg == bg_a && st1.attr.bits == 0);
assert!(heme_terminal::cell_text(&gt, 2, 0) == " " && heme_terminal::cell_width(&gt, 2, 0) == 1 && st2.fg == heme_terminal::Color::Default && st2.bg == bg_b && st2.attr.bits == 0);
assert!(heme_terminal::cell_text(&gt, 3, 0) == "─" && heme_terminal::cell_width(&gt, 3, 0) == 1 && st3.fg == bfg_c && st3.bg == bg_c);
Ok(())
});
}
