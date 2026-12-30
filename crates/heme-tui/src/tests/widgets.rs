//! `pkg/tui/widgets_tests.blood`.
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
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum WidgetTestMsg {
Ok,
Cancel,
Quit,
}

pub(crate) fn widget_test_screen(v: &mut View<WidgetTestMsg>, heading: &str, body_copy: &str, left: &str, right: &str, toast_msg: &str, dialog_prompt: &str) {
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| rt::sure(panel(v, "panel", heading, Box { width: Sizing::Fill, border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> {
rt::sure(card(v, "card", Box { width: Sizing::Fill, height: Sizing::fixed(6), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.text(body_copy, TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
status_bar(v, "status", left, right);
let hints: Vec<KeyHint> = vec![KeyHint { key: Str::lit("q"), label: Str::lit("quit") }, KeyHint { key: Str::lit("?"), label: Str::lit("help") }];
key_hints(v, "hints", &hints);
let items: Vec<TabItem> = vec![TabItem { label: Str::lit("One") }, TabItem { label: Str::lit("Two") }];
tabs(v, "tabs", &items, 1);
toast(v, "toast", ToastKind::Warn, toast_msg);
rt::sure(modal(v, "modal", heading, Overlay { width: Sizing::fixed(40), height: Sizing::fixed(8), border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| -> Result<_, std::convert::Infallible> { { v.text(body_copy, TextOptions { wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }); Ok(()) } }));
confirm_dialog(v, "confirm", heading, dialog_prompt, WidgetTestMsg::Ok, WidgetTestMsg::Cancel, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug });
Ok(())
})));
v.finish_build();
}

pub(crate) fn widget_count_kind(d: &Decl, kind: NodeKind) -> u64 {
let mut count: u64 = 0;
let n: u64 = d.len();
for i in 0..n {
if d.kind[i as usize] == kind {
count = count + 1;
}
}
count
}

pub(crate) fn widget_count_traps(d: &Decl) -> u64 {
let mut traps: u64 = 0;
let n: u64 = d.len();
for i in 0..n {
if (d.focus_flags[i as usize] & FOCUS_TRAP) != 0 {
traps = traps + 1;
}
}
traps
}

#[test]
fn tui_widgets_nested_screen_captures_outer_strs() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let mut v: View<WidgetTestMsg> = View::<WidgetTestMsg>::new(128, 100, 40, &pal);
let heading: Str = Str::lit("Blood TUI Swarm Widgets Verification Heading");
let body_copy: Str = Str::lit("Nested card body with captured outer string content for wrapping.");
let left: Str = Str::lit("ready");
let right: Str = Str::lit("12:00 UTC");
let toast_msg: Str = Str::lit("Disk usage above eighty percent threshold");
let dialog_prompt: Str = Str::lit("Permanently delete the selected workspace and all cached artifacts?");
widget_test_screen(&mut v, &heading, &body_copy, &left, &right, &toast_msg, &dialog_prompt);
assert!(v.decl.len() >= 28);
assert_eq!(widget_count_kind(&v.decl, NodeKind::Col), 3);
assert_eq!(widget_count_kind(&v.decl, NodeKind::Row), 5);
assert_eq!(widget_count_kind(&v.decl, NodeKind::Overlay), 2);
assert_eq!(widget_count_traps(&v.decl), 2);
assert_eq!(v.decl.spans.len() as u64, 6);
assert_eq!(v.msgs.len() as u64, 2);
// Heading and captured strings landed in the frame text buffer.
assert!(v.decl.text.contains(&*heading));
assert!(v.decl.text.contains(&*body_copy));
assert!(v.decl.text.contains(&*left));
assert!(v.decl.text.contains(&*right));
assert!(v.decl.text.contains(&*toast_msg));
assert!(v.decl.text.contains(&*dialog_prompt));
Ok(())
});
}

#[test]
fn tui_widgets_spinner_glyph_ascii_and_braille_cycles() {
rt::testing::check(|| {
assert_eq!(&*spinner_glyph(0, SpinnerStyle::Ascii), "|");
assert_eq!(&*spinner_glyph(1, SpinnerStyle::Ascii), "/");
assert_eq!(&*spinner_glyph(2, SpinnerStyle::Ascii), "-");
assert_eq!(&*spinner_glyph(3, SpinnerStyle::Ascii), "\\");
assert_eq!(&*spinner_glyph(4, SpinnerStyle::Ascii), "|");
assert_eq!(&*spinner_glyph(9, SpinnerStyle::Ascii), "/");
assert_eq!(&*spinner_glyph(0, SpinnerStyle::Braille), "⠋");
assert_eq!(&*spinner_glyph(1, SpinnerStyle::Braille), "⠙");
assert_eq!(&*spinner_glyph(2, SpinnerStyle::Braille), "⠹");
assert_eq!(&*spinner_glyph(3, SpinnerStyle::Braille), "⠸");
assert_eq!(&*spinner_glyph(4, SpinnerStyle::Braille), "⠼");
assert_eq!(&*spinner_glyph(5, SpinnerStyle::Braille), "⠴");
assert_eq!(&*spinner_glyph(6, SpinnerStyle::Braille), "⠦");
assert_eq!(&*spinner_glyph(7, SpinnerStyle::Braille), "⠧");
assert_eq!(&*spinner_glyph(8, SpinnerStyle::Braille), "⠇");
assert_eq!(&*spinner_glyph(9, SpinnerStyle::Braille), "⠏");
assert_eq!(&*spinner_glyph(10, SpinnerStyle::Braille), "⠋");
assert_eq!(&*spinner_glyph(13, SpinnerStyle::Braille), "⠸");
Ok(())
});
}

#[test]
fn tui_widgets_confirm_dialog_records_two_messages_and_trap_overlay() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<WidgetTestMsg> = View::<WidgetTestMsg>::new(32, 60, 20, &pal);
confirm_dialog(&mut v, "confirm", "Delete Workspace", "This cannot be undone.", WidgetTestMsg::Ok, WidgetTestMsg::Cancel, &ConfirmOptions { ok_label: Str::lit("Delete"), cancel_label: Str::lit("Keep"), width: Sizing::Fixed(44), height: Sizing::Hug });
v.finish_build();
assert!(v.decl.len() >= 6);
assert_eq!(widget_count_kind(&v.decl, NodeKind::Overlay), 1);
assert_eq!(widget_count_traps(&v.decl), 1);
assert_eq!(widget_count_kind(&v.decl, NodeKind::Button), 2);
assert_eq!(v.msgs.len() as u64, 2);
match v.msgs[0] {
WidgetTestMsg::Cancel => {},
_ => { assert!(false); },
}
match v.msgs[1] {
WidgetTestMsg::Ok => {},
_ => { assert!(false); },
}
assert!(v.decl.text.contains("Delete Workspace"));
assert!(v.decl.text.contains("This cannot be undone."));
assert!(v.decl.text.contains("Delete"));
assert!(v.decl.text.contains("Keep"));
Ok(())
});
}
