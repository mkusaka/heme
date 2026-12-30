//! `pkg/tui/spine_tests.blood`.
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
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum SpineMsg {
Quit,
Pick(u64),
}

#[derive(Clone, Debug)]
pub(crate) struct SpineState {
pub title: Str,
pub items: Vec<Str>,
pub selected: u64,
}

/// Example reusable container widget following the hybrid convention (`open_*` + `body(mut v)` + `end`).
#[inline]
pub(crate) fn spine_panel<Msg>(v: &mut View<Msg>, key: &str, heading: &str, body: impl FnOnce(&mut View<Msg>)) {
let tok: Group = v.open_col_keyed(key, Box { width: Sizing::Fill, border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, clip: false, focusable: false, selected: false });
v.text(heading, TextOptions { bold: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.divider(DividerOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single, axis: Axis::Horizontal });
body(v);
v.end(tok);
}

pub(crate) fn build_spine(s: &SpineState, v: &mut View<SpineMsg>) {
let th: Theme = v.theme();
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, gap: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
spine_panel(v, "main", &s.title, |v| {
v.row_keyed("bar", Box { width: Sizing::Fill, gap: 2, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.badge("LIVE", Style { background: th.accent.foreground, bold: true, foreground: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.button("quit", "Quit", SpineMsg::Quit, ButtonOptions { emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
});
let n: u64 = s.items.len() as u64;
for i in 0..n {
v.indexed(i, |v| {
let sel: bool = i == s.selected;
v.row_keyed("item", Box { width: Sizing::Fill, focusable: true, selected: sel, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false }, |v| v.text(&s.items[i as usize], TextOptions { foreground: if sel {
th.accent.foreground
} else {
th.text.foreground
}, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.on_click(SpineMsg::Pick(i));
});
}
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("status: ", Style { foreground: th.quiet.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("ready", Style { foreground: th.ok.foreground, bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
});
v.progress(ProgressOptions { permille: 450, foreground: th.ok.foreground, background: heme_ui_tokens::PackedColor::default(), track_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, attributes: 0 });
v.canvas("plot", CanvasOptions { height: Sizing::fixed(4), tag: 7, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, focusable: false });
});
v.finish_build();
}

pub(crate) fn rebuild_warm(s: &SpineState, v: &mut View<SpineMsg>, theme: &Theme) {
let _budget = AllocBudget::new(0);
for _frame in 0..100u64 {
v.reset(120, 40, 1000, Id::none(), Id::none(), theme);
build_spine(s, v);
}
}

#[test]
fn tui_spine_layout_sizes_and_palette() {
rt::testing::check(|| {
assert!(std::mem::size_of::<TuiStyle>() as u64 == 16 && std::mem::align_of::<TuiStyle>() as u64 == 4);
assert!(std::mem::size_of::<RichSpan>() as u64 == 16 && std::mem::align_of::<RichSpan>() as u64 == 4);
assert_eq!(std::mem::size_of::<Emphasis>() as u64, 1);
assert!((std::mem::size_of::<ButtonOptions>() as u64) <= 36);
assert!(matches!((ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }).emphasis, Emphasis::Secondary));
assert!(ButtonOptions { emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false } != (ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
assert!(std::mem::size_of::<Style>() as u64 == 16 && (std::mem::size_of::<Box>() as u64) <= 40);
assert!((std::mem::size_of::<Scroll>() as u64) <= 48 && (std::mem::size_of::<Overlay>() as u64) <= 48);
assert!((std::mem::size_of::<TextOptions>() as u64) <= 32 && (std::mem::size_of::<ButtonOptions>() as u64) <= 36);
assert!((std::mem::size_of::<DividerOptions>() as u64) <= 16 && (std::mem::size_of::<ProgressOptions>() as u64) <= 24);
assert!((std::mem::size_of::<CanvasOptions>() as u64) <= 24);
assert!((std::mem::size_of::<InputOptions>() as u64) <= 64 && (std::mem::size_of::<TextInputOptions>() as u64) <= 40);
let sb: Style = Style { foreground: heme_ui_tokens::PackedColor::hex(0x112233), bold: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, dim: false, italic: false, underline: false, reverse: false, strike: false };
let sm: Style = Style { foreground: heme_ui_tokens::PackedColor::hex(0x112233), attributes: heme_ui_tokens::ATTR_BOLD, background: heme_ui_tokens::PackedColor::default(), bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false };
assert!(sb == sm && rt::Hash::hash(&sb) == rt::Hash::hash(&sm));
assert!(sb.to_text() == (TextOptions { foreground: heme_ui_tokens::PackedColor::hex(0x112233), bold: true, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert!((TextOptions { foreground: heme_ui_tokens::PackedColor::hex(0x112233), italic: true, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, underline: false, reverse: false, strike: false, wrap: false }).to_style() == (Style { foreground: heme_ui_tokens::PackedColor::hex(0x112233), attributes: heme_ui_tokens::ATTR_ITALIC, background: heme_ui_tokens::PackedColor::default(), bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
assert!(Style::from_pen(InkPen { foreground: heme_ui_tokens::PackedColor::hex(0x112233), attributes: heme_ui_tokens::ATTR_DIM }) == (Style { foreground: heme_ui_tokens::PackedColor::hex(0x112233), dim: true, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, italic: false, underline: false, reverse: false, strike: false }));
assert!(ButtonOptions { bold: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false } == (ButtonOptions { attributes: heme_ui_tokens::ATTR_BOLD, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
assert!(InputOptions { underline: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false } == (InputOptions { attributes: heme_ui_tokens::ATTR_UNDERLINE, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, height: Sizing::Hug, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
assert!(TextInputOptions { strike: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, disabled: false } == (TextInputOptions { attributes: heme_ui_tokens::ATTR_STRIKE, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, height: Sizing::Hug, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }));
let base_box: Box = Box { width: Sizing::fixed(20), height: Sizing::Fill, gap: 2, background: heme_ui_tokens::PackedColor::hex(0x102030), border: Border::Rounded, padding: Insets::x(1), focusable: true, selected: true, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, clip: false };
assert!(base_box.to_scroll().to_box() == (Box { clip: true, ..base_box }));
assert!(base_box.to_overlay().to_box() == (Box { clip: true, ..base_box }));
let mono: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
assert!(mono.base.is_default() && mono.selected.is_default() && mono.text.foreground.is_default() && mono.accent.foreground.is_default());
assert!((mono.quiet.attributes & heme_ui_tokens::ATTR_DIM) != 0 && (mono.ok.attributes & heme_ui_tokens::ATTR_BOLD) != 0);
let tc: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
assert!(tc.base.raw() != 0 && tc.accent.foreground.raw() != 0 && tc.base != tc.raised);
Ok(())
});
}

#[test]
fn tui_spine_nested_inline_closures_and_zero_alloc_warm() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let items: Vec<Str> = vec![Str::lit("alpha item exceeding inline twenty three byte string threshold"), Str::lit("beta item exceeding inline twenty three byte string threshold"), Str::lit("gamma item exceeding inline twenty three byte string threshold")];
let s: SpineState = SpineState { title: Str::lit("Blood TUI Swarm Spine Verification"), items, selected: 1 };
let mut v: View<SpineMsg> = View::<SpineMsg>::new(64, 120, 40, &pal);
// Warm up once, then verify 100 consecutive rebuilds do zero heap allocations.
build_spine(&s, &mut v);
let first_nodes: u64 = v.decl.len();
assert!(first_nodes >= 16 && v.decl.spans.len() == 2 && v.decl.canvases.len() == 1);
assert_eq!(v.msgs.len() as u64, 4);
rebuild_warm(&s, &mut v, &pal);
assert!(v.decl.len() == first_nodes && v.decl.spans.len() == 2);
Ok(())
});
}

#[test]
fn r5_pack_insets_packs_full_0_255_range_without_sentinel_collision() {
rt::testing::check(|| {
let packed_max: u32 = pack_insets(Insets::all(255));
assert_eq!(packed_max, 0xffff_ffff);
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(4, 10, 4, &pal);
let bt: Group = v.open_box_keyed("b", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.end(bt);
v.finish_build();
v.decl.pad_sides[0] = packed_max;
let (pt, pr, pb, pl) = v.decl.node_pad_sides(0);
assert!(pt == 255 && pr == 255 && pb == 255 && pl == 255);
v.decl.pad_sides[0] = pack_insets(Insets { top: 255, right: 1, bottom: 2, left: 3 });
let (pt2, pr2, pb2, pl2) = v.decl.node_pad_sides(0);
assert!(pt2 == 255 && pr2 == 1 && pb2 == 2 && pl2 == 3);
Ok(())
});
}

#[test]
fn group_and_idscope_reject_stale_tokens_across_view_reset() {
rt::testing::check(|| {
{
rt::testing::expect_trap_msg("requires_violation", || {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(8, 20, 5, &pal);
let stale: Group = v.open_box_keyed("a", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.reset(20, 5, 1, Id::none(), Id::none(), &pal);
let fresh: Group = v.open_box_keyed("b", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.end(stale);
if v.open.is_empty() {
v.open.push(0);
v.ids.push(Id::root());
}
v.end(fresh);
assert!(false);
});
rt::testing::expect_trap_msg("requires_violation", || {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(8, 20, 5, &pal);
v.gen_ = 0xFFFF_FFFF_FFFF_FFFF;
let stale: Group = v.open_box_keyed("a", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.reset(20, 5, 2, Id::none(), Id::none(), &pal);
let fresh: Group = v.open_box_keyed("b", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.end(stale);
if v.open.is_empty() {
v.open.push(0);
v.ids.push(Id::root());
}
v.end(fresh);
assert!(false);
});
rt::testing::expect_trap_msg("requires_violation", || {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(8, 20, 5, &pal);
let stale: IdScope = v.push_index(0);
v.reset(20, 5, 1, Id::none(), Id::none(), &pal);
let fresh: IdScope = v.push_index(1);
v.pop_scope(stale);
if v.ids.len() == 1 {
v.ids.push(Id::root());
}
v.pop_scope(fresh);
assert!(false);
});
rt::testing::expect_trap_msg("requires_violation", || {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(8, 20, 5, &pal);
v.gen_ = 0xFFFF_FFFF_FFFF_FFFF;
let stale: IdScope = v.push_index(0);
v.reset(20, 5, 2, Id::none(), Id::none(), &pal);
let fresh: IdScope = v.push_index(1);
v.pop_scope(stale);
if v.ids.len() == 1 {
v.ids.push(Id::root());
}
v.pop_scope(fresh);
assert!(false);
});
}
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut vw: View<SpineMsg> = View::<SpineMsg>::new(8, 20, 5, &pal);
vw.gen_ = 0xFFFF_FFFF_FFFF_FFFF;
vw.reset(20, 5, 3, Id::none(), Id::none(), &pal);
assert_eq!(vw.gen_, 0);
let sc: IdScope = vw.push_index(7);
let bt: Group = vw.open_box_keyed("ok", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
vw.end(bt);
vw.pop_scope(sc);
vw.finish_build();
Ok(())
});
}

#[test]
fn decl_node_pad_sides_bounds_guard_and_decl_new_saturating_capacity() {
rt::testing::check(|| {
let empty: Decl = Decl::new(0);
let (et, er, eb, el) = empty.node_pad_sides(0);
assert!(et == 0 && er == 0 && eb == 0 && el == 0);
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(4, 10, 4, &pal);
let bt: Group = v.open_box_keyed("b", Box { padding: Insets::xy(2, 3), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
v.end(bt);
v.finish_build();
let (ot, or_, ob, ol) = v.decl.node_pad_sides(1);
assert!(ot == 0 && or_ == 0 && ob == 0 && ol == 0);
let (t0, r0, b0, l0) = v.decl.node_pad_sides(0);
assert!(t0 == 3 && r0 == 2 && b0 == 3 && l0 == 2);
v.decl.pad_sides.clear();
let (mt, mr, mb, ml) = v.decl.node_pad_sides(0);
assert!(mt == 0 && mr == 0 && mb == 0 && ml == 0);
{
let over_cap: u64 = u64::MAX / 32 + 1;
{
let rep: Result<(i32, Str), Errno> = match 'try_3: {
Ok(Ok(match rt::test::child_report(|| {
let _d: Decl = Decl::new(over_cap);
}) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match rep {
Ok((status, msg)) => {
let exited: bool = (status & 127) == 0;
let code: i32 = (status >> 8i32) & 255;
assert!(!exited && msg.contains("memory allocation of") && !msg.contains("attempt to"));
Ok(())
},
Err(_) => {
assert!(false);
Ok(())
},
}
}
}
});
}

pub(crate) fn spine_early_return_scopes(v: &mut View<SpineMsg>, alt: &Theme, bail: bool) {
v.with_theme(alt, |v| {
assert!(matches!(v.theme().mode, heme_ui_tokens::Theme::Light));
v.col_keyed("outer", Box::fill(), |v| v.row_keyed("inner", Box::row(1), |v| v.indexed(7, |v| v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("a", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
if bail {
return;
}
v.span("b", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
}))));
});
}

pub(crate) fn spine_warm_theme_frame(v: &mut View<SpineMsg>, dark: &Theme, light: &Theme, ph: &str, inp: &mut TextInputState) {
let _budget = AllocBudget::new(0);
v.reset(40, 10, 1, Id::none(), Id::none(), dark);
v.with_theme(light, |v| {
let th: Theme = v.theme();
v.text("hi", TextOptions { foreground: th.text.foreground, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
text_input(v, "q", inp, ph, TextInputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
});
v.finish_build();
}

#[test]
fn tui_spine_dream_api_color_insets_divider_and_defer() {
rt::testing::check(|| {
assert!(heme_ui_tokens::PackedColor::default().is_default() && heme_ui_tokens::PackedColor::default().raw() == 0);
let c_hex: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x11_22_33);
let c_rgb: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(0x11, 0x22, 0x33);
assert!(c_hex == c_rgb && !c_hex.is_default() && heme_ui_tokens::PackedColor::from_raw(c_hex.raw()) == c_hex);
assert!(heme_terminal::unpack_color(c_hex.raw()) == (heme_terminal::Color::Rgb { r: 0x11, g: 0x22, b: 0x33 }));
assert!(heme_terminal::unpack_color(heme_ui_tokens::PackedColor::palette(42).raw()) == heme_terminal::Color::Palette(42));
assert!(heme_terminal::unpack_color(heme_ui_tokens::PackedColor::ansi(5).raw()) == heme_terminal::Color::Ansi(5));
assert!(heme_ui_tokens::PackedColor::tint(heme_ui_tokens::PackedColor::rgb(0, 0, 0), heme_ui_tokens::PackedColor::rgb(200, 100, 50), 128) == heme_ui_tokens::PackedColor::rgb(100, 50, 25));
assert!(heme_ui_tokens::PackedColor::tint(c_hex, heme_ui_tokens::PackedColor::rgb(255, 255, 255), 0) == c_hex);
let dark: Theme = Theme::dark(ColorDepth::Truecolor);
let light: Theme = Theme::light(ColorDepth::Truecolor);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(16, 40, 10, &dark);
v.box_keyed("pad255", Box { padding: Insets { top: 255, right: 254, bottom: 255, left: 128 }, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.divider(DividerOptions { axis: Axis::Vertical, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::Single }));
spine_early_return_scopes(&mut v, &light, true);
assert!(matches!(v.theme().mode, heme_ui_tokens::Theme::Dark));
v.finish_build();
let (pt, pr, pb, pl) = v.decl.node_pad_sides(0);
assert!(pt == 255 && pr == 254 && pb == 255 && pl == 128);
assert!(matches!(v.decl.kind[1], NodeKind::DividerV));
assert_eq!(v.decl.aux_color[1], 0);
let mut ov_inp: TextInputState = TextInputState::single_line().with_text(Str::lit("abc"));
v.reset(40, 10, 2, Id::none(), Id::none(), &dark);
assert!(v.last_id().is_none());
text_input_themed(&mut v, "q", &mut ov_inp, "ph", TextInputOptions { foreground: c_hex, border: Border::Single, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
assert!(v.last_id() == v.child_id("q"));
assert_eq!(v.decl.style[0].fg, c_hex.raw());
assert_eq!(v.decl.style[0].bg, dark.sunken.raw());
let mut ph_inp: TextInputState = TextInputState::single_line();
text_input_themed(&mut v, "q2", &mut ph_inp, "ph", TextInputOptions { placeholder_color: c_hex, height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
assert!(v.last_id() == v.child_id("q2"));
assert_eq!(v.decl.style[1].fg, c_hex.raw());
v.finish_build();
let mut inp: TextInputState = TextInputState::single_line();
let ph: Str = Str::lit("Search...");
spine_warm_theme_frame(&mut v, &dark, &light, &ph, &mut inp);
spine_warm_theme_frame(&mut v, &dark, &light, &ph, &mut inp);
assert!(matches!(v.theme().mode, heme_ui_tokens::Theme::Dark));
// Warm > 23-byte non-static input text and placeholder before entering the zero-alloc budget.
let mut long_inp: TextInputState = TextInputState::single_line();
assert!(long_inp.insert("abcdefghijklmnopqrstuvwxyz012345"));
let long_ph: Str = rt::str_concat(&ph, " across workspace items");
assert!(long_ph.len() > 23);
v.reset(40, 10, 1, Id::none(), Id::none(), &dark);
v.with_theme(&light, |v| {
let th: Theme = v.theme();
v.text("hi", TextOptions { foreground: th.text.foreground, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
text_input(v, "q", &mut long_inp, &ph, TextInputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
text_input(v, "q2", &mut inp, &long_ph, TextInputOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, height: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
});
v.finish_build();
spine_warm_theme_frame(&mut v, &dark, &light, &ph, &mut long_inp);
spine_warm_theme_frame(&mut v, &dark, &light, &long_ph, &mut inp);
assert!(matches!(v.theme().mode, heme_ui_tokens::Theme::Dark));
Ok(())
});
}

#[test]
fn tui_spine_padded_button_confirm_defaults_and_scroll_align() {
rt::testing::check(|| {
let mut app: TestApp<SpineMsg> = TestApp::<SpineMsg>::new_mono(80, 24);
let root: Id = Id::root().child("root");
// 1. Padded button includes vertical padding so its label stays visible and focusable.
let _ = app.draw(|v| v.col_keyed("root", Box::fill(), |v| {
v.button("ok", "Go", SpineMsg::Quit, ButtonOptions { padding: Insets::all(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
rt::sure(panel(v, "pnl", "P", Box { width: Sizing::fixed(16), height: Sizing::fixed(4), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.text("x", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
rt::sure(modal(v, "mdl", "M", Overlay { width: Sizing::fixed(16), height: Sizing::fixed(5), backdrop: false, trap_focus: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.text("y", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
v.scroll("sc", Scroll { width: Sizing::fixed(20), height: Sizing::fixed(5), align: Align::End, justify: Justify::End, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, border: Border::None, focusable: false, selected: false }, |v| v.box_keyed("child", Box::fixed(4, 1), |_| {}));
v.overlay("ov", Overlay { width: Sizing::fixed(20), height: Sizing::fixed(5), align: Align::End, selected: true, backdrop: false, trap_focus: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false }, |v| v.box_keyed("oc", Box::fixed(4, 1), |_| {}));
}));
let Some(pi) = app.rt.find_node(root.child("pnl")) else {
assert!(false);
return Ok(());
};
let (ppt, ppr, ppb, ppl) = app.rt.view.decl.node_pad_sides(pi as u64);
assert!(ppt == 0 && ppr == 1 && ppb == 0 && ppl == 1);
let Some(mi) = app.rt.find_node(root.child("mdl")) else {
assert!(false);
return Ok(());
};
assert_eq!(app.rt.view.decl.style[mi as u64 as usize].border, BORDER_ROUNDED);
let (mpt, mpr, mpb, mpl) = app.rt.view.decl.node_pad_sides(mi as u64);
assert!(mpt == 0 && mpr == 1 && mpb == 0 && mpl == 1);
let Some(br) = app.rt.node_rect(root.child("ok")) else {
assert!(false);
return Ok(());
};
assert_eq!(br.h, 3);
assert!(app.contains("Go"));
let Some(bi) = app.rt.find_node(root.child("ok")) else {
assert!(false);
return Ok(());
};
assert!(!tui_node_is_collapsed(&app.rt.view.decl, &app.rt.laid, bi as u64));
let Some(sc_r) = app.rt.node_rect(root.child("sc")) else {
assert!(false);
return Ok(());
};
let Some(cr) = app.rt.node_rect(root.child("sc").child("child")) else {
assert!(false);
return Ok(());
};
assert!(cr.x == 16 && cr.y == sc_r.y + 4);
let Some(oi) = app.rt.find_node(root.child("ov")) else {
assert!(false);
return Ok(());
};
assert!((app.rt.view.decl.focus_flags[oi as u64 as usize] & FOCUS_SELECTED) != 0);
let Some(ov_r) = app.rt.node_rect(root.child("ov")) else {
assert!(false);
return Ok(());
};
let Some(ocr) = app.rt.node_rect(root.child("ov").child("oc")) else {
assert!(false);
return Ok(());
};
assert_eq!(ocr.x, ov_r.x + ov_r.w - 4);
// 2. confirm_dialog defaults to width 44 and sheds vertical padding/title when h is fixed(4).
let _ = app.draw(|v| v.col_keyed("root", Box::fill(), |v| confirm_dialog(v, "cdef", "Title", "Body", SpineMsg::Quit, SpineMsg::Quit, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug })));
let Some(dr) = app.rt.node_rect(root.child("cdef")) else {
assert!(false);
return Ok(());
};
assert_eq!(dr.w, 44);
let _ = app.draw(|v| v.col_keyed("root", Box::fill(), |v| confirm_dialog(v, "c4", "Title", "Body line one line two", SpineMsg::Quit, SpineMsg::Quit, &ConfirmOptions { height: Sizing::fixed(4), ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44) })));
let Some(dr4) = app.rt.node_rect(root.child("c4")) else {
assert!(false);
return Ok(());
};
assert_eq!(dr4.h, 4);
assert!(app.contains("OK") && app.contains("Cancel"));
// 3. confirm_dialog with percentage height sheds chrome against effective height, not viewport.
let _ = app.draw(|v| v.col_keyed("root", Box::fill(), |v| confirm_dialog(v, "cpct", "Title", "Body", SpineMsg::Quit, SpineMsg::Quit, &ConfirmOptions { height: Sizing::percent(17), ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44) })));
let Some(drp) = app.rt.node_rect(root.child("cpct")) else {
assert!(false);
return Ok(());
};
assert_eq!(drp.h, 4);
let Some(pi_p) = app.rt.find_node(root.child("cpct")) else {
assert!(false);
return Ok(());
};
let (ptp, _prp, pbp, _plp) = app.rt.view.decl.node_pad_sides(pi_p as u64);
assert!(ptp == 0 && pbp == 0 && app.rt.view.decl.style[pi_p as u64 as usize].gap == 0);
assert!(app.contains("OK") && app.contains("Cancel"));
let _ = app.draw(|v| v.col_keyed("root", Box::fill(), |v| confirm_dialog(v, "cpct3", "Title", "Body", SpineMsg::Quit, SpineMsg::Quit, &ConfirmOptions { height: Sizing::percent(13), ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44) })));
let Some(drp3) = app.rt.node_rect(root.child("cpct3")) else {
assert!(false);
return Ok(());
};
assert!(drp3.h == 3 && !app.contains("Title"));
assert!(app.contains("OK") && app.contains("Cancel"));
// 4. confirm_dialog with Sizing.Hug wraps tightly to content instead of filling the viewport.
let _ = app.draw(|v| v.col_keyed("root", Box::fill(), |v| confirm_dialog(v, "chug", "Hi", "Go?", SpineMsg::Quit, SpineMsg::Quit, &ConfirmOptions { width: Sizing::Hug, ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), height: Sizing::Hug })));
let Some(drh) = app.rt.node_rect(root.child("chug")) else {
assert!(false);
return Ok(());
};
assert!(drh.w < 30);
assert!(app.contains("OK") && app.contains("Cancel"));
Ok(())
});
}

pub(crate) fn spine_draw_cond(a: &mut TestApp<u32>, show: bool) {
let _ = a.draw(|v| v.col_keyed("root", Box::fill(), |v| {
if show {
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("banner", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}
v.button("ok", "OK", 10, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.row_keyed("frow", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| v.text("row", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}));
}

#[test]
fn tui_optional_layout_keys_are_transparent_and_preserve_scope_and_focus() {
rt::testing::check(|| {
// 1. Unkeyed row/col/box/open_row emit Id.none() and preserve scope_id().
let mut app: TestApp<u32> = TestApp::<u32>::new(30, 10);
let _ = app.draw(|v| {
let base: Id = v.scope_id();
assert!(base == Id::root());
v.col_keyed("root", Box::fill(), |v| {
let root_scope: Id = v.scope_id();
assert!(root_scope == Id::root().child("root"));
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.last_id().is_none());
assert!(v.scope_id() == root_scope);
v.col(Box { gap: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.last_id().is_none());
assert!(v.scope_id() == root_scope);
v.box_(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.last_id().is_none());
assert!(v.scope_id() == root_scope);
let g: Group = v.open_row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
assert!(v.last_id().is_none());
assert!(v.scope_id() == root_scope);
v.button("inner", "Go", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
assert!(v.last_id() == root_scope.child("inner"));
v.end(g);
assert!(v.last_id().is_none());
});
});
});
assert!(v.scope_id() == root_scope);
});
assert!(v.scope_id() == base);
});
assert!(matches!(app.rt.find_node(Id::root().child("root").child("inner")), Some(_)));
// 2. Conditional unkeyed wrapper before a keyed focusable target keeps Id and focus stable.
let mut fapp: TestApp<u32> = TestApp::<u32>::new(30, 8);
let want_btn: Id = Id::root().child("root").child("ok");
let want_row: Id = Id::root().child("root").child("frow");
spine_draw_cond(&mut fapp, false);
assert!(fapp.rt.focus.current == want_btn);
assert!(matches!(fapp.rt.find_node(want_btn), Some(_)));
assert!(matches!(fapp.rt.find_node(want_row), Some(_)));
// Tab to focusable keyed row, toggle banner on and off, and confirm focus stays.
let _ = fapp.press(heme_terminal::KEY_TAB, 0);
assert!(fapp.rt.focus.current == want_row);
spine_draw_cond(&mut fapp, true);
assert!(fapp.rt.focus.current == want_row);
assert!(matches!(fapp.rt.find_node(want_btn), Some(_)));
spine_draw_cond(&mut fapp, false);
assert!(fapp.rt.focus.current == want_row);
Ok(())
});
}

#[test]
fn tui_optional_layout_keys_click_hover_keyed_scope_and_audit_frame() {
rt::testing::check(|| {
// 1. on_click works on an unkeyed v.row, and hover_chain skips it while keeping its keyed ancestor.
let mut app: TestApp<u32> = TestApp::<u32>::new(30, 6);
let root_id: Id = Id::root().child("root");
let _ = app.draw(|v| v.col_keyed("root", Box::fill(), |v| v.row(Box { width: Sizing::fixed(12), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.on_click(42);
v.text("click-me", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
})));
match app.click(2, 0) {
Some(ix) => { assert_eq!(app.rt.view.msgs[ix as u64 as usize], 42); },
None => { assert!(false); },
}
let _ = app.rt.route_event(heme_terminal::Event::Mouse { kind: heme_terminal::MOUSE_MOVE, button: 0, col: 2, row: 0, mods: 0, sub_x: 128, sub_y: 128 });
assert_eq!(app.rt.hover_chain.len() as u64, 1);
assert!(app.rt.hovered_id() == root_id);
assert!(app.rt.hovered_contains(root_id));
// 2. Two unkeyed sibling rows with identical child keys trigger duplicate_id; v.keyed resolves it.
let mut dapp: TestApp<u32> = TestApp::<u32>::new(30, 8);
let _ = dapp.draw(|v| v.col(Box::fill(), |v| {
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("ok", "One", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("ok", "Two", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
}));
let dup_issues: Vec<AuditIssue> = audit_frame(&dapp.rt.view.decl, &dapp.rt.laid, &dapp.rt.grid);
let mut saw_dup: bool = false;
for i in 0u64..dup_issues.len() as u64 {
if dup_issues[i as usize].rule == "duplicate_id" {
saw_dup = true;
}
}
assert!(saw_dup);
let mut kapp: TestApp<u32> = TestApp::<u32>::new(30, 8);
let _ = kapp.draw(|v| {
let top: Id = v.scope_id();
v.col(Box::fill(), |v| {
v.keyed("a", |v| {
assert!(v.scope_id() == top.child("a"));
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("ok", "One", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
});
assert!(v.scope_id() == top);
v.keyed("b", |v| {
assert!(v.scope_id() == top.child("b"));
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("ok", "Two", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
});
assert!(v.scope_id() == top);
});
});
assert_eq!(audit_frame(&kapp.rt.view.decl, &kapp.rt.laid, &kapp.rt.grid).len() as u64, 0);
assert!(matches!(kapp.rt.find_node(Id::root().child("a").child("ok")), Some(_)));
assert!(matches!(kapp.rt.find_node(Id::root().child("b").child("ok")), Some(_)));
// 3. audit_frame flags unkeyed_focusable when a node has FOCUS_CAN without an Id.
let mut uapp: TestApp<u32> = TestApp::<u32>::new(20, 4);
let _ = uapp.draw(|v| v.row(Box { width: Sizing::fixed(6), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("x", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
uapp.rt.view.decl.focus_flags[0] = uapp.rt.view.decl.focus_flags[0] | FOCUS_CAN;
let u_issues: Vec<AuditIssue> = audit_frame(&uapp.rt.view.decl, &uapp.rt.laid, &uapp.rt.grid);
let mut saw_uf: bool = false;
for i in 0u64..u_issues.len() as u64 {
if u_issues[i as usize].rule == "unkeyed_focusable" {
saw_uf = true;
}
}
assert!(saw_uf);
Ok(())
});
}

#[test]
fn unkeyed_focusable_and_hover_background_containers_get_scoped_auto_ids() {
rt::testing::check(|| {
let base = heme_ui_tokens::PackedColor::hex(0x102030);
let hov = heme_ui_tokens::PackedColor::hex(0x405060);
// 1. Sibling unkeyed focusable/hover_background containers (including across sibling unkeyed
//    wrappers and nested inside one another) get distinct non-zero IDs, stay transparent to
//    descendant keys, and pass audit_frame cleanly.
let mut app = TestApp::<u32>::new(30, 8);
let mut id_a = Id::none();
let mut id_b = Id::none();
let mut id_outer = Id::none();
let mut id_inner = Id::none();
let _ = app.draw(|v| v.col(Box::fill(), |v| {
v.col(Box { width: Sizing::fixed(12), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row(Box { width: Sizing::fixed(12), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
id_a = v.last_id();
v.text("one", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}));
v.col(Box { width: Sizing::fixed(12), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
let g = v.open_box(Box { width: Sizing::fixed(12), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false });
id_b = v.last_id();
v.text("two", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.end(g);
});
v.row(Box { width: Sizing::fixed(12), height: Sizing::fixed(2), background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
id_outer = v.last_id();
v.row(Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
id_inner = v.last_id();
v.button("ok", "OK", 7, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
});
}));
assert!(!id_a.is_none());
assert!(!id_b.is_none());
assert!(!id_outer.is_none());
assert!(!id_inner.is_none());
assert!(id_a != id_b);
assert!(id_a != id_outer);
assert!(id_a != id_inner);
assert!(id_b != id_outer);
assert!(id_b != id_inner);
assert!(id_outer != id_inner);
assert!(id_a != Id::root().index(0));
assert!(id_a != Id::root().child("0"));
assert!(matches!(app.rt.find_node(Id::root().child("ok")), Some(_)));
assert_eq!(audit_frame(&app.rt.view.decl, &app.rt.laid, &app.rt.grid).len() as u64, 0);
assert!(app.rt.focus.current == id_a);
let _ = app.press(heme_terminal::KEY_TAB, 0);
assert!(app.rt.focus.current == id_b);
// 2. Hovering an unkeyed hover_background row resolves hover_background on redraw, and
//    scope_hovered() inside it still sees the enclosing keyed container.
let mut happ = TestApp::<u32>::new(20, 4);
let root_id = Id::root().child("root");
let mut row_id = Id::none();
let mut saw_scope_hov = false;
let _ = happ.draw(|v| v.col_keyed("root", Box::fill(), |v| v.row(Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
row_id = v.last_id();
saw_scope_hov = v.scope_hovered();
v.text("hi", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
})));
assert!(!saw_scope_hov);
assert_eq!(happ.rt.view.decl.style[happ.rt.view.decl.find(row_id) as u64 as usize].bg, base.raw());
let _ = happ.rt.route_event(heme_terminal::Event::Mouse { kind: heme_terminal::MOUSE_MOVE, button: 0, col: 1, row: 0, mods: 0, sub_x: 128, sub_y: 128 });
assert!(happ.rt.hovered_id() == row_id);
assert!(happ.rt.hovered_contains(root_id));
// Pure indexed scope whose 64-bit Id collides with auto_id(root_id, 0) must still report false.
let colliding_index: u64 = 0xe6c89e5e834b8c15;
assert!(root_id.index(colliding_index) == row_id);
let mut saw_pure_key_hov = true;
let mut saw_colliding_index_hov = true;
let _ = happ.draw(|v| v.col_keyed("root", Box::fill(), |v| {
v.row(Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
saw_scope_hov = v.scope_hovered();
v.indexed(colliding_index, |v| {
saw_colliding_index_hov = v.scope_hovered();
});
v.text("hi", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.keyed("pure", |v| v.row(Box { width: Sizing::fixed(10), height: Sizing::fixed(1), hover_background: hov, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
saw_pure_key_hov = v.scope_hovered();
}));
}));
assert!(saw_scope_hov);
assert!(!saw_pure_key_hov);
assert!(!saw_colliding_index_hov);
assert_eq!(happ.rt.view.decl.style[happ.rt.view.decl.find(row_id) as u64 as usize].bg, hov.raw());
// 3. Keyed/indexed scopes isolate ordinal counters; plain unkeyed wrappers do not consume an
//    ordinal, while toggling an earlier unkeyed interactive sibling in the same scope shifts
//    later ordinals (callers use *_keyed when stability across toggles is needed).
let pal = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v0 = View::<SpineMsg>::new(16, 20, 6, &pal);
let mut a0 = Id::none();
let mut b0 = Id::none();
let mut ix0 = Id::none();
let mut ix1 = Id::none();
let mut outer0 = Id::none();
v0.keyed("a", |v| v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
a0 = v.last_id();
}));
v0.keyed("b", |v| v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
b0 = v.last_id();
}));
v0.indexed(0, |v| v.row(Box { hover_background: hov, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
ix0 = v.last_id();
}));
v0.indexed(1, |v| v.row(Box { hover_background: hov, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
ix1 = v.last_id();
}));
v0.col_keyed("c", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |_| {}));
v0.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
outer0 = v.last_id();
});
v0.finish_build();
assert!(ix0 != ix1);
assert!(a0 != b0);
let mut v1 = View::<SpineMsg>::new(16, 20, 6, &pal);
let mut a1_extra = Id::none();
let mut a1_shifted = Id::none();
let mut b1 = Id::none();
let mut outer1 = Id::none();
v1.keyed("a", |v| {
v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
a1_extra = v.last_id();
});
v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
a1_shifted = v.last_id();
});
});
v1.keyed("b", |v| {
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
b1 = v.last_id();
});
});
v1.col_keyed("c", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |_| {});
v.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |_| {});
});
v1.row(Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
outer1 = v.last_id();
});
v1.finish_build();
assert!(a1_extra == a0);
assert!(a1_shifted != a0);
assert!(b1 == b0);
assert!(outer1 == outer0);
Ok(())
});
}

#[test]
fn out_of_order_group_idscope_traps() {
rt::testing::check(|| {
rt::testing::expect_trap_msg("requires_violation", || {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<SpineMsg> = View::<SpineMsg>::new(8, 20, 5, &pal);
let g: Group = v.open_col(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false });
let s: IdScope = v.push_key("x");
let before_end: u64 = v.ids.len() as u64;
v.end(g);
if (v.ids.len() as u64) < before_end {
v.ids.push(Id::root());
}
v.pop_scope(s);
assert!(false);
});
Ok(())
});
}

#[test]
fn view_trailing_block_wrappers_default_omitted_options() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v_def: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v_def.col(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("c", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_def.col_keyed("ck", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("ck", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_def.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("r", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_def.row_keyed("rk", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("rk", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_def.box_(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("b", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_def.box_(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_def.box_keyed("bk", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_def.scroll("sk", Scroll { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, scrollbar: true }, |v| v.text("s", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_def.overlay("ok", Overlay { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("o", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_def.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("hi", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v_def.row(Box { gap: 2, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_def.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_def.row_keyed("rk2", Box { gap: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_def.col(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("nested", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
v_def.scroll("sk2", Scroll { scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |_| {});
v_def.overlay("ok2", Overlay { trap_focus: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true }, |_| {});
v_def.rich(TextOptions { bold: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("b", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v_def.row_keyed("rkf", Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |_| {});
v_def.finish_build();
let mut v_exp: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v_exp.col(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("c", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_exp.col_keyed("ck", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("ck", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_exp.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("r", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_exp.row_keyed("rk", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("rk", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_exp.box_(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("b", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_exp.box_(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_exp.box_keyed("bk", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_exp.scroll("sk", Scroll { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, scrollbar: true }, |v| v.text("s", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_exp.overlay("ok", Overlay { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("o", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v_exp.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("hi", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v_exp.row(Box { gap: 2, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_exp.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_exp.row_keyed("rk2", Box { gap: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v_exp.col(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("nested", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
v_exp.scroll("sk2", Scroll { scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |_| {});
v_exp.overlay("ok2", Overlay { trap_focus: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true }, |_| {});
v_exp.rich(TextOptions { bold: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| v.span("b", Style { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
v_exp.row_keyed("rkf", Box { focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |_| {});
v_exp.finish_build();
let n: u64 = v_def.decl.len();
assert_eq!(n, v_exp.decl.len());
for i in 0u64..n {
assert!(v_def.decl.id[i as usize] == v_exp.decl.id[i as usize]);
assert!(v_def.decl.kind[i as usize] == v_exp.decl.kind[i as usize]);
assert_eq!(v_def.decl.parent[i as usize], v_exp.decl.parent[i as usize]);
assert_eq!(v_def.decl.first_child[i as usize], v_exp.decl.first_child[i as usize]);
assert_eq!(v_def.decl.last_child[i as usize], v_exp.decl.last_child[i as usize]);
assert_eq!(v_def.decl.next_sibling[i as usize], v_exp.decl.next_sibling[i as usize]);
assert!(v_def.decl.style[i as usize] == v_exp.decl.style[i as usize]);
assert!(v_def.decl.w[i as usize] == v_exp.decl.w[i as usize]);
assert!(v_def.decl.h[i as usize] == v_exp.decl.h[i as usize]);
assert_eq!(v_def.decl.min_w[i as usize], v_exp.decl.min_w[i as usize]);
assert_eq!(v_def.decl.max_w[i as usize], v_exp.decl.max_w[i as usize]);
assert_eq!(v_def.decl.min_h[i as usize], v_exp.decl.min_h[i as usize]);
assert_eq!(v_def.decl.max_h[i as usize], v_exp.decl.max_h[i as usize]);
assert_eq!(v_def.decl.text_off[i as usize], v_exp.decl.text_off[i as usize]);
assert_eq!(v_def.decl.text_len[i as usize], v_exp.decl.text_len[i as usize]);
assert_eq!(v_def.decl.span_off[i as usize], v_exp.decl.span_off[i as usize]);
assert_eq!(v_def.decl.span_len[i as usize], v_exp.decl.span_len[i as usize]);
assert_eq!(v_def.decl.aux_color[i as usize], v_exp.decl.aux_color[i as usize]);
assert_eq!(v_def.decl.slot[i as usize], v_exp.decl.slot[i as usize]);
assert_eq!(v_def.decl.pad_sides[i as usize], v_exp.decl.pad_sides[i as usize]);
assert_eq!(v_def.decl.focus_flags[i as usize], v_exp.decl.focus_flags[i as usize]);
assert_eq!(v_def.decl.msg_idx[i as usize], v_exp.decl.msg_idx[i as usize]);
assert_eq!(v_def.decl.hover_msg_idx[i as usize], v_exp.decl.hover_msg_idx[i as usize]);
}
assert_eq!(n, 27);
assert_eq!(&*v_def.decl.text, &*v_exp.decl.text);
assert_eq!(v_def.decl.scrolls.len() as u64, 2);
assert_eq!(v_def.decl.overlays.len() as u64, 2);
assert_eq!(v_def.decl.spans.len() as u64, 2);
assert_eq!(v_def.decl.span_attr.len() as u64, 2);
assert_eq!(v_def.decl.scrolls.len() as u64, v_exp.decl.scrolls.len() as u64);
assert_eq!(v_def.decl.overlays.len() as u64, v_exp.decl.overlays.len() as u64);
assert_eq!(v_def.decl.spans.len() as u64, v_exp.decl.spans.len() as u64);
assert_eq!(v_def.decl.span_attr.len() as u64, v_exp.decl.span_attr.len() as u64);
for i in 0u64..2 {
assert!(v_def.decl.scrolls[i as usize] == v_exp.decl.scrolls[i as usize]);
assert!(v_def.decl.overlays[i as usize] == v_exp.decl.overlays[i as usize]);
assert!(v_def.decl.spans[i as usize] == v_exp.decl.spans[i as usize]);
assert_eq!(v_def.decl.span_attr[i as usize], v_exp.decl.span_attr[i as usize]);
}
assert!(v_def.decl.scrolls[0].scrollbar);
assert!((v_def.decl.focus_flags[v_def.decl.overlays[0].node as u64 as usize] & FOCUS_TRAP) != 0);
assert_eq!(v_def.decl.max_w[0], 65535);
Ok(())
});
}

#[derive(Clone, Debug)]
pub(crate) struct SpineOwnedMsg {
pub label: Str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpineFail {
}

#[test]
fn tui_kit_container_defaults_and_once_move_forwarding() {
rt::testing::check(|| {
let pal = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v_def: View<SpineOwnedMsg> = View::<SpineOwnedMsg>::new(64, 40, 16, &pal);
rt::sure(panel(&mut v_def, "p", "T", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.text("a", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
rt::sure(card(&mut v_def, "c", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.text("b", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
rt::sure(modal(&mut v_def, "m", "M", Overlay { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| -> Result<_, std::convert::Infallible> { { v.text("c", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
v_def.finish_build();
let mut v_exp: View<SpineOwnedMsg> = View::<SpineOwnedMsg>::new(64, 40, 16, &pal);
rt::sure(panel(&mut v_exp, "p", "T", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.text("a", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
rt::sure(card(&mut v_exp, "c", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.text("b", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
rt::sure(modal(&mut v_exp, "m", "M", Overlay { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| -> Result<_, std::convert::Infallible> { { v.text("c", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }); Ok(()) } }));
v_exp.finish_build();
let n: u64 = v_def.decl.len();
assert_eq!(n, 10);
assert_eq!(n, v_exp.decl.len());
for i in 0u64..n {
assert!(v_def.decl.id[i as usize] == v_exp.decl.id[i as usize]);
assert!(v_def.decl.kind[i as usize] == v_exp.decl.kind[i as usize]);
assert_eq!(v_def.decl.parent[i as usize], v_exp.decl.parent[i as usize]);
assert_eq!(v_def.decl.first_child[i as usize], v_exp.decl.first_child[i as usize]);
assert_eq!(v_def.decl.last_child[i as usize], v_exp.decl.last_child[i as usize]);
assert_eq!(v_def.decl.next_sibling[i as usize], v_exp.decl.next_sibling[i as usize]);
assert!(v_def.decl.style[i as usize] == v_exp.decl.style[i as usize]);
assert!(v_def.decl.w[i as usize] == v_exp.decl.w[i as usize]);
assert!(v_def.decl.h[i as usize] == v_exp.decl.h[i as usize]);
assert_eq!(v_def.decl.min_w[i as usize], v_exp.decl.min_w[i as usize]);
assert_eq!(v_def.decl.max_w[i as usize], v_exp.decl.max_w[i as usize]);
assert_eq!(v_def.decl.min_h[i as usize], v_exp.decl.min_h[i as usize]);
assert_eq!(v_def.decl.max_h[i as usize], v_exp.decl.max_h[i as usize]);
assert_eq!(v_def.decl.text_off[i as usize], v_exp.decl.text_off[i as usize]);
assert_eq!(v_def.decl.text_len[i as usize], v_exp.decl.text_len[i as usize]);
assert_eq!(v_def.decl.span_off[i as usize], v_exp.decl.span_off[i as usize]);
assert_eq!(v_def.decl.span_len[i as usize], v_exp.decl.span_len[i as usize]);
assert_eq!(v_def.decl.aux_color[i as usize], v_exp.decl.aux_color[i as usize]);
assert_eq!(v_def.decl.slot[i as usize], v_exp.decl.slot[i as usize]);
assert_eq!(v_def.decl.pad_sides[i as usize], v_exp.decl.pad_sides[i as usize]);
assert_eq!(v_def.decl.focus_flags[i as usize], v_exp.decl.focus_flags[i as usize]);
assert_eq!(v_def.decl.msg_idx[i as usize], v_exp.decl.msg_idx[i as usize]);
assert_eq!(v_def.decl.hover_msg_idx[i as usize], v_exp.decl.hover_msg_idx[i as usize]);
}
assert_eq!(&*v_def.decl.text, &*v_exp.decl.text);
assert_eq!(v_def.decl.overlays.len() as u64, v_exp.decl.overlays.len() as u64);
for i in 0u64..v_def.decl.overlays.len() as u64 {
assert!(v_def.decl.overlays[i as usize] == v_exp.decl.overlays[i as usize]);
}
assert!((v_def.decl.focus_flags[v_def.decl.overlays[0].node as u64 as usize] & FOCUS_TRAP) != 0);
assert_eq!(v_def.decl.max_w[0], 65535);
let mut v_mv: View<SpineOwnedMsg> = View::<SpineOwnedMsg>::new(64, 40, 16, &pal);
let m_panel = SpineOwnedMsg { label: Str::lit("panel") };
rt::sure(panel(&mut v_mv, "mp", "P", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.button("bp", "P", m_panel, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }); Ok(()) } }));
let m_card = SpineOwnedMsg { label: Str::lit("card") };
rt::sure(card(&mut v_mv, "mc", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| -> Result<_, std::convert::Infallible> { { v.button("bc", "C", m_card, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }); Ok(()) } }));
let m_modal = SpineOwnedMsg { label: Str::lit("modal") };
rt::sure(modal(&mut v_mv, "mm", "M", Overlay { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| -> Result<_, std::convert::Infallible> { { v.button("bm", "M", m_modal, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }); Ok(()) } }));
let m_row = SpineOwnedMsg { label: Str::lit("row") };
rt::sure(table_row(&mut v_mv, 0, false, 1, |v| -> Result<_, std::convert::Infallible> { { v.button("br", "R", m_row, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }); Ok(()) } }));
v_mv.finish_build();
assert_eq!(v_mv.msgs.len() as u64, 4);
assert_eq!(&*v_mv.msgs[0].label, "panel");
assert_eq!(&*v_mv.msgs[1].label, "card");
assert_eq!(&*v_mv.msgs[2].label, "modal");
assert_eq!(&*v_mv.msgs[3].label, "row");
let mut vp: View<SpineOwnedMsg> = View::<SpineOwnedMsg>::new(64, 40, 16, &pal);
let f_panel: bool = match 'try_10: {
match panel(&mut vp, "fp", "T", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_v| -> Result<_, SpineFail> { Err(SpineFail {  }) }) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SpineFail {  }) => true, };
assert!(f_panel);
vp.finish_build();
let mut vc: View<SpineOwnedMsg> = View::<SpineOwnedMsg>::new(64, 40, 16, &pal);
let f_card: bool = match 'try_11: {
match card(&mut vc, "fc", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_v| -> Result<_, SpineFail> { Err(SpineFail {  }) }) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SpineFail {  }) => true, };
assert!(f_card);
vc.finish_build();
let mut vm: View<SpineOwnedMsg> = View::<SpineOwnedMsg>::new(64, 40, 16, &pal);
let f_modal: bool = match 'try_12: {
match modal(&mut vm, "fm", "M", Overlay { background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_v| -> Result<_, SpineFail> { Err(SpineFail {  }) }) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SpineFail {  }) => true, };
assert!(f_modal);
vm.finish_build();
let mut vr: View<SpineOwnedMsg> = View::<SpineOwnedMsg>::new(64, 40, 16, &pal);
let f_row: bool = match 'try_13: {
match table_row(&mut vr, 0, false, 1, |_v| -> Result<_, SpineFail> { Err(SpineFail {  }) }) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SpineFail {  }) => true, };
assert!(f_row);
vr.finish_build();
assert!(vr.scope_id() == Id::root());
Ok(())
});
}

#[test]
fn box_hover_background_resolves_on_keyed_hovered_containers() {
rt::testing::check(|| {
let pal = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let base: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x102030);
let hov: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(0x405060);
let r_id: Id = Id::root().child("r");
let mut v0: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v0.row_keyed("r", Box { background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v0.finish_build();
assert_eq!(v0.decl.style[v0.decl.find(r_id) as u64 as usize].bg, base.raw());
let mut v1: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v1.set_hover_state(&vec![r_id], 0, 0);
v1.row_keyed("r", Box { background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v1.finish_build();
assert_eq!(v1.decl.style[v1.decl.find(r_id) as u64 as usize].bg, hov.raw());
let mut v2: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v2.set_hover_state(&vec![r_id.child("c"), r_id], 0, 0);
v2.row_keyed("r", Box { background: base, hover_background: hov, border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v2.finish_build();
assert_eq!(v2.decl.style[v2.decl.find(r_id) as u64 as usize].bg, hov.raw());
let mut v3: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v3.set_hover_state(&vec![r_id], 0, 0);
v3.row_keyed("r", Box { background: base, hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
v3.finish_build();
assert_eq!(v3.decl.style[v3.decl.find(r_id) as u64 as usize].bg, base.raw());
Ok(())
});
}

#[test]
fn view_scope_hovered_tracks_innermost_keyed_container_and_skips_pure_key_scopes() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let r_id: Id = Id::root().child("r");
let mut v0: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
assert!(!v0.scope_hovered());
v0.finish_build();
let mut v1: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v1.set_hover_state(&vec![r_id], 0, 0);
v1.row_keyed("r", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
v.row(Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
});
});
v1.finish_build();
let mut v2: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v2.set_hover_state(&vec![r_id.child("c"), r_id], 0, 0);
v2.row_keyed("r", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
});
v2.finish_build();
let mut v3: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v3.set_hover_state(&vec![r_id], 0, 0);
v3.row_keyed("other", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(!v.scope_hovered());
});
v3.finish_build();
let mut v4: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
let k_id: Id = Id::root().child("k");
let k_c: Id = k_id.child("c");
v4.set_hover_state(&vec![k_c], 0, 0);
let ks: IdScope = v4.push_key("k");
assert!(!v4.scope_hovered());
v4.row_keyed("c", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
});
v4.pop_scope(ks);
v4.finish_build();
let mut v5: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
let i_c: Id = Id::root().index(0).child("c");
v5.set_hover_state(&vec![i_c], 0, 0);
let ix: IdScope = v5.push_index(0);
assert!(!v5.scope_hovered());
v5.row_keyed("c", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
});
v5.pop_scope(ix);
v5.finish_build();
let mut v6: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v6.set_hover_state(&vec![k_id], 0, 0);
v6.row_keyed("k", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
});
let ks6: IdScope = v6.push_key("k");
assert!(!v6.scope_hovered());
v6.pop_scope(ks6);
v6.finish_build();
let mut v6b: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
let root_id: Id = Id::root().child("root");
let rk_id: Id = root_id.child("k");
v6b.set_hover_state(&vec![rk_id, root_id], 0, 0);
v6b.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row_keyed("k", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
});
let ks: IdScope = v.push_key("k");
assert!(!v.scope_hovered());
v.pop_scope(ks);
assert!(v.scope_hovered());
});
v6b.finish_build();
let mut v7: View<SpineMsg> = View::<SpineMsg>::new(64, 40, 16, &pal);
v7.set_hover_state(&vec![r_id], 0, 0);
v7.row_keyed("r", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
assert!(v.scope_hovered());
let ks: IdScope = v.push_key("k");
assert!(!v.scope_hovered());
v.pop_scope(ks);
assert!(v.scope_hovered());
});
v7.finish_build();
Ok(())
});
}
