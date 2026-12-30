//! `pkg/tui/runtime_tests.blood`.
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
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_table::*;
#[allow(unused_imports)]
use crate::tests_vlist::*;
#[allow(unused_imports)]
use crate::tests_widgets::*;

pub(crate) fn test_caps(color: ColorDepth, glyphs: heme_terminal::Glyphs, forced: bool) -> heme_terminal::Caps {
heme_terminal::Caps { color, glyphs, glyph_override: forced, osc8: false, osc52: false, rep: false, bce: true, grapheme_clusters: false, mux: heme_terminal::Mux::None, kind: heme_terminal::Kind::Unknown, ver_major: 0, ver_minor: 0, ver_patch: 0, from_xtversion: false, remote: false, in_screen: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, kitty_keyboard: true, explicit_cursor_pos: false, mode_2027: 255, force_width: None, width_method: heme_ui_tokens::WidthMethod::Unicode, notify: heme_terminal::NotifyProto::None, force_truecolor: false, force_hyperlink: None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: heme_terminal::Support::Unknown, image_protocol: heme_terminal::ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: heme_terminal::SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: heme_terminal::NotifyProto::None }
}

pub(crate) fn draw_basic(v: &mut View<u32>) {
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row_keyed("line", Box { width: Sizing::Fill, gap: 1, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("Hello", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.button("ok", "OK", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
}

pub(crate) fn draw_two(v: &mut View<u32>) {
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
}

pub(crate) fn out_has<Msg>(rt: &Runtime<Msg>, needle: &str) -> bool {
let out = &rt.out[..];
let n: u64 = needle.len() as u64;
if n == 0 || (out.len() as u64) < n {
return false;
}
let limit: u64 = out.len() as u64 - n;
{
let mut i: u64 = 0;
loop {
if i > limit {
break false;
}
let same: bool = 'find_2: { for j in 0..n {
if out[(i + j) as usize] != needle.as_bytes()[j as usize] {
break 'find_2 false;
}
}
true
 };
if same {
break true;
}
{
i = i + 1;
continue;
};
}
}
}

#[test]
fn tui_runtime_headless_render_capture() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let cfg: RunConfig = RunConfig { title: Str::lit("Blood"), alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, init_cap: 256 };
let mut rt: Runtime<u32> = Runtime::<u32>::new(36, 6, heme_ui_tokens::Theme::Dark, &caps, &cfg);
let n: u64 = rt.render(1_000, |v| draw_basic(v));
assert!(n > 0);
assert!(!rt.is_dirty());
assert_eq!(rt.frame_count, 1);
let all: Str = rt.capture_text();
assert!(all.contains("Hello") && all.contains("OK"));
let row0: Str = rt.capture_row(0);
assert!(row0.contains("Hello") && !row0.ends_with(" "));
assert_eq!(&*rt.capture_row(99), "");
Ok(())
});
}

#[test]
fn tui_runtime_tab_focus_and_enter_dispatch() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(24, 6, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| draw_two(v));
let first: Id = rt.focus.current;
assert!(!first.is_none());
let tab_ev: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None };
let r0: Option<u32> = rt.route_event(tab_ev);
assert!(matches!(r0, None));
let second: Id = rt.focus.current;
assert!(!second.is_none() && second != first);
let _ = rt.route_event(tab_ev);
assert!(rt.focus.current == first);
let enter_ev: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None };
match rt.route_event(enter_ev) {
Some(ix) => {
assert_eq!(ix, 0);
assert_eq!(rt.view.msgs[ix as u64 as usize], 1);
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn tui_runtime_mono_ignores_truecolor_and_glyph_override_blocks_octant() {
rt::testing::check(|| {
let mono: heme_terminal::Caps = test_caps(ColorDepth::Mono, heme_terminal::Glyphs::Ascii, true);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &mono, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| draw_basic(v));
let _ = rt.route_event(heme_terminal::Event::Truecolor);
assert!(rt.caps.color == ColorDepth::Mono);
let _ = rt.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Kitty, major: 0, minor: 40, patch: 0 });
assert!(rt.caps.glyphs == heme_terminal::Glyphs::Ascii);
assert!(rt.grid.glyphs == heme_terminal::Glyphs::Ascii);
assert!(rt.enc.rep);
Ok(())
});
}

#[test]
fn tui_runtime_resize_updates_size_and_emits_diff() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let n0: u64 = rt.render(0, |v| draw_basic(v));
assert!(n0 > 0);
rt.resize(32, 8);
assert!(rt.cols == 32 && rt.rows == 8 && rt.is_dirty());
let n1: u64 = rt.render(1_000, |v| draw_basic(v));
assert!(n1 > 0);
assert!(rt.grid.cols == 32 && rt.grid.rows == 8);
Ok(())
});
}

#[test]
fn tui_runtime_set_title_emits_sanitized_osc2_once() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| draw_basic(v));
rt.set_title("A\nB");
assert!(rt.meta_dirty != 0 && rt.is_dirty());
let _ = rt.render(1_000, |v| draw_basic(v));
assert_eq!(rt.meta_dirty, 0);
assert!(out_has(&rt, "\u{1b}]2;A B\u{1b}\\"));
let _ = rt.render(2_000, |v| draw_basic(v));
assert!(!out_has(&rt, "\u{1b}]2;A B\u{1b}\\"));
// Progress and cursor-shape changes write only their own sequence without re-emitting title.
rt.set_progress(heme_terminal::ProgressState::Normal(50));
let _ = rt.render(3_000, |v| draw_basic(v));
assert!(out_has(&rt, "\u{1b}]9;4;1;50\u{1b}\\"));
assert!(!out_has(&rt, "\u{1b}]2;"));
rt.set_cursor_shape(heme_terminal::CursorShape::Bar);
let _ = rt.render(4_000, |v| draw_basic(v));
assert!(out_has(&rt, "\u{1b}[6 q"));
assert!(!out_has(&rt, "\u{1b}]2;"));
assert!(!out_has(&rt, "\u{1b}]9;4;"));
// Explicit empty title emits an OSC 2 reset.
rt.set_title("");
let _ = rt.render(5_000, |v| draw_basic(v));
assert!(out_has(&rt, "\u{1b}]2;\u{1b}\\"));
// Unchanged frame with no dirty metadata emits nothing.
let zero_len: u64 = rt.render(6_000, |v| draw_basic(v));
assert_eq!(zero_len, 0);
Ok(())
});
}

#[test]
fn tui_runtime_render_with_canvas_runs_after_paint() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let n: u64 = rt::sure(rt.render_with_canvas(0, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("BG", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })), |d: &Decl, _l: &Laid, g: &mut heme_terminal::Grid| -> Result<_, std::convert::Infallible> {
assert!(d.len() >= 1);
let _ = heme_terminal::put_str(g, 0, 0, "PLOT", heme_terminal::default_style());
Ok(())
}));
assert!(n > 0);
assert!(rt.capture_row(0).contains("PLOT"));
Ok(())
});
}

#[test]
fn tui_runtime_step_bytes_decodes_key() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(8);
rt.step_bytes(b"a", 1_000, &mut evs);
assert_eq!(evs.len() as u64, 1);
match evs[0] {
heme_terminal::Event::Key { code, mods, kind, .. } => {
assert!(code == 97 && mods == 0 && kind == heme_terminal::KEY_PRESS);
Ok(())
},
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn tui_runtime_inline_clamps_rows() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let cfg: RunConfig = RunConfig { alt_screen: false, inline_rows: 4, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 };
let mut rt: Runtime<u32> = Runtime::<u32>::new(24, 12, heme_ui_tokens::Theme::Dark, &caps, &cfg);
assert!(rt.rows == 4 && rt.cols == 24);
assert_eq!(rt.inline_rows, 4);
let n: u64 = rt.render(0, |v| draw_basic(v));
assert!(n > 0);
let cfg2: RunConfig = RunConfig { alt_screen: false, inline_rows: 4, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 };
let rt2: Runtime<u32> = Runtime::<u32>::new(24, 2, heme_ui_tokens::Theme::Dark, &caps, &cfg2);
assert_eq!(rt2.rows, 2);
Ok(())
});
}

pub(crate) fn mouse_ev(kind: u8, button: u8, col: u32, row: u32) -> heme_terminal::Event {
heme_terminal::Event::Mouse { kind, button, col, row, mods: 0, sub_x: 128, sub_y: 128 }
}

pub(crate) fn draw_hover_tree(v: &mut View<u32>) {
v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row_keyed("item_a", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.on_hover(101);
v.text("Alpha", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.row_keyed("item_b", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("Beta", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.on_hover(102);
});
}

#[test]
fn tui_runtime_hover_chain_on_hover_and_clearing() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(24, 6, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| draw_hover_tree(v));
let root_id: Id = Id::root().child("root");
let a_id: Id = root_id.child("item_a");
let b_id: Id = root_id.child("item_b");
assert!(rt.hovered_id().is_none());
assert!(!rt.hovered_contains(a_id));
assert!(rt.hit_chain_contains(1, 0, a_id));
assert!(rt.hit_chain_contains(1, 0, root_id));
assert!(!rt.hit_chain_contains(1, 0, b_id));
assert!(matches!(rt.hit_node_at(1, 0), Some(_)));
// Hovering unnamed Text("Alpha") enters item_a and keeps root in the ancestor chain.
match rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 1, 0)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 101); },
None => { assert!(false); },
}
assert!(rt.hovered_id() == a_id);
assert!(rt.hovered_contains(a_id) && rt.hovered_contains(root_id) && !rt.hovered_contains(b_id));
assert!(rt.is_dirty());
// Re-rendering syncs the full hover chain and pointer coords into View.
let _ = rt.render(1, |v| draw_hover_tree(v));
assert!(rt.view.is_hovered(root_id) && rt.view.is_hovered(a_id));
assert!(rt.view.is_hovered_exact(a_id) && !rt.view.is_hovered_exact(root_id));
assert!(rt.view.last_hovered());
assert!(rt.view.mouse_col() == 1 && rt.view.mouse_row() == 0);
let a_node: u32 = rt.view.decl.find(a_id);
let r_node: u32 = rt.view.decl.find(root_id);
assert!((rt.view.decl.focus_flags[a_node as u64 as usize] & FOCUS_HOVERED) != 0);
assert!((rt.view.decl.focus_flags[r_node as u64 as usize] & FOCUS_HOVERED) != 0);
assert!(!rt.is_dirty());
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 2, 0)), None));
assert!(!rt.is_dirty());
// Moving to item_b fires 102 once.
match rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 0, 1)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 102); },
None => { assert!(false); },
}
assert!(rt.hovered_id() == b_id);
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 3, 1)), None));
// FocusOut clears hover and resets mouse coords.
assert!(matches!(rt.route_event(heme_terminal::Event::Focus(false)), None));
assert!(rt.hovered_id().is_none() && !rt.hovered_contains(b_id));
assert!(rt.mouse_col == -1 && rt.mouse_row == -1);
assert!(rt.is_dirty());
let _ = rt.render(3, |v| draw_hover_tree(v));
assert!(rt.view.hovered().is_none());
// Re-entering item_a after clear fires 101 again; MOUSE_LEAVE clears it and marks dirty.
match rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 0, 0)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 101); },
None => { assert!(false); },
}
let _ = rt.render(4, |v| draw_hover_tree(v));
assert!(!rt.is_dirty());
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_LEAVE, 0, 0, 0)), None));
assert!(rt.hovered_id().is_none() && rt.is_dirty());
// clear_hover clears active hover and marks dirty.
let _ = rt.render(5, |v| draw_hover_tree(v));
let _ = rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 0, 0));
let _ = rt.render(6, |v| draw_hover_tree(v));
assert!(!rt.is_dirty());
rt.clear_hover();
assert!(rt.hovered_id().is_none() && rt.is_dirty());
Ok(())
});
}

#[test]
fn tui_runtime_backdrop_click_node_rect_and_set_palette() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(30, 12, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("behind", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.overlay("dlg", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(4), anchor: Anchor::TopCenter, offset_y: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
v.text("modal", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.on_backdrop_click(77);
});
// Non-backdrop toast above modal must not swallow modal backdrop outside clicks.
v.overlay("toast", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(1), anchor: Anchor::TopRight, offset_x: 1, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, trap_focus: true }, |v| v.text("ok", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}));
let root_id: Id = Id::root().child("root");
let dlg_id: Id = root_id.child("dlg");
match rt.node_rect(dlg_id) {
Some(r) => { assert!(r.x == 10 && r.y == 2 && r.w == 10 && r.h == 4); },
None => { assert!(false); },
}
assert!(matches!(rt.node_rect(Id::none()), None));
// Hovering inside overlay stops at overlay and does not hover root behind it.
let _ = rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 11, 2));
assert!(rt.hovered_contains(dlg_id) && !rt.hovered_contains(root_id));
// Clicking inside modal does not fire backdrop click; outside fires 77.
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 11, 2)), None));
match rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 77); },
None => { assert!(false); },
}
// Calling on_backdrop_click right after v.overlay also attaches cleanly.
let _ = rt.render(1, |v| {
v.overlay("dlg2", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: 10, offset_y: 5, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("x", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.on_backdrop_click(88);
});
match rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 88); },
None => { assert!(false); },
}
// A topmost backdrop overlay with no handler blocks an outside click from hitting one underneath.
let _ = rt.render(2, |v| {
v.overlay("bot", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: 10, offset_y: 5, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.on_backdrop_click(77));
v.overlay("top", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: 12, offset_y: 5, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
});
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0)), None));
// set_theme updates rt.theme and marks runtime dirty.
let _ = rt.render(2, |v| draw_basic(v));
assert!(!rt.is_dirty());
let custom: Theme = Theme::from(heme_ui_tokens::Theme::Light, ColorDepth::Truecolor);
let custom_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(12, 34, 56);
let pal2: Theme = Theme { sunken: custom.sunken, base: custom_bg, raised: custom.raised, overlay: custom.overlay, selected: custom.selected, text: custom.text, title: custom.title, quiet: custom.quiet, faint: custom.faint, accent: custom.accent, link: custom.link, ok: custom.ok, warn: custom.warn, danger: custom.danger, border: custom.border, border_focus: custom.border_focus, depth: custom.depth, mode: custom.mode };
rt.set_theme(&pal2);
assert!(rt.is_dirty() && rt.theme.base == custom_bg);
let _ = rt.render(3, |v| draw_basic(v));
assert!(rt.view.theme().base == custom_bg);
// paint_with_canvas paints without encoding; commit encodes once.
let before_fc: u64 = rt.frame_count;
rt::sure(rt.paint_with_canvas(4, |v| draw_basic(v), |_d, _l, _g| -> Result<_, std::convert::Infallible> { Ok(()) }));
assert!(!rt.is_dirty() && rt.frame_count == before_fc);
let _ = rt.commit();
assert_eq!(rt.frame_count, before_fc + 1);
Ok(())
});
}

#[derive(Clone, Debug)]
pub(crate) struct RawApp {
pub seen_a: bool,
pub pasted: Str,
pub msg_count: u64,
}

pub(crate) fn raw_draw(_s: &mut RawApp, v: &mut View<u8>) {
v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.input_box("inp", "", InputOptions { height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
}

pub(crate) fn raw_on(s: &mut RawApp, _msg: u8) -> Action {
s.msg_count += 1;
Action::Redraw
}

pub(crate) fn raw_on_event(s: &mut RawApp, ev: heme_terminal::Event, rx: &[u8]) -> Action {
match ev {
heme_terminal::Event::Key { code, mods, kind, .. } => {
if kind != heme_terminal::KEY_RELEASE && mods == 0 && code == 97 {
s.seen_a = true;
return Action::Redraw;
}
Action::None
},
heme_terminal::Event::Paste(span) => {
let off: u64 = span.off as u64;
let slen: u64 = span.len as u64;
if off <= rx.len() as u64 && slen <= rx.len() as u64 - off {
s.pasted = rt::text::from_utf8_lossy(&rx[off as usize..(off + slen) as usize]);
}
Action::Redraw
},
_ => Action::None,
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct OnceBtnApp {
pub disabled: bool,
pub presses: u64,
}

pub(crate) fn once_btn_draw(s: &mut OnceBtnApp, v: &mut View<u8>) {
v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("go", "Go", 1, ButtonOptions { disabled: s.disabled, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary }));
}

pub(crate) fn once_btn_on(s: &mut OnceBtnApp, _msg: u8) -> Action {
s.presses += 1;
s.disabled = true;
Action::Redraw
}

#[test]
fn tui_runtime_inline_default_collapsed_dialog_canvas_clip_and_app_dispatch() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, true);
// 1. Default inline height does not latch to clamped initial rows (0x0 -> inline_rows 12).
let mut rt_in: Runtime<u8> = Runtime::<u8>::new(0, 0, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt_in.rows == 1 && rt_in.inline_rows == 12);
rt_in.resize(80, 24);
assert_eq!(rt_in.rows, 12);
rt_in.resize(80, 5);
assert_eq!(rt_in.rows, 5);
// 2. Collapsed 1x1 confirm_dialog cannot focus or activate invisible buttons.
let mut rt_sm: Runtime<u8> = Runtime::<u8>::new(1, 1, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt_sm.render(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| confirm_dialog(v, "c", "T", "P", 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug })));
assert!(rt_sm.focus.current.is_none());
let tab_ev: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None };
let ent_ev: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None };
assert!(matches!(rt_sm.route_event(tab_ev), None));
assert!(rt_sm.focus.current.is_none());
assert!(matches!(rt_sm.route_event(ent_ev), None));
rt_sm.resize(40, 12);
let _ = rt_sm.render(2, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| confirm_dialog(v, "c", "T", "P", 1, 2, &ConfirmOptions { ok_label: Str::lit("OK"), cancel_label: Str::lit("Cancel"), width: Sizing::Fixed(44), height: Sizing::Hug })));
assert!(!rt_sm.focus.current.is_none());
assert!(matches!(rt_sm.route_event(ent_ev), Some(_)));
// 3. render_with_canvas brackets single-canvas drawing with its scrolled visible clip.
let mut rt_cv: Runtime<u8> = Runtime::<u8>::new(10, 3, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt::sure(rt_cv.render_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), focusable: true, offset_y: 1, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.canvas("c", CanvasOptions { height: Sizing::fixed(1), tag: 9, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, focusable: false });
});
v.text("SIB", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}), |_d, _l, g| -> Result<_, std::convert::Infallible> { { heme_terminal::fill_rect(g, heme_ui_tokens::Area::new(0, 0, 10, 3), rt::text::Char(88), heme_terminal::default_style()); Ok(()) } }));
assert_eq!(&*rt_cv.capture_row(0), "XXXXXXXXX█");
assert_eq!(&*rt_cv.capture_row(1), "SIB");
// 4. Raw input-only callbacks receive printable key, bracketed paste from borrowed rx, and exit on Ctrl-C.
let mut rt_raw: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut raw_app: RawApp = RawApp { seen_a: false, pasted: Str::new(), msg_count: 0 };
let _ = rt_raw.render(1, |v| raw_draw(&mut raw_app, v));
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(16);
rt_raw.step_bytes(b"a\x1b[200~hello\x1b[201~\x03", 2, &mut evs);
let did_quit: bool = dispatch_events(&mut rt_raw, &mut raw_app, &evs, 2, raw_draw, raw_on, raw_on_event);
assert!(raw_app.seen_a && raw_app.pasted == "hello" && did_quit);
// 5. Batched "\r\r" rebuilds dirty declaration so a self-disabling button fires only once.
let mut rt_btn: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut btn_app: OnceBtnApp = OnceBtnApp { disabled: false, presses: 0 };
let _ = rt_btn.render(1, |v| once_btn_draw(&mut btn_app, v));
evs.clear();
rt_btn.step_bytes(b"\r\r", 2, &mut evs);
let q2: bool = dispatch_events(&mut rt_btn, &mut btn_app, &evs, 2, once_btn_draw, once_btn_on, |_s, _ev, _rx| Action::None);
let btn_presses: u64 = btn_app.presses;
let btn_disabled: bool = btn_app.disabled;
assert!(!q2 && btn_presses == 1 && btn_disabled && rt_btn.is_dirty());
// 6. Overlay-owned canvas paints after its overlay background and under higher overlapping modals,
//    and a base-layer canvas stays beneath the lower overlay in both render_with_canvas and paint_with_canvas.
let mut rt_ov1: Runtime<u8> = Runtime::<u8>::new(8, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt::sure(rt_ov1.render_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.canvas("base", CanvasOptions { width: Sizing::fixed(6), height: Sizing::fixed(1), tag: 1, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.overlay("ov1", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.canvas("plot", CanvasOptions { tag: 2, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, height: Sizing::Fill, focusable: false }));
v.overlay("ov2", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}), |d, l, g| -> Result<_, std::convert::Infallible> { { paint_each_canvas(d, l, g, |slot, _vis, g| if slot.tag == 1 {
let _ = heme_terminal::put_str(g, 0, 0, "BBBBBB", heme_terminal::default_style());
} else if slot.tag == 2 {
let _ = heme_terminal::put_str(g, 0, 0, "PLOT", heme_terminal::default_style());
}); Ok(()) } }));
assert_eq!(&*rt_ov1.capture_row(0), "PLHIBB");
assert_eq!(rt_ov1.view.decl.canvases.len() as u64, 2);
let mut rt_ov2: Runtime<u8> = Runtime::<u8>::new(6, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt::sure(rt_ov2.paint_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.overlay("ov1", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.canvas("plot", CanvasOptions { tag: 2, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Fill, height: Sizing::Fill, focusable: false }));
v.overlay("ov2", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}), |_d, _l, g| -> Result<_, std::convert::Infallible> {
let _ = heme_terminal::put_str(g, 0, 0, "PLOT", heme_terminal::default_style());
Ok(())
}));
let _ = rt_ov2.commit();
assert_eq!(&*rt_ov2.capture_row(0), "PLHI");
// 7. Ctrl+Shift+C (CSI 99;6u) and Ctrl+Alt+C (CSI 99;7u) do not trigger default quit and leave
//    subsequent printable keys intact; raw ETX and plain Ctrl+C (CSI 99;5u) still quit.
let mut rt_cc: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut cc_app: RawApp = RawApp { seen_a: false, pasted: Str::new(), msg_count: 0 };
let _ = rt_cc.render(1, |v| raw_draw(&mut cc_app, v));
evs.clear();
rt_cc.step_bytes(b"\x1b[99;6u\x1b[99;7ua", 2, &mut evs);
let q_mod: bool = dispatch_events(&mut rt_cc, &mut cc_app, &evs, 2, raw_draw, raw_on, raw_on_event);
assert!(!q_mod && cc_app.seen_a);
evs.clear();
rt_cc.step_bytes(b"\x1b[99;5u", 3, &mut evs);
let mut cc_app2: RawApp = RawApp { seen_a: false, pasted: Str::new(), msg_count: 0 };
assert!(dispatch_events(&mut rt_cc, &mut cc_app2, &evs, 3, raw_draw, raw_on, raw_on_event));
evs.clear();
evs.push(heme_terminal::Event::Key { code: 3, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None });
let mut cc_app3: RawApp = RawApp { seen_a: false, pasted: Str::new(), msg_count: 0 };
assert!(dispatch_events(&mut rt_cc, &mut cc_app3, &evs, 4, raw_draw, raw_on, raw_on_event));
// 8. Two visible canvases in one overlay preserve the full tui.engine.Decl.canvases table and slot
//    slot indices inside after_paint for both render_with_canvas and paint_with_canvas.
let mut rt_two: Runtime<u8> = Runtime::<u8>::new(6, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt::sure(rt_two.render_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.row_keyed("rr", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.canvas("a", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 11, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.canvas("b", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 12, background: heme_ui_tokens::PackedColor::default(), focusable: false });
}))), |d, l, g| -> Result<_, std::convert::Infallible> {
assert_eq!(d.canvases.len() as u64, 2);
for si in 0u64..d.canvases.len() as u64 {
let nu: u64 = d.canvases[si as usize].node as u64;
assert_eq!(d.slot[nu as usize] as u64, si);
assert!(d.canvases[d.slot[nu as usize] as u64 as usize].id == d.canvases[si as usize].id);
}
paint_each_canvas(d, l, g, |slot, vis, g| if slot.tag == 11 {
let _ = heme_terminal::put_str(g, vis.x as u64, vis.y as u64, "AA", heme_terminal::default_style());
} else if slot.tag == 12 {
let _ = heme_terminal::put_str(g, vis.x as u64, vis.y as u64, "BB", heme_terminal::default_style());
});
Ok(())
}));
assert_eq!(&*rt_two.capture_row(0), "AABB");
let mut rt_two_p: Runtime<u8> = Runtime::<u8>::new(6, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt::sure(rt_two_p.paint_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.row_keyed("rr", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.canvas("a", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 11, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.canvas("b", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 12, background: heme_ui_tokens::PackedColor::default(), focusable: false });
}))), |d, l, g| -> Result<_, std::convert::Infallible> {
assert_eq!(d.canvases.len() as u64, 2);
for si in 0u64..d.canvases.len() as u64 {
let nu: u64 = d.canvases[si as usize].node as u64;
assert_eq!(d.slot[nu as usize] as u64, si);
}
paint_each_canvas(d, l, g, |slot, vis, g| if slot.tag == 11 {
let _ = heme_terminal::put_str(g, vis.x as u64, vis.y as u64, "CC", heme_terminal::default_style());
} else if slot.tag == 12 {
let _ = heme_terminal::put_str(g, vis.x as u64, vis.y as u64, "DD", heme_terminal::default_style());
});
Ok(())
}));
let _ = rt_two_p.commit();
assert_eq!(&*rt_two_p.capture_row(0), "CCDD");
// 9. Failing out of @inline render_with_canvas / paint_with_canvas via try/catch restores
//    active_canvas_slot, keeps decl.canvases intact, and pops the pushed scissor clip.
let mut rt_err: Runtime<u8> = Runtime::<u8>::new(8, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let caught_r: bool = match 'try_6: {
let _ = match rt_err.render_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), anchor: Anchor::Absolute, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.row_keyed("rr", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.canvas("a", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 21, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.canvas("b", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 22, background: heme_ui_tokens::PackedColor::default(), focusable: false });
}))), |_d, _l, _g| -> Result<_, NotFound> { Err(NotFound {  }) }) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(false)
} { Ok(v) => v, Err(NotFound {  }) => true, };
assert!(caught_r && rt_err.view.decl.canvases.len() == 2 && rt_err.view.decl.active_canvas_slot == NO_NODE);
assert!(matches!(canvas_area_by_tag(&rt_err.view.decl, &rt_err.laid, 21), Some(_)));
assert!(matches!(canvas_area_by_tag(&rt_err.view.decl, &rt_err.laid, 22), Some(_)));
let _ = heme_terminal::put_str(&mut rt_err.grid, 6, 1, "OK", heme_terminal::default_style());
assert_eq!(&*rt_err.capture_row(1), "      OK");
let mut rt_err_p: Runtime<u8> = Runtime::<u8>::new(8, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let caught_p: bool = match 'try_7: {
match rt_err_p.paint_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.canvas("a", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 23, background: heme_ui_tokens::PackedColor::default(), focusable: false })), |_d, _l, _g| -> Result<_, NotFound> { Err(NotFound {  }) }) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(false)
} { Ok(v) => v, Err(NotFound {  }) => true, };
assert!(caught_p && rt_err_p.view.decl.canvases.len() == 1 && rt_err_p.view.decl.active_canvas_slot == NO_NODE);
let _ = heme_terminal::put_str(&mut rt_err_p.grid, 6, 1, "OK", heme_terminal::default_style());
assert_eq!(&*rt_err_p.capture_row(1), "      OK");
Ok(())
});
}

#[test]
fn tui_runtime_width_method_propagates_to_layout_paint_and_input_caret() {
rt::testing::check(|| {
// Default Unicode: auto-width label with क्त gets 2 columns and actually renders (not dropped at width 1)
let kta: Str = Str::lit("\u{0915}\u{094D}\u{0924}");
let u_caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rtu: Runtime<u32> = Runtime::<u32>::new(16, 2, heme_ui_tokens::Theme::Dark, &u_caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rtu.render(0, |v| v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text(&kta, TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("!", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}));
assert_eq!(&*rtu.capture_row(0), "\u{0915}\u{094D}\u{0924}!");
assert!(heme_terminal::cell_width(&rtu.grid, 0, 0) == 2 && heme_terminal::cell_text(&rtu.grid, 2, 0) == "!");
// Wcwidth: ZWJ family emoji gets 6 columns in layout, paint, and focused input caret
let fam: Str = Str::lit("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}");
let wc_caps: heme_terminal::Caps = heme_terminal::caps_from_term_env(&heme_terminal::Env { term_name: Str::lit("alacritty"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(wc_caps.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let mut rtw: Runtime<u32> = Runtime::<u32>::new(20, 3, heme_ui_tokens::Theme::Dark, &wc_caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut inp: TextInputState = TextInputState::single_line().with_text(fam.clone());
let _ = rtw.render(0, |v| v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text(&fam, TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("!", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
text_input_themed(v, "ed", &mut inp, "", TextInputOptions { height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
}));
assert_eq!(&*heme_terminal::cell_text(&rtw.grid, 6, 0), "!");
let (cx, cy) = inp.cursor_coords();
assert!(cx == 6 && cy == 0);
assert!(rtw.grid.cursor_visible && rtw.grid.cursor_col == 6);
Ok(())
});
}

#[test]
fn tui_audit_frame_accepts_multi_continuation_3col_cluster_and_rejects_orphan() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(10, 1, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}X", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
let issues = audit_frame(&rt.view.decl, &rt.laid, &rt.grid);
for i in 0u64..issues.len() as u64 {
assert!(issues[i as usize].rule != "grid_orphan_cont" && issues[i as usize].rule != "grid_split_wide");
}
// An orphan continuation after a width-1 cell is still flagged
rt.grid.next_a[5] = 0;
let bad = audit_frame(&rt.view.decl, &rt.laid, &rt.grid);
let mut found: bool = false;
for i in 0u64..bad.len() as u64 {
if bad[i as usize].rule == "grid_orphan_cont" {
found = true;
}
}
assert!(found);
Ok(())
});
}

#[test]
fn tui_runtime_disabled_explicit_on_click_and_split_input_bytes() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(30, 6, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("dis", "Disabled", 1, ButtonOptions { disabled: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary });
v.on_click(99);
v.button("ok", "OK", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
let click_dis: heme_terminal::Event = heme_terminal::Event::Mouse { kind: heme_terminal::MOUSE_PRESS, button: 0, col: 1, row: 0, mods: 0, sub_x: 128, sub_y: 128 };
assert!(matches!(rt.route_event(click_dis), None));
// Split CSI arrow sequence and 3-byte UTF-8 across separate step_bytes calls.
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(8);
rt.step_bytes(&[0x1B, 0x5B], 10, &mut evs);
assert_eq!(evs.len() as u64, 0);
rt.step_bytes(&[0x41, 0xE4, 0xB8], 20, &mut evs);
let mut saw_up: bool = false;
for i in 0..evs.len() as u64 {
if let heme_terminal::Event::Key { code, .. } = evs[i as usize] {
if code == heme_terminal::KEY_UP {
saw_up = true;
}
}
}
assert!(saw_up);
rt.step_bytes(&[0xAD], 30, &mut evs);
let mut saw_cjk: bool = false;
for i in 0..evs.len() as u64 {
if let heme_terminal::Event::Key { code, .. } = evs[i as usize] {
if code == 0x4E2D {
saw_cjk = true;
}
}
}
assert!(saw_cjk);
Ok(())
});
}

pub(crate) fn count_substr(hay: &[u8], needle: &str) -> u64 {
let n: u64 = needle.len() as u64;
if n == 0 || (hay.len() as u64) < n {
return 0;
}
let mut cnt: u64 = 0;
let mut i: u64 = 0;
while i + n <= hay.len() as u64 {
let mut ok: bool = true;
for j in 0..n {
if hay[(i + j) as usize] != needle.as_bytes()[j as usize] {
ok = false;
break;
}
}
if ok {
cnt += 1;
i += n;
} else {
i += 1;
}
}
cnt
}

pub(crate) fn pty_poll(fd: i32, timeout_ms: i32) -> i32 {
loop {
let rc: i32 = rt::os::term_poll(fd, rt::os::POLLIN, timeout_ms);
if rc != -libc::EINTR {
break rc;
}
}
}

pub(crate) fn pty_expect(fd: i32, want: &[u8]) -> bool {
let mut chunk: [u8; 256] = [0u8; 256];
{
let mut at: u64 = 0;
loop {
if at == want.len() as u64 {
break pty_poll(fd, 0) == 0;
}
if pty_poll(fd, 1000) != 1 {
break false;
}
let n: i64 = match rt::host::os::libc::read(fd, &mut chunk) { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
-2
} else {
-1
}, };
if n == -2 {
continue;
}
if n <= 0 || n as u64 > want.len() as u64 - at {
break false;
}
let end: u64 = at + n as u64;
if !(&chunk[..n as u64 as usize] == &want[at as usize..end as usize]) {
break false;
}
{
at = end;
continue;
};
}
}
}

pub(crate) fn drain_fd(fd: i32) -> Bytes {
let mut acc: Bytes = Bytes::with_capacity(256);
let mut buf: [u8; 512] = [0u8; 512];
loop {
if pty_poll(fd, 0) <= 0 {
break;
}
let n: i64 = match rt::host::os::libc::read(fd, &mut buf) { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
-2
} else {
0
}, };
if n == -2 {
continue;
}
if n <= 0 {
break;
}
rt::push_bytes(&mut acc, &buf[..n as u64 as usize]);
}
acc
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LoopApp {
pub draws: u64,
pub msgs: u64,
pub saw_x: bool,
pub quit_on_msg: bool,
}

pub(crate) fn loop_draw(s: &mut LoopApp, v: &mut View<u8>) {
v.text(&rt::text(&[&"R2:", &s.msgs]), TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
}

pub(crate) fn loop_on(s: &mut LoopApp, msg: u8) -> Action {
s.msgs += msg as u64;
if s.quit_on_msg {
Action::Quit
} else {
Action::Redraw
}
}

pub(crate) fn loop_on_event(s: &mut LoopApp, ev: heme_terminal::Event, _rx: &[u8]) -> Action {
if let heme_terminal::Event::Key { code, .. } = ev {
if code == b'x' as u32 {
s.saw_x = true;
return Action::Redraw;
}
if code == b'q' as u32 {
return Action::Quit;
}
}
Action::None
}

#[test]
fn r2_termversion_bce_custom_palette_hover_focus_sync_redraw_inline_cap_and_host_flush_poll_run() {
rt::testing::check(|| {
// #5: BCE disabled on Screen TermVersion even when color/width/explicit_pos already match.
let mut c5: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
c5.color = ColorDepth::C256;
c5.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
c5.explicit_cursor_pos = true;
c5.bce = true;
let mut rt5: Runtime<u8> = Runtime::<u8>::new(10, 2, heme_ui_tokens::Theme::Dark, &c5, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt5.enc.bce = true;
let _ = rt5.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(!rt5.enc.bce);
// #6: custom palette preserved on same-depth glyph-only TermVersion change.
let mut c6: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
c6.color = ColorDepth::Truecolor;
c6.glyphs = heme_terminal::Glyphs::Ascii;
c6.glyph_override = false;
let mut rt6: Runtime<u8> = Runtime::<u8>::new(10, 2, heme_ui_tokens::Theme::Dark, &c6, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut custom_pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
custom_pal.base = heme_ui_tokens::PackedColor::rgb(12, 34, 56);
rt6.set_theme(&custom_pal);
let _ = rt6.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Kitty, major: 0, minor: 40, patch: 0 });
assert!(rt6.theme.base == heme_ui_tokens::PackedColor::rgb(12, 34, 56));
// #7 & #8: initial auto-focus updates View.focused and redraws once; stationary hover removal clears state.
let mut rt7: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let id_r: Id = Id::root().child("r");
let id_a: Id = id_r.child("a");
let id_b: Id = id_r.child("b");
let _ = rt7.render(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
let lbl: Str = if v.is_focused(id_a) {
Str::lit("FOC")
} else {
Str::lit("NO")
};
v.button("a", &lbl, 1, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.on_hover(10);
}));
assert!(rt7.view.focused == id_a);
assert_eq!(&*heme_terminal::cell_text(&rt7.grid, 0, 0), "F");
let hm: Option<u32> = rt7.route_event(heme_terminal::Event::Mouse { kind: heme_terminal::MOUSE_MOVE, button: 0, col: 1, row: 0, mods: 0, sub_x: 128, sub_y: 128 });
assert!(matches!(hm, Some(_)) && rt7.focus.hovered == id_a && !rt7.last_hover_msg_id.is_none());
// Remove button a while pointer stays stationary at (1, 0): hover clears on same frame.
let _ = rt7.render(2, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text("empty", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false })));
assert!(rt7.focus.hovered == id_r && rt7.hover_chain.len() == 1 && rt7.last_hover_msg_id.is_none());
// Empty frame under stationary pointer clears hover_chain and focus.hovered.
let _ = rt7.render(3, |_v| {});
assert!(rt7.focus.hovered.is_none() && rt7.hover_chain.is_empty() && rt7.last_hover_msg_id.is_none());
// Replace with button b at (1, 0): hover updates to b and last_hover_msg_id resets.
let _ = rt7.render(4, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("b", "B", 2, ButtonOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.on_hover(20);
}));
assert!(rt7.focus.hovered == id_b && rt7.last_hover_msg_id.is_none());
let hm2: Option<u32> = rt7.route_event(heme_terminal::Event::Mouse { kind: heme_terminal::MOUSE_MOVE, button: 0, col: 1, row: 0, mods: 0, sub_x: 128, sub_y: 128 });
assert!(matches!(hm2, Some(_)));
// #12: shared inline_rows default and MAX_TERM_ROWS clamp.
assert_eq!(resolve_inline_rows(&RunConfig { alt_screen: true, inline_rows: 600, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 }), 0);
assert_eq!(resolve_inline_rows(&RunConfig { alt_screen: false, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 }), 12);
assert_eq!(resolve_inline_rows(&RunConfig { alt_screen: false, inline_rows: 600, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 }), heme_terminal::MAX_TERM_ROWS as u16);
let rt12: Runtime<u8> = Runtime::<u8>::new(80, 600, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: false, inline_rows: 600, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert_eq!(rt12.inline_rows, heme_terminal::MAX_TERM_ROWS as u16);
// #9 & #14: pipe-backed flush (DECSCUSR once + CSI 0 q teardown), poll_host (short scratch + deadline), run_with_host.
{
let ok: bool = {
let _layer_26 = rt::sys::env::Empty::provide();

let mut inp: PipePair = PipePair { read: -1, write: -1 };
let mut outp: PipePair = PipePair { read: -1, write: -1 };
let p1: bool = match 'try_17: {
let _ = match rt::host::sys::proc_sys::pipe(&mut inp) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let p2: bool = p1 && (match 'try_18: {
let _ = match rt::host::sys::proc_sys::pipe(&mut outp) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let reg: bool = p2 && (match 'try_19: {
let _ = match rt::os::exit_cleanup::register(outp.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if reg {
let mut h: heme_terminal::Host = heme_terminal::Host::from_fds(inp.read, outp.write);
let wch: heme_terminal::WakeChannel = heme_terminal::WakeChannel::open();
let mut rth: Runtime<u8> = Runtime::<u8>::new(12, 2, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rth.set_cursor_shape(heme_terminal::CursorShape::Bar);
let _ = rth.render(1, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let headless_has: bool = out_has(&rth, "\u{1b}[6 q");
let flushed: bool = rth.flush(&mut h);
let wrote1: Bytes = drain_fd(outp.read);
let one_bar: bool = count_substr(&wrote1, "\u{1b}[6 q") == 1;
// poll_host deadline timeout returns 0, then 4-byte short scratch fallback reads "Z".
let now0: u64 = h.now();
let mut tiny: [u8; 4] = [0u8; 4];
let to_rc: i32 = rth.poll_host(&mut h, &wch, now0 + 1_000_000, &mut tiny);
let _ = match 'try_20: {
match rt::host::os::libc::write(inp.write, b"Z") { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(0i64)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let in_rc: i32 = rth.poll_host(&mut h, &wch, now0 + 200_000_000, &mut tiny);
let got_z: bool = rth.rx.len() >= 1 && rth.rx[rth.rx.len() - 1] == b'Z';
// run_with_host handles prequeued msg + wake + input 'x' + 'q' and closes cleanly.
let rx_ch: Channel<u8> = rt::Channel::<u8>::new(8);
let _ = rx_ch.try_send(3);
let _ = wch.waker().wake();
let _ = match 'try_21: {
match rt::host::os::libc::write(inp.write, b"xq") { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(0i64)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let mut app: LoopApp = LoopApp { draws: 0, msgs: 0, saw_x: false, quit_on_msg: false };
rth.pending_inline_rows = 3;
rth.out_inline_rows = 2;
rth.out_written_from = 1;
rth.out_flushed = false;
let rc: i32 = run_with_host(&mut rth, &mut app, h, &RunConfig { tick_ms: 5, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, title: Str::new(), init_cap: 256 }, &wch, &rx_ch, loop_draw, loop_on, loop_on_event);
assert!(rth.out_flushed && rth.pending_inline_rows == 0 && rth.out_inline_rows == 0 && rth.out_written_from == 0);
// Non-TTY early exit takes `if !h.is_tty()` before render/flush and clears all flush state.
let h_nt: heme_terminal::Host = heme_terminal::host_open_fds(-1, -1, heme_terminal::HostOptions { mouse: true, kitty: true, probes: true, inline: 0 });
let nt_inactive: bool = !h_nt.is_tty();
let nt_st: i32 = h_nt.status();
let mut rth_nt: Runtime<u8> = Runtime::<u8>::new(12, 2, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rth_nt.pending_inline_rows = 5;
rth_nt.out_inline_rows = 4;
rth_nt.out_written_from = 2;
rth_nt.out_cursor_end = 7;
rth_nt.out_has_progress = true;
rth_nt.out_meta_mask = META_CURSOR;
rth_nt.out_flushed = false;
let mut app_nt: LoopApp = LoopApp { draws: 0, msgs: 0, saw_x: false, quit_on_msg: false };
let rc_nt: i32 = run_with_host(&mut rth_nt, &mut app_nt, h_nt, &RunConfig { tick_ms: 5, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, title: Str::new(), init_cap: 256 }, &wch, &rx_ch, loop_draw, loop_on, loop_on_event);
assert!(nt_inactive && nt_st != 0 && rc_nt == nt_st && rth_nt.frame_count == 0 && rth_nt.cols == 12);
assert!(rth_nt.out_flushed && rth_nt.pending_inline_rows == 0 && rth_nt.out_inline_rows == 0 && rth_nt.out_written_from == 0 && rth_nt.out_cursor_end == 0 && !rth_nt.out_has_progress && rth_nt.out_meta_mask == 0);
// Prequeued Action.Quit breaks before render/flush and still clears all flush state on exit.
let _ = rx_ch.try_send(1);
let h_q: heme_terminal::Host = heme_terminal::Host::from_fds(-1, -1);
let mut rth_q: Runtime<u8> = Runtime::<u8>::new(12, 2, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rth_q.pending_inline_rows = 6;
rth_q.out_inline_rows = 3;
rth_q.out_written_from = 4;
rth_q.out_cursor_end = 9;
rth_q.out_has_progress = true;
rth_q.out_meta_mask = META_CURSOR;
rth_q.out_flushed = false;
let mut app_q: LoopApp = LoopApp { draws: 0, msgs: 0, saw_x: false, quit_on_msg: true };
let rc_q: i32 = run_with_host(&mut rth_q, &mut app_q, h_q, &RunConfig { tick_ms: 5, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, title: Str::new(), init_cap: 256 }, &wch, &rx_ch, loop_draw, loop_on, loop_on_event);
assert!(rc_q == 0 && rth_q.frame_count == 0 && app_q.msgs == 1);
assert!(rth_q.out_flushed && rth_q.pending_inline_rows == 0 && rth_q.out_inline_rows == 0 && rth_q.out_written_from == 0 && rth_q.out_cursor_end == 0 && !rth_q.out_has_progress && rth_q.out_meta_mask == 0);
let _ = rt::Channel::into_vec(rx_ch);
heme_terminal::WakeChannel::close(wch);
let wrote2: Bytes = drain_fd(outp.read);
let has_reset: bool = count_substr(&wrote2, "\u{1b}[0 q") == 1;
assert!(headless_has);
assert!(flushed);
assert!(one_bar);
assert_eq!(to_rc, 0);
assert!((in_rc & heme_terminal::WAIT_INPUT) != 0);
assert!(got_z);
assert_eq!(rc, 0);
assert_eq!(app.msgs, 3);
assert!(app.saw_x);
assert!(has_reset);
true
} else {
false
};
if inp.read >= 0 {
let _ = match 'try_22: {
match rt::os::close(rt::os::from_raw(inp.read)) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if inp.write >= 0 {
let _ = match 'try_23: {
match rt::os::close(rt::os::from_raw(inp.write)) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.read >= 0 {
let _ = match 'try_24: {
match rt::os::close(rt::os::from_raw(outp.read)) { Ok(v) => v, Err(e) => break 'try_24 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.write >= 0 {
let _ = match 'try_25: {
match rt::os::close(rt::os::from_raw(outp.write)) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r3_testapp_draw_matches_runtime_render_first_frame_focus_trap_reorder_restores_saved_focus_tfoc_step_empty_returns_true() {
rt::testing::check(|| {
let caps_k: heme_terminal::Caps = heme_terminal::Caps { color: ColorDepth::Truecolor, glyphs: heme_terminal::Glyphs::Octant, glyph_override: false, kitty_keyboard: true, osc8: false, osc52: false, rep: false, bce: true, grapheme_clusters: false, mux: heme_terminal::Mux::None, kind: heme_terminal::Kind::Unknown, ver_major: 0, ver_minor: 0, ver_patch: 0, from_xtversion: false, remote: false, in_screen: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, explicit_cursor_pos: false, mode_2027: 255, force_width: None, width_method: heme_ui_tokens::WidthMethod::Unicode, notify: heme_terminal::NotifyProto::None, force_truecolor: false, force_hyperlink: None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: heme_terminal::Support::Unknown, image_protocol: heme_terminal::ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: heme_terminal::SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: heme_terminal::NotifyProto::None };
assert_eq!(Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps_k, &RunConfig { alt_screen: true, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 }).modes.kitty, 31);
assert_eq!(Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps_k, &RunConfig { alt_screen: false, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 }).modes.kitty, 7);
assert_eq!(Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps_k, &RunConfig { alt_screen: false, kitty: false, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 }).modes.kitty, 0);
let id_a: Id = Id::root().child("r").child("a");
let mut app: TestApp<u8> = TestApp::<u8>::new(20, 4);
let _ = app.draw(|v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
let lbl: Str = if v.is_focused(id_a) {
Str::lit("FOC")
} else {
Str::lit("NO")
};
v.button("a", &lbl, 1, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
assert!(app.contains("FOC") && !app.contains("NO"));
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut fs: FocusState = FocusState::new();
let b1: Id = Id::root().child("B").child("b1");
let b2: Id = Id::root().child("B").child("b2");
let mut vb: View<u8> = View::<u8>::new(16, 20, 5, &pal);
vb.overlay("A", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(2), border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.button("a1", "A", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
vb.overlay("B", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(2), border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
v.button("b1", "1", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b2", "2", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
vb.finish_build();
fs.sync(&vb.decl);
assert!(fs.set(&vb.decl, b2) && fs.current == b2);
let mut va: View<u8> = View::<u8>::new(16, 20, 5, &pal);
va.overlay("B", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(2), border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
v.button("b1", "1", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b2", "2", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
va.overlay("A", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(2), border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.button("a1", "A", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
va.finish_build();
fs.sync(&va.decl);
fs.sync(&vb.decl);
assert!(fs.current == b2);
let mut ve: View<u8> = View::<u8>::new(4, 20, 5, &pal);
ve.finish_build();
assert!(fs.next(&ve.decl) && fs.current.is_none());
assert!(!fs.next(&ve.decl));
fs.sync(&vb.decl);
assert!(fs.current == b1);
assert!(fs.prev(&ve.decl) && fs.current.is_none());
assert!(!fs.prev(&ve.decl));
let mut sl: TextInputState = TextInputState::single_line();
assert!(sl.insert("a\nb") && sl.text() == "a b");
assert!(sl.replace_range(0, 3, "x\r\ny") && sl.text() == "x y");
sl.set_text(Str::lit("p\nq"));
assert_eq!(&*sl.text(), "p q");
let wt: TextInputState = TextInputState::single_line().with_text(Str::lit("m\nn"));
assert_eq!(&*wt.text(), "m n");
assert!(matches!(sl.handle_key(KeyEvent { code: 0x202E, mods: 0, kind: heme_terminal::KEY_PRESS }), InputAction::None));
assert!(matches!(sl.handle_key(KeyEvent { code: 0x2028, mods: 0, kind: heme_terminal::KEY_PRESS }), InputAction::None));
assert_eq!(&*sl.text(), "p q");
let mut ml: TextInputState = TextInputState::multiline();
assert!(ml.insert("a\nb") && ml.text() == "a\nb");
Ok(())
});
}

#[test]
fn r4_vlist_prepend_pop_recenters_bounded_rich_text_preserves_split_grapheme_scroll_wraps_around_active_bar_dispatch_rebuil() {
rt::testing::check(|| {
// 1. Sustained prepend/pop at fixed live lengths 1 and 2 keeps VList.cap == 16 and exact top/seek.
let mut vl: VList = VList::new(16);
vl.push(5);
for step in 1i64..200 {
vl.prepend(step);
assert!(vl.pop());
assert!(vl.len() == 1 && vl.total_rows() == step && vl.top(0) == 0);
let sk: Seek = vl.seek(step / 2);
assert!(sk.row == 0 && sk.top == 0);
}
assert_eq!(vl.cap, 16);
let mut vl2: VList = VList::new(16);
vl2.push(3);
vl2.push(7);
for step in 1i64..200 {
vl2.prepend(step);
assert!(vl2.pop());
assert!(vl2.len() == 2 && vl2.top(0) == 0 && vl2.top(1) == step);
let sk2: Seek = vl2.seek(step);
assert!(sk2.row == 1 && sk2.top == step);
}
assert_eq!(vl2.cap, 16);
// 2. Rich text with combining mark and ZWJ emoji split across spans matches plain text capture.
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let mut vp: View<u8> = View::<u8>::new(8, 10, 1, &pal);
vp.text("e\u{0301}", TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vp.finish_build();
let mut lp: Laid = Laid::new(8);
layout(&vp.decl, 10, 1, &mut lp);
let mut gp: heme_terminal::Grid = heme_terminal::new_grid(10, 1);
paint(&vp.decl, &lp, &pal, &mut gp);
let mut vr: View<u8> = View::<u8>::new(8, 10, 1, &pal);
vr.rich(TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("e", Style { foreground: heme_ui_tokens::PackedColor::hex(0xFFFFFF), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("\u{0301}", Style { foreground: heme_ui_tokens::PackedColor::hex(0x00FF00), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
vr.finish_build();
let mut lr: Laid = Laid::new(8);
layout(&vr.decl, 10, 1, &mut lr);
let mut gr: heme_terminal::Grid = heme_terminal::new_grid(10, 1);
paint(&vr.decl, &lr, &pal, &mut gr);
assert_eq!(&*heme_terminal::cell_text(&gp, 0, 0), &*heme_terminal::cell_text(&gr, 0, 0));
let mut vzp: View<u8> = View::<u8>::new(8, 10, 1, &pal);
vzp.text("\u{1F468}\u{200D}\u{1F4BB}", TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
vzp.finish_build();
let mut lzp: Laid = Laid::new(8);
layout(&vzp.decl, 10, 1, &mut lzp);
let mut gzp: heme_terminal::Grid = heme_terminal::new_grid(10, 1);
paint(&vzp.decl, &lzp, &pal, &mut gzp);
let mut vzr: View<u8> = View::<u8>::new(8, 10, 1, &pal);
vzr.rich(TextOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span("\u{1F468}", Style { foreground: heme_ui_tokens::PackedColor::hex(0xFFFFFF), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
v.span("\u{200D}\u{1F4BB}", Style { foreground: heme_ui_tokens::PackedColor::hex(0x00FF00), background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false });
});
vzr.finish_build();
let mut lzr: Laid = Laid::new(8);
layout(&vzr.decl, 10, 1, &mut lzr);
let mut gzr: heme_terminal::Grid = heme_terminal::new_grid(10, 1);
paint(&vzr.decl, &lzr, &pal, &mut gzr);
assert_eq!(&*heme_terminal::cell_text(&gzp, 0, 0), &*heme_terminal::cell_text(&gzr, 0, 0));
// 3. 5x1 Scroll with scrollbar wraps fill-width "abcdefghij" into 3 lines ("abcd", "efgh", "ij")
//    and preserves an explicitly wide child (10 cols).
let expected: [Str; 3] = [Str::lit("abcd"), Str::lit("efgh"), Str::lit("ij  ")];
for row_i in 0u32..3 {
let mut vs: View<u8> = View::<u8>::new(8, 5, 1, &pal);
vs.scroll("sc", Scroll { width: Sizing::fixed(5), height: Sizing::fixed(1), focusable: true, offset_y: row_i, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| v.text("abcdefghij", TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
let sc_id: u32 = vs.last_node;
vs.finish_build();
let mut ls: Laid = Laid::new(8);
layout(&vs.decl, 5, 1, &mut ls);
assert_eq!(ls.content_h[sc_id as u64 as usize], 3);
let mut gs: heme_terminal::Grid = heme_terminal::new_grid(5, 1);
paint(&vs.decl, &ls, &pal, &mut gs);
let mut line: Str = Str::new();
for c in 0u64..4 {
line = rt::text(&[&line, &heme_terminal::cell_text(&gs, c, 0)]);
}
assert_eq!(&*line, &*expected[row_i as u64 as usize]);
}
let mut vw: View<u8> = View::<u8>::new(8, 5, 1, &pal);
vw.scroll("sc", Scroll { width: Sizing::fixed(5), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, selected: false, scrollbar: true }, |v| {
v.text("0123456789", TextOptions { width: Sizing::fixed(10), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("row2", TextOptions { width: Sizing::Fill, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
let wsc: u32 = vw.last_node;
vw.finish_build();
let mut lw: Laid = Laid::new(8);
layout(&vw.decl, 5, 1, &mut lw);
assert!(lw.content_w[wsc as u64 as usize] == 10 && lw.content_h[wsc as u64 as usize] == 2);
// 4. One Redraw followed by 100 ignored releases rebuilds layout only once while keeping rt.dirty true.
let mut rt: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &heme_terminal::Caps { color: ColorDepth::Mono, glyphs: heme_terminal::Glyphs::Ascii, glyph_override: false, osc8: false, osc52: false, rep: false, bce: true, grapheme_clusters: false, mux: heme_terminal::Mux::None, kind: heme_terminal::Kind::Unknown, ver_major: 0, ver_minor: 0, ver_patch: 0, from_xtversion: false, remote: false, in_screen: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, kitty_keyboard: true, explicit_cursor_pos: false, mode_2027: 255, force_width: None, width_method: heme_ui_tokens::WidthMethod::Unicode, notify: heme_terminal::NotifyProto::None, force_truecolor: false, force_hyperlink: None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: heme_terminal::Support::Unknown, image_protocol: heme_terminal::ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: heme_terminal::SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: heme_terminal::NotifyProto::None }, &RunConfig { alt_screen: true, mouse: false, probes: false, inline_rows: 0, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut app: OnceBtnApp = OnceBtnApp { disabled: false, presses: 0 };
let _ = rt.render(1, |v| once_btn_draw(&mut app, v));
let gen0: u64 = rt.view.gen_;
let mut evs: Vec<heme_terminal::Event> = Vec::new();
evs.push(heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None });
for _i in 0u64..100 {
evs.push(heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: 0, kind: heme_terminal::KEY_RELEASE, key: 0, us_key: None });
}
let _ = dispatch_events(&mut rt, &mut app, &evs, 2, once_btn_draw, once_btn_on, |_s, _ev, _rx| Action::None);
let presses: u64 = app.presses;
assert!(presses == 1 && rt.is_dirty() && (rt.view.gen_ - gen0) <= 2);
Ok(())
});
}

#[test]
fn tui_runtime_r6_mouse_press_updates_pointer_and_hover_preserving_click() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(24, 6, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(0, |v| draw_hover_tree(v));
let root_id: Id = Id::root().child("root");
let a_id: Id = root_id.child("item_a");
let b_id: Id = root_id.child("item_b");
// Left press without prior move updates coords and hover without returning the hover message.
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 1, 0)), None));
assert!(rt.mouse_col == 1 && rt.mouse_row == 0 && rt.hovered_id() == a_id && rt.is_dirty());
let _ = rt.render(1, |v| draw_hover_tree(v));
assert!(rt.view.mouse_col() == 1 && rt.view.mouse_row() == 0 && rt.view.hovered() == a_id);
// Prior move to item_b followed by direct press on item_a replaces stale hover with item_a.
match rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 0, 1)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 102); },
None => { assert!(false); },
}
assert!(rt.hovered_id() == b_id);
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 1, 0)), None));
assert!(rt.hovered_id() == a_id && rt.mouse_col == 1 && rt.mouse_row == 0);
let _ = rt.render(2, |v| draw_hover_tree(v));
assert!(rt.view.hovered() == a_id && rt.view.mouse_col() == 1 && rt.view.mouse_row() == 0);
// Right press also updates pointer coords and hover without triggering click.
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 2, 0, 1)), None));
assert!(rt.hovered_id() == b_id && rt.mouse_col == 0 && rt.mouse_row == 1);
// Node with both on_hover and on_click preserves the click message and updates hover/coords.
let mut rt2: Runtime<u32> = Runtime::<u32>::new(24, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt2.render(0, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row_keyed("item_c", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.on_hover(103);
v.on_click(203);
v.text("Gamma", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
})));
let c_id: Id = root_id.child("item_c");
match rt2.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 2, 0)) {
Some(ix) => { assert_eq!(rt2.view.msgs[ix as u64 as usize], 203); },
None => { assert!(false); },
}
assert!(rt2.hovered_id() == c_id && rt2.mouse_col == 2 && rt2.mouse_row == 0);
let _ = rt2.render(1, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row_keyed("item_c", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.on_hover(103);
v.on_click(203);
v.text("Gamma", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
})));
assert!(rt2.view.mouse_col() == 2 && rt2.view.mouse_row() == 0 && rt2.view.hovered() == c_id);
// TestApp.click matches direct MOUSE_PRESS behavior.
let mut app: TestApp<u32> = TestApp::<u32>::new(24, 4);
let _ = app.draw(|v| draw_hover_tree(v));
assert!(matches!(app.click(1, 0), None));
assert!(app.rt.hovered_id() == a_id);
let _ = app.draw(|v| draw_hover_tree(v));
assert!(app.rt.view.mouse_col() == 1 && app.rt.view.mouse_row() == 0 && app.rt.view.hovered() == a_id);
Ok(())
});
}

#[test]
fn r8_collapsed_button_with_empty_visible_content_is_unfocusable_and_blocks_activation() {
rt::testing::check(|| {
// Default pad_x=1 with width 1 or 2 leaves inner_w=0: collapsed, unfocusable, Enter and click ignored.
let mut app: TestApp<u32> = TestApp::<u32>::new_mono(10, 1);
let _ = app.draw(|v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("b", "OK", 7, ButtonOptions { width: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false })));
let bid: Id = Id::root().child("r").child("b");
let bn: u32 = app.rt.view.decl.find(bid);
assert!(bn != NO_NODE && (app.rt.view.decl.focus_flags[bn as u64 as usize] & FOCUS_COLLAPSED) != 0);
assert!(app.rt.focus.current.is_none());
assert!(matches!(app.press(heme_terminal::KEY_TAB, 0), None) && app.rt.focus.current.is_none());
assert!(matches!(app.press(heme_terminal::KEY_ENTER, 0), None));
assert!(matches!(app.click(0, 0), None) && app.rt.focus.current.is_none());
let mut app2: TestApp<u32> = TestApp::<u32>::new_mono(10, 1);
let _ = app2.draw(|v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("b", "OK", 7, ButtonOptions { width: Sizing::fixed(2), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false })));
assert!(app2.rt.focus.current.is_none());
assert!(matches!(app2.press(heme_terminal::KEY_ENTER, 0), None));
assert!(matches!(app2.click(0, 0), None));
// Compact 1-cell borderless button with pad_x=0 has visible inner width 1 and stays active.
let mut compact: TestApp<u32> = TestApp::<u32>::new_mono(10, 1);
let _ = compact.draw(|v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("c", "X", 9, ButtonOptions { width: Sizing::fixed(1), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false })));
let cid: Id = Id::root().child("r").child("c");
assert!(compact.rt.focus.current == cid);
assert!((match compact.press(heme_terminal::KEY_ENTER, 0) {
Some(ix) => compact.rt.view.msgs[ix as u64 as usize] == 9,
None => false,
}));
assert!((match compact.click(0, 0) {
Some(ix) => compact.rt.view.msgs[ix as u64 as usize] == 9,
None => false,
}));
// Button scrolled so only its right padding cell remains visible (inner clipped out) is collapsed.
let mut scrolled: TestApp<u32> = TestApp::<u32>::new_mono(10, 1);
let _ = scrolled.draw(|v| v.scroll("sc", Scroll { width: Sizing::fixed(4), height: Sizing::fixed(1), offset_x: 3, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| v.button("s", "OK", 11, ButtonOptions { width: Sizing::fixed(4), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false })));
assert!(scrolled.rt.focus.current.is_none());
assert!(matches!(scrolled.press(heme_terminal::KEY_ENTER, 0), None));
assert!(matches!(scrolled.click(0, 0), None));
// Button with width 3 (inner_w=1) remains focusable and clickable including on its padding cell.
let mut vis: TestApp<u32> = TestApp::<u32>::new_mono(10, 1);
let _ = vis.draw(|v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("ok", "OK", 13, ButtonOptions { width: Sizing::fixed(3), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false })));
assert!(vis.rt.focus.current == Id::root().child("r").child("ok"));
assert!((match vis.click(0, 0) {
Some(ix) => vis.rt.view.msgs[ix as u64 as usize] == 13,
None => false,
}));
Ok(())
});
}

pub(crate) fn test_append<Msg>(rt: &mut Runtime<Msg>, bytes: &[u8], is_report: bool) {
let prev: u64 = rt.rx.len() as u64;
rt::push_bytes(&mut rt.rx, bytes);
{ let new_len = rt.rx.len() as u64; note_rx_bytes(rt, prev, new_len, is_report) }
}

#[test]
fn tui_runtime_rx_is_report_provenance_and_reset() {
rt::testing::check(|| {
let mut rt: Runtime<u8> = Runtime::<u8>::new(40, 10, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(8);
let rep: &[u8] = b"\x1b[=48;30;100;0;0t";
rt.step_bytes(b"\x1b]0;title", 0, &mut evs);
rt.step_bytes(rep, 5_000_000, &mut evs);
let raw_stayed: bool = evs.is_empty() && rt.rx_chunks.is_empty();
test_append(&mut rt, rep, true);
rt.step_bytes(b"", 10_000_000, &mut evs);
let trusted_flushed: bool = evs.len() == 1 && matches!(evs[0], heme_terminal::Event::Resize { .. }) && rt.rx_chunks.is_empty();
evs.clear();
rt.step_bytes(b"\x1b]0;x", 11_000_000, &mut evs);
rt.step_bytes(rep, 12_000_000, &mut evs);
let no_leak: bool = evs.is_empty() && rt.rx_chunks.is_empty();
assert!(raw_stayed);
assert!(trusted_flushed);
assert!(no_leak);
Ok(())
});
}

#[test]
fn tui_runtime_rx_chunks_preserve_boundaries_across_repeated_reads() {
rt::testing::check(|| {
// 1. Unread raw OSC followed by a synthetic resize before draining must still flush and emit Resize.
let mut rt1: Runtime<u8> = Runtime::<u8>::new(40, 10, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut evs1: Vec<heme_terminal::Event> = Vec::with_capacity(8);
test_append(&mut rt1, b"\x1b]0;title", false);
test_append(&mut rt1, b"\x1b[=48;25;90;0;0t", true);
drain_events(&mut rt1, 1_000_000, &mut evs1);
assert_eq!(evs1.len() as u64, 1);
assert!((match evs1[0] {
heme_terminal::Event::Resize { cols, rows, .. } => cols == 90 && rows == 25,
_ => false,
}));
assert_eq!(rt1.rx_chunks.len() as u64, 0);
// 2. Observed raw OSC, then unread raw resize-shaped payload, then synthetic resize before draining:
// the spoofed 100x30 stays inside the raw OSC; only the trusted 120x40 resize is emitted.
let mut rt2: Runtime<u8> = Runtime::<u8>::new(40, 10, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut evs2: Vec<heme_terminal::Event> = Vec::with_capacity(8);
rt2.step_bytes(b"\x1b]0;title", 0, &mut evs2);
assert_eq!(evs2.len() as u64, 0);
test_append(&mut rt2, b"\x1b[=48;30;100;0;0t", false);
test_append(&mut rt2, b"\x1b[=48;40;120;0;0t", true);
drain_events(&mut rt2, 2_000_000, &mut evs2);
assert_eq!(evs2.len() as u64, 1);
assert!((match evs2[0] {
heme_terminal::Event::Resize { cols, rows, .. } => cols == 120 && rows == 40,
_ => false,
}));
assert_eq!(rt2.rx_chunks.len() as u64, 0);
// 3. Report followed by raw tail + compact_rx before drain keeps both boundaries intact.
let mut rt3: Runtime<u8> = Runtime::<u8>::new(40, 10, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut evs3: Vec<heme_terminal::Event> = Vec::with_capacity(8);
rt3.step_bytes(b"a", 0, &mut evs3);
evs3.clear();
test_append(&mut rt3, b"\x1b]0;z", false);
test_append(&mut rt3, b"\x1b[=48;22;88;0;0t", true);
rt3.compact_rx();
rt3.step_bytes(b"b", 3_000_000, &mut evs3);
assert_eq!(evs3.len() as u64, 2);
assert!((match evs3[0] {
heme_terminal::Event::Resize { cols, rows, .. } => cols == 88 && rows == 22,
_ => false,
}));
assert!((match evs3[1] {
heme_terminal::Event::Key { code, .. } => code == 98,
_ => false,
}));
// 4. Unterminated paste + spoofed raw resize followed by trusted synthetic resize (after Host
//    expired the 5s paste timeout) and a trailing raw key, all buffered before draining:
//    the fresh decoder paste deadline must not swallow the trusted report or the trailing key.
let mut rt4: Runtime<u8> = Runtime::<u8>::new(40, 10, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut evs4: Vec<heme_terminal::Event> = Vec::with_capacity(8);
test_append(&mut rt4, b"\x1b[200~hello", false);
test_append(&mut rt4, b"\x1b[=48;30;100;0;0t", false);
test_append(&mut rt4, b"\x1b[=48;28;110;0;0t", true);
test_append(&mut rt4, b"x", false);
drain_events(&mut rt4, 1_000_000, &mut evs4);
assert_eq!(evs4.len() as u64, 2);
assert!((match evs4[0] {
heme_terminal::Event::Resize { cols, rows, .. } => cols == 110 && rows == 28,
_ => false,
}));
assert!((match evs4[1] {
heme_terminal::Event::Key { code, .. } => code == 120,
_ => false,
}));
assert_eq!(rt4.rx_chunks.len() as u64, 0);
assert!(matches!(rt4.keys.cursor.mode, heme_terminal::InputMode::Key));
Ok(())
});
}

pub(crate) fn all_rows_invalidated(g: &heme_terminal::Grid) -> bool {
let total: u64 = g.cols * g.rows;
if g.front_a.len() as u64 != total || g.front_b.len() as u64 != total || g.front_hashes.len() as u64 != g.rows {
return false;
}
if heme_terminal::damaged_row_count(g) != g.rows || !heme_terminal::verify_invariants(g) {
return false;
}
for i in 0u64..total {
if g.front_a[i as usize] != 0xffff_ffff_ffff_ffff || g.front_b[i as usize] != heme_terminal::BLANK_B {
return false;
}
}
for r in 0u64..g.rows {
if g.front_hashes[r as usize] != 0 || !heme_terminal::is_row_damaged(g, r) || !heme_terminal::row_differs(g, r) {
return false;
}
}
true
}

pub(crate) fn opt_u32_is(opt: Option<u32>, want: u32) -> bool {
if let Some(v) = opt {
v == want
} else {
false
}
}

#[test]
fn tui_runtime_resize_invalidates_and_forgets_without_redraw() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let n0: u64 = rt.render(0, |v| draw_basic(v));
assert!(n0 > 0 && !rt.is_dirty() && !rt.layout_dirty && heme_terminal::damaged_row_count(&rt.grid) == 0);
assert!(rt.enc.pen_known && rt.enc.cursor_known);
assert_eq!(rt.render(0, |v| draw_basic(v)), 0);
// Same-size resize still invalidates front/hashes, damages every row, and forgets encoder state.
rt.enc.pen_known = true;
rt.enc.pos_known = true;
rt.enc.cursor_known = true;
rt.resize(20, 4);
assert!(rt.cols == 20 && rt.rows == 4 && rt.is_dirty() && rt.layout_dirty);
assert!(!rt.enc.pen_known && !rt.enc.pos_known && !rt.enc.cursor_known);
assert!(all_rows_invalidated(&rt.grid));
let n_same: u64 = rt.render(1, |v| draw_basic(v));
assert!(n_same > 0 && !rt.is_dirty() && heme_terminal::damaged_row_count(&rt.grid) == 0);
assert!(out_has(&rt, "Hello") && rt.capture_row(0).contains("OK"));
// Grow resize.
rt.enc.pen_known = true;
rt.enc.pos_known = true;
rt.enc.cursor_known = true;
rt.resize(30, 7);
assert!(rt.cols == 30 && rt.rows == 7 && rt.is_dirty() && rt.layout_dirty);
assert!(!rt.enc.pen_known && !rt.enc.pos_known && !rt.enc.cursor_known);
assert!(all_rows_invalidated(&rt.grid));
let n_grow: u64 = rt.render(2, |v| draw_basic(v));
assert!(n_grow > 0 && !rt.is_dirty() && heme_terminal::damaged_row_count(&rt.grid) == 0);
assert!(out_has(&rt, "Hello"));
// Shrink resize.
rt.enc.pen_known = true;
rt.enc.pos_known = true;
rt.enc.cursor_known = true;
rt.resize(12, 2);
assert!(rt.cols == 12 && rt.rows == 2 && rt.is_dirty() && rt.layout_dirty);
assert!(!rt.enc.pen_known && !rt.enc.pos_known && !rt.enc.cursor_known);
assert!(all_rows_invalidated(&rt.grid));
let n_shrink: u64 = rt.render(3, |v| draw_basic(v));
assert!(n_shrink > 0 && !rt.is_dirty() && heme_terminal::damaged_row_count(&rt.grid) == 0);
assert!(out_has(&rt, "Hello"));
// Inline resize preserves inline_area reservation, invalidates every row, and forgets encoder state.
let mut rti: Runtime<u32> = Runtime::<u32>::new(20, 10, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 4, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rti.render(0, |v| draw_basic(v)) > 0);
rti.enc.pen_known = true;
rti.enc.pos_known = true;
rti.enc.cursor_known = true;
rti.resize(24, 12);
assert!(rti.cols == 24 && rti.rows == 4 && rti.enc.area == 4 && rti.is_dirty() && rti.layout_dirty);
assert!(!rti.enc.pen_known && !rti.enc.pos_known && !rti.enc.cursor_known);
assert!(all_rows_invalidated(&rti.grid));
let ni1: u64 = rti.render(1, |v| draw_basic(v));
assert!(ni1 > 0 && rti.enc.area == 0 && !rti.is_dirty() && out_has(&rti, "\u{1b}[0m\u{1b}[J") && out_has(&rti, "Hello"));
rti.resize(16, 2);
assert!(rti.cols == 16 && rti.rows == 2 && rti.enc.area == 2 && rti.is_dirty() && rti.layout_dirty);
assert!(!rti.enc.pen_known && !rti.enc.pos_known && !rti.enc.cursor_known);
assert!(all_rows_invalidated(&rti.grid));
let ni2: u64 = rti.render(2, |v| draw_basic(v));
assert!(ni2 > 0 && rti.enc.area == 0 && !rti.is_dirty() && out_has(&rti, "Hello"));
Ok(())
});
}

#[test]
fn tui_runtime_background_event_updates_theme_ground_and_respects_custom_palette() {
rt::testing::check(|| {
let raised_slot: u64 = heme_ui_tokens::Tone::Raised.slot();
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let dark_pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let light_pal: Theme = Theme::from(heme_ui_tokens::Theme::Light, ColorDepth::Truecolor);
assert!(rt.render(0, |v| draw_basic(v)) > 0);
assert!(matches!(rt.mode, heme_ui_tokens::Theme::Dark) && rt.theme.base == dark_pal.base && rt.theme.raised == dark_pal.raised);
assert!(!rt.ground.follow && matches!(rt.ground.rgb, None) && !rt.is_dirty() && !rt.layout_dirty);
// By default (follow: false), Event.Background is cached without mutating theme, palette,
// ground, dirty, or modes.want (including rgb-less reports not queuing ASK_GROUND).
let _ = rt.route_event(heme_terminal::Event::Mode { mode: 2031, value: 1 });
let want_off: u8 = rt.modes.want;
let r_ignored_none: Option<u32> = rt.route_event(heme_terminal::Event::Background { light: true, rgb: None });
assert!(matches!(r_ignored_none, None) && matches!(rt.mode, heme_ui_tokens::Theme::Dark));
assert!(rt.theme.base == dark_pal.base && rt.theme.raised == dark_pal.raised);
assert!(rt.modes.want == want_off && !rt.is_dirty() && !rt.layout_dirty);
let r_ignored: Option<u32> = rt.route_event(heme_terminal::Event::Background { light: true, rgb: Some(0xffffff) });
assert!(matches!(r_ignored, None) && matches!(rt.mode, heme_ui_tokens::Theme::Dark));
assert!(rt.theme.base == dark_pal.base && rt.theme.raised == dark_pal.raised);
assert!(!rt.ground.follow && matches!(rt.ground.rgb, None) && !rt.is_dirty() && !rt.layout_dirty);
assert_eq!(rt.modes.want, want_off);
// Opting in via set_ground_follow(true) immediately applies the cached Background report,
// uses PackedColor.default() for base, and marks dirty; repeat is a no-op.
rt.set_ground_follow(true);
assert!(rt.ground.follow && matches!(rt.mode, heme_ui_tokens::Theme::Light));
assert!(opt_u32_is(rt.ground.rgb, 0xffffff));
assert!(rt.theme.base == heme_ui_tokens::PackedColor::default() && rt.theme.raised == heme_ui_tokens::PackedColor::hex(rt.ground.tones[raised_slot as usize]));
assert!(rt.is_dirty() && rt.layout_dirty && rt.modes.want == want_off);
// With follow enabled, a following rgb-less Background report queues ASK_GROUND in modes.want.
let r_follow_none: Option<u32> = rt.route_event(heme_terminal::Event::Background { light: true, rgb: None });
assert!(matches!(r_follow_none, None) && matches!(rt.mode, heme_ui_tokens::Theme::Light));
assert!(matches!(rt.ground.rgb, None) && rt.modes.want == 8 && rt.modes.want != want_off);
let _ = rt.render(1, |v| draw_basic(v));
assert!(!rt.is_dirty() && !rt.layout_dirty);
rt.set_ground_follow(true);
assert!(!rt.is_dirty() && !rt.layout_dirty);
// With follow enabled, Event.Background updates theme, ground, ground-derived tones, and dirty flags.
let r_light: Option<u32> = rt.route_event(heme_terminal::Event::Background { light: true, rgb: Some(0xf0f0f0) });
assert!(matches!(r_light, None) && matches!(rt.mode, heme_ui_tokens::Theme::Light));
assert!(opt_u32_is(rt.ground.rgb, 0xf0f0f0));
let derived_raised: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::hex(rt.ground.tones[raised_slot as usize]);
assert!(rt.theme.base == heme_ui_tokens::PackedColor::default() && rt.theme.raised == derived_raised && rt.is_dirty() && rt.layout_dirty);
// Theme.from_ground preserves 24-bit RGB on C256 for encoder quantization (not Color.palette)
// and maps C16/Mono to PackedColor.default().
let pal256: Theme = Theme::from_ground(heme_ui_tokens::Theme::Light, ColorDepth::C256, rt.ground);
assert!(pal256.base == heme_ui_tokens::PackedColor::default() && pal256.raised == heme_ui_tokens::PackedColor::hex(rt.ground.tones[raised_slot as usize]));
assert!(pal256.raised != heme_ui_tokens::PackedColor::palette(rt.ground.c256[raised_slot as usize]));
let pal16: Theme = Theme::from_ground(heme_ui_tokens::Theme::Light, ColorDepth::C16, rt.ground);
assert!(pal16.base == heme_ui_tokens::PackedColor::default() && pal16.raised == heme_ui_tokens::PackedColor::default());
// Repeating the exact same Event.Background after clearing dirty leaves runtime clean.
let _ = rt.render(2, |v| draw_basic(v));
assert!(!rt.is_dirty() && !rt.layout_dirty);
let r_dup: Option<u32> = rt.route_event(heme_terminal::Event::Background { light: true, rgb: Some(0xf0f0f0) });
assert!(matches!(r_dup, None) && !rt.is_dirty() && !rt.layout_dirty);
assert!(rt.theme.base == heme_ui_tokens::PackedColor::default() && rt.theme.raised == derived_raised && opt_u32_is(rt.ground.rgb, 0xf0f0f0));
// Same-theme Event.Background with rgb: None clears cached RGB, reverts raised tone, and marks dirty.
let light_follow_pal: Theme = Theme::from_ground(heme_ui_tokens::Theme::Light, ColorDepth::Truecolor, heme_terminal::Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] });
let r_clear: Option<u32> = rt.route_event(heme_terminal::Event::Background { light: true, rgb: None });
assert!(matches!(r_clear, None) && matches!(rt.mode, heme_ui_tokens::Theme::Light));
assert!(matches!(rt.ground.rgb, None) && rt.theme.base == heme_ui_tokens::PackedColor::default() && rt.theme.raised == light_follow_pal.raised);
assert!(rt.is_dirty() && rt.layout_dirty);
// Opting back out restores the theme's own base color and ignores subsequent Background reports.
let _ = rt.render(3, |v| draw_basic(v));
rt.set_ground_follow(false);
assert!(!rt.ground.follow && rt.theme.base == light_pal.base && rt.is_dirty() && rt.layout_dirty);
let _ = rt.render(4, |v| draw_basic(v));
let _ = rt.route_event(heme_terminal::Event::Background { light: false, rgb: Some(0x101010) });
assert!(matches!(rt.mode, heme_ui_tokens::Theme::Light) && matches!(rt.ground.rgb, None) && !rt.is_dirty());
// Re-enabling follow applies the background cached while off, and toggling true -> false -> true retains it.
rt.set_ground_follow(true);
assert!(rt.ground.follow && matches!(rt.mode, heme_ui_tokens::Theme::Dark) && opt_u32_is(rt.ground.rgb, 0x101010));
assert!(rt.theme.base == heme_ui_tokens::PackedColor::default() && rt.is_dirty() && rt.layout_dirty);
let _ = rt.render(5, |v| draw_basic(v));
rt.set_ground_follow(false);
assert!(!rt.ground.follow && matches!(rt.ground.rgb, None) && rt.is_dirty());
let _ = rt.render(6, |v| draw_basic(v));
rt.set_ground_follow(true);
assert!(rt.ground.follow && matches!(rt.mode, heme_ui_tokens::Theme::Dark) && opt_u32_is(rt.ground.rgb, 0x101010));
assert!(rt.theme.base == heme_ui_tokens::PackedColor::default() && rt.is_dirty() && rt.layout_dirty);
// Enabling follow before any Background was ever seen leaves theme unchanged and rgb None.
let mut rt_unseen: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt_unseen.render(0, |v| draw_basic(v));
rt_unseen.set_ground_follow(true);
assert!(rt_unseen.ground.follow && matches!(rt_unseen.mode, heme_ui_tokens::Theme::Dark));
assert!(matches!(rt_unseen.ground.rgb, None) && rt_unseen.theme.base == heme_ui_tokens::PackedColor::default() && rt_unseen.is_dirty());
// An rgb-less Background while follow is false overwrites an earlier cached RGB.
let mut rt_ovr: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt_ovr.render(0, |v| draw_basic(v));
let _ = rt_ovr.route_event(heme_terminal::Event::Background { light: true, rgb: Some(0xffffff) });
let _ = rt_ovr.route_event(heme_terminal::Event::Background { light: true, rgb: None });
assert!(!rt_ovr.is_dirty());
rt_ovr.set_ground_follow(true);
assert!(matches!(rt_ovr.mode, heme_ui_tokens::Theme::Light) && matches!(rt_ovr.ground.rgb, None) && rt_ovr.is_dirty());
// Applying a cached Background on set_ground_follow(true) preserves a custom palette and theme.
let mut rt_cp: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let cp_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(12, 34, 56);
let cp_raised: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(78, 90, 12);
let mut cp_pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
cp_pal.base = cp_bg;
cp_pal.raised = cp_raised;
rt_cp.set_theme(&cp_pal);
let _ = rt_cp.render(0, |v| draw_basic(v));
let _ = rt_cp.route_event(heme_terminal::Event::Background { light: true, rgb: Some(0xffffff) });
assert!(matches!(rt_cp.mode, heme_ui_tokens::Theme::Dark) && matches!(rt_cp.ground.rgb, None) && !rt_cp.is_dirty());
rt_cp.set_ground_follow(true);
assert!(rt_cp.ground.follow && opt_u32_is(rt_cp.ground.rgb, 0xffffff));
assert!(matches!(rt_cp.mode, heme_ui_tokens::Theme::Dark) && rt_cp.theme.base == cp_bg && rt_cp.theme.raised == cp_raised);
assert!(rt_cp.is_dirty() && rt_cp.layout_dirty);
// Custom palette stays locked across Background, Truecolor, and depth-changing TermVersion (even with follow: true).
let c_caps: heme_terminal::Caps = test_caps(ColorDepth::C256, heme_terminal::Glyphs::Octant, false);
let mut rt_c: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &c_caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt_c.set_ground_follow(true);
let custom_bg: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(12, 34, 56);
let custom_raised: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::rgb(78, 90, 12);
let mut custom: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::C256);
custom.base = custom_bg;
custom.raised = custom_raised;
rt_c.set_theme(&custom);
let _ = rt_c.render(0, |v| draw_basic(v));
assert!(!rt_c.is_dirty() && !rt_c.layout_dirty);
let r_cbg: Option<u32> = rt_c.route_event(heme_terminal::Event::Background { light: true, rgb: Some(0x223344) });
assert!(matches!(r_cbg, None) && matches!(rt_c.mode, heme_ui_tokens::Theme::Dark));
assert!(rt_c.theme.base == custom_bg && rt_c.theme.raised == custom_raised);
assert!(opt_u32_is(rt_c.ground.rgb, 0x223344) && rt_c.is_dirty() && rt_c.layout_dirty);
let _ = rt_c.render(1, |v| draw_basic(v));
let _ = rt_c.route_event(heme_terminal::Event::Background { light: true, rgb: Some(0x223344) });
assert!(!rt_c.is_dirty() && !rt_c.layout_dirty);
let _ = rt_c.route_event(heme_terminal::Event::Truecolor);
assert!(rt_c.caps.color == ColorDepth::Truecolor && matches!(rt_c.mode, heme_ui_tokens::Theme::Dark));
assert!(rt_c.theme.base == custom_bg && rt_c.theme.raised == custom_raised);
let _ = rt_c.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(rt_c.caps.color == ColorDepth::C256 && matches!(rt_c.mode, heme_ui_tokens::Theme::Dark));
assert!(rt_c.theme.base == custom_bg && rt_c.theme.raised == custom_raised);
// set_theme clears custom_palette and re-derives both ground and palette for the new theme.
rt_c.set_mode(heme_ui_tokens::Theme::Light);
let want_g: heme_terminal::Ground = (heme_terminal::Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }).heard(0x223344, heme_ui_tokens::Theme::Light, &rt_c.enc.palette);
let want_pal: Theme = Theme::from_ground(heme_ui_tokens::Theme::Light, ColorDepth::C256, want_g);
assert!(matches!(rt_c.mode, heme_ui_tokens::Theme::Light) && opt_u32_is(rt_c.ground.rgb, 0x223344));
assert!(rt_c.ground.tones[raised_slot as usize] == want_g.tones[raised_slot as usize] && rt_c.ground.c256[raised_slot as usize] == want_g.c256[raised_slot as usize]);
assert!(rt_c.theme.base == heme_ui_tokens::PackedColor::default() && rt_c.theme.raised == want_pal.raised && rt_c.is_dirty() && rt_c.layout_dirty);
let _ = rt_c.render(2, |v| draw_basic(v));
let _ = rt_c.route_event(heme_terminal::Event::Background { light: false, rgb: None });
assert!(matches!(rt_c.mode, heme_ui_tokens::Theme::Dark) && matches!(rt_c.ground.rgb, None) && rt_c.is_dirty() && rt_c.layout_dirty);
// Following on C256 without reported RGB packs 24-bit RGB (not a literal palette index),
// matching terminal.tone_color so a pending or overwritten slot 232 cannot change Sunken.
let dark_follow_ground: heme_terminal::Ground = heme_terminal::Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] };
let want_sunken: heme_ui_tokens::PackedColor = heme_ui_tokens::PackedColor::from_raw(heme_terminal::pack_color(heme_terminal::tone_color(heme_terminal::Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, ground: dark_follow_ground, undercurl: false, links: false, bce: true, glyphs: heme_terminal::Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None }, heme_ui_tokens::Tone::Sunken)));
let dark_sunken_row: heme_ui_tokens::ToneRow = heme_ui_tokens::Theme::Dark.tone(heme_ui_tokens::Tone::Sunken);
let dark_follow_c256: Theme = Theme::from_ground(heme_ui_tokens::Theme::Dark, ColorDepth::C256, dark_follow_ground);
assert!(dark_follow_c256.sunken == want_sunken && dark_follow_c256.sunken != heme_ui_tokens::PackedColor::palette(dark_sunken_row.c256));
assert!(dark_follow_c256.base == heme_ui_tokens::PackedColor::default());
assert!(rt_c.theme.sunken == want_sunken && rt_c.theme.base == heme_ui_tokens::PackedColor::default());
Ok(())
});
}

#[test]
fn tui_runtime_new_propagates_caps_rep() {
rt::testing::check(|| {
let mut caps_rep: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
caps_rep.rep = true;
let rt_rep: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps_rep, &RunConfig { probes: false, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt_rep.enc.rep);
let caps_no_rep: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let rt_no_rep: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps_no_rep, &RunConfig { probes: false, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(!rt_no_rep.enc.rep);
Ok(())
});
}

#[test]
fn r11_theme_ink_honors_custom_stored_pen_overrides_including_code_tokens() {
rt::testing::check(|| {
let mut pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let orig_accent: InkPen = pal.accent;
let custom_title: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(10, 20, 30), attributes: heme_ui_tokens::ATTR_UNDERLINE };
let custom_text: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(40, 50, 60), attributes: heme_ui_tokens::ATTR_STRIKE };
let custom_quiet: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(70, 80, 90), attributes: heme_ui_tokens::ATTR_DIM };
let custom_faint: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(100, 110, 120), attributes: heme_ui_tokens::ATTR_ITALIC };
let custom_accent: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(0, 220, 60), attributes: heme_ui_tokens::ATTR_UNDERLINE };
let custom_link: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(130, 140, 150), attributes: heme_ui_tokens::ATTR_UNDERLINE };
let custom_ok: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(160, 170, 180), attributes: heme_ui_tokens::ATTR_BOLD };
let custom_warn: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(190, 200, 210), attributes: heme_ui_tokens::ATTR_DIM };
let custom_danger: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::rgb(220, 30, 40), attributes: heme_ui_tokens::ATTR_STRIKE };
pal.title = custom_title;
pal.text = custom_text;
pal.quiet = custom_quiet;
pal.faint = custom_faint;
pal.accent = custom_accent;
pal.link = custom_link;
pal.ok = custom_ok;
pal.warn = custom_warn;
pal.danger = custom_danger;
assert!(pal.ink(heme_ui_tokens::Ink::Title) == custom_title);
assert!(pal.ink(heme_ui_tokens::Ink::Text) == custom_text);
assert!(pal.ink(heme_ui_tokens::Ink::Quiet) == custom_quiet);
assert!(pal.ink(heme_ui_tokens::Ink::Faint) == custom_faint);
assert!(pal.ink(heme_ui_tokens::Ink::Accent) == custom_accent && custom_accent != orig_accent);
assert!(pal.ink(heme_ui_tokens::Ink::Link) == custom_link);
assert!(pal.ink(heme_ui_tokens::Ink::Ok) == custom_ok);
assert!(pal.ink(heme_ui_tokens::Ink::Warn) == custom_warn);
assert!(pal.ink(heme_ui_tokens::Ink::Danger) == custom_danger);
assert!(pal.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Plain)) == custom_text);
assert!(pal.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Keyword)) == (InkPen { foreground: custom_link.foreground, attributes: custom_link.attributes | heme_ui_tokens::ATTR_BOLD }));
assert!(pal.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Type)) == custom_link);
assert!(pal.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Literal)) == custom_warn);
assert!(pal.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Str)) == custom_ok);
assert!(pal.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Comment)) == (InkPen { foreground: custom_quiet.foreground, attributes: custom_quiet.attributes | heme_ui_tokens::ATTR_ITALIC }));
let mut pal16: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::C16);
let c16_quiet: InkPen = InkPen { foreground: heme_ui_tokens::PackedColor::ansi(5), attributes: heme_ui_tokens::ATTR_UNDERLINE };
pal16.quiet = c16_quiet;
assert!(pal16.ink(heme_ui_tokens::Ink::Code(heme_ui_tokens::Tok::Comment)) == (InkPen { foreground: c16_quiet.foreground, attributes: heme_ui_tokens::ATTR_UNDERLINE | heme_ui_tokens::ATTR_ITALIC }));
Ok(())
});
}

pub(crate) fn draw_layered_canvases(v: &mut View<u8>) {
v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.canvas("b1", CanvasOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), tag: 1, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.overlay("ov1", Overlay { width: Sizing::fixed(6), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: 1, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
v.canvas("o1a", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 10, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.canvas("o1_empty", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(0), tag: 99, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.overlay("ov_nested", Overlay { width: Sizing::fixed(3), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 2, offset_y: 1, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.canvas("on", CanvasOptions { width: Sizing::fixed(3), height: Sizing::fixed(1), tag: 20, background: heme_ui_tokens::PackedColor::default(), focusable: false }));
v.canvas("o1b", CanvasOptions { width: Sizing::fixed(4), height: Sizing::fixed(1), tag: 11, background: heme_ui_tokens::PackedColor::default(), focusable: false });
});
v.overlay("ov_empty", Overlay { width: Sizing::fixed(2), height: Sizing::fixed(1), anchor: Anchor::Absolute, offset_x: 10, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("ZZ", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.overlay("ov2", Overlay { width: Sizing::fixed(5), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: 3, offset_y: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
v.canvas("o2a", CanvasOptions { width: Sizing::fixed(5), height: Sizing::fixed(1), tag: 30, background: heme_ui_tokens::PackedColor::default(), focusable: false });
v.canvas("o2b", CanvasOptions { width: Sizing::fixed(2), height: Sizing::fixed(1), tag: 31, background: heme_ui_tokens::PackedColor::default(), focusable: false });
});
v.canvas("b2", CanvasOptions { width: Sizing::fixed(3), height: Sizing::fixed(1), tag: 2, background: heme_ui_tokens::PackedColor::default(), focusable: false });
});
}

#[test]
fn r11_layered_canvas_iteration_visits_each_layer_in_declaration_order_with_exact_bounds() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u8> = Runtime::<u8>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let want_tags: [u32; 7] = [1, 2, 10, 11, 20, 30, 31];
let want_areas: [heme_ui_tokens::Area; 7] = [heme_ui_tokens::Area::new(0, 0, 4, 1), heme_ui_tokens::Area::new(0, 1, 3, 1), heme_ui_tokens::Area::new(1, 0, 2, 1), heme_ui_tokens::Area::new(1, 1, 4, 1), heme_ui_tokens::Area::new(2, 1, 3, 1), heme_ui_tokens::Area::new(3, 2, 5, 1), heme_ui_tokens::Area::new(3, 3, 2, 1)];
let mut seen_tags: Vec<u32> = Vec::with_capacity(8);
let mut seen_areas: Vec<heme_ui_tokens::Area> = Vec::with_capacity(8);
let _ = rt::sure(rt.render_with_canvas(1, |v| draw_layered_canvases(v), |d, l, _g| -> Result<_, std::convert::Infallible> {
assert!(d.active_canvas_slot != NO_NODE);
let slot: CanvasSlot = d.canvases[d.active_canvas_slot as u64 as usize];
let vis: heme_ui_tokens::Area = node_visible_inner_rect(d, l, slot.node as u64);
assert!((match canvas_area(d, l, slot.id) {
Some(a) => a == vis,
None => false,
}));
seen_tags.push(slot.tag);
seen_areas.push(vis);
Ok(())
}));
assert!(seen_tags.len() == 7 && seen_areas.len() == 7);
for k in 0u64..7 {
assert!(seen_tags[k as usize] == want_tags[k as usize] && seen_areas[k as usize] == want_areas[k as usize]);
}
assert!(rt.capture_row(0).contains("ZZ"));
assert_eq!(rt.view.decl.active_canvas_slot, NO_NODE);
// Warm second frame via paint_with_canvas reuses bucket buffers identically.
seen_tags.clear();
seen_areas.clear();
rt::sure(rt.paint_with_canvas(2, |v| draw_layered_canvases(v), |d, l, _g| -> Result<_, std::convert::Infallible> {
assert!(d.active_canvas_slot != NO_NODE);
let slot: CanvasSlot = d.canvases[d.active_canvas_slot as u64 as usize];
let vis: heme_ui_tokens::Area = node_visible_inner_rect(d, l, slot.node as u64);
seen_tags.push(slot.tag);
seen_areas.push(vis);
Ok(())
}));
assert!(seen_tags.len() == 7 && seen_areas.len() == 7);
for k in 0u64..7 {
assert!(seen_tags[k as usize] == want_tags[k as usize] && seen_areas[k as usize] == want_areas[k as usize]);
}
assert_eq!(rt.view.decl.active_canvas_slot, NO_NODE);
Ok(())
});
}

pub(crate) fn find_substr(hay: &[u8], needle: &str) -> u64 {
let n: u64 = needle.len() as u64;
let none: u64 = hay.len() as u64 + 1;
if n == 0 || (hay.len() as u64) < n {
return none;
}
let mut i: u64 = 0;
while i + n <= hay.len() as u64 {
let mut ok: bool = true;
for j in 0..n {
if hay[(i + j) as usize] != needle.as_bytes()[j as usize] {
ok = false;
break;
}
}
if ok {
return i;
}
i += 1;
}
none
}

pub(crate) fn check_progress_exit(mode: u8) -> bool {
{
let mut inp: PipePair = PipePair { read: -1, write: -1 };
let mut outp: PipePair = PipePair { read: -1, write: -1 };
let p1: bool = match 'try_38: {
let _ = match rt::host::sys::proc_sys::pipe(&mut inp) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let p2: bool = p1 && (match 'try_39: {
let _ = match rt::host::sys::proc_sys::pipe(&mut outp) { Ok(v) => v, Err(e) => break 'try_39 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let reg: bool = p2 && ((mode != 1 && mode != 4) || (match 'try_40: {
let _ = match rt::os::exit_cleanup::register(outp.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_40 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
let res: bool = if reg {
let mut h: heme_terminal::Host = heme_terminal::Host::from_fds(inp.read, outp.write);
let wch: heme_terminal::WakeChannel = heme_terminal::WakeChannel::open();
let mut rth: Runtime<u8> = Runtime::<u8>::new(12, 2, heme_ui_tokens::Theme::Dark, &test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false), &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let pre_ok: bool = if mode == 1 || mode == 4 {
rth.set_cursor_shape(heme_terminal::CursorShape::Bar);
rth.set_progress(heme_terminal::ProgressState::Indeterminate);
let _ = rth.render(1, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let fl: bool = rth.flush(&mut h);
let wrote_pre: Bytes = drain_fd(outp.read);
fl && count_substr(&wrote_pre, "\u{1b}]9;4;3;0\u{1b}\\") == 1
} else if mode == 2 {
rth.set_progress(heme_terminal::ProgressState::Indeterminate);
true
} else if mode == 3 {
rth.set_progress(heme_terminal::ProgressState::Indeterminate);
let _ = rth.render(1, |v| v.text("A", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let fl1: bool = rth.flush(&mut h);
rth.set_progress(heme_terminal::ProgressState::Hidden);
let _ = rth.render(2, |v| v.text("B", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let fl2: bool = rth.flush(&mut h);
let _ = drain_fd(outp.read);
fl1 && fl2
} else {
true
};
let rx_ch: Channel<u8> = rt::Channel::<u8>::new(4);
if mode != 4 {
let _ = match 'try_41: {
match rt::host::os::libc::write(inp.write, b"q") { Ok(v) => v, Err(e) => break 'try_41 Err(e) };
Ok(0i64)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
let mut app: LoopApp = LoopApp { draws: 0, msgs: 0, saw_x: false, quit_on_msg: false };
let mut rc: i32 = 0;
let mut poll_err_ok: bool = true;
if mode == 4 {
// A second WakeChannel open fails with -EBUSY (gen == 0), so poll_host fails
// with status != 0 without tearing down `h` while `outp.write` stays open.
let bad_wch: heme_terminal::WakeChannel = heme_terminal::WakeChannel::open();
poll_err_ok = !bad_wch.is_open();
rc = run_with_host(&mut rth, &mut app, h, &RunConfig { tick_ms: 5, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, title: Str::new(), init_cap: 256 }, &bad_wch, &rx_ch, loop_draw, loop_on, loop_on_event);
heme_terminal::WakeChannel::close(bad_wch);
} else {
rc = run_with_host(&mut rth, &mut app, h, &RunConfig { tick_ms: 5, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, title: Str::new(), init_cap: 256 }, &wch, &rx_ch, loop_draw, loop_on, loop_on_event);
}
let _ = rt::Channel::into_vec(rx_ch);
heme_terminal::WakeChannel::close(wch);
let wrote: Bytes = drain_fd(outp.read);
let view = &wrote[..];
let n_indet: u64 = count_substr(view, "\u{1b}]9;4;3;0\u{1b}\\");
let n_hide: u64 = count_substr(view, "\u{1b}]9;4;0;0\u{1b}\\");
let n_any: u64 = count_substr(view, "\u{1b}]9;4;");
let post_ok: bool = if mode == 0 || mode == 3 {
n_any == 0
} else if mode == 1 || mode == 4 {
let p_hide: u64 = find_substr(view, "\u{1b}]9;4;0;0\u{1b}\\");
let p_cur: u64 = find_substr(view, "\u{1b}[0 q");
n_indet == 0 && n_hide == 1 && p_hide < p_cur && p_cur < view.len() as u64 && matches!(rth.progress, heme_terminal::ProgressState::Hidden)
} else {
let p_indet: u64 = find_substr(view, "\u{1b}]9;4;3;0\u{1b}\\");
let p_hide: u64 = find_substr(view, "\u{1b}]9;4;0;0\u{1b}\\");
n_indet == 1 && n_hide == 1 && p_indet < p_hide && p_hide < view.len() as u64 && matches!(rth.progress, heme_terminal::ProgressState::Hidden)
};
let rc_ok: bool = if mode == 4 {
rc != 0
} else {
rc == 0
};
pre_ok && poll_err_ok && rc_ok && post_ok
} else {
false
};
if inp.read >= 0 {
let _ = match 'try_42: {
match rt::os::close(rt::os::from_raw(inp.read)) { Ok(v) => v, Err(e) => break 'try_42 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if inp.write >= 0 {
let _ = match 'try_43: {
match rt::os::close(rt::os::from_raw(inp.write)) { Ok(v) => v, Err(e) => break 'try_43 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.read >= 0 {
let _ = match 'try_44: {
match rt::os::close(rt::os::from_raw(outp.read)) { Ok(v) => v, Err(e) => break 'try_44 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.write >= 0 {
let _ = match 'try_45: {
match rt::os::close(rt::os::from_raw(outp.write)) { Ok(v) => v, Err(e) => break 'try_45 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
res
}
}

#[test]
fn r11_run_with_host_clears_active_progress_on_exit_and_skips_when_unset() {
rt::testing::check(|| {
let (ok0, ok1, ok2, ok3, ok4) = {
(check_progress_exit(0), check_progress_exit(1), check_progress_exit(2), check_progress_exit(3), check_progress_exit(4))
};
assert!(ok0);
assert!(ok1);
assert!(ok2);
assert!(ok3);
assert!(ok4);
Ok(())
});
}

#[test]
fn layered_paint_each_canvas_and_canvas_lookups_honor_active_canvas_slot_directly() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let n_canv: u64 = 64;
let mut rt: Runtime<u8> = Runtime::<u8>::new(64, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let mut visits: u64 = 0;
let mut tag_sum: u64 = 0;
rt::sure(rt.paint_with_canvas(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.overlay("ov", Overlay { width: Sizing::fixed(64), height: Sizing::fixed(1), anchor: Anchor::Absolute, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.row_keyed("rr", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
for i in 0u64..n_canv {
v.canvas(&rt::text(&[&"c", &i]), CanvasOptions { width: Sizing::fixed(1), height: Sizing::fixed(1), tag: (i + 1) as u32, background: heme_ui_tokens::PackedColor::default(), focusable: false });
}
}))), |d, l, g| -> Result<_, std::convert::Infallible> {
assert!(d.active_canvas_slot != NO_NODE);
let act: u64 = d.active_canvas_slot as u64;
let want_tag: u32 = (act + 1) as u32;
let want_id: Id = d.canvases[act as usize].id;
let other_tag: u32 = if act == 0 {
2
} else {
1
};
assert!(matches!(canvas_area(d, l, want_id), Some(_)));
assert!(matches!(canvas_area_by_tag(d, l, want_tag), Some(_)));
assert!(matches!(canvas_area_by_tag(d, l, other_tag), None));
assert!(matches!(canvas_origin(d, l, want_id), Some(_)));
paint_each_canvas(d, l, g, |slot, vis, g| {
assert_eq!(slot.tag, want_tag);
visits += 1;
tag_sum += slot.tag as u64;
let _ = heme_terminal::put_str(g, vis.x as u64, vis.y as u64, "X", heme_terminal::default_style());
});
Ok(())
}));
assert!(visits == n_canv && tag_sum == n_canv * (n_canv + 1) / 2);
let _ = rt.commit();
assert_eq!(rt.capture_row(0).len() as u64, n_canv);
// Out-of-bounds active_canvas_slot yields empty range with no callbacks.
rt.view.decl.active_canvas_slot = 999;
let mut extra: u64 = 0;
paint_each_canvas(&rt.view.decl, &rt.laid, &mut rt.grid, |_s, _v, _g| {
extra += 1;
});
assert!(extra == 0 && matches!(canvas_area_by_tag(&rt.view.decl, &rt.laid, 1), None));
rt.view.decl.active_canvas_slot = NO_NODE;
Ok(())
});
}

#[derive(Clone, Debug)]
pub(crate) struct R14InputApp {
pub input: TextInputState,
}

pub(crate) fn nest_deep_overlay(v: &mut View<u8>, rem: u64) {
if rem == 0 {
v.overlay("deep", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(1), padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
return;
}
v.box_keyed("n", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| nest_deep_overlay(v, rem - 1));
}

pub(crate) fn r14_input_draw(s: &mut R14InputApp, v: &mut View<u8>) {
text_input_themed(v, "q", &mut s.input, "type", TextInputOptions { height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Fill, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
}

#[test]
fn r14_draw_mut_textinputstate_resize_drag_release_hover_depth_128_trap_inner_collapse_lint_vlist_total_0_anchor_right() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
// 1. draw can directly render a retained TextInputState via text_input(mut s.input).
let mut ia: R14InputApp = R14InputApp { input: TextInputState::single_line() };
let mut rti: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rti.render(1, |v| r14_input_draw(&mut ia, v));
assert!(rti.capture_text().contains("type"));
// 2. MOUSE_DRAG and MOUSE_RELEASE update pointer coordinates & hover; resize clears OOB pointer.
let mut rtm: Runtime<u8> = Runtime::<u8>::new(20, 5, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rtm.render(1, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
let a_id: Id = Id::root().child("root").child("a");
let b_id: Id = Id::root().child("root").child("b");
let _ = rtm.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0));
assert!(rtm.mouse_row == 0 && rtm.hovered_id() == a_id);
let _ = rtm.route_event(mouse_ev(heme_terminal::MOUSE_DRAG, 0, 0, 1));
assert!(rtm.mouse_row == 1 && rtm.hovered_id() == b_id);
let _ = rtm.route_event(mouse_ev(heme_terminal::MOUSE_RELEASE, 0, 15, 3));
assert!(rtm.mouse_col == 15 && rtm.mouse_row == 3);
rtm.resize(10, 2);
assert!(rtm.mouse_col == -1 && rtm.mouse_row == -1 && rtm.hovered_id().is_none());
let _ = rtm.render(2, |v| {
assert!(v.mouse_col() == -1 && v.mouse_row() == -1);
});
// OOB MOUSE_PRESS clears hover and returns .None without activating a click or backdrop handler.
assert!(matches!(rtm.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 99, 99)), None));
assert!(rtm.mouse_col == -1 && rtm.mouse_row == -1);
// Resizing while pointer is still in bounds preserves coordinates.
let _ = rtm.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 2, 1));
rtm.resize(8, 4);
assert!(rtm.mouse_col == 2 && rtm.mouse_row == 1);
// 3. Trapping overlay nested past tui.engine.MAX_TREE_DEPTH (128) does not capture focus or block root clicks.
let mut rtd: Runtime<u8> = Runtime::<u8>::new(20, 5, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rtd.render(1, |v| v.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("ok", "OK", 7, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
nest_deep_overlay(v, 128);
}));
assert_eq!(active_trap_in_layout(&rtd.view.decl, &rtd.laid), NO_NODE);
assert_eq!(active_trap(&rtd.view.decl), NO_NODE);
assert!(!rtd.focus.in_trap);
match rtd.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0)) {
Some(ix) => { assert_eq!(rtd.view.msgs[ix as u64 as usize], 7); },
None => { assert!(false); },
}
// Standalone tui.engine.FocusState.sync_with_layout without sync_collapsed_focus keeps unlaid trap ignored in next/set.
let mut sv: View<u8> = View::<u8>::new(256, 20, 5, &rtd.view.theme.clone());
sv.col_keyed("r", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("b1", "B1", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b2", "B2", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
nest_deep_overlay(v, 128);
});
let mut sl: Laid = Laid::new(256);
layout(&sv.decl, 20, 5, &mut sl);
let mut sf: FocusState = FocusState::new();
sf.sync_with_layout(&sv.decl, &sl);
let b1_id: Id = Id::root().child("r").child("b1");
let b2_id: Id = Id::root().child("r").child("b2");
assert!(sf.current == b1_id && sf.next(&sv.decl) && sf.current == b2_id);
assert!(sf.set(&sv.decl, b1_id) && sf.current == b1_id);
// 4. Default-padded button squeezed to 1x1 (inner width 0) triggers zero_size_interactive in lint_layout and audit_frame.
let mut rtc: Runtime<u8> = Runtime::<u8>::new(10, 1, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rtc.render(1, |v| v.col_keyed("c", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("tiny", "X", 1, ButtonOptions { width: Sizing::fixed(1), padding: Insets::x(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false })));
let lissues: Vec<LayoutIssue> = lint_layout(&rtc.view.decl, &rtc.laid);
let mut saw_lint: bool = false;
for i in 0..lissues.len() as u64 {
if lissues[i as usize].message.contains("collapsed") {
saw_lint = true;
}
}
assert!(saw_lint);
let aissues: Vec<AuditIssue> = audit_frame(&rtc.view.decl, &rtc.laid, &rtc.grid);
let mut saw_zsi: bool = false;
for i in 0..aissues.len() as u64 {
if aissues[i as usize].rule == "zero_size_interactive" {
saw_zsi = true;
}
}
assert!(saw_zsi);
// 5. VList with 10,000 zero-height rows returns empty visible_range when overscan == 0.
let mut vl: VList = VList::new(16);
for _i in 0u64..10000 {
let _ = VList::push(&mut vl, 0);
}
let vr: VisibleRange = VList::visible_range(&vl, 10, 0);
assert!(vr.first == 0 && vr.end == 0);
let vro: VisibleRange = VList::visible_range(&vl, 10, 3);
assert!(vro.first == 0 && vro.end == 3);
// 6. Anchor.Right vertically centers (y == 8 in 40x20 for h == 4), distinct from Anchor.TopRight (y == 0).
let mut rto: Runtime<u8> = Runtime::<u8>::new(40, 20, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rto.render(1, |v| {
v.overlay("rr", Overlay { width: Sizing::fixed(12), height: Sizing::fixed(4), border: Border::Rounded, padding: Insets::x(1), anchor: Anchor::Right, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
v.overlay("tr", Overlay { width: Sizing::fixed(12), height: Sizing::fixed(4), border: Border::Rounded, padding: Insets::x(1), anchor: Anchor::TopRight, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |_| {});
});
let rri: u64 = rto.view.decl.find(Id::root().child("rr")) as u64;
let tri: u64 = rto.view.decl.find(Id::root().child("tr")) as u64;
assert!(rto.laid.rect[rri as usize].x == 28 && rto.laid.rect[rri as usize].y == 8);
assert!(rto.laid.rect[tri as usize].x == 28 && rto.laid.rect[tri as usize].y == 0);
Ok(())
});
}

#[test]
fn r15_runtime_route_event_termversion_enables_and_revokes_enc_rep_on_kitty_then_alacritty() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rtr: Runtime<u8> = Runtime::<u8>::new(40, 12, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(!rtr.caps.rep && !rtr.enc.rep);
let _ = rtr.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Kitty, major: 0, minor: 35, patch: 0 });
assert!(rtr.caps.rep && rtr.enc.rep);
let _ = rtr.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Alacritty, major: 0, minor: 13, patch: 0 });
assert!(!rtr.caps.rep && !rtr.enc.rep);
Ok(())
});
}

pub(crate) fn r16_resize(cols: u32, rows: u32, inband: bool) -> heme_terminal::Event {
heme_terminal::Event::Resize { cols, rows, width: 0, height: 0, inband }
}

pub(crate) fn r16_expect_redraw<Msg>(rt: &Runtime<Msg>) -> bool {
rt.is_dirty() && rt.layout_dirty && heme_terminal::damaged_row_count(&rt.grid) == rt.grid.rows && rt.grid.front_a[0] == 0xffff_ffff_ffff_ffff && !rt.enc.pen_known && !rt.enc.pos_known && !rt.enc.cursor_known
}

#[test]
fn r16_late_capability_events_trigger_terminal_redraw() {
rt::testing::check(|| {
let wc: heme_terminal::Caps = heme_terminal::caps_from_term_env(&heme_terminal::Env { term_name: Str::lit("alacritty"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(wc.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let mut rt_m: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &wc, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt_m.render(1, |v| draw_basic(v)) > 0);
rt_m.enc.pos_known = true;
let _ = rt_m.route_event(heme_terminal::Event::Mode { mode: 2027, value: 1 });
assert!(rt_m.caps.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(r16_expect_redraw(&rt_m));
assert!(rt_m.render(2, |v| draw_basic(v)) > 0);
let c256: heme_terminal::Caps = test_caps(ColorDepth::C256, heme_terminal::Glyphs::Octant, false);
let mut rt_t: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &c256, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt_t.render(1, |v| draw_basic(v)) > 0);
rt_t.enc.pos_known = true;
let _ = rt_t.route_event(heme_terminal::Event::Truecolor);
assert!(rt_t.caps.color == ColorDepth::Truecolor);
assert!(r16_expect_redraw(&rt_t));
assert!(rt_t.render(2, |v| draw_basic(v)) > 0);
// TermVersion redraws even when caps already match except encoder flag drift (bce/rep/explicit_cursor_pos).
let sc: heme_terminal::Caps = test_caps(ColorDepth::C256, heme_terminal::Glyphs::Block, false);
let mut rt_v: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &sc, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt_v.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(rt_v.render(1, |v| draw_basic(v)) > 0);
rt_v.enc.bce = true;
rt_v.enc.pos_known = true;
let _ = rt_v.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(!rt_v.enc.bce && r16_expect_redraw(&rt_v));
assert!(rt_v.render(2, |v| draw_basic(v)) > 0);
rt_v.enc.explicit_cursor_pos = false;
rt_v.enc.pos_known = true;
let _ = rt_v.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(rt_v.enc.explicit_cursor_pos && r16_expect_redraw(&rt_v));
Ok(())
});
}

#[test]
fn r16_runtime_out_cap_0x0_resize_inband_dedup_and_per_event_resumed_provenance() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let big: Runtime<u8> = Runtime::<u8>::new(1024, 512, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(big.out.capacity() <= 262_144 && big.out.capacity() > 0);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 6, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(1, |v| draw_basic(v));
assert!(!rt.is_dirty());
// Non-resumed 0-dimension resizes are ignored without collapsing to 1x1.
let _ = rt.route_event(r16_resize(0, 0, false));
let _ = rt.route_event(r16_resize(0, 8, false));
let _ = rt.route_event(r16_resize(8, 0, false));
assert!(rt.cols == 20 && rt.rows == 6 && !rt.is_dirty());
// Same-size non-inband resize still repaints before any in-band resize is seen.
let _ = rt.route_event(r16_resize(20, 6, false));
assert!(rt.is_dirty());
let _ = rt.render(2, |v| draw_basic(v));
// In-band resize applies once; matching host echo is deduped.
let _ = rt.route_event(r16_resize(30, 10, true));
assert!(rt.cols == 30 && rt.rows == 10 && rt.is_dirty());
let _ = rt.render(3, |v| draw_basic(v));
assert!(!rt.is_dirty());
let _ = rt.route_event(r16_resize(30, 10, false));
assert!(!rt.is_dirty());
let _ = rt.route_event(r16_resize(30, 10, true));
assert!(!rt.is_dirty());
// Inline terminal tracks terminal rows so host echo matches in-band resize even when clamped.
let mut rti: Runtime<u32> = Runtime::<u32>::new(20, 10, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 4, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rti.render(1, |v| draw_basic(v));
let _ = rti.route_event(r16_resize(20, 12, true));
assert!(rti.rows == 4 && rti.enc.area == 4 && rti.is_dirty());
let _ = rti.render(2, |v| draw_basic(v));
assert!(!rti.is_dirty());
let _ = rti.route_event(r16_resize(20, 12, false));
assert!(!rti.is_dirty());
// Draining an ordinary + resumed resize followed by a key latches pending_resumed so routing
// either ONLY the coalesced last event or both in order triggers the resume redraw exactly once.
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(8);
rt.step_host_bytes(b"\x1b[=48;10;30;0;0t\x1b[=49;10;30;0;0tx", true, 10_000, &mut evs);
assert!(evs.len() == 3 && !rt.keys.cursor.resumed);
let _ = rt.route_event(evs[1]);
assert!(rt.is_dirty() && rt.cols == 30 && rt.rows == 10 && all_rows_invalidated(&rt.grid));
let _ = rt.render(4, |v| draw_basic(v));
assert!(!rt.is_dirty());
evs.clear();
rt.step_host_bytes(b"\x1b[=48;10;30;0;0t\x1b[=49;10;30;0;0ty", true, 15_000, &mut evs);
let _ = rt.route_event(evs[0]);
assert!(rt.is_dirty());
let _ = rt.render(5, |v| draw_basic(v));
let _ = rt.route_event(evs[1]);
assert!(!rt.is_dirty());
// Resumed 0x0 report keeps existing dimensions and still triggers redraw.
evs.clear();
rt.step_host_bytes(b"\x1b[=49;0;0;0;0ty", true, 20_000, &mut evs);
assert!(evs.len() == 2 && !rt.keys.cursor.resumed);
let _ = rt.route_event(evs[0]);
assert!(rt.cols == 30 && rt.rows == 10 && rt.is_dirty() && all_rows_invalidated(&rt.grid));
Ok(())
});
}

#[test]
fn r16_inline_resume_calls_encoder_note_resume_and_wait_resize_distinguishes_ordinary_resize_from_wait_resumed() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 10, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 3, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(1, |v| draw_basic(v));
// Simulate cursor resting on row 2, col 5 of the inline area.
rt.enc.row = 2;
rt.enc.col = 5;
// Establish an in-band resize first; an ordinary WAIT_RESIZE (no WAIT_RESUMED) must NOT
// treat it as a resume, must NOT reset enc.row/col, and must stay deduplicated.
let _ = rt.route_event(heme_terminal::Event::Resize { cols: 20, rows: 10, width: 0, height: 0, inband: true });
rt.dirty = false;
let ws_same: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 10, ws_col: 20, ws_xpixel: 0, ws_ypixel: 0 };
apply_wait_resize(&mut rt, ws_same, heme_terminal::WAIT_RESIZE);
assert!(!rt.is_dirty() && rt.enc.row == 2 && rt.enc.col == 5);
// Ordinary 0x0 WAIT_RESIZE is ignored and keeps enc.row/col intact.
let ws_zero: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 0, ws_col: 0, ws_xpixel: 0, ws_ypixel: 0 };
apply_wait_resize(&mut rt, ws_zero, heme_terminal::WAIT_RESIZE);
assert!(!rt.is_dirty() && rt.enc.row == 2 && rt.enc.col == 5);
// Ordinary non-resumed resize to a new size forgets pen/pos but retains tracked inline row/col.
let ws_wide: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 10, ws_col: 24, ws_xpixel: 0, ws_ypixel: 0 };
apply_wait_resize(&mut rt, ws_wide, heme_terminal::WAIT_RESIZE);
assert!(rt.is_dirty() && rt.cols == 24 && rt.enc.row == 2 && rt.enc.col == 5);
let _ = rt.render(2, |v| draw_basic(v));
let ord_s: Str = rt::text::from_utf8_lossy(&rt.out);
assert!(ord_s.contains("\r\u{1b}[2A\u{1b}[0m\u{1b}[J"));
// Now deliver WAIT_RESIZE | WAIT_RESUMED with stale inline row 2: note_resume resets row/col to 0
// so td_area erases directly at row 0 without emitting CSI 2 A before ED below (the later
// `\n\n\u{1b}[2A` is td_area reserving `area - 1` lines after erasing).
rt.enc.row = 2;
rt.enc.col = 5;
let _ = rt.route_event(heme_terminal::Event::Resize { cols: 24, rows: 10, width: 0, height: 0, inband: true });
rt.dirty = false;
apply_wait_resize(&mut rt, ws_wide, heme_terminal::WAIT_RESIZE | heme_terminal::WAIT_RESUMED);
assert!(rt.is_dirty() && rt.enc.row == 0 && rt.enc.col == 0);
let _ = rt.render(3, |v| draw_basic(v));
let out_s: Str = rt::text::from_utf8_lossy(&rt.out);
assert!(out_s.contains("\r\u{1b}[0m\u{1b}[J") && !out_s.contains("\r\u{1b}[2A") && !out_s.contains("\r\u{1b}[1A"));
// WAIT_RESUMED alone with 0x0 size still resets enc.row/col and keeps dimensions.
rt.enc.row = 2;
rt.enc.col = 4;
apply_wait_resize(&mut rt, ws_zero, heme_terminal::WAIT_RESUMED);
assert!(rt.is_dirty() && rt.cols == 24 && rt.rows == 3 && rt.enc.row == 0 && rt.enc.col == 0);
// In-band CSI = 49 t resume report via step_host_bytes also resets enc.row/col to 0.
rt.enc.row = 2;
rt.enc.col = 3;
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(4);
rt.step_host_bytes(b"\x1b[=49;10;24;0;0t", true, 5_000, &mut evs);
assert_eq!(evs.len() as u64, 1);
let _ = rt.route_event(evs[0]);
assert!(rt.is_dirty() && rt.enc.row == 0 && rt.enc.col == 0);
// Latched pending_resumed + ordinary WAIT_RESIZE (without WAIT_RESUMED) still applies resume.
rt.enc.row = 2;
rt.enc.col = 1;
rt.pending_resumed = true;
rt.dirty = false;
apply_wait_resize(&mut rt, ws_wide, heme_terminal::WAIT_RESIZE);
assert!(rt.is_dirty() && !rt.pending_resumed && rt.enc.row == 0 && rt.enc.col == 0);
Ok(())
});
}

#[test]
fn r16_anonymous_hover_owner_id_key_tab_modifier_guard_misplaced_on_backdrop_click_and_flush_idempotency() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(1, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row_keyed("row_a", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("Alpha", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.on_hover(11);
})));
match rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 1, 0)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 11); },
None => { assert!(false); },
}
assert!(matches!(rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 2, 0)), None));
// Replace keyed row while keeping the anonymous text node at the exact same decl index.
let _ = rt.render(2, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.row_keyed("row_b", Box { width: Sizing::fixed(10), height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text("Beta", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.on_hover(22);
})));
match rt.route_event(mouse_ev(heme_terminal::MOUSE_MOVE, 0, 1, 0)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 22); },
None => { assert!(false); },
}
// KEY_TAB cycles focus only for bare Tab and Shift+Tab (ignoring lock bits).
let mut rtk: Runtime<u32> = Runtime::<u32>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rtk.render(1, |v| draw_two(v));
let id_a: Id = Id::root().child("root").child("a");
let id_b: Id = Id::root().child("root").child("b");
assert!(rtk.focus.current == id_a);
let bad_tab: [u8; 6] = [heme_terminal::MOD_CTRL, heme_terminal::MOD_ALT, heme_terminal::MOD_SUPER, 16, 32, heme_terminal::MOD_CTRL | heme_terminal::MOD_SHIFT];
for mi in 0u64..6 {
let _ = rtk.route_event(heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: bad_tab[mi as usize], kind: heme_terminal::KEY_PRESS, key: 0, us_key: None });
assert!(rtk.focus.current == id_a);
}
let _ = rtk.route_event(heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None });
assert!(rtk.focus.current == id_b);
let _ = rtk.route_event(heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None });
assert!(rtk.focus.current == id_a);
let _ = rtk.route_event(heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: 64, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None });
assert!(rtk.focus.current == id_b);
// KEY_ENTER and Space also ignore lock bits (CapsLock 64 / NumLock 128) via tui.engine.KEY_MOD_MASK.
assert!(matches!(rtk.route_event(heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: 64, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }), Some(_)));
assert!(matches!(rtk.route_event(heme_terminal::Event::Key { code: 32, mods: 128, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }), Some(_)));
assert!(matches!(rtk.route_event(heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: 192, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }), Some(_)));
assert!(matches!(rtk.route_event(heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: heme_terminal::MOD_CTRL | 64, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None }), None));
// Misplaced on_backdrop_click after an unrelated sibling does not attach to or overwrite earlier overlay.
let mut rto: Runtime<u32> = Runtime::<u32>::new(20, 6, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rto.render(1, |v| {
v.overlay("ov", Overlay { width: Sizing::fixed(4), height: Sizing::fixed(2), anchor: Anchor::Absolute, offset_x: 10, offset_y: 2, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.text("m", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
v.text("unrelated", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.on_backdrop_click(99);
});
assert_eq!(rto.view.decl.overlays[0].backdrop_msg_idx, NO_MSG);
assert_eq!(rto.view.msgs.len() as u64, 0);
assert!(matches!(rto.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0)), None));
// Runtime.flush is idempotent and skips already-consumed cursor-shape prefix on retry.
{
let ok: bool = {
let mut inp: PipePair = PipePair { read: -1, write: -1 };
let mut outp: PipePair = PipePair { read: -1, write: -1 };
let p1: bool = match 'try_51: {
let _ = match rt::host::sys::proc_sys::pipe(&mut inp) { Ok(v) => v, Err(e) => break 'try_51 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let p2: bool = p1 && (match 'try_52: {
let _ = match rt::host::sys::proc_sys::pipe(&mut outp) { Ok(v) => v, Err(e) => break 'try_52 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let reg: bool = p2 && (match 'try_53: {
let _ = match rt::os::exit_cleanup::register(outp.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_53 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if reg {
let mut h: heme_terminal::Host = heme_terminal::Host::from_fds(inp.read, outp.write);
let mut rth: Runtime<u8> = Runtime::<u8>::new(12, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rth.set_cursor_shape(heme_terminal::CursorShape::Bar);
let len1: u64 = rth.render(1, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let f1: bool = rth.flush(&mut h);
let w1: Bytes = drain_fd(outp.read);
let f2: bool = rth.flush(&mut h);
let w2: Bytes = drain_fd(outp.read);
// Simulate retry after set_cursor_shape succeeded and set_inline_rows/write failed.
rth.set_cursor_shape(heme_terminal::CursorShape::Underline);
let _ = rth.render(2, |v| v.text("BYE", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let cur_end: u64 = rth.out_cursor_end;
rth.host_cursor_dirty = false;
rth.out_written_from = cur_end;
rth.out_cursor_end = 0;
let f3: bool = rth.flush(&mut h);
let w3: Bytes = drain_fd(outp.read);
let f4: bool = rth.flush(&mut h);
let w4: Bytes = drain_fd(outp.read);
// Consecutive unchanged encodes after set_title / set_progress must not drop
// pending host metadata when flush runs only after the second render.
rth.set_title("T2");
rth.set_progress(heme_terminal::ProgressState::Normal(42));
let _ = rth.render(3, |v| v.text("BYE", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let _ = rth.render(4, |v| v.text("BYE", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let f5: bool = rth.flush(&mut h);
let w5: Bytes = drain_fd(outp.read);
let f6: bool = rth.flush(&mut h);
let w6: Bytes = drain_fd(outp.read);
let prog_active: bool = rth.host_progress_active;
// Updating progress after render 1 without a second render must flush the latest value.
let _ = rth.render(5, |v| v.text("HI2", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
rth.set_progress(heme_terminal::ProgressState::Hidden);
let f7: bool = rth.flush(&mut h);
let w7: Bytes = drain_fd(outp.read);
let prog_cleared: bool = !rth.host_progress_active;
// Direct flush of metadata updated after render must clear rt.meta_dirty so a
// subsequent unchanged render/flush emits 0 bytes (no duplicate OSC/DECSCUSR).
let dup_len0: u64 = rth.render(6, |v| v.text("HI2", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let f7b: bool = rth.flush(&mut h);
let w7b: Bytes = drain_fd(outp.read);
rth.set_title("T3");
rth.set_progress(heme_terminal::ProgressState::Normal(10));
rth.set_cursor_shape(heme_terminal::CursorShape::Bar);
let f8: bool = rth.flush(&mut h);
let w8: Bytes = drain_fd(outp.read);
let dup_len1: u64 = rth.render(7, |v| v.text("HI2", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let f9: bool = rth.flush(&mut h);
let w9: Bytes = drain_fd(outp.read);
let meta_clean: bool = rth.meta_dirty == 0;
let _ = heme_terminal::Host::close(h);
f1 && f2 && f3 && f4 && f5 && f6 && f7 && f7b && f8 && f9 && dup_len0 == 0 && w7b.is_empty() && !w8.is_empty() && dup_len1 == 0 && w9.is_empty() && meta_clean && rth.out_flushed && rth.out_written_from == 0 && !w1.is_empty() && w2.is_empty() && cur_end > 0 && count_substr(&w3, "\u{1b}[4 q") == 0 && count_substr(&w3, "BYE") == 1 && w4.is_empty() && count_substr(&w5, "\u{1b}]2;T2\u{1b}\\") == 1 && count_substr(&w5, "\u{1b}]9;4;1;42\u{1b}\\") == 1 && w6.is_empty() && prog_active && count_substr(&w7, "\u{1b}]9;4;0;0\u{1b}\\") == 1 && prog_cleared && len1 > 0
} else {
false
};
if inp.read >= 0 {
let _ = match 'try_54: {
match rt::os::close(rt::os::from_raw(inp.read)) { Ok(v) => v, Err(e) => break 'try_54 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if inp.write >= 0 {
let _ = match 'try_55: {
match rt::os::close(rt::os::from_raw(inp.write)) { Ok(v) => v, Err(e) => break 'try_55 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.read >= 0 {
let _ = match 'try_56: {
match rt::os::close(rt::os::from_raw(outp.read)) { Ok(v) => v, Err(e) => break 'try_56 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.write >= 0 {
let _ = match 'try_57: {
match rt::os::close(rt::os::from_raw(outp.write)) { Ok(v) => v, Err(e) => break 'try_57 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r19_runtime_new_and_runtime_resize_keep_enc_rows_clamped_synced_with_max_term_rows() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let big: u16 = (heme_terminal::MAX_TERM_ROWS + 10) as u16;
let mut rt_big: Runtime<u8> = Runtime::<u8>::new(80, big, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt_big.enc.rows_clamped);
rt_big.resize(80, 24);
assert!(!rt_big.enc.rows_clamped);
let mut rt: Runtime<u8> = Runtime::<u8>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(!rt.enc.rows_clamped);
let _ = rt.route_event(heme_terminal::Event::Resize { cols: 80, rows: big as u32, width: 0, height: 0, inband: false });
assert!(rt.enc.rows_clamped);
rt.resize(80, 24);
assert!(!rt.enc.rows_clamped);
rt.resize(80, big);
assert!(rt.enc.rows_clamped);
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShiftHoverApp {
pub last_msg: u8,
}

pub(crate) fn shift_hover_draw(_s: &mut ShiftHoverApp, v: &mut View<u8>) {
let row_id: Id = v.child_id("row");
let btn_id: Id = row_id.child("btn");
let foc: bool = v.is_focused(btn_id);
let hov: bool = v.is_hovered(btn_id);
v.row_keyed("row", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
if !foc {
v.spacer(Sizing::fixed(1), Sizing::fixed(1));
}
let lbl: Str = if hov {
Str::lit("HOV")
} else {
Str::lit("OFF")
};
let msg: u8 = if hov {
2
} else {
1
};
v.button("btn", &lbl, msg, ButtonOptions { width: Sizing::fixed(5), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
}

pub(crate) fn shift_hover_on(s: &mut ShiftHoverApp, msg: u8) -> Action {
s.last_msg = msg;
Action::None
}

pub(crate) fn osc_draw(v: &mut View<u8>) {
let btn_id: Id = v.child_id("row").child("btn");
let hov: bool = v.is_hovered(btn_id);
v.row_keyed("row", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
if hov {
v.spacer(Sizing::fixed(4), Sizing::fixed(1));
}
v.button("btn", "X", 1, ButtonOptions { width: Sizing::fixed(3), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EscWakeApp {
pub saw_esc: bool,
}

pub(crate) fn esc_wake_on_event(s: &mut EscWakeApp, ev: heme_terminal::Event, _rx: &[u8]) -> Action {
if let heme_terminal::Event::Key { code, .. } = ev {
if code == heme_terminal::KEY_ESCAPE {
s.saw_esc = true;
return Action::Quit;
}
}
Action::None
}

#[test]
fn r21_chained_focus_then_hover_settles_label_msg_oscillating_layout_stays_dirty_and_expired_deadline_fires_on_wake_resize() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u8> = Runtime::<u8>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt.mouse_col = 0;
rt.mouse_row = 0;
let mut app: ShiftHoverApp = ShiftHoverApp { last_msg: 0 };
let _ = rt.render(1, |v| shift_hover_draw(&mut app, v));
assert!(!rt.is_dirty() && !rt.layout_dirty);
assert!(rt.capture_row(0).contains("HOV"));
match rt.route_event(mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0)) {
Some(ix) => { assert_eq!(rt.view.msgs[ix as u64 as usize], 2); },
None => { assert!(false); },
}
// paint_with_canvas + commit and oscillating layout exhaustion.
let mut rto: Runtime<u8> = Runtime::<u8>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rto.mouse_col = 0;
rto.mouse_row = 0;
rt::sure(rto.paint_with_canvas(1, |v| osc_draw(v), |_d, _l, _g| -> Result<_, std::convert::Infallible> { Ok(()) }));
assert!(rto.is_dirty() && rto.layout_dirty);
let _ = rto.commit();
assert!(rto.is_dirty() && rto.layout_dirty);
// Batched dispatch also keeps layout_dirty when oscillating and settles chained focus->hover.
let mut rtd: Runtime<u8> = Runtime::<u8>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rtd.mouse_col = 0;
rtd.mouse_row = 0;
let evs: Vec<heme_terminal::Event> = vec![mouse_ev(heme_terminal::MOUSE_PRESS, 0, 0, 0), mouse_ev(heme_terminal::MOUSE_RELEASE, 0, 0, 0)];
let mut dapp: ShiftHoverApp = ShiftHoverApp { last_msg: 0 };
let _ = dispatch_events(&mut rtd, &mut dapp, &evs, 1, shift_hover_draw, shift_hover_on, |_s, _ev, _rx| Action::None);
let dapp_msg: u8 = dapp.last_msg;
assert!(!rtd.layout_dirty && dapp_msg == 2);
// Deadline flush predicate does not starve on WAIT_WAKE / WAIT_RESIZE.
assert!(!deadline_due(heme_terminal::WAIT_WAKE, 0, 100));
assert!(!deadline_due(heme_terminal::WAIT_WAKE, 100, 99));
assert!(deadline_due(heme_terminal::WAIT_WAKE, 100, 100));
assert!(deadline_due(heme_terminal::WAIT_RESIZE, 100, 105));
assert!(deadline_due(0, 100, 50));
// End-to-end run_with_host: compacted lone ESC with expired deadline flushes on WAIT_WAKE.
{
let ok: bool = {
let mut inp: PipePair = PipePair { read: -1, write: -1 };
let mut outp: PipePair = PipePair { read: -1, write: -1 };
let p1: bool = match 'try_58: {
let _ = match rt::host::sys::proc_sys::pipe(&mut inp) { Ok(v) => v, Err(e) => break 'try_58 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let p2: bool = p1 && (match 'try_59: {
let _ = match rt::host::sys::proc_sys::pipe(&mut outp) { Ok(v) => v, Err(e) => break 'try_59 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let reg: bool = p2 && (match 'try_60: {
let _ = match rt::os::exit_cleanup::register(outp.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_60 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if reg {
let h: heme_terminal::Host = heme_terminal::Host::from_fds(inp.read, outp.write);
let wch: heme_terminal::WakeChannel = heme_terminal::WakeChannel::open();
let mut rth: Runtime<u8> = Runtime::<u8>::new(12, 2, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let now0: u64 = h.now();
rth.keys.cursor.saved[0] = 27;
rth.keys.cursor.saved_len = 1;
rth.keys.deadline = if now0 > 1 {
now0 - 1
} else {
1
};
compact_rx_impl(&mut rth);
assert!(rth.rx.is_empty() && rth.keys.deadline != 0);
let _ = wch.waker().wake();
let rx_ch: Channel<u8> = rt::Channel::<u8>::new(4);
let mut wapp: EscWakeApp = EscWakeApp { saw_esc: false };
let rc: i32 = run_with_host(&mut rth, &mut wapp, h, &RunConfig { tick_ms: 0, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, title: Str::new(), init_cap: 256 }, &wch, &rx_ch, |_s, v| v.text("W", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }), |_s, _msg| Action::None, esc_wake_on_event);
let _ = rt::Channel::into_vec(rx_ch);
heme_terminal::WakeChannel::close(wch);
rc == 0 && wapp.saw_esc
} else {
false
};
if inp.read >= 0 {
let _ = match 'try_61: {
match rt::os::close(rt::os::from_raw(inp.read)) { Ok(v) => v, Err(e) => break 'try_61 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if inp.write >= 0 {
let _ = match 'try_62: {
match rt::os::close(rt::os::from_raw(inp.write)) { Ok(v) => v, Err(e) => break 'try_62 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.read >= 0 {
let _ = match 'try_63: {
match rt::os::close(rt::os::from_raw(outp.read)) { Ok(v) => v, Err(e) => break 'try_63 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.write >= 0 {
let _ = match 'try_64: {
match rt::os::close(rt::os::from_raw(outp.write)) { Ok(v) => v, Err(e) => break 'try_64 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
res
};
assert!(ok);
Ok(())
}
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FivePassApp {
pub saw_d_focused: bool,
pub settled_before_q: bool,
}

pub(crate) fn five_pass_draw(s: &mut FivePassApp, v: &mut View<u8>) {
let id_a: Id = v.child_id("col").child("a");
let id_b: Id = v.child_id("col").child("b");
let id_c: Id = v.child_id("col").child("c");
let id_d: Id = v.child_id("col").child("d");
v.col_keyed("col", Box { width: Sizing::Fill, height: Sizing::Fill, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| if v.focused == id_a {
v.button("b", "B", 2, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
} else if v.focused == id_b {
v.button("c", "C", 3, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
} else if v.focused == id_c || v.focused == id_d {
let lbl: Str = if v.focused == id_d {
s.saw_d_focused = true;
Str::lit("D1")
} else {
Str::lit("D0")
};
v.button("d", &lbl, 4, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
} else {
v.button("a", "A", 1, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
}

pub(crate) fn five_pass_on_event(s: &mut FivePassApp, ev: heme_terminal::Event, _rx: &[u8]) -> Action {
if let heme_terminal::Event::Key { code, .. } = ev {
if code == b'q' as u32 {
s.settled_before_q = s.saw_d_focused;
return Action::Quit;
}
}
Action::None
}

#[test]
fn r22_ctrl_c_key_us_key_commit_preserves_dirty_and_live_loop_retries_unsettled_render() {
rt::testing::check(|| {
let ev_key_c: heme_terminal::Event = heme_terminal::Event::Key { code: 0, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: b'c' as u32, us_key: None };
let ev_cyr_c: heme_terminal::Event = heme_terminal::Event::Key { code: 1089, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: 1089, us_key: Some(99) };
let ev_dvorak_j: heme_terminal::Event = heme_terminal::Event::Key { code: b'j' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: b'j' as u32, us_key: Some(99) };
let ev_etx: heme_terminal::Event = heme_terminal::Event::Key { code: 3, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None };
assert!(is_ctrl_c(ev_key_c));
assert!(is_ctrl_c(ev_cyr_c));
assert!(!is_ctrl_c(ev_dvorak_j));
assert!(is_ctrl_c(ev_etx));
assert_eq!(min_deadline(0, 0), 0);
assert_eq!(min_deadline(100, 0), 100);
assert_eq!(min_deadline(0, 50), 50);
assert_eq!(min_deadline(100, 50), 50);
assert_eq!(min_deadline(30, 50), 30);
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u8> = Runtime::<u8>::new(16, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt::sure(rt.paint_with_canvas(1, |v| v.row_keyed("r", Box { width: Sizing::Fill, height: Sizing::fixed(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("b1", "One", 1, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b2", "Two", 2, ButtonOptions { width: Sizing::fixed(4), padding: Insets::zero(), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}), |_d, _l, _g| -> Result<_, std::convert::Infallible> {
Ok(())
}));
assert!(!rt.is_dirty() && !rt.layout_dirty);
let tab: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: 0, kind: heme_terminal::KEY_PRESS, key: heme_terminal::KEY_TAB, us_key: None };
let _ = rt.route_event(tab);
assert!(rt.is_dirty() && rt.layout_dirty);
let _ = rt.commit();
assert!(rt.is_dirty() && rt.layout_dirty);
let mut papp: FivePassApp = FivePassApp { saw_d_focused: false, settled_before_q: false };
let mut rtp: Runtime<u8> = Runtime::<u8>::new(12, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rtp.render(1, |v| five_pass_draw(&mut papp, v));
assert!(rtp.is_dirty() && !papp.saw_d_focused);
let _ = rtp.render(2, |v| five_pass_draw(&mut papp, v));
assert!(!rtp.is_dirty() && papp.saw_d_focused);
{
let ok: bool = {
let _layer_74 = rt::sys::clock::Live::provide();

let mut inp: PipePair = PipePair { read: -1, write: -1 };
let mut outp: PipePair = PipePair { read: -1, write: -1 };
let p1: bool = match 'try_65: {
let _ = match rt::host::sys::proc_sys::pipe(&mut inp) { Ok(v) => v, Err(e) => break 'try_65 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let p2: bool = p1 && (match 'try_66: {
let _ = match rt::host::sys::proc_sys::pipe(&mut outp) { Ok(v) => v, Err(e) => break 'try_66 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let reg: bool = p2 && (match 'try_67: {
let _ = match rt::os::exit_cleanup::register(outp.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_67 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if reg {
let h: heme_terminal::Host = heme_terminal::Host::from_fds(inp.read, outp.write);
let wch: heme_terminal::WakeChannel = heme_terminal::WakeChannel::open();
let mut rth: Runtime<u8> = Runtime::<u8>::new(12, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { probes: false, tick_ms: 0, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, title: Str::new(), init_cap: 256 });
let rx_ch: Channel<u8> = rt::Channel::<u8>::new(4);
let mut fapp: FivePassApp = FivePassApp { saw_d_focused: false, settled_before_q: false };
let wfd: i32 = inp.write;
let mut rc: i32 = 1;
let mut settled_before_q: bool = false;
rt::tasks::scope(|scope_68__| {
let stopper = scope_68__.fork(move || -> Result<_, std::convert::Infallible> {
rt::sys::clock::sleep(rt::Duration { ns: 250 * 1_000_000 });
let _ = match 'try_69: {
match rt::host::os::libc::write(wfd, b"q") { Ok(v) => v, Err(e) => break 'try_69 Err(e) };
Ok(0i64)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
Ok(0u8)
});
rc = run_with_host(&mut rth, &mut fapp, h, &RunConfig { probes: false, tick_ms: 0, alt_screen: true, inline_rows: 0, mouse: true, kitty: true, title: Str::new(), init_cap: 256 }, &wch, &rx_ch, five_pass_draw, |_s, _msg| Action::None, five_pass_on_event);
settled_before_q = fapp.settled_before_q;
let _ = stopper.join();
});
let _ = rt::Channel::into_vec(rx_ch);
heme_terminal::WakeChannel::close(wch);
let wrote: Bytes = drain_fd(outp.read);
rc == 0 && settled_before_q && !rth.is_dirty() && !wrote.is_empty() && heme_terminal::cell_text(&rth.grid, 1, 0) == "D" && heme_terminal::cell_text(&rth.grid, 2, 0) == "1"
} else {
false
};
if inp.read >= 0 {
let _ = match 'try_70: {
match rt::os::close(rt::os::from_raw(inp.read)) { Ok(v) => v, Err(e) => break 'try_70 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if inp.write >= 0 {
let _ = match 'try_71: {
match rt::os::close(rt::os::from_raw(inp.write)) { Ok(v) => v, Err(e) => break 'try_71 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.read >= 0 {
let _ = match 'try_72: {
match rt::os::close(rt::os::from_raw(outp.read)) { Ok(v) => v, Err(e) => break 'try_72 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.write >= 0 {
let _ = match 'try_73: {
match rt::os::close(rt::os::from_raw(outp.write)) { Ok(v) => v, Err(e) => break 'try_73 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r23_set_ground_follow_true_queues_ask_ground_for_cached_rgb_less_background() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u8> = Runtime::<u8>::new(12, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.route_event(heme_terminal::Event::Mode { mode: 2031, value: 1 });
rt.modes.want = 0;
let _ = rt.route_event(heme_terminal::Event::Background { light: true, rgb: None });
assert_eq!(rt.modes.want, 0);
rt.set_ground_follow(true);
assert_eq!(rt.modes.want, 8);
// Without MODE_THEME active, set_ground_follow(true) does not queue ASK_GROUND.
let mut rt2: Runtime<u8> = Runtime::<u8>::new(12, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt2.modes.want = 0;
let _ = rt2.route_event(heme_terminal::Event::Background { light: true, rgb: None });
rt2.set_ground_follow(true);
assert_eq!(rt2.modes.want, 0);
Ok(())
});
}

#[test]
fn inline_shrink_failure_records_written_frame_and_retries_set_inline_rows_without_rewriting() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u8> = Runtime::<u8>::new(12, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 4, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt::push_bytes(&mut rt.out, "FRAME".as_bytes());
rt.out_inline_rows = 4;
rt.out_written_from = 0;
rt.out_flushed = false;
// 8 -> 4 shrink: first step is Write (not Grow); after write succeeds, next step is Shrink(4).
// When Shrink(4) fails, rt stays unflushed with pending_inline_rows == 4 and out_written_from == total,
// so retrying requests Shrink(4) directly without rewriting the frame.
let total: u64 = rt.out.len() as u64;
assert!(flush_next(&rt, 8, 8) == (FlushAction::Write { start: 0, total }));
flush_mark_written(&mut rt, total, true);
assert!(!rt.out_flushed && rt.pending_inline_rows == 4 && rt.out_written_from == total);
assert!(flush_next(&rt, 8, 8) == FlushAction::Shrink(4));
// Grow clamps to inline_cap (never loops if out_inline_rows > inline_cap).
let mut rtg: Runtime<u8> = Runtime::<u8>::new(12, 8, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 8, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt::push_bytes(&mut rtg.out, "X".as_bytes());
rtg.out_inline_rows = 12;
rtg.out_flushed = false;
assert!(flush_next(&rtg, 8, 4) == FlushAction::Grow(8));
// Consecutive non-empty (metadata/cursor) then unchanged re-encodes before flush must preserve pending_inline_rows.
let mut rt2: Runtime<u8> = Runtime::<u8>::new(12, 8, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 8, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt2.resize(12, 4);
let _ = rt2.render(1, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert_eq!(rt2.out_inline_rows, 4);
{ let item_75__ = rt2.out.len() as u64; flush_mark_written(&mut rt2, item_75__, true) };
assert_eq!(rt2.pending_inline_rows, 4);
// Metadata-only render followed by an unchanged render (0 bytes) before flush:
rt2.set_title("T");
let nt: u64 = rt2.render(2, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert!(nt > 0 && rt2.out_written_from == 0 && rt2.pending_inline_rows == 4);
let n3: u64 = rt2.render(3, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert!(n3 == 0 && !rt2.out_flushed && rt2.pending_inline_rows == 4);
assert!(flush_next(&rt2, 8, 8) == FlushAction::Shrink(4));
// Cursor-shape render followed by an unchanged render before flush (e.g. failed pre-write):
rt2.set_cursor_shape(heme_terminal::CursorShape::Bar);
let nc: u64 = rt2.render(4, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert!(nc > 0 && rt2.out_written_from == 0 && rt2.pending_inline_rows == 4);
let n5: u64 = rt2.render(5, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert!(n5 == 0 && !rt2.out_flushed && rt2.pending_inline_rows == 4);
assert!(flush_next(&rt2, 8, 8) == FlushAction::Shrink(4));
// An unwritten newer resize must not overwrite pending_inline_rows until written; once written it supersedes it.
rt2.resize(12, 6);
let n6: u64 = rt2.render(6, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
assert!(n6 > 0 && rt2.out_inline_rows == 6 && rt2.pending_inline_rows == 4);
{ let item_76__ = rt2.out.len() as u64; flush_mark_written(&mut rt2, item_76__, true) };
assert_eq!(rt2.pending_inline_rows, 6);
assert!(flush_next(&rt2, 8, 8) == FlushAction::Shrink(6));
// Unwritten out_inline_rows with no pending_inline_rows must not emit .Shrink when total == start.
let mut rtu: Runtime<u8> = Runtime::<u8>::new(12, 8, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 8, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rtu.out_inline_rows = 4;
rtu.out_written_from = rtu.out.len() as u64;
rtu.out_flushed = false;
assert!(flush_next(&rtu, 8, 8) == FlushAction::Done);
// On Linux, open a real 8-row inline PTY so Runtime.flush executes .Shrink(4) and updates h.inline_rows().
// Uses bounded EINTR-retrying poll/read helpers (modeled on tty_expect with EINTR retry) so Linux's
// async tty_flip_buffer_push workqueue cannot race a 0 ms poll.
if cfg!(target_os = "linux") {
let ok: bool = {
let _layer_83 = rt::sys::env::Empty::provide();

let master: i32 = match rt::host::os::libc::open("/dev/ptmx", rt::os::O_RDWR, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut slave: i32 = -1;
let res: bool = if master >= 0 {
let mut val: SockValue = SockValue { bytes: [0u8; 128] };
let u_ok: bool = rt::host::os::libc::ioctl(master, 0x4004_5431, &mut val).is_ok();
let g_ok: bool = u_ok && rt::host::os::libc::ioctl(master, 0x8004_5430, &mut val).is_ok();
if g_ok {
let peer: Str = rt::text(&[&"/dev/pts/", &rt::SockValue::load_u32_le(val, 0)]);
slave = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | 0x100, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
}
if slave >= 0 {
let mut ws: SockValue = SockValue { bytes: [0u8; 128] };
ws.bytes[0] = 24;
ws.bytes[2] = 80;
let _ = match 'try_77: {
match rt::host::os::libc::ioctl(slave, 0x5414, &mut ws) { Ok(v) => v, Err(e) => break 'try_77 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let mut h: heme_terminal::Host = heme_terminal::host_open_fds(slave, slave, heme_terminal::HostOptions { inline: 8, kitty: false, probes: false, mouse: true });
let entry_ok: bool = h.is_tty() && h.inline_rows() == 8 && pty_expect(master, b"\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?2048h\r\x1b[J\n\n\n\n\n\n\n\x1b[7A\x1b7");
// 1. Retry already-written shrink: 0 wire bytes emitted, h.inline_rows drops 8 -> 4.
let f1_ok: bool = entry_ok && rt.flush(&mut h) && pty_poll(master, 25) == 0 && h.inline_rows() == 4 && rt.out_flushed && rt.out_inline_rows == 0 && rt.pending_inline_rows == 0 && rt.out_written_from == 0;
// 2. Grow back to 8 (in-place, 0 bytes), then title + unchanged re-encode shrinks 8 -> 4 and writes exact OSC 2.
let g2_ok: bool = f1_ok && h.set_inline_rows(8) && h.inline_rows() == 8 && pty_poll(master, 0) == 0;
let mut rt3: Runtime<u8> = Runtime::<u8>::new(12, 8, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 8, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt3.resize(12, 4);
let _ = rt3.render(1, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
{ let item_78__ = rt3.out.len() as u64; flush_mark_written(&mut rt3, item_78__, true) };
rt3.set_title("T");
let _ = rt3.render(2, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let _ = rt3.render(3, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let f3_ok: bool = g2_ok && rt3.flush(&mut h) && h.inline_rows() == 4 && pty_expect(master, b"\x1b]2;T\x1b\\") && rt3.out_flushed && rt3.pending_inline_rows == 0;
// 3. Single set_title render (wrote_frame=true, out_inline_rows==0) directly via Runtime.flush shrinks 8 -> 4.
let g3_ok: bool = f3_ok && h.set_inline_rows(8) && h.inline_rows() == 8;
let mut rt4: Runtime<u8> = Runtime::<u8>::new(12, 8, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 8, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt4.resize(12, 4);
let _ = rt4.render(1, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
{ let item_79__ = rt4.out.len() as u64; flush_mark_written(&mut rt4, item_79__, true) };
rt4.set_title("U");
let _ = rt4.render(2, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let f4_ok: bool = g3_ok && rt4.flush(&mut h) && h.inline_rows() == 4 && pty_expect(master, b"\x1b]2;U\x1b\\") && rt4.out_flushed && rt4.pending_inline_rows == 0;
// 4. Single set_cursor_shape render (out_cursor_end==total, wrote_frame=false) directly via Runtime.flush shrinks 8 -> 4.
let g4_ok: bool = f4_ok && h.set_inline_rows(8) && h.inline_rows() == 8;
let mut rt5: Runtime<u8> = Runtime::<u8>::new(12, 8, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: false, inline_rows: 8, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt5.resize(12, 4);
let _ = rt5.render(1, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
{ let item_80__ = rt5.out.len() as u64; flush_mark_written(&mut rt5, item_80__, true) };
rt5.set_cursor_shape(heme_terminal::CursorShape::Bar);
let _ = rt5.render(2, |v| v.text("HI", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
let f5_ok: bool = g4_ok && rt5.flush(&mut h) && h.inline_rows() == 4 && pty_expect(master, b"\x1b[6 q") && rt5.out_flushed && rt5.pending_inline_rows == 0;
// 5. Host.close emits the exact 4-row LIFO inline teardown (CSI 3 B, not CSI 7 B) with no trailing bytes.
let close_rc: i32 = heme_terminal::Host::close(h);
f5_ok && close_rc == 0 && pty_expect(master, b"\x1b[0 q\x1b8\x1b[0m\r\x1b[3B\n\x1b[?2048l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h") && pty_poll(master, 25) == 0
} else {
false
}
} else {
false
};
if slave >= 0 {
let _ = match 'try_81: {
match rt::os::close(rt::os::from_raw(slave)) { Ok(v) => v, Err(e) => break 'try_81 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if master >= 0 {
let _ = match 'try_82: {
match rt::os::close(rt::os::from_raw(master)) { Ok(v) => v, Err(e) => break 'try_82 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
res
};
assert!(ok);
};
Ok(())
});
}

#[test]
fn runtime_query_helpers_expose_layout_metadata_messages_and_clear_focus() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = heme_terminal::caps_for_env("xterm-256color", "truecolor", &None, &None, false);
let mut rt: Runtime<u8> = Runtime::<u8>::new(40, 12, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(1, |v| v.col_keyed("root", Box { width: Sizing::Fill, height: Sizing::Fill, padding: Insets::xy(2, 1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.box_keyed("btn", Box { width: Sizing::fixed(6), height: Sizing::fixed(1), focusable: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, selected: false }, |v| {
v.on_click(42);
v.on_hover(7);
v.text("ok", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
})));
let root_id: Id = Id::root().child("root");
let btn_id: Id = root_id.child("btn");
assert_eq!(rt.node_count(), 3);
let Some(rn) = rt.find_node(root_id) else {
assert!(false);
return Ok(());
};
let Some(bn) = rt.find_node(btn_id) else {
assert!(false);
return Ok(());
};
assert!(matches!(rt.find_node(Id::root().child("missing")), None));
assert!(rt.node_id(rn) == root_id && rt.node_id(bn) == btn_id && rt.node_id(99) == Id::none());
assert!(matches!(rt.node_kind(rn), Some(NodeKind::Col)) && matches!(rt.node_kind(bn), Some(NodeKind::Box)) && matches!(rt.node_kind(99), None));
assert!(matches!(rt.node_parent(rn), None) && (rt.node_parent(bn) == Some(rn)) && matches!(rt.node_parent(99), None));
let Some(r_inner) = rt.node_inner_rect(root_id) else {
assert!(false);
return Ok(());
};
assert!(r_inner == heme_ui_tokens::Area::new(2, 1, 36, 10));
assert!(matches!(rt.node_inner_rect(Id::none()), None));
assert!((rt.node_rect_at(bn) == rt.node_rect(btn_id)) && matches!(rt.node_rect_at(99), None));
let Some(mi) = rt.node_click_msg(bn) else {
assert!(false);
return Ok(());
};
assert!(rt.msg_at(mi) == Some(42) && matches!(rt.msg_at(99), None));
assert!(matches!(rt.node_click_msg(rn), None) && matches!(rt.node_click_msg(99), None));
assert!(rt.node_has_hover_msg(bn) && !rt.node_has_hover_msg(rn) && !rt.node_has_hover_msg(99));
let _ = rt.focus.set(&rt.view.decl, btn_id);
rt.view.focused = btn_id;
patch_focus_flags(&mut rt.view.decl, Id::none(), btn_id);
assert!(rt.focus.current == btn_id && rt.view.focused == btn_id);
assert!((rt.view.decl.focus_flags[bn as u64 as usize] & FOCUS_ACTIVE) != 0);
let was_dirty: bool = rt.is_dirty();
rt.clear_focus();
assert!(rt.focus.current == Id::none() && rt.view.focused == Id::none());
assert_eq!((rt.view.decl.focus_flags[bn as u64 as usize] & FOCUS_ACTIVE), 0);
assert!(rt.is_dirty() == was_dirty);
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RxDrainState {
pub count: u64,
pub sum: u64,
pub expected: u64,
pub order_ok: bool,
pub quit_at: u64,
}

pub(crate) fn rx_drain_on(s: &mut RxDrainState, msg: u64) -> Action {
if msg != s.expected {
s.order_ok = false;
}
s.expected += 1;
s.count += 1;
s.sum += msg;
if s.quit_at != 0 && msg == s.quit_at {
Action::Quit
} else {
Action::Redraw
}
}

#[test]
fn r24_drain_rx_batch_bounds_batches_preserves_fifo_order_and_stops_early_on_quit() {
rt::testing::check(|| {
let rx_ch: Channel<u64> = rt::Channel::<u64>::new(32);
for i in 1u64..11 {
let _ = rx_ch.try_send(i);
}
let mut st: RxDrainState = RxDrainState { count: 0, sum: 0, expected: 1, order_ok: true, quit_at: 0 };
let (q1, d1, more1) = drain_rx_batch(&rx_ch, &mut st, rx_drain_on, 4);
assert!(!q1 && d1 && more1 && st.count == 4 && st.sum == 10 && st.expected == 5 && st.order_ok);
let (q2, d2, more2) = drain_rx_batch(&rx_ch, &mut st, rx_drain_on, 4);
assert!(!q2 && d2 && more2 && st.count == 8 && st.sum == 36 && st.expected == 9 && st.order_ok);
// Fewer than max_batch remain: drains to empty and clears more_rx.
let (q3, d3, more3) = drain_rx_batch(&rx_ch, &mut st, rx_drain_on, 4);
assert!(!q3 && d3 && !more3 && st.count == 10 && st.sum == 55 && st.expected == 11 && st.order_ok);
let (q4, d4, more4) = drain_rx_batch(&rx_ch, &mut st, rx_drain_on, 4);
assert!(!q4 && !d4 && !more4 && st.count == 10 && st.order_ok);
// Action.None does not set dirty.
let _ = rx_ch.try_send(11);
let _ = rx_ch.try_send(12);
let mut st_none: RxDrainState = RxDrainState { expected: 11, count: 0, sum: 0, order_ok: true, quit_at: 0 };
let (q5, d5, more5) = drain_rx_batch(&rx_ch, &mut st_none, |s, msg| {
if msg != s.expected {
s.order_ok = false;
}
s.expected += 1;
s.count += 1;
s.sum += msg;
Action::None
}, 4);
assert!(!q5 && !d5 && !more5 && st_none.count == 2 && st_none.sum == 23 && st_none.expected == 13 && st_none.order_ok);
let _ = rt::Channel::into_vec(rx_ch);
// Full MAX_RX_BATCH signals more_rx until the tail is drained.
let cap: u64 = MAX_RX_BATCH + 8;
let big_ch: Channel<u64> = rt::Channel::<u64>::new(cap);
let total: u64 = MAX_RX_BATCH + 5;
for i in 1u64..(total + 1) {
let _ = big_ch.try_send(i);
}
let mut big: RxDrainState = RxDrainState { count: 0, sum: 0, expected: 1, order_ok: true, quit_at: 0 };
let (bq1, bd1, bmore1) = drain_rx_batch(&big_ch, &mut big, rx_drain_on, MAX_RX_BATCH);
assert!(!bq1 && bd1 && bmore1 && big.count == MAX_RX_BATCH && big.expected == MAX_RX_BATCH + 1 && big.order_ok);
let (bq2, bd2, bmore2) = drain_rx_batch(&big_ch, &mut big, rx_drain_on, MAX_RX_BATCH);
assert!(!bq2 && bd2 && !bmore2 && big.count == total && big.expected == total + 1 && big.order_ok && big.sum == (total * (total + 1)) / 2);
let _ = rt::Channel::into_vec(big_ch);
// Action.Quit stops early on message 2 and reports more_rx false with the rest queued.
let q_ch: Channel<u64> = rt::Channel::<u64>::new(8);
for i in 1u64..6 {
let _ = q_ch.try_send(i);
}
let mut qs: RxDrainState = RxDrainState { quit_at: 2, count: 0, sum: 0, expected: 1, order_ok: true };
let (quit, dirty, more) = drain_rx_batch(&q_ch, &mut qs, rx_drain_on, 8);
assert!(quit && dirty && !more && qs.count == 2 && qs.sum == 3 && qs.expected == 3 && qs.order_ok);
let leftover: Vec<u64> = rt::Channel::into_vec(q_ch);
assert_eq!(leftover.len() as u64, 3);
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct OobDispatchState {
pub on_calls: u64,
pub on_event_calls: u64,
}

#[test]
fn r24_runtime_message_lookup_is_bounds_checked() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt.render(1, |v| {
v.button("a", "A", 7, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
assert!(rt.msg_at(0) == Some(7));
assert!(matches!(rt.msg_at(rt.view.msgs.len() as u64 as u32), None));
assert!(matches!(rt.msg_at(999), None));
let enter_ev: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_ENTER, mods: 0, kind: heme_terminal::KEY_PRESS, key: 0, us_key: None };
match rt.route_event(enter_ev) {
Some(ix) => { assert_eq!(ix, 0); },
None => { assert!(false); },
}
assert!(!rt.layout_dirty);
rt.view.msgs.clear();
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(1);
evs.push(enter_ev);
let mut probe: OobDispatchState = OobDispatchState { on_calls: 0, on_event_calls: 0 };
let quit: bool = dispatch_events(&mut rt, &mut probe, &evs, 2, |_s, _v| {}, |s, _msg| {
s.on_calls += 1;
Action::Redraw
}, |s, _ev, _rx| {
s.on_event_calls += 1;
Action::Redraw
});
assert!(!quit && probe.on_calls == 0 && probe.on_event_calls == 0);
Ok(())
});
}

#[test]
fn r11_apply_wait_resize_refreshes_mode_1016_pixel_geometry_and_modes() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let mut rt: Runtime<u32> = Runtime::<u32>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
{ let ev = heme_terminal::Event::Mode { mode: 1016, value: 2 }; let form = rt.keys.cursor.form; rt.modes.hear(ev, form) };
assert_eq!(rt.modes.want, 0);
let ws_px: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 800, ws_ypixel: 480 };
apply_wait_resize(&mut rt, ws_px, heme_terminal::WAIT_RESIZE);
assert!(rt.keys.cursor.form.w == 10 && rt.keys.cursor.form.h == 20 && rt.keys.cursor.pixels_source == 1);
assert!((rt.modes.want & 2) != 0); // MODE_PIXELS
let ws_zero_px: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
apply_wait_resize(&mut rt, ws_zero_px, heme_terminal::WAIT_RESIZE);
assert!(rt.keys.cursor.form.w == 0 && rt.keys.cursor.form.h == 0 && rt.keys.cursor.pixels_source == 0);
assert_eq!((rt.modes.want & 2), 0); // MODE_PIXELS
// Pixel mouse reports divide by the refreshed cell geometry.
rt.keys.cursor.form.pixels = true;
let ws_hi: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 1600, ws_ypixel: 960 };
apply_wait_resize(&mut rt, ws_hi, heme_terminal::WAIT_RESIZE);
assert!(rt.keys.cursor.form.w == 20 && rt.keys.cursor.form.h == 40 && rt.keys.cursor.pixels_source == 1);
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(4);
rt.step_bytes(b"\x1b[<0;25;45M", 0, &mut evs);
assert_eq!(evs.len() as u64, 1);
assert!((match evs[0] {
heme_terminal::Event::Mouse { col, row, .. } => col == 1 && row == 1,
_ => false,
}));
// Zero cell axes leave host-sourced pixel geometry untouched whether or not pixels are sent.
let ws_zero_cells: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 0, ws_col: 0, ws_xpixel: 0, ws_ypixel: 0 };
let ws_zero_cells_px: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 0, ws_col: 0, ws_xpixel: 800, ws_ypixel: 480 };
apply_wait_resize(&mut rt, ws_zero_cells, heme_terminal::WAIT_RESIZE);
assert!(rt.keys.cursor.form.w == 20 && rt.keys.cursor.form.h == 40 && rt.keys.cursor.pixels_source == 1);
apply_wait_resize(&mut rt, ws_zero_cells_px, heme_terminal::WAIT_RESIZE);
assert!(rt.keys.cursor.form.w == 20 && rt.keys.cursor.form.h == 40 && rt.keys.cursor.pixels_source == 1);
// An in-band size report wins over a host report with zero pixels.
rt.step_bytes(b"\x1b[48;24;80;480;800t", 1, &mut evs);
assert!(rt.keys.cursor.form.w == 10 && rt.keys.cursor.form.h == 20 && rt.keys.cursor.pixels_source == 2);
apply_wait_resize(&mut rt, ws_zero_px, heme_terminal::WAIT_RESIZE);
assert!(rt.keys.cursor.form.w == 10 && rt.keys.cursor.form.h == 20 && rt.keys.cursor.pixels_source == 2);
// Zero cell axes leave in-band pixel geometry untouched too.
apply_wait_resize(&mut rt, ws_zero_cells, heme_terminal::WAIT_RESIZE);
assert!(rt.keys.cursor.form.w == 10 && rt.keys.cursor.form.h == 20 && rt.keys.cursor.pixels_source == 2);
// Rows above MAX_TERM_ROWS clamp the grid while preserving exact per-cell pixels and the clamped flag.
let mut rt_tall: Runtime<u32> = Runtime::<u32>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let tall_rows: u16 = (heme_terminal::MAX_TERM_ROWS + 100) as u16;
let ws_tall: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: tall_rows, ws_col: 10, ws_xpixel: 100, ws_ypixel: (tall_rows as u32 * 20) as u16 };
apply_wait_resize(&mut rt_tall, ws_tall, heme_terminal::WAIT_RESIZE);
assert!(rt_tall.enc.rows_clamped && rt_tall.keys.cursor.form.w == 10 && rt_tall.keys.cursor.form.h == 20 && rt_tall.keys.cursor.pixels_source == 1);
Ok(())
});
}

#[test]
fn r11_note_host_size_startup_geometry_and_buffered_host_resize_ordering() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
// note_host_size seeds pixel geometry and Modes on a fresh runtime before any WAIT_RESIZE.
let mut rt0: Runtime<u32> = Runtime::<u32>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
{ let ev = heme_terminal::Event::Mode { mode: 1016, value: 2 }; let form = rt0.keys.cursor.form; rt0.modes.hear(ev, form) };
assert!(rt0.keys.cursor.form.w == 0 && rt0.keys.cursor.form.h == 0 && rt0.keys.cursor.pixels_source == 0);
let ws_px: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 800, ws_ypixel: 480 };
note_host_size(&mut rt0, ws_px);
assert!(rt0.keys.cursor.form.w == 10 && rt0.keys.cursor.form.h == 20 && rt0.keys.cursor.pixels_source == 1);
assert!((rt0.modes.want & 2) != 0);
// Undecoded buffered input decodes before the newer host resize boundary; later input uses the
// refreshed pixel geometry instead of retroactively changing the earlier mouse report.
let mut rt1: Runtime<u32> = Runtime::<u32>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt1.keys.cursor.form.pixels = true;
rt1.keys.cursor.form.w = 10;
rt1.keys.cursor.form.h = 20;
rt1.keys.cursor.pixels_source = 1;
rt::push_bytes(&mut rt1.rx, b"\x1b[<0;25;45M");
let ws_hi: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 1600, ws_ypixel: 960 };
apply_wait_resize(&mut rt1, ws_hi, heme_terminal::WAIT_RESIZE);
assert_eq!(rt1.keys.cursor.form.w, 10);
let mut evs: Vec<heme_terminal::Event> = Vec::with_capacity(4);
rt1.step_bytes(b"\x1b[<0;25;45M", 10, &mut evs);
assert_eq!(evs.len() as u64, 2);
assert!((match evs[0] {
heme_terminal::Event::Mouse { col, row, .. } => col == 2 && row == 2,
_ => false,
}));
assert!((match evs[1] {
heme_terminal::Event::Mouse { col, row, .. } => col == 1 && row == 1,
_ => false,
}));
assert!(rt1.keys.cursor.form.w == 20 && rt1.keys.cursor.form.h == 40 && rt1.keys.cursor.pixels_source == 1);
// A newer host resize queued behind an earlier buffered in-band resize wins after draining.
let mut rt2: Runtime<u32> = Runtime::<u32>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt::push_bytes(&mut rt2.rx, b"\x1b[48;24;80;480;800t");
apply_wait_resize(&mut rt2, ws_hi, heme_terminal::WAIT_RESIZE);
assert!(rt2.keys.cursor.form.w == 0 && rt2.keys.cursor.form.h == 0 && rt2.keys.cursor.pixels_source == 0);
let mut evs2: Vec<heme_terminal::Event> = Vec::with_capacity(4);
rt2.step_bytes(b"", 20, &mut evs2);
assert!(rt2.keys.cursor.form.w == 20 && rt2.keys.cursor.form.h == 40 && rt2.keys.cursor.pixels_source == 1);
// Empty rt.rx with an interrupted saved ESC applies the host resize immediately instead of
// queueing it, and the expired prefix still flushes through drain_events.
let mut rt_esc: Runtime<u32> = Runtime::<u32>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt_esc.keys.cursor.saved[0] = 27;
rt_esc.keys.cursor.saved_len = 1;
rt_esc.keys.observed = 0;
rt_esc.keys.deadline = 100;
apply_wait_resize(&mut rt_esc, ws_hi, heme_terminal::WAIT_RESIZE);
assert!(rt_esc.keys.cursor.form.w == 20 && rt_esc.keys.cursor.form.h == 40);
assert_eq!(rt_esc.rx_chunks.len() as u64, 0);
let mut evs_esc: Vec<heme_terminal::Event> = Vec::with_capacity(4);
drain_events(&mut rt_esc, 100, &mut evs_esc);
assert!(evs_esc.len() == 1 && rt_esc.keys.deadline == 0 && rt_esc.keys.cursor.saved_len == 0);
// A HostSize-only chunk at total == 0 still runs terminal.decode and flushes the expired ESC.
let mut rt_esc2: Runtime<u32> = Runtime::<u32>::new(80, 24, heme_ui_tokens::Theme::Dark, &caps, &RunConfig { alt_screen: true, inline_rows: 0, mouse: true, kitty: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
rt_esc2.keys.cursor.saved[0] = 27;
rt_esc2.keys.cursor.saved_len = 1;
rt_esc2.keys.observed = 0;
rt_esc2.keys.deadline = 200;
let ws_lo: heme_terminal::Winsize = heme_terminal::Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 800, ws_ypixel: 480 };
queue_host_size(&mut rt_esc2, ws_lo);
let mut evs_esc2: Vec<heme_terminal::Event> = Vec::with_capacity(4);
drain_events(&mut rt_esc2, 200, &mut evs_esc2);
assert!(rt_esc2.keys.cursor.form.w == 10 && evs_esc2.len() == 1 && rt_esc2.keys.deadline == 0 && rt_esc2.keys.cursor.saved_len == 0);
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CrossWakeRunApp {
pub(crate) msgs: u64,
pub(crate) saw_x: bool,
pub(crate) woke_before_x: bool,
pub(crate) notified_ready: bool,
pub(crate) notified_woke: bool,
pub(crate) notified_x: bool,
}

pub(crate) fn cross_wake_draw(s: &mut CrossWakeRunApp, v: &mut View<u8>, ready_ch: &Channel<u8>, woke_ch: &Channel<u8>, drew_x_ch: &Channel<u8>) {
let x_flag: u64 = if s.saw_x {
1
} else {
0
};
v.text(&rt::text(&[&"W:", &s.msgs, &":", &x_flag]), TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
if !s.notified_ready {
s.notified_ready = true;
let _ = ready_ch.try_send(1);
} else if s.msgs == 7 && !s.notified_woke {
s.notified_woke = true;
let _ = woke_ch.try_send(1);
} else if s.saw_x && !s.notified_x {
s.notified_x = true;
let _ = drew_x_ch.try_send(1);
}
}

pub(crate) fn cross_wake_on(s: &mut CrossWakeRunApp, msg: u8) -> Action {
s.msgs += msg as u64;
if !s.saw_x && s.msgs == 7 {
s.woke_before_x = true;
}
Action::Redraw
}

pub(crate) fn cross_wake_on_event(s: &mut CrossWakeRunApp, ev: heme_terminal::Event, _rx: &[u8]) -> Action {
if let heme_terminal::Event::Key { code, kind, .. } = ev {
if kind != heme_terminal::KEY_RELEASE {
if code == b'x' as u32 {
s.saw_x = true;
return Action::Redraw;
}
if code == b'q' as u32 {
return Action::Quit;
}
}
}
Action::None
}

#[test]
fn tui_run_handles_cross_thread_wake_and_input_without_exiting_on_first_wait() {
rt::testing::check(|| {
let caps: heme_terminal::Caps = test_caps(ColorDepth::Truecolor, heme_terminal::Glyphs::Octant, false);
let cfg: RunConfig = RunConfig { alt_screen: true, mouse: false, kitty: false, probes: false, tick_ms: 0, inline_rows: 0, title: Str::new(), init_cap: 256 };
// Also verify duplicate unopened WakeChannel returns status 1 cleanly on Windows console.
{
let ok: bool = {
let mut inp: PipePair = PipePair { read: -1, write: -1 };
let mut outp: PipePair = PipePair { read: -1, write: -1 };
let p1: bool = rt::host::sys::proc_sys::pipe(&mut inp).is_ok();
let p2: bool = p1 && rt::host::sys::proc_sys::pipe(&mut outp).is_ok();
let reg: bool = p2 && rt::os::exit_cleanup::register(outp.write, b"", -1, 0).is_ok();
let res: bool = if reg {
let h: heme_terminal::Host = heme_terminal::Host::from_fds(inp.read, outp.write);
let wch: heme_terminal::WakeChannel = heme_terminal::WakeChannel::open();
let wch_open: bool = wch.is_open();
let waker: heme_terminal::Waker = wch.waker();
let rx_ch: Channel<u8> = rt::Channel::<u8>::new(8);
let rx_sink: Sink<u8> = rx_ch.sink();
let ready_ch: Channel<u8> = rt::Channel::<u8>::new(4);
let woke_ch: Channel<u8> = rt::Channel::<u8>::new(4);
let drew_x_ch: Channel<u8> = rt::Channel::<u8>::new(4);
let mut app = CrossWakeRunApp { msgs: 0, saw_x: false, woke_before_x: false, notified_ready: false, notified_woke: false, notified_x: false };
let mut rt: Runtime<u8> = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &caps, &cfg);
let wfd: i32 = inp.write;
let mut rc: i32 = 1;
let mut worker_ok: bool = false;
rt::tasks::scope(|scope_87__| {
let worker = {
let drew_x_ch = &drew_x_ch;
let ready_ch = &ready_ch;
let rx_sink = &rx_sink;
let woke_ch = &woke_ch;
scope_87__.fork(move || -> Result<_, std::convert::Infallible> {
let r1: u8 = match ready_ch.recv() { Ok(v) => v, Err(ChannelClosed {  }) => 0, };
if r1 == 1 {
let _ = rx_sink.send(7);
let _ = waker.wake();
let r2: u8 = match woke_ch.recv() { Ok(v) => v, Err(ChannelClosed {  }) => 0, };
let wrote_x: i64 = if r2 == 1 {
match rt::host::os::libc::write(wfd, b"x") { Ok(v) => v, Err(Errno { .. }) => -1, }
} else {
-1
};
if wrote_x == 1 {
let r3: u8 = match drew_x_ch.recv() { Ok(v) => v, Err(ChannelClosed {  }) => 0, };
let wrote_q: i64 = if r3 == 1 {
match rt::host::os::libc::write(wfd, b"q") { Ok(v) => v, Err(Errno { .. }) => -1, }
} else {
-1
};
if wrote_q == 1 {
Ok(1u8)
} else {
Ok(0u8)
}
} else {
Ok(0u8)
}
} else {
Ok(0u8)
}
})
};
rc = run_with_host(&mut rt, &mut app, h, &cfg, &wch, &rx_ch, |s, v| cross_wake_draw(s, v, &ready_ch, &woke_ch, &drew_x_ch), cross_wake_on, cross_wake_on_event);
worker_ok = match worker.join() {
Ok(v) => v == 1u8,
Err(_) => false,
};
});
rt::Sink::<u8>::release(rx_sink);
ready_ch.close();
woke_ch.close();
drew_x_ch.close();
rx_ch.close();
let _ = rt::Channel::<u8>::into_vec(ready_ch);
let _ = rt::Channel::<u8>::into_vec(woke_ch);
let _ = rt::Channel::<u8>::into_vec(drew_x_ch);
let _ = rt::Channel::<u8>::into_vec(rx_ch);
heme_terminal::WakeChannel::close(wch);
let _ = drain_fd(outp.read);
let _ = rt::os::exit_cleanup::clear();
wch_open && worker_ok && rc == 0 && app.msgs == 7 && app.saw_x && app.woke_before_x && heme_terminal::cell_text(&rt.grid, 0, 0) == "W" && heme_terminal::cell_text(&rt.grid, 2, 0) == "7" && heme_terminal::cell_text(&rt.grid, 4, 0) == "1"
} else {
false
};
if inp.read >= 0 {
let _ = match 'try_88: {
match rt::os::close(rt::os::from_raw(inp.read)) { Ok(v) => v, Err(e) => break 'try_88 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if inp.write >= 0 {
let _ = match 'try_89: {
match rt::os::close(rt::os::from_raw(inp.write)) { Ok(v) => v, Err(e) => break 'try_89 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.read >= 0 {
let _ = match 'try_90: {
match rt::os::close(rt::os::from_raw(outp.read)) { Ok(v) => v, Err(e) => break 'try_90 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
if outp.write >= 0 {
let _ = match 'try_91: {
match rt::os::close(rt::os::from_raw(outp.write)) { Ok(v) => v, Err(e) => break 'try_91 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn runtime_route_event_settles_deviceattrs_keeps_vs_code_kitty_suppression_and_preserves_dirty_state() {
rt::testing::check(|| {
let plain_caps = heme_terminal::caps_from_term_env(&heme_terminal::Env { term_name: Str::lit("xterm-256color"), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let mut rt = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &plain_caps, &RunConfig { alt_screen: true, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt.modes.kitty == 31 && rt.caps.kitty_keyboard && !rt.caps.reply_settled);
rt.dirty = false;
let _ = rt.route_event(heme_terminal::Event::KittyFlags(3));
assert!(rt.caps.kitty_keyboard && rt.caps.kitty_keyboard_queried && rt.modes.kitty == 31 && !rt.dirty);
let _ = rt.route_event(heme_terminal::Event::DeviceAttrs);
assert!(rt.caps.reply_settled && !rt.dirty);
// Explicit opt-out (kitty: false) and inline (7) stay intact after KittyFlags.
let mut rt_off = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &plain_caps, &RunConfig { alt_screen: true, kitty: false, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert_eq!(rt_off.modes.kitty, 0);
let _ = rt_off.route_event(heme_terminal::Event::KittyFlags(3));
assert!(rt_off.caps.kitty_keyboard_queried && rt_off.modes.kitty == 0);
let mut rt_inl = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &plain_caps, &RunConfig { alt_screen: false, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert_eq!(rt_inl.modes.kitty, 7);
let _ = rt_inl.route_event(heme_terminal::Event::KittyFlags(1));
assert!(rt_inl.modes.kitty == 7 && rt_inl.caps.kitty_keyboard_queried);
// VS Code keeps kitty_keyboard disabled and modes.kitty == 0 in either reply order (including flags: 0).
let vsc_caps = heme_terminal::caps_from_term_env(&heme_terminal::Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("vscode")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let mut rt_vsc = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &vsc_caps, &RunConfig { alt_screen: true, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(rt_vsc.modes.kitty == 0 && !rt_vsc.caps.kitty_keyboard);
rt_vsc.dirty = false;
let _ = rt_vsc.route_event(heme_terminal::Event::KittyFlags(0));
assert!(!rt_vsc.caps.kitty_keyboard && rt_vsc.caps.kitty_keyboard_queried && rt_vsc.modes.kitty == 0 && !rt_vsc.dirty);
let mut rt_a = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &plain_caps, &RunConfig { alt_screen: true, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt_a.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::VSCode, major: 1, minor: 0, patch: 0 });
let _ = rt_a.route_event(heme_terminal::Event::KittyFlags(3));
assert!(rt_a.modes.kitty == 0 && !rt_a.caps.kitty_keyboard && rt_a.caps.kitty_keyboard_queried);
let mut rt_b = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &plain_caps, &RunConfig { alt_screen: true, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt_b.route_event(heme_terminal::Event::KittyFlags(3));
let _ = rt_b.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::VSCode, major: 1, minor: 0, patch: 0 });
assert!(rt_b.modes.kitty == 0 && !rt_b.caps.kitty_keyboard && rt_b.caps.kitty_keyboard_queried);
// Real-world VS Code XTVERSION (xterm.js) + KittyFlags keeps kitty_keyboard false and modes.kitty == 0.
let mut rt_xjs = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &vsc_caps, &RunConfig { alt_screen: true, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
let _ = rt_xjs.route_event(heme_terminal::Event::TermVersion { kind: heme_terminal::Kind::XTermJs, major: 6, minor: 1, patch: 0 });
let _ = rt_xjs.route_event(heme_terminal::Event::KittyFlags(0));
assert!(!rt_xjs.caps.kitty_keyboard && rt_xjs.caps.kitty_keyboard_queried && rt_xjs.modes.kitty == 0);
// Pending force_hyperlink update is applied through apply_caps when DeviceAttrs routes.
let mut rt_hl = Runtime::<u8>::new(20, 4, heme_ui_tokens::Theme::Dark, &plain_caps, &RunConfig { alt_screen: true, kitty: true, inline_rows: 0, mouse: true, probes: true, tick_ms: 0, title: Str::new(), init_cap: 256 });
assert!(!rt_hl.caps.osc8 && !rt_hl.enc.osc8);
rt_hl.dirty = false;
rt_hl.caps.force_hyperlink = Some(true);
let _ = rt_hl.route_event(heme_terminal::Event::DeviceAttrs);
assert!(rt_hl.caps.osc8 && rt_hl.caps.reply_settled && rt_hl.dirty && rt_hl.enc.osc8);
Ok(())
});
}
