//! `pkg/tui/harness_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_budget::*;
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
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

pub(crate) fn draw_demo(w: &mut View<u32>) {
w.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("Hello harness", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.button("ok", "OK", 0, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
}

#[test]
fn tui_harness_draw_capture_click_press_and_lint() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(40, 10);
let n = app.draw(|v| draw_demo(v));
assert!(n > 0);
assert!(app.rt.frame_count == 1 && app.rt.rows == 10 && app.rt.cols == 40);
assert!(app.contains("Hello harness") && app.contains("OK"));
assert_eq!(&*app.row(0), "Hello harness");
match app.click(0, 2) {
Some(ix) => { assert_eq!(ix, 0); },
None => { assert!(false); },
}
match app.press(heme_terminal::KEY_ENTER, 0) {
Some(ix) => { assert_eq!(ix, 0); },
None => { assert!(false); },
}
let issues: Vec<LayoutIssue> = lint_layout(&app.rt.view.decl, &app.rt.laid);
assert_eq!(issues.len() as u64, 0);
app.tick(1_000);
assert_eq!(app.now_ns, 1_000);
Ok(())
});
}

#[test]
fn tui_harness_mono_emits_no_color_sgr() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new_mono(30, 5);
let _ = app.draw(|v| draw_demo(v));
let ansi: Str = app.ansi_str();
assert!(app.ansi_len() > 0 && app.ansi_len() == ansi.len() as u64);
assert!(!ansi.contains("38;") && !ansi.contains("48;"));
assert!(app.contains("Hello harness") && app.contains("OK"));
Ok(())
});
}

#[test]
fn tui_harness_golden_diff_reports_first_differing_line() {
rt::testing::check(|| {
let same: Option<Str> = golden_diff("alpha\nbeta\n", "alpha\nbeta\n");
assert!(matches!(same, None));
let diff: Option<Str> = golden_diff("alpha\nbeta\n", "alpha\ngamma\n");
match diff {
Some(msg) => {
assert!(msg.contains("line 2"));
assert!(msg.contains("beta") && msg.contains("gamma"));
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn tui_harness_empty_title_reset_and_shared_lint_audit_rules() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(30, 10);
let _ = app.draw(|v| draw_demo(v));
app.rt.set_title("Hi");
let _ = app.draw(|v| draw_demo(v));
assert!(app.ansi_str().contains("\u{1b}]2;Hi\u{1b}\\"));
app.rt.set_title("");
let _ = app.draw(|v| draw_demo(v));
assert!(app.ansi_str().contains("\u{1b}]2;\u{1b}\\"));
let unchanged = app.draw(|v| draw_demo(v));
assert_eq!(unchanged, 0);
// Collapsed control flagged by lint_layout; nonconsecutive overlap flagged by audit_frame.
let _ = app.draw(|v| v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("A", TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("B", TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("C", TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.button("gone", "G", 1, ButtonOptions { width: Sizing::fixed(0), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
let lissues: Vec<LayoutIssue> = lint_layout(&app.rt.view.decl, &app.rt.laid);
assert!(lissues.len() >= 1);
// Force child 3 (C) to overlap nonconsecutive child 1 (A) without touching child 2 (B).
app.rt.laid.rect[3] = heme_ui_tokens::Area::new(0, 0, 4, 1);
let aissues: Vec<AuditIssue> = audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid);
let mut saw_overlap: bool = false;
for i in 0..aissues.len() as u64 {
if aissues[i as usize].rule == "sibling_overlap" {
saw_overlap = true;
}
}
assert!(saw_overlap);
// Orphan focus is caught by audit_focus.
app.rt.focus.current = Id::root().child("missing");
let fissues: Vec<AuditIssue> = audit_focus(&app.rt);
assert!(fissues.len() == 1 && fissues[0].rule == "focus_orphan");
Ok(())
});
}

#[test]
fn r2_audit_frame_flags_collapsed_focusable_controls_inside_scroll_collapsed_parent_and_tiny_viewport() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(80, 24);
let _ = app.draw(|v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.button("zbtn", "Z", 1, ButtonOptions { width: Sizing::fixed(0), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false })));
let l1: Vec<LayoutIssue> = lint_layout(&app.rt.view.decl, &app.rt.laid);
let a1: Vec<AuditIssue> = audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid);
assert!(l1.len() >= 1);
let mut saw_z1: bool = false;
for i in 0..a1.len() as u64 {
if a1[i as usize].rule == "zero_size_interactive" {
saw_z1 = true;
}
}
assert!(saw_z1);
// Collapsed parent and tiny 10x4 viewport.
let mut small: TestApp<u32> = TestApp::<u32>::new(10, 4);
let _ = small.draw(|v| v.row_keyed("root", Box::fill(), |v| v.col_keyed("c", Box { width: Sizing::fixed(0), height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("z2", "Z", 1, ButtonOptions { width: Sizing::Fill, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }))));
let a2: Vec<AuditIssue> = audit_frame(&small.rt.view.decl, &small.rt.laid, &small.rt.grid);
let mut saw_z2: bool = false;
for i in 0..a2.len() as u64 {
if a2[i as usize].rule == "zero_size_interactive" {
saw_z2 = true;
}
}
assert!(saw_z2);
Ok(())
});
}

pub(crate) fn test_has_overlap(issues: &Vec<AuditIssue>) -> bool {
for i in 0..issues.len() as u64 {
if issues[i as usize].rule == "sibling_overlap" {
return true;
}
}
false
}

pub(crate) fn test_lint_has_overlap(issues: &Vec<LayoutIssue>) -> bool {
for i in 0..issues.len() as u64 {
if issues[i as usize].message.contains("overlap") {
return true;
}
}
false
}

pub(crate) fn test_copy_geom(l: &mut Laid, dst: u64, src: u64) {
let r: heme_ui_tokens::Area = l.rect[src as usize];
let inn: heme_ui_tokens::Area = l.inner[src as usize];
l.rect[dst as usize] = r;
l.inner[dst as usize] = inn;
}

#[test]
fn r9_audit_frame_checks_scroll_siblings_and_stacked_scroll_overlay_children_using_wide_coords() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(30, 10);
// Scroll + Text overlap inside a Row is caught when Text is moved onto Scroll.
let _ = app.draw(|v| v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { width: Sizing::fixed(4), height: Sizing::fixed(1), focusable: true, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false }, |v| v.text("S", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.text("T", TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}));
let sc_n: u64 = app.rt.view.decl.find(Id::root().child("r").child("sc")) as u64;
let txt_n: u64 = app.rt.view.decl.next_sibling[sc_n as usize] as u64;
assert!(!test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
test_copy_geom(&mut app.rt.laid, txt_n, sc_n);
assert!(test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
assert!(test_lint_has_overlap(&lint_layout(&app.rt.view.decl, &app.rt.laid)));
// Stacked children inside Scroll: clean when distinct, flagged on overlap (even without updating pos_y).
let _ = app.draw(|v| v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, offset_y: 1, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.text("alpha", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("beta", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}));
let sroot: u64 = app.rt.view.decl.find(Id::root().child("sc")) as u64;
let a_n: u64 = app.rt.view.decl.first_child[sroot as usize] as u64;
let b_n: u64 = app.rt.view.decl.next_sibling[a_n as usize] as u64;
assert!(!test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
test_copy_geom(&mut app.rt.laid, b_n, a_n);
assert!(test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
assert!(test_lint_has_overlap(&lint_layout(&app.rt.view.decl, &app.rt.laid)));
// Wide scrolled coords past 65535 share clamped rect.y == 65535 without false positives,
// and still report overlap when their wide logical pos_y collides.
let _ = app.draw(|v| v.scroll("wide", Scroll { width: Sizing::Fill, height: Sizing::Fill, focusable: true, offset_y: 65535, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.spacer(Sizing::Fill, Sizing::fixed(65535));
v.text("one", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("two", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}));
let wroot: u64 = app.rt.view.decl.find(Id::root().child("wide")) as u64;
let wsp: u64 = app.rt.view.decl.first_child[wroot as usize] as u64;
let w1: u64 = app.rt.view.decl.next_sibling[wsp as usize] as u64;
let w2: u64 = app.rt.view.decl.next_sibling[w1 as usize] as u64;
assert!(app.rt.laid.rect[w1 as usize].y == 65535 && app.rt.laid.rect[w2 as usize].y == 65535);
assert!(app.rt.laid.pos_y[w1 as usize] == 65535 && app.rt.laid.pos_y[w2 as usize] == 65536);
assert!(!test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
assert!(!test_lint_has_overlap(&lint_layout(&app.rt.view.decl, &app.rt.laid)));
app.rt.laid.pos_y[w2 as usize] = 65535;
assert!(test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
// Stacked children inside Overlay: clean when distinct, flagged when forced to overlap.
let _ = app.draw(|v| v.overlay("ov", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(4), backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| {
v.text("top", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("bot", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}));
let oroot: u64 = app.rt.view.decl.find(Id::root().child("ov")) as u64;
let o1: u64 = app.rt.view.decl.first_child[oroot as usize] as u64;
let o2: u64 = app.rt.view.decl.next_sibling[o1 as usize] as u64;
assert!(!test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
test_copy_geom(&mut app.rt.laid, o2, o1);
assert!(test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
assert!(test_lint_has_overlap(&lint_layout(&app.rt.view.decl, &app.rt.laid)));
// Absolute Overlay child overlapping a sibling (in Row and in Overlay) and intentional Box layering stay allowed.
let _ = app.draw(|v| v.row_keyed("r", Box::fill(), |v| {
v.text("base", TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("abs", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| {
v.text("tip", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("nested_abs", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.text("top", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
});
v.box_keyed("layer", Box { width: Sizing::fixed(6), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("bg", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("fg", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
}));
assert!(!test_has_overlap(&audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid)));
assert!(!test_lint_has_overlap(&lint_layout(&app.rt.view.decl, &app.rt.laid)));
Ok(())
});
}

pub(crate) fn draw_backdrop_hover(v: &mut View<u32>, show_ov: bool) {
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x102030);
let hov: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x405060);
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row_keyed("row", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text(if v.scope_hovered() {
"HOV"
} else {
"IDLE"
}, TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
if show_ov {
v.overlay("ov", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(3), anchor: Anchor::Center, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("DLG", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}
});
}

#[test]
fn backdrop_overlay_clears_hovered_row_on_first_rendered_frame() {
rt::testing::check(|| {
let mut app: TestApp<u32> = TestApp::<u32>::new(40, 10);
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x102030);
let hov: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x405060);
let row_id: Id = Id::root().child("root").child("row");
let _ = app.draw(|v| draw_backdrop_hover(v, false));
let _ = app.rt.route_event(heme_terminal::Event::Mouse { kind: heme_terminal::MOUSE_MOVE, button: 0, col: 1, row: 0, mods: 0, sub_x: 128, sub_y: 128 });
assert!(app.rt.hovered_contains(row_id));
assert!(app.rt.is_dirty());
let _ = app.draw(|v| draw_backdrop_hover(v, false));
assert_eq!(app.rt.view.decl.style[app.rt.view.decl.find(row_id) as u64 as usize].bg, hov.raw());
assert!(app.contains("HOV"));
assert!(!app.contains("IDLE"));
assert!(!app.rt.is_dirty());
assert!((app.rt.view.decl.focus_flags[app.rt.view.decl.find(row_id) as u64 as usize] & FOCUS_HOVERED) != 0);
let fc: u64 = app.rt.frame_count;
let _ = app.draw(|v| draw_backdrop_hover(v, true));
assert_eq!(app.rt.frame_count, fc + 1);
assert_eq!(app.rt.view.decl.style[app.rt.view.decl.find(row_id) as u64 as usize].bg, base.raw());
assert!(app.contains("IDLE"));
assert!(!app.contains("HOV"));
assert!(app.contains("DLG"));
assert!(app.rt.hovered_id().is_none());
assert!(!app.rt.hovered_contains(row_id));
assert!(!app.rt.is_dirty());
assert_eq!((app.rt.view.decl.focus_flags[app.rt.view.decl.find(row_id) as u64 as usize] & FOCUS_HOVERED), 0);
let _ = app.draw(|v| draw_backdrop_hover(v, false));
assert_eq!(app.rt.view.decl.style[app.rt.view.decl.find(row_id) as u64 as usize].bg, hov.raw());
assert!(app.contains("HOV"));
assert!(app.rt.hovered_contains(row_id));
assert!(!app.rt.is_dirty());
Ok(())
});
}
