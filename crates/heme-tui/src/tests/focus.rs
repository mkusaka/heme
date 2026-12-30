//! `pkg/tui/focus_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_layout::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum FocusAction {
Act,
}

pub(crate) fn test_build_cycle(v: &mut View<FocusAction>) {
v.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", FocusAction::Act, ButtonOptions { disabled: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary });
v.button("c", "C", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
v.finish_build();
}

pub(crate) fn test_build_trap(v: &mut View<FocusAction>, with_overlay: bool) {
v.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
if with_overlay {
v.overlay("modal", Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
v.button("m1", "One", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("m2", "Two", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.overlay("nested", Overlay { border: Border::Rounded, padding: Insets::x(1), trap_focus: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true }, |v| v.button("hidden", "Hidden", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
});
}
});
v.finish_build();
}

pub(crate) fn test_score(o: Option<i64>) -> i64 {
match o {
Some(value) => value,
None => -1000000,
}
}

#[test]
fn tui_focus_next_prev_wraps_and_skips_disabled() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<FocusAction> = View::<FocusAction>::new(32, 40, 12, &pal);
test_build_cycle(&mut v);
let id_a: Id = v.decl.id[1];
let id_b: Id = v.decl.id[2];
let id_c: Id = v.decl.id[3];
assert_eq!(active_trap(&v.decl), NO_NODE);
assert!(is_focusable(&v.decl, 1) && !is_focusable(&v.decl, 2) && is_focusable(&v.decl, 3));
let mut f: FocusState = FocusState::new();
f.sync(&v.decl);
assert!(f.current == id_a && !f.in_trap);
assert!(f.prev(&v.decl) && f.current == id_c);
assert!(f.next(&v.decl) && f.current == id_a);
assert!(f.next(&v.decl) && f.current == id_c);
assert!(f.next(&v.decl) && f.current == id_a);
assert!(!f.set(&v.decl, id_b) && f.current == id_a);
assert!(f.set(&v.decl, id_c) && f.current == id_c);
assert!(!f.set(&v.decl, id_c) && f.current == id_c);
assert!(!f.set(&v.decl, v.decl.id[0]) && f.current == id_c);
f.clear_hover();
assert!(f.hovered.is_none());
Ok(())
});
}

#[test]
fn tui_focus_trap_cycles_inside_and_restores_focus() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut base_v: View<FocusAction> = View::<FocusAction>::new(32, 60, 20, &pal);
test_build_trap(&mut base_v, false);
let mut open_v: View<FocusAction> = View::<FocusAction>::new(32, 60, 20, &pal);
test_build_trap(&mut open_v, true);
assert_eq!(active_trap(&base_v.decl), NO_NODE);
assert_eq!(active_trap(&open_v.decl), 3);
let id_a: Id = base_v.decl.id[1];
let id_m1: Id = open_v.decl.id[4];
let id_m2: Id = open_v.decl.id[5];
let id_hidden: Id = open_v.decl.id[7];
let mut f: FocusState = FocusState::new();
f.sync(&base_v.decl);
assert!(f.current == id_a && !f.in_trap);
f.sync(&open_v.decl);
assert!(f.in_trap && f.current == id_m1 && f.saved.len() == 1);
f.sync(&open_v.decl);
assert!(f.in_trap && f.current == id_m1 && f.saved.len() == 1);
assert!(f.next(&open_v.decl) && f.current == id_m2);
assert!(f.next(&open_v.decl) && f.current == id_m1);
assert!(f.prev(&open_v.decl) && f.current == id_m2);
assert!(f.current != id_hidden && !f.set(&open_v.decl, id_a) && !f.set(&open_v.decl, id_hidden));
assert!(!in_focus_scope(&open_v.decl, active_trap(&open_v.decl), 7));
f.sync(&base_v.decl);
assert!(!f.in_trap && f.current == id_a && f.saved.is_empty());
Ok(())
});
}

#[test]
fn tui_focus_stacked_traps_unwind_and_fallback_when_saved_missing() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v0: View<FocusAction> = View::<FocusAction>::new(32, 40, 12, &pal);
v0.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
v0.finish_build();
let id_a: Id = Id::root().child("root").child("a");
let id_b: Id = Id::root().child("root").child("b");
let mut v1: View<FocusAction> = View::<FocusAction>::new(32, 40, 12, &pal);
v1.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.overlay("t1", Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.button("x1", "X1", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
});
v1.finish_build();
let id_x1: Id = Id::root().child("root").child("t1").child("x1");
let mut v2: View<FocusAction> = View::<FocusAction>::new(32, 40, 12, &pal);
v2.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.overlay("t1", Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.button("x1", "X1", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
v.overlay("t2", Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.button("y1", "Y1", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
});
v2.finish_build();
let id_y1: Id = Id::root().child("root").child("t2").child("y1");
let mut f: FocusState = FocusState::new();
f.sync(&v0.decl);
assert!(f.set(&v0.decl, id_b));
f.sync(&v1.decl);
assert!(f.current == id_x1 && f.saved.len() == 1);
f.sync(&v2.decl);
assert!(f.current == id_y1 && f.saved.len() == 2);
f.sync(&v1.decl);
assert!(f.current == id_x1 && f.saved.len() == 1);
// Closing t1 when saved id_b is now disabled falls back to id_a.
let mut v_dis: View<FocusAction> = View::<FocusAction>::new(32, 40, 12, &pal);
v_dis.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", FocusAction::Act, ButtonOptions { disabled: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary });
});
v_dis.finish_build();
f.sync(&v_dis.decl);
assert!(!f.in_trap && f.current == id_a);
Ok(())
});
}

#[test]
fn tui_focus_matches_chord_modifiers_and_release() {
rt::testing::check(|| {
let ctrl_k: heme_terminal::Event = heme_terminal::Event::Key { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: b'k' as u32, us_key: None };
assert!(matches_chord(chord(b'k' as u32, heme_terminal::MOD_CTRL), ctrl_k));
assert!(!matches_chord(chord(b'k' as u32, 0), ctrl_k));
let rel: heme_terminal::Event = heme_terminal::Event::Key { code: b'k' as u32, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_RELEASE, key: b'k' as u32, us_key: None };
assert!(!matches_chord(chord(b'k' as u32, heme_terminal::MOD_CTRL), rel));
let esc: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_ESCAPE, mods: 0, kind: heme_terminal::KEY_PRESS, key: heme_terminal::KEY_ESCAPE, us_key: None };
assert!(matches_chord(chord(heme_terminal::KEY_ESCAPE, 0), esc));
let tab: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: 0, kind: heme_terminal::KEY_PRESS, key: heme_terminal::KEY_TAB, us_key: None };
assert!(matches_chord(chord(heme_terminal::KEY_TAB, 0), tab));
assert!(!matches_chord(chord(heme_terminal::KEY_TAB, heme_terminal::MOD_SHIFT), tab));
let stab: heme_terminal::Event = heme_terminal::Event::Key { code: heme_terminal::KEY_TAB, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS, key: heme_terminal::KEY_TAB, us_key: None };
assert!(matches_chord(chord(heme_terminal::KEY_TAB, heme_terminal::MOD_SHIFT), stab));
assert!(!matches_chord(chord(heme_terminal::KEY_TAB, 0), stab));
assert!(!matches_chord(chord(heme_terminal::KEY_ESCAPE, 0), tab));
let shift_k: heme_terminal::Event = heme_terminal::Event::Key { code: b'K' as u32, mods: heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS, key: b'k' as u32, us_key: None };
assert!(matches_chord(chord(b'k' as u32, heme_terminal::MOD_SHIFT), shift_k));
assert!(matches_chord(chord(b'K' as u32, 0), shift_k));
let plain_k: heme_terminal::Event = heme_terminal::Event::Key { code: b'k' as u32, mods: 0, kind: heme_terminal::KEY_PRESS, key: b'k' as u32, us_key: None };
assert!(matches_chord(chord(b'k' as u32, 0), plain_k));
assert!(!matches_chord(chord(b'K' as u32, 0), plain_k));
assert!(!matches_chord(chord(b'k' as u32, heme_terminal::MOD_SHIFT), plain_k));
let legacy_upper_k: heme_terminal::Event = heme_terminal::Event::Key { code: b'K' as u32, mods: 0, kind: heme_terminal::KEY_PRESS, key: b'k' as u32, us_key: None };
assert!(!matches_chord(chord(b'k' as u32, 0), legacy_upper_k));
assert!(matches_chord(chord(b'K' as u32, 0), legacy_upper_k));
assert!(matches_chord(chord(b'k' as u32, heme_terminal::MOD_SHIFT), legacy_upper_k));
let fallback: heme_terminal::Event = heme_terminal::Event::Key { code: 11, mods: heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: b'k' as u32, us_key: None };
assert!(matches_chord(chord(b'k' as u32, heme_terminal::MOD_CTRL), fallback));
assert!(!matches_chord(chord(heme_terminal::KEY_ESCAPE, 0), heme_terminal::Event::None));
Ok(())
});
}

#[test]
fn tui_focus_fuzzy_score_orders_exact_prefix_boundary_scattered() {
rt::testing::check(|| {
let empty: Option<i64> = fuzzy_score("", "anything");
assert!(empty == Some(0));
assert!(matches!(fuzzy_score("zzz", "abc"), None));
assert!(matches!(fuzzy_score("abcd", "abc"), None));
assert!(matches!(fuzzy_score("HK", "hello kitty"), Some(_)));
let exact: i64 = test_score(fuzzy_score("abc", "abc"));
let prefix: i64 = test_score(fuzzy_score("abc", "abcdef"));
let boundary: i64 = test_score(fuzzy_score("abc", "alpha_beta_charlie"));
let scattered: i64 = test_score(fuzzy_score("abc", "axbxcx"));
let missing: i64 = test_score(fuzzy_score("abc", "abx"));
assert!(exact > prefix && prefix > boundary && boundary > scattered && scattered > missing);
let camel_hi: i64 = test_score(fuzzy_score("fb", "fooBar"));
let camel_lo: i64 = test_score(fuzzy_score("fb", "foobar"));
assert!(camel_hi > camel_lo);
Ok(())
});
}

#[test]
fn tui_focus_filter_commands_ranks_and_clears() {
rt::testing::check(|| {
let cmds: Vec<CommandSpec> = vec![CommandSpec { id: 1, title: Str::lit("tab"), hint: Str::lit("h1"), shortcut: Str::new(), group: Str::lit("View") }, CommandSpec { id: 2, title: Str::lit("tabs"), hint: Str::lit("h2"), shortcut: Str::new(), group: Str::lit("View") }, CommandSpec { id: 3, title: Str::lit("open tab"), hint: Str::lit("h3"), shortcut: Str::new(), group: Str::lit("View") }, CommandSpec { id: 4, title: Str::lit("txaxb"), hint: Str::lit("h4"), shortcut: Str::new(), group: Str::lit("View") }, CommandSpec { id: 5, title: Str::lit("Toggle"), hint: Str::lit("h5"), shortcut: Str::new(), group: Str::lit("Tabs") }, CommandSpec { id: 6, title: Str::lit("Quit"), hint: Str::lit("h6"), shortcut: Str::new(), group: Str::lit("System") }];
let mut out: Vec<u64> = Vec::with_capacity(8);
out.push(99);
filter_commands(&cmds, "tab", &mut out);
assert_eq!(out.len() as u64, 5);
assert!(out[0] == 0 && out[1] == 1 && out[2] == 2 && out[3] == 4 && out[4] == 3);
filter_commands(&cmds, "", &mut out);
assert!(out.len() == 6 && out[0] == 0 && out[1] == 1 && out[2] == 2 && out[3] == 3 && out[4] == 4 && out[5] == 5);
filter_commands(&cmds, "zzzz", &mut out);
assert_eq!(out.len() as u64, 0);
filter_commands(&cmds, "quit", &mut out);
assert!(out.len() == 1 && out[0] == 5);
Ok(())
});
}

#[test]
fn r2_fuzzy_score_matches_folded_unicode_scalars_without_cross_scalar_byte_matching() {
rt::testing::check(|| {
assert!(matches!(fuzzy_score("é", "àĩ"), None));
assert!((match fuzzy_score("é", "É") {
Some(v) => v > 0,
None => false,
}));
assert!((match fuzzy_score("İ", "İ") {
Some(v) => v > 0,
None => false,
}));
assert!((match fuzzy_score("", "é") {
Some(v) => v == 0,
None => false,
}));
Ok(())
});
}

pub(crate) fn draw_scroll_list(v: &mut View<u32>, offset_y: u32, scroll_h: Sizing, b0_w: Sizing, include_b0: bool, disable_b0: bool, with_modal: bool) {
let keys: [Str; 10] = [Str::lit("b0"), Str::lit("b1"), Str::lit("b2"), Str::lit("b3"), Str::lit("b4"), Str::lit("b5"), Str::lit("b6"), Str::lit("b7"), Str::lit("b8"), Str::lit("b9")];
v.col_keyed("root", Box::fill(), |v| {
v.button("before", "Before", 100, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.scroll("sc", Scroll { width: Sizing::Fill, height: scroll_h, offset_y, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false, scrollbar: true }, |v| {
for i in 0u64..10 {
if i != 0 || include_b0 {
let w: Sizing = if i == 0 {
b0_w
} else {
Sizing::Hug
};
let disabled: bool = i == 0 && disable_b0;
v.button(&keys[i as usize], &keys[i as usize], (i + 1) as u32, ButtonOptions { width: w, disabled, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary });
}
}
});
if with_modal {
v.overlay("modal", Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.button("m1", "M1", 200, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
}
});
}

#[test]
fn r11_scroll_clipping_preserves_focus_while_tab_traps_disable_zero_size_and_removal_still_move_it() {
rt::testing::check(|| {
let root_id: Id = Id::root().child("root");
let id_before: Id = root_id.child("before");
let sc_id: Id = root_id.child("sc");
let id_b0: Id = sc_id.child("b0");
let id_b5: Id = sc_id.child("b5");
let id_m1: Id = root_id.child("modal").child("m1");
let mut app: TestApp<u32> = TestApp::<u32>::new_mono(20, 10);
// Initial focus lands on `before`; Tab focuses `b0` inside the 3-row scroll viewport.
let _ = app.draw(|v| draw_scroll_list(v, 0, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.current == id_before);
assert!(matches!(app.press(heme_terminal::KEY_TAB, 0), None));
assert!(app.rt.focus.current == id_b0);
// Scrolling to offset_y = 5 clips b0 out of view: FOCUS_COLLAPSED is set and Enter is blocked,
// yet focus stays on b0 instead of jumping to b5 or `before`.
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, false, false));
let b0_node: u32 = app.rt.view.decl.find(id_b0);
assert!(b0_node != NO_NODE && (app.rt.view.decl.focus_flags[b0_node as u64 as usize] & FOCUS_COLLAPSED) != 0);
assert!(!is_focusable(&app.rt.view.decl, b0_node));
assert!(app.rt.focus.current == id_b0);
assert!(matches!(app.press(heme_terminal::KEY_ENTER, 0), None));
// Scrolling back to 0 leaves b0 focused and activatable again.
let _ = app.draw(|v| draw_scroll_list(v, 0, Sizing::fixed(3), Sizing::Hug, true, false, false));
let b0_vis: u32 = app.rt.view.decl.find(id_b0);
assert!(b0_vis != NO_NODE && is_focusable(&app.rt.view.decl, b0_vis));
assert!(app.rt.focus.current == id_b0);
assert!(matches!(app.press(heme_terminal::KEY_ENTER, 0), Some(_)));
// Tab from scrolled-out b0 advances to the next visible focusable node (b5), skipping b1..b4.
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.current == id_b0);
assert!(matches!(app.press(heme_terminal::KEY_TAB, 0), None));
assert!(app.rt.focus.current == id_b5);
let b5_node: u32 = app.rt.view.decl.find(id_b5);
assert!(b5_node != NO_NODE && is_focusable(&app.rt.view.decl, b5_node));
// Scrolling back to 0 also preserves b5 when clipped below the viewport; re-focus b0 and
// verify Shift-Tab from scrolled-out b0 moves back to `before`.
let _ = app.draw(|v| draw_scroll_list(v, 0, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.current == id_b5);
assert!(app.rt.focus.set(&app.rt.view.decl, id_b0));
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.current == id_b0);
assert!(matches!(app.press(heme_terminal::KEY_TAB, heme_terminal::MOD_SHIFT), None));
assert!(app.rt.focus.current == id_before);
// A trap_focus overlay still captures focus from scrolled-out b0 and restores b0 on close.
let _ = app.draw(|v| draw_scroll_list(v, 0, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.set(&app.rt.view.decl, id_b0));
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.current == id_b0);
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, false, true));
assert!(app.rt.focus.in_trap && app.rt.focus.current == id_m1);
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(!app.rt.focus.in_trap && app.rt.focus.current == id_b0);
// Disabling b0 while scrolled out moves focus away.
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, true, false));
assert!(app.rt.focus.current == id_before);
// Zero inner layout size (pad_x = 1 with w = 1) moves focus away even inside a Scroll.
let _ = app.draw(|v| draw_scroll_list(v, 0, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.set(&app.rt.view.decl, id_b0));
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::fixed(1), true, false, false));
assert!(app.rt.focus.current == id_before);
// A collapsed Scroll viewport (h = 0) moves focus away.
let _ = app.draw(|v| draw_scroll_list(v, 0, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.set(&app.rt.view.decl, id_b0));
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(0), Sizing::Hug, true, false, false));
assert!(app.rt.focus.current == id_before);
// Removing b0 while scrolled out moves focus away.
let _ = app.draw(|v| draw_scroll_list(v, 0, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.set(&app.rt.view.decl, id_b0));
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, true, false, false));
assert!(app.rt.focus.current == id_b0);
let _ = app.draw(|v| draw_scroll_list(v, 5, Sizing::fixed(3), Sizing::Hug, false, false, false));
assert!(app.rt.focus.current == id_before);
Ok(())
});
}

#[test]
fn r11_bordered_input_with_empty_visible_inner_bounds_cannot_receive_focus() {
rt::testing::check(|| {
// Bordered 1-row input (outer height 1, inner height 0) before a visible button is skipped.
let mut app: TestApp<u32> = TestApp::<u32>::new_mono(20, 2);
let _ = app.draw(|v| v.col_keyed("r", Box::fill(), |v| {
v.input_box("inp", "hi", InputOptions { width: Sizing::fixed(10), height: Sizing::fixed(1), border: Border::Single, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.button("btn", "OK", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
let root: Id = Id::root().child("r");
let id_inp: Id = root.child("inp");
let id_btn: Id = root.child("btn");
let inp_node: u32 = app.rt.view.decl.find(id_inp);
assert!(inp_node != NO_NODE && (app.rt.view.decl.focus_flags[inp_node as u64 as usize] & FOCUS_COLLAPSED) != 0);
assert!(!is_focusable(&app.rt.view.decl, inp_node));
assert!(app.rt.focus.current == id_btn);
assert!(matches!(app.press(heme_terminal::KEY_TAB, 0), None) && app.rt.focus.current == id_btn);
assert!(matches!(app.click(1, 0), None) && app.rt.focus.current == id_btn);
assert!(!app.rt.focus.set(&app.rt.view.decl, id_inp));
// Scroll clipping leaving only the input's top border visible blocks new focus (sync/Tab/click),
// preserves focus when the input already held it with non-empty inner layout height, and drops
// focus once the input's own inner height shrinks to 0.
let mut sapp: TestApp<u32> = TestApp::<u32>::new_mono(20, 4);
let sroot: Id = Id::root().child("r");
let sid_inp: Id = sroot.child("sc").child("inp");
let sid_btn: Id = sroot.child("btn");
let _ = sapp.draw(|v| v.col_keyed("r", Box::fill(), |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| v.input_box("inp", "hi", InputOptions { width: Sizing::fixed(10), height: Sizing::fixed(3), border: Border::Single, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v.button("btn", "OK", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
let sinp_node: u32 = sapp.rt.view.decl.find(sid_inp);
assert!(sinp_node != NO_NODE && (sapp.rt.view.decl.focus_flags[sinp_node as u64 as usize] & FOCUS_COLLAPSED) != 0);
assert!(sapp.rt.focus.current == sid_btn);
assert!(matches!(sapp.press(heme_terminal::KEY_TAB, 0), None) && sapp.rt.focus.current == sid_btn);
assert!(matches!(sapp.click(1, 0), None) && sapp.rt.focus.current == sid_btn);
assert!(!sapp.rt.focus.set(&sapp.rt.view.decl, sid_inp));
let _ = sapp.draw(|v| v.col_keyed("r", Box::fill(), |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(3), scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| v.input_box("inp", "hi", InputOptions { width: Sizing::fixed(10), height: Sizing::fixed(3), border: Border::Single, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v.button("btn", "OK", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
assert!(sapp.rt.focus.set(&sapp.rt.view.decl, sid_inp) && sapp.rt.focus.current == sid_inp);
let _ = sapp.draw(|v| v.col_keyed("r", Box::fill(), |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| v.input_box("inp", "hi", InputOptions { width: Sizing::fixed(10), height: Sizing::fixed(3), border: Border::Single, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v.button("btn", "OK", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
assert!(sapp.rt.focus.current == sid_inp);
let _ = sapp.draw(|v| v.col_keyed("r", Box::fill(), |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| v.input_box("inp", "hi", InputOptions { width: Sizing::fixed(10), height: Sizing::fixed(1), border: Border::Single, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false }));
v.button("btn", "OK", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
}));
assert!(sapp.rt.focus.current == sid_btn);
Ok(())
});
}

#[test]
fn r11_matches_chord_checks_kitty_hyper_and_meta_modifier_bits_while_ignoring_locks() {
rt::testing::check(|| {
let meta_x: heme_terminal::Event = heme_terminal::Event::Key { code: b'x' as u32, mods: 32, kind: heme_terminal::KEY_PRESS, key: b'x' as u32, us_key: None };
let hyper_x: heme_terminal::Event = heme_terminal::Event::Key { code: b'x' as u32, mods: 16, kind: heme_terminal::KEY_PRESS, key: b'x' as u32, us_key: None };
assert!(!matches_chord(chord(b'x' as u32, 0), meta_x));
assert!(!matches_chord(chord(b'X' as u32, 0), meta_x));
assert!(matches_chord(chord(b'x' as u32, 32), meta_x));
assert!(!matches_chord(chord(b'x' as u32, 16), meta_x));
assert!(!matches_chord(chord(b'x' as u32, 0), hyper_x));
assert!(matches_chord(chord(b'x' as u32, 16), hyper_x));
assert!(!matches_chord(chord(b'x' as u32, 32), hyper_x));
let meta_ctrl_x: heme_terminal::Event = heme_terminal::Event::Key { code: b'x' as u32, mods: 32 | heme_terminal::MOD_CTRL, kind: heme_terminal::KEY_PRESS, key: b'x' as u32, us_key: None };
assert!(!matches_chord(chord(b'x' as u32, heme_terminal::MOD_CTRL), meta_ctrl_x));
let meta_shift_x: heme_terminal::Event = heme_terminal::Event::Key { code: b'X' as u32, mods: 32 | heme_terminal::MOD_SHIFT, kind: heme_terminal::KEY_PRESS, key: b'x' as u32, us_key: None };
assert!(!matches_chord(chord(b'X' as u32, 0), meta_shift_x));
// Kitty CSI 120;33u decodes to mods = 32 (Meta) and CSI 120;17u decodes to mods = 16 (Hyper).
let mut app: TestApp<u8> = TestApp::<u8>::new(10, 2);
let evs: Vec<heme_terminal::Event> = app.feed_bytes(b"\x1b[120;33u\x1b[120;17u");
assert_eq!(evs.len() as u64, 2);
assert!(!matches_chord(chord(b'x' as u32, 0), evs[0]) && matches_chord(chord(b'x' as u32, 32), evs[0]));
assert!(!matches_chord(chord(b'x' as u32, 0), evs[1]) && matches_chord(chord(b'x' as u32, 16), evs[1]));
// Lock bits (64 CapsLock, 128 NumLock) remain ignored.
let locked_x: heme_terminal::Event = heme_terminal::Event::Key { code: b'x' as u32, mods: 64 | 128, kind: heme_terminal::KEY_PRESS, key: b'x' as u32, us_key: None };
assert!(matches_chord(chord(b'x' as u32, 0), locked_x));
Ok(())
});
}

#[test]
fn r11_filter_commands_ranks_exact_over_scattered_with_stable_ties_on_large_input() {
rt::testing::check(|| {
let mut cmds: Vec<CommandSpec> = Vec::with_capacity(240);
for i in 0u64..240 {
let bucket: u64 = i % 4;
let title: Str = if bucket == 3 {
Str::lit("abc")
} else if bucket == 2 {
Str::lit("abcdef")
} else if bucket == 0 {
Str::lit("axbxcx")
} else {
Str::lit("zzzz")
};
cmds.push(CommandSpec { id: i as u32, title, hint: Str::new(), shortcut: Str::new(), group: Str::lit("none") });
}
let mut out: Vec<u64> = Vec::with_capacity(240);
filter_commands(&cmds, "abc", &mut out);
assert_eq!(out.len() as u64, 180);
for k in 0u64..60 {
assert_eq!(out[k as usize], k * 4 + 3);
assert_eq!(out[(60 + k) as usize], k * 4 + 2);
assert_eq!(out[(120 + k) as usize], k * 4);
}
filter_commands(&cmds, "", &mut out);
assert_eq!(out.len() as u64, 240);
for k in 0u64..240 {
assert_eq!(out[k as usize], k);
}
Ok(())
});
}

#[test]
fn r11_sync_with_layout_evaluates_collapsedness_directly_from_layout_without_sync_collapsed_focus() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
// Zero-sized input (w = 0) before a visible button, with FOCUS_COLLAPSED intentionally unrefreshed.
let mut vz: View<FocusAction> = View::<FocusAction>::new(16, 20, 4, &pal);
vz.col_keyed("r", Box::fill(), |v| {
v.input_box("zero", "hi", InputOptions { width: Sizing::fixed(0), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.button("ok", "OK", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
vz.finish_build();
let mut lz: Laid = Laid::new(16);
layout(&vz.decl, 20, 4, &mut lz);
let id_zero: Id = Id::root().child("r").child("zero");
let id_ok: Id = Id::root().child("r").child("ok");
let zn: u32 = vz.decl.find(id_zero);
assert!(zn != NO_NODE);
assert_eq!((vz.decl.focus_flags[zn as u64 as usize] & FOCUS_COLLAPSED), 0);
assert!(lz.rect[zn as u64 as usize].is_empty() && lz.inner[zn as u64 as usize].is_empty());
// (a) Focused zero-sized input is not retained; focus moves to the next focusable node.
let mut fa: FocusState = FocusState::new();
assert!(fa.set(&vz.decl, id_zero) && fa.current == id_zero);
fa.sync_with_layout(&vz.decl, &lz);
assert!(fa.current == id_ok);
// (b) Zero-sized input is skipped as fallback when nothing is focused.
let mut fb: FocusState = FocusState::new();
fb.sync_with_layout(&vz.decl, &lz);
assert!(fb.current == id_ok);
// Stale FOCUS_COLLAPSED on a visible button does not prevent it from receiving focus.
let ok_n: u32 = vz.decl.find(id_ok);
assert!(ok_n != NO_NODE);
vz.decl.focus_flags[ok_n as u64 as usize] = vz.decl.focus_flags[ok_n as u64 as usize] | FOCUS_COLLAPSED;
let mut fs_stale: FocusState = FocusState::new();
fs_stale.sync_with_layout(&vz.decl, &lz);
assert!(fs_stale.current == id_ok);
// (c) Focused input merely clipped out of a non-empty Scroll viewport is retained without
// pre-refreshing FOCUS_COLLAPSED, while an unfocused sync falls back to the visible button.
let mut vs: View<FocusAction> = View::<FocusAction>::new(16, 20, 4, &pal);
vs.col_keyed("r", Box::fill(), |v| {
v.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(2), offset_y: 2, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| {
v.input_box("inp", "hi", InputOptions { width: Sizing::fixed(10), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.text("r1", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("r2", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("r3", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.text("r4", TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
v.button("ok", "OK", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
vs.finish_build();
let mut ls: Laid = Laid::new(16);
layout(&vs.decl, 20, 4, &mut ls);
let sid_inp: Id = Id::root().child("r").child("sc").child("inp");
let sid_ok: Id = Id::root().child("r").child("ok");
let sn: u32 = vs.decl.find(sid_inp);
assert!(sn != NO_NODE);
assert_eq!((vs.decl.focus_flags[sn as u64 as usize] & FOCUS_COLLAPSED), 0);
assert!(!ls.inner[sn as u64 as usize].is_empty() && node_visible_inner_rect(&vs.decl, &ls, sn as u64).is_empty());
let mut fc: FocusState = FocusState::new();
assert!(fc.set(&vs.decl, sid_inp) && fc.current == sid_inp);
fc.sync_with_layout(&vs.decl, &ls);
assert!(fc.current == sid_inp);
let mut fd: FocusState = FocusState::new();
fd.sync_with_layout(&vs.decl, &ls);
assert!(fd.current == sid_ok);
Ok(())
});
}

#[test]
fn r16_focusstate_next_prev_set_skip_cached_collapsed_inputs_and_invalidate_equal_length_decl_traps() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut vz: View<FocusAction> = View::<FocusAction>::new(16, 20, 4, &pal);
vz.col_keyed("r", Box::fill(), |v| {
v.input_box("zero", "hi", InputOptions { width: Sizing::fixed(0), height: Sizing::fixed(1), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), placeholder_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, cursor_col: 0, cursor_row: 0, scroll_x: 0, scroll_y: 0, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, multiline: false, is_placeholder: false, disabled: false });
v.button("ok", "OK", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
vz.finish_build();
let mut lz: Laid = Laid::new(16);
layout(&vz.decl, 20, 4, &mut lz);
let id_zero: Id = Id::root().child("r").child("zero");
let id_ok: Id = Id::root().child("r").child("ok");
let mut f: FocusState = FocusState::new();
f.sync_with_layout(&vz.decl, &lz);
assert!(f.current == id_ok);
// Without sync_collapsed_focus, standalone next/prev/set must not reselect the collapsed input.
assert!(!f.next(&vz.decl) && f.current == id_ok);
assert!(!f.prev(&vz.decl) && f.current == id_ok);
assert!(!f.set(&vz.decl, id_zero) && f.current == id_ok);
// Transient FOCUS_ACTIVE / FOCUS_HOVERED changes must not invalidate the cached layout fingerprint.
let ok_n: u64 = vz.decl.find(id_ok) as u64;
vz.decl.focus_flags[ok_n as usize] = vz.decl.focus_flags[ok_n as usize] | FOCUS_ACTIVE | FOCUS_HOVERED;
assert!(!f.set(&vz.decl, id_zero) && f.current == id_ok);
// Two distinct equal-length Decls (4 nodes each): d1 has no trap, d2 adds a trapping overlay.
let mut v1: View<FocusAction> = View::<FocusAction>::new(16, 20, 4, &pal);
v1.col_keyed("r", Box::fill(), |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b", "B", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.box_keyed("slot", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |_| {});
});
v1.finish_build();
let mut l1: Laid = Laid::new(16);
layout(&v1.decl, 20, 4, &mut l1);
let mut ft: FocusState = FocusState::new();
ft.sync_with_layout(&v1.decl, &l1);
let id_a: Id = Id::root().child("r").child("a");
assert!(ft.current == id_a);
let mut v2: View<FocusAction> = View::<FocusAction>::new(16, 20, 4, &pal);
v2.col_keyed("r", Box::fill(), |v| {
v.button("a", "A", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.overlay("trap", Overlay { width: Sizing::fixed(10), height: Sizing::fixed(2), padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| v.button("in", "IN", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
});
v2.finish_build();
assert_eq!(v1.decl.len(), v2.decl.len());
let id_in: Id = Id::root().child("r").child("trap").child("in");
assert!(ft.next(&v2.decl) && ft.current == id_in);
assert!(!ft.set(&v2.decl, id_a) && ft.current == id_in);
// Rebuilding the same keyed input from tui.Sizing.fixed(0) to tui.Sizing.fixed(8) invalidates the cached collapsed set.
let z_n: u64 = vz.decl.find(id_zero) as u64;
let mut fg: FocusState = f.clone();
let saved_w: Sizing = vz.decl.w[z_n as usize];
vz.decl.w[z_n as usize] = Sizing::fixed(8);
assert!(fg.set(&vz.decl, id_zero) && fg.current == id_zero);
assert!(fg.next(&vz.decl) && fg.current == id_ok);
vz.decl.w[z_n as usize] = saved_w;
// Changing InputSlot.multiline or scroll_y invalidates the cached layout fingerprint.
assert!(!vz.decl.inputs.is_empty());
let fp_base: u64 = decl_fingerprint(&vz.decl);
let orig_inp: InputSlot = vz.decl.inputs[0];
vz.decl.inputs[0] = InputSlot { id: orig_inp.id, node: orig_inp.node, cursor_col: orig_inp.cursor_col, cursor_row: orig_inp.cursor_row, scroll_x: orig_inp.scroll_x, scroll_y: orig_inp.scroll_y, multiline: !orig_inp.multiline, is_placeholder: orig_inp.is_placeholder };
assert!(decl_fingerprint(&vz.decl) != fp_base);
vz.decl.inputs[0] = InputSlot { id: orig_inp.id, node: orig_inp.node, cursor_col: orig_inp.cursor_col, cursor_row: orig_inp.cursor_row, scroll_x: orig_inp.scroll_x, scroll_y: orig_inp.scroll_y + 1, multiline: orig_inp.multiline, is_placeholder: orig_inp.is_placeholder };
assert!(decl_fingerprint(&vz.decl) != fp_base);
// High bit of u32 scroll_y (0x8000_0000) must not collide with bit 0 of an odd node index.
vz.decl.inputs[0] = InputSlot { id: orig_inp.id, node: orig_inp.node, cursor_col: orig_inp.cursor_col, cursor_row: orig_inp.cursor_row, scroll_x: orig_inp.scroll_x, scroll_y: orig_inp.scroll_y ^ 0x8000_0000, multiline: orig_inp.multiline, is_placeholder: orig_inp.is_placeholder };
assert!(decl_fingerprint(&vz.decl) != fp_base);
vz.decl.inputs[0] = orig_inp;
// sync() without layout clears the cached layout trap/collapsed state.
f.sync(&vz.decl);
assert!(f.set(&vz.decl, id_zero) && f.current == id_zero);
Ok(())
});
}

pub(crate) fn r17_nest_boxes_and_ov(v: &mut View<FocusAction>, rem: u64, key: &str) -> u32 {
if rem == 0 {
let mut go_idx: u32 = 0;
v.overlay("ov", Overlay { width: Sizing::fixed(5), height: Sizing::fixed(1), trap_focus: false, backdrop: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false }, |v| {
v.button("go", "Go", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
go_idx = v.last_node;
});
// Sibling box at depth 127: its child sits at depth 128 and must remain skipped after
// ascending out of `ov`.
v.box_keyed("sib", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.button("deep", "Deep", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }));
return go_idx;
}
let k: Str = rt::text(&[&key, &"_", &rem]);
let mut go_idx: u32 = 0;
v.box_keyed(&k, Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
go_idx = r17_nest_boxes_and_ov(v, rem - 1, key);
});
go_idx
}

#[test]
fn r17_non_trapping_overlay_at_depth_127_resets_focus_layer_depth_without_leaking_to_siblings() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let mut v: View<FocusAction> = View::<FocusAction>::new(256, 20, 5, &pal);
let mut go_idx: u32 = 0;
v.box_keyed("root", Box::fill(), |v| {
go_idx = r17_nest_boxes_and_ov(v, 126, "b");
});
v.finish_build();
let mut laid: Laid = Laid::new(256);
layout(&v.decl, 20, 5, &mut laid);
let mut f: FocusState = FocusState::new();
f.sync_with_layout(&v.decl, &laid);
assert!(!f.current.is_none());
let first: Id = f.current;
assert!(v.decl.find(first) == go_idx && matches!(v.decl.kind[go_idx as u64 as usize], NodeKind::Button));
// Tabbing must stay on the single reachable overlay button, not reach `deep` at depth 128.
let _ = f.next(&v.decl);
assert!(f.current == first);
// Clear cached layout geometry so traversal cannot rely on layout-collapse filtering to skip `deep`.
f.sync(&v.decl);
assert!(f.current == first);
let _ = f.next(&v.decl);
assert!(f.current == first);
let _ = f.prev(&v.decl);
assert!(f.current == first);
Ok(())
});
}

#[test]
fn r17_repeated_container_keys_across_64_nested_levels_do_not_collide() {
rt::testing::check(|| {
let mut cur: Id = Id::root().child("r");
let outer_btn: Id = cur.child("go");
let mut seen: Vec<u64> = vec![cur.bits];
let mut i: u64 = 0;
while i < 128 {
cur = cur.child("b");
let mut j: u64 = 0;
while j < seen.len() as u64 {
assert!(seen[j as usize] != cur.bits);
j += 1;
}
assert!(cur.child("go") != outer_btn);
seen.push(cur.bits);
i += 1;
}
assert!(seen.len() == 129 && cur != outer_btn);
Ok(())
});
}

pub(crate) fn r18_trap_view(pal: &Theme, names: &[Str]) -> Decl {
let mut v: View<FocusAction> = View::<FocusAction>::new(32, 40, 12, pal);
v.col_keyed("root", Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("r", "R", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
for nm in names.iter() {
v.overlay(nm, Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
v.button("1", "1", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("2", "2", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
});
}
});
v.finish_build();
v.decl
}

pub(crate) fn r18_nest_btn(v: &mut View<FocusAction>, rem: u64) -> u32 {
if rem == 0 {
v.button("leaf", "L", FocusAction::Act, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
return v.last_node;
}
let mut idx: u32 = 0;
v.box_keyed(&rt::text(&[&"n_", &rem]), Box { background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
idx = r18_nest_btn(v, rem - 1);
});
idx
}

#[test]
fn r18_covered_overlay_close_prunes_trap_history_stays_bounded_and_depth_128_is_out_of_scope() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Mono);
let id_r: Id = Id::root().child("root").child("r");
let id_a1: Id = Id::root().child("root").child("a").child("1");
let id_a2: Id = Id::root().child("root").child("a").child("2");
let id_b1: Id = Id::root().child("root").child("b").child("1");
let id_b2: Id = Id::root().child("root").child("b").child("2");
// [root] -> [a] -> [a, b] (pick b2) -> [b] (a closed underneath) -> [b, a] -> [b] -> []
let mut f: FocusState = FocusState::new();
let d0: Decl = r18_trap_view(&pal, &[]);
let da: Decl = r18_trap_view(&pal, &[Str::lit("a")]);
let dab: Decl = r18_trap_view(&pal, &[Str::lit("a"), Str::lit("b")]);
let db: Decl = r18_trap_view(&pal, &[Str::lit("b")]);
let dba: Decl = r18_trap_view(&pal, &[Str::lit("b"), Str::lit("a")]);
f.sync(&d0);
assert!(f.current == id_r);
f.sync(&da);
assert!(f.current == id_a1 && f.set(&da, id_a2));
f.sync(&dab);
assert!(f.current == id_b1 && f.set(&dab, id_b2));
f.sync(&db);
assert!(f.current == id_b2 && f.trap_ids.len() == 1 && f.saved.len() == 1);
f.sync(&dba);
assert!(f.current == id_a1 && f.trap_ids.len() == 2 && f.saved.len() == 2);
f.sync(&db);
assert!(f.current == id_b2 && f.trap_ids.len() == 1);
f.sync(&d0);
assert!(!f.in_trap && f.current == id_r && f.trap_ids.is_empty() && f.saved.is_empty());
// Sliding pair [k0, k1] -> [k1, k2] -> ... keeps history bounded by 2 live overlays.
let mut fs: FocusState = FocusState::new();
let keys: &[Str] = &[Str::lit("k0"), Str::lit("k1"), Str::lit("k2"), Str::lit("k3"), Str::lit("k4"), Str::lit("k5")];
for i in 0u64..5 {
let a_k: Str = keys[i as usize].clone();
let b_k: Str = keys[(i + 1) as usize].clone();
let dp: Decl = r18_trap_view(&pal, &[a_k, b_k]);
fs.sync(&dp);
assert!(fs.trap_ids.len() <= 2 && fs.saved.len() <= 2);
}
assert_eq!(fs.trap_ids.len() as u64, 2);
// Reordering two live traps [a, b] -> [b, a] preserves b2 when a later closes.
let mut fr: FocusState = FocusState::new();
fr.sync(&d0);
fr.sync(&da);
assert!(fr.set(&da, id_a2));
fr.sync(&dab);
assert!(fr.set(&dab, id_b2));
fr.sync(&dba);
assert!(fr.current == id_a2 && fr.trap_ids.len() == 2);
fr.sync(&db);
assert!(fr.current == id_b2 && fr.trap_ids.len() == 1);
fr.sync(&d0);
assert!(fr.current == id_r && fr.trap_ids.is_empty());
// in_focus_scope rejects a node 128 parent hops below the trap (matching MAX_TREE_DEPTH = 128).
let mut vd: View<FocusAction> = View::<FocusAction>::new(256, 20, 4, &pal);
let mut trap_idx: u32 = 0;
let mut leaf128: u32 = 0;
vd.overlay("trap", Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
trap_idx = v.last_node;
leaf128 = r18_nest_btn(v, 127);
});
vd.finish_build();
assert!(!in_focus_scope(&vd.decl, trap_idx, leaf128));
let mut fd: FocusState = FocusState::new();
fd.sync(&vd.decl);
assert!(!fd.set(&vd.decl, vd.decl.id[leaf128 as u64 as usize]));
let mut vok: View<FocusAction> = View::<FocusAction>::new(256, 20, 4, &pal);
let mut trap_idx2: u32 = 0;
let mut leaf127: u32 = 0;
vok.overlay("trap", Overlay { border: Border::Rounded, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, gap: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false, backdrop: true, trap_focus: true }, |v| {
trap_idx2 = v.last_node;
leaf127 = r18_nest_btn(v, 126);
});
vok.finish_build();
assert!(in_focus_scope(&vok.decl, trap_idx2, leaf127));
Ok(())
});
}

#[test]
fn r22_tab_preserves_scroll_clipped_focus_when_no_visible_focusable_remains() {
rt::testing::check(|| {
let pal: Theme = Theme::from(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor);
let mut l: Laid = Laid::new(16);
let mut f: FocusState = FocusState::new();
let mut v0: View<u8> = View::<u8>::new(16, 16, 1, &pal);
v0.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, offset_y: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| {
v.button("b0", "Zero", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b1", "One", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.spacer(Sizing::fixed(1), Sizing::fixed(4));
});
v0.finish_build();
layout(&v0.decl, 16, 1, &mut l);
let id1: Id = Id::root().child("sc").child("b1");
f.sync_with_layout(&v0.decl, &l);
let mut v0b: View<u8> = View::<u8>::new(16, 16, 1, &pal);
v0b.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), offset_y: 1, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| {
v.button("b0", "Zero", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b1", "One", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.spacer(Sizing::fixed(1), Sizing::fixed(4));
});
v0b.finish_build();
layout(&v0b.decl, 16, 1, &mut l);
f.sync_with_layout(&v0b.decl, &l);
assert!(f.set(&v0b.decl, id1) && f.current == id1);
let mut v1: View<u8> = View::<u8>::new(16, 16, 1, &pal);
v1.scroll("sc", Scroll { width: Sizing::Fill, height: Sizing::fixed(1), offset_y: 3, scrollbar: false, background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, offset_x: 0, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| {
v.button("b0", "Zero", 1, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("b1", "One", 2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.spacer(Sizing::fixed(1), Sizing::fixed(4));
});
v1.finish_build();
layout(&v1.decl, 16, 1, &mut l);
f.sync_with_layout(&v1.decl, &l);
assert!(f.current == id1);
assert!(!f.next(&v1.decl) && f.current == id1);
assert!(!f.prev(&v1.decl) && f.current == id1);
Ok(())
});
}
