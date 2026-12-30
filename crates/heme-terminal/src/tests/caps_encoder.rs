//! `pkg/terminal/caps_encoder_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_clip::*;
#[allow(unused_imports)]
use crate::tests_color_caps_parity::*;
#[allow(unused_imports)]
use crate::tests_decode::*;
#[allow(unused_imports)]
use crate::tests_diff::*;
#[allow(unused_imports)]
use crate::tests_encode_parity::*;
#[allow(unused_imports)]
use crate::tests_encode::*;
#[allow(unused_imports)]
use crate::tests_exit_ir_audit::*;
#[allow(unused_imports)]
use crate::tests_exit_signal_r7::*;
#[allow(unused_imports)]
use crate::tests_grid_draw::*;
#[allow(unused_imports)]
use crate::tests_grid::*;
#[allow(unused_imports)]
use crate::tests_ground::*;
#[allow(unused_imports)]
use crate::tests_host_modes::*;
#[allow(unused_imports)]
use crate::tests_host::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_input_options::*;
#[allow(unused_imports)]
use crate::tests_input::*;
#[allow(unused_imports)]
use crate::tests_opentui_conformance::*;
#[allow(unused_imports)]
use crate::tests_palette::*;
#[allow(unused_imports)]
use crate::tests_r11::*;
#[allow(unused_imports)]
use crate::tests_r12::*;
#[allow(unused_imports)]
use crate::tests_r7::*;
#[allow(unused_imports)]
use crate::tests_resize_reuse::*;
#[allow(unused_imports)]
use crate::tests_sanitize::*;
#[allow(unused_imports)]
use crate::tests_screen_r7::*;
#[allow(unused_imports)]
use crate::tests_screen::*;
#[allow(unused_imports)]
use crate::tests_scroll::*;
#[allow(unused_imports)]
use crate::tests_split_scrollback::*;
#[allow(unused_imports)]
use crate::tests_subcell::*;
#[allow(unused_imports)]
use crate::tests_torture::*;
#[allow(unused_imports)]
use crate::tests_tty::*;
#[allow(unused_imports)]
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

/// One frame of an `A` in `style` at the depth `caps_for` reads from `term_name`, and nothing on the
/// next unchanged frame.
pub(crate) fn cap_test_frame(term_name: &str, style: Style, want: &str) -> bool {
let c = caps_for(term_name, "", &None, &None);
let mut g: Grid = new_grid(4, 1);
let mut e: Encoder = new_encoder(false);
e.depth = c.color;
let mut out: Bytes = Bytes::with_capacity(256);
put_char(&mut g, 0, 0, rt::text::Char(65), style);
let n: u64 = diff(&mut g, &mut e, &mut out);
let exact: bool = tit_is(&out, want);
out.clear();
n == want.len() as u64 && exact && diff(&mut g, &mut e, &mut out) == 0 && tit_is(&out, "")
}

#[test]
fn an_rgb_ink_is_written_at_the_depth_the_terminal_s_name_gives() {
rt::testing::check(|| {
let style: Style = style_fg_bg(rgb(255, 0, 0), rgb(0, 0, 255));
assert!(cap_test_frame("xterm-256color", style, "\u{1b}[H\u{1b}[0;38;5;196;48;5;21mA\u{1b}[?25l"));
assert!(cap_test_frame("vt100", style, "\u{1b}[H\u{1b}[0;91;104mA\u{1b}[?25l"));
Ok(())
});
}

#[test]
fn a_new_encoder_maps_an_rgb_ink_to_the_nearest_colour_its_depth_has() {
rt::testing::check(|| {
for &depth in [ColorDepth::C256, ColorDepth::C16].iter() {
let mut g: Grid = new_grid(1, 1);
let mut e: Encoder = new_encoder(false);
e.depth = depth;
let mut out: Bytes = Bytes::with_capacity(64);
put_char(&mut g, 0, 0, rt::text::Char(65), style_fg(rgb(255, 0, 0)));
diff(&mut g, &mut e, &mut out);
assert!(tit_is(&out, if depth == ColorDepth::C256 {
"\u{1b}[H\u{1b}[0;38;5;196mA\u{1b}[?25l"
} else {
"\u{1b}[H\u{1b}[0;91mA\u{1b}[?25l"
}));
}
Ok(())
});
}

#[test]
fn extended_ansi_indices_follow_the_palette_at_the_negotiated_depth() {
rt::testing::check(|| {
let style: Style = style_fg_bg(ansi(196), palette(21));
assert!(cap_test_frame("vt100", style, "\u{1b}[H\u{1b}[0;91;104mA\u{1b}[?25l"));
assert!(cap_test_frame("xterm-256color", style, "\u{1b}[H\u{1b}[0;38;5;196;48;5;21mA\u{1b}[?25l"));
Ok(())
});
}

#[test]
fn ordinary_frame_deltas_use_the_negotiated_depth_until_it_changes() {
rt::testing::check(|| {
let mut g: Grid = new_grid(1, 1);
let mut e: Encoder = new_encoder(false);
e.depth = caps_for("vt100", "", &None, &None).color;
let mut out: Bytes = Bytes::with_capacity(64);
put_char(&mut g, 0, 0, rt::text::Char(65), style_fg(ansi(196)));
diff(&mut g, &mut e, &mut out);
assert!(tit_is(&out, "\u{1b}[H\u{1b}[0;91mA\u{1b}[?25l"));
out.clear();
put_char(&mut g, 0, 0, rt::text::Char(66), style_fg(ansi(21)));
diff(&mut g, &mut e, &mut out);
assert!(tit_is(&out, "\u{1b}[H\u{1b}[94mB"));
out.clear();
e.depth = ColorDepth::C256;
redraw(&mut g, &mut e);
diff(&mut g, &mut e, &mut out);
assert!(tit_is(&out, "\u{1b}[H\u{1b}[0;38;5;21mB\u{1b}[?25l"));
Ok(())
});
}

#[test]
fn with_no_reply_vt100_is_16_colours_and_an_explicit_glyph_choice_holds() {
rt::testing::check(|| {
let c = caps_for("vt100", "", &Some(Str::lit("block")), &None);
assert!(c.color == ColorDepth::C16 && c.glyphs == Glyphs::Block && c.glyph_override);
Ok(())
});
}

#[test]
fn caps_bce_reaches_encoder_bce_through_the_look() {
rt::testing::check(|| {
let screen_caps = caps_for("screen-256color", "", &None, &None);
assert!(!screen_caps.bce);
let mut e: Encoder = new_encoder(false);
encoder_follow(&mut e, look_from_caps(&screen_caps, heme_ui_tokens::Theme::Dark));
assert!(!e.bce);
let vt_caps = caps_for("xterm-256color", "", &None, &None);
assert!(vt_caps.bce);
encoder_follow(&mut e, look_from_caps(&vt_caps, heme_ui_tokens::Theme::Dark));
assert!(e.bce);
Ok(())
});
}

#[test]
fn tcap_caps_for_env_no_color_overrides_colorterm_truecolor() {
rt::testing::check(|| {
let c = caps_for_env("xterm-256color", "truecolor", &None, &None, true);
assert!(c.color == ColorDepth::Mono);
Ok(())
});
}

#[test]
fn tcap_caps_for_env_term_dumb_is_mono_with_ascii_glyphs() {
rt::testing::check(|| {
let c = caps_for_env("dumb", "truecolor", &None, &None, false);
assert!(c.color == ColorDepth::Mono && c.glyphs == Glyphs::Ascii);
let delegated = caps_for("dumb", "", &None, &None);
assert!(delegated.color == ColorDepth::Mono && delegated.glyphs == Glyphs::Ascii);
Ok(())
});
}

#[test]
fn tcap_caps_from_env_no_color_only_disables_colour_when_non_empty() {
rt::testing::check(|| {
{
let _layer_2 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("TERM", "xterm-256color");
rt::sys::env::Test::set("COLORTERM", "truecolor");
rt::sys::env::Test::set("NO_COLOR", "1");
let mono: Caps = caps_from_env();
assert!(mono.color == ColorDepth::Mono);
rt::sys::env::Test::set("NO_COLOR", "");
let color: Caps = caps_from_env();
assert!(color.color == ColorDepth::Truecolor);
rt::sys::env::Test::unset("NO_COLOR");
rt::sys::env::Test::set("BLOOD_TERM_GLYPHS", "ascii");
rt::sys::env::Test::set("TERM_PROGRAM", "ghostty");
let glyph: Caps = caps_from_env();
assert!(glyph.color == ColorDepth::Truecolor && glyph.glyphs == Glyphs::Ascii && glyph.glyph_override);
rt::sys::env::Test::unset("BLOOD_TERM_GLYPHS");
let octant: Caps = caps_from_env();
assert!(octant.glyphs == Glyphs::Octant);
Ok(())
}
});
}

#[test]
fn tcap_screen_in_mono_ignores_a_truecolor_reply() {
rt::testing::check(|| {
let mut u = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Mono, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 8, 2);
sc_heard(&mut u, Event::Truecolor);
assert!(u.look.depth == ColorDepth::Mono);
Ok(())
});
}

#[test]
fn tcap_mono_tone_color_and_ink_pen_stay_colourless() {
rt::testing::check(|| {
let look: Look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Mono, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
assert!(tone_color(look, heme_ui_tokens::Tone::Selected) == Color::Default);
assert!(tone_color(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Mono, ground: Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None }, heme_ui_tokens::Tone::Raised) == Color::Default);
let text: Pen = ink_pen(look, heme_ui_tokens::Ink::Text, 0);
assert!(text.fg == Color::Default);
let quiet: Pen = ink_pen(look, heme_ui_tokens::Ink::Quiet, 0);
assert!(quiet.fg == Color::Default && (quiet.attr.bits & ATTR_DIM.bits) != 0);
let ok: Pen = ink_pen(look, heme_ui_tokens::Ink::Ok, 0);
let styled: Pen = ink_pen(look, heme_ui_tokens::Ink::Text, heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_ITALIC | heme_ui_tokens::ATTR_UNDERLINE | heme_ui_tokens::ATTR_STRIKE);
assert_eq!((styled.attr.bits & (ATTR_BOLD.bits | ATTR_ITALIC.bits | ATTR_UNDERLINE.bits | ATTR_STRIKE.bits)), (ATTR_BOLD.bits | ATTR_ITALIC.bits | ATTR_UNDERLINE.bits | ATTR_STRIKE.bits));
assert!(ok.fg == Color::Default && (ok.attr.bits & ATTR_BOLD.bits) != 0);
Ok(())
});
}

#[test]
fn tcap_mono_palette_suppressed_and_depth_switch_invalidates() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
let mut g: Grid = new_grid(4, 1);
let mut out: Bytes = Bytes::with_capacity(256);
let st: Style = style_fg_bg(rgb(255, 0, 0), rgb(0, 0, 255));
put_str(&mut g, 0, 0, "A", st);
let n1: u64 = diff(&mut g, &mut e, &mut out);
assert!(n1 > 0 && e.has_frame);
// Switching depth after a frame marks depth_dirty so unchanged cells repaint without color.
encoder_follow(&mut e, Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Mono, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } });
assert!(e.depth_dirty);
out.clear();
let n2: u64 = diff(&mut g, &mut e, &mut out);
assert!(n2 > 0 && !e.depth_dirty);
// Mono must not emit OSC 4 palette definitions even when palette colors are configured.
let mut pal: Vec<u32> = Vec::new();
pal.push(0xff0000);
palette_define(&mut e, &pal[..pal.len()]);
out.clear();
write_palette(&e, &mut out);
assert_eq!(out.len() as u64, 0);
Ok(())
});
}

#[test]
fn tcap_look_from_caps_preserves_glyph_override() {
rt::testing::check(|| {
let c = caps_for_env("xterm-256color", "truecolor", &Some(Str::lit("ascii")), &Some(Str::lit("ghostty")), false);
let mut u: Screen = Screen::new(look_from_caps(&c, heme_ui_tokens::Theme::Dark), 8, 2);
assert!(u.grid.glyphs == Glyphs::Ascii && u.look.glyph_override);
sc_heard(&mut u, Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 0 });
assert!(u.grid.glyphs == Glyphs::Ascii);
let d = caps_for_env("dumb", "", &None, &None, false);
let mut ud: Screen = Screen::new(look_from_caps(&d, heme_ui_tokens::Theme::Dark), 8, 2);
assert!(ud.grid.glyphs == Glyphs::Ascii && ud.look.glyph_override);
sc_heard(&mut ud, Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 40, patch: 0 });
assert!(ud.grid.glyphs == Glyphs::Ascii);
Ok(())
});
}

#[test]
fn tcap_truecolor_fg_bg_swap_updates_bg() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
let mut g: Grid = new_grid(2, 1);
let mut out: Bytes = Bytes::with_capacity(128);
let ab: Style = style_fg_bg(rgb(255, 0, 0), rgb(0, 0, 255));
let ba: Style = style_fg_bg(rgb(0, 0, 255), rgb(255, 0, 0));
put_str(&mut g, 0, 0, "A", ab);
put_str(&mut g, 1, 0, "B", ba);
let _ = diff(&mut g, &mut e, &mut out);
let s: Str = rt::text::from_utf8_lossy(&out);
assert!(s.contains("38;2;0;0;255") && s.contains("48;2;255;0;0"));
Ok(())
});
}

#[test]
fn r5_force_hyperlink_override_persists_across_xtversion_in_caps_look_screen_and_encoder() {
rt::testing::check(|| {
let c_off = caps_from_term_env(&Env { force_hyperlink: Some(false), term_name: Str::new(), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!c_off.osc8);
let mut u_from: Screen = Screen::from_caps(&c_off, heme_ui_tokens::Theme::Dark, 8, 2);
let mut u_look: Screen = Screen::new(look_from_caps(&c_off, heme_ui_tokens::Theme::Dark), 8, 2);
assert!(matches!(sc_read_str(&mut u_from, "\u{1b}P>|kitty(0.40.1)\u{1b}\\", 10), Event::TermVersion { .. }));
assert!(matches!(sc_read_str(&mut u_look, "\u{1b}P>|kitty(0.40.1)\u{1b}\\", 10), Event::TermVersion { .. }));
assert!(!u_from.caps.osc8 && !u_from.look.links && !u_from.enc.osc8 && u_from.enc.rep);
assert!(!u_look.caps.osc8 && !u_look.look.links && !u_look.enc.osc8 && u_look.enc.rep);
let c_on = caps_from_term_env(&Env { force_hyperlink: Some(true), term_name: Str::new(), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(c_on.osc8);
let mut u_on: Screen = Screen::from_caps(&c_on, heme_ui_tokens::Theme::Dark, 8, 2);
assert!(matches!(sc_read_str(&mut u_on, "\u{1b}P>|screen 4.9.0\u{1b}\\", 10), Event::TermVersion { .. }));
assert!(u_on.caps.osc8 && u_on.look.links && u_on.enc.osc8);
let c_auto: Caps = caps_from_term_env(&Env { term_name: Str::new(), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let mut u_auto: Screen = Screen::from_caps(&c_auto, heme_ui_tokens::Theme::Dark, 8, 2);
assert!(matches!(sc_read_str(&mut u_auto, "\u{1b}P>|kitty(0.40.1)\u{1b}\\", 10), Event::TermVersion { .. }));
assert!(u_auto.caps.osc8 && u_auto.look.links && u_auto.enc.osc8);
Ok(())
});
}

#[test]
fn r6_write_caps_probe_options_gates_xtgettcap_rgb_and_tc_with_probes_not_kitty() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(128);
write_caps_probe_options(&mut out, HostOptions { kitty: true, probes: false, mouse: true, inline: 0 });
assert!(tit_is(&out, "\u{1b}[?u\u{1b}[c"));
let dcs = "\u{1b}P+q524742\u{1b}\\\u{1b}P+q5463\u{1b}\\";
let head = "\u{1b}[>q\u{1b}]11;?\u{1b}\\\u{1b}[?2031$p\u{1b}[?2027$p";
out.clear();
write_caps_probe_options(&mut out, HostOptions { kitty: false, probes: true, mouse: true, inline: 0 });
assert!(tit_is(&out, &rt::text(&[&dcs, &head, &"\u{1b}[?1016$p\u{1b}[?2026$p\u{1b}[c"])));
out.clear();
write_caps_probe_options(&mut out, HostOptions { kitty: false, probes: true, mouse: false, inline: 0 });
assert!(tit_is(&out, &rt::text(&[&dcs, &head, &"\u{1b}[?2026$p\u{1b}[c"])));
out.clear();
write_caps_probe_options(&mut out, HostOptions { kitty: false, probes: false, mouse: false, inline: 0 });
assert!(tit_is(&out, "\u{1b}[c"));
out.clear();
write_caps_probe_for(&mut out, HostOptions { kitty: false, probes: true, mouse: true, inline: 0 }, XtgettcapProbe::Skip);
assert!(tit_is(&out, "\u{1b}[>q\u{1b}]11;?\u{1b}\\\u{1b}[?2031$p\u{1b}[?2027$p\u{1b}[?1016$p\u{1b}[?2026$p\u{1b}[c"));
Ok(())
});
}

#[test]
fn tracks_mode_2027_unset_valid_0_4_replies_and_ignores_out_of_range_255() {
rt::testing::check(|| {
let lit: Caps = Caps { color: ColorDepth::Truecolor, glyphs: Glyphs::Octant, glyph_override: false, osc8: false, osc52: false, rep: false, bce: true, grapheme_clusters: false, mux: Mux::None, kind: Kind::Unknown, ver_major: 0, ver_minor: 0, ver_patch: 0, from_xtversion: false, remote: false, in_screen: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, kitty_keyboard: true, explicit_cursor_pos: false, mode_2027: MODE_2027_UNKNOWN, force_width: None, width_method: heme_ui_tokens::WidthMethod::Unicode, notify: NotifyProto::None, force_truecolor: false, force_hyperlink: None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: Support::Unknown, image_protocol: ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: NotifyProto::None };
assert!(lit.mode_2027 == MODE_2027_UNKNOWN && !lit.grapheme_clusters && lit.select_width_method() == heme_ui_tokens::WidthMethod::Unicode);
// Out-of-range replies (5, 255) are ignored before any valid reply arrives.
let mut c: Caps = caps_from_term_env(&Env { term_name: Str::new(), colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(c.mode_2027 == MODE_2027_UNKNOWN && !c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(!c.apply_event(Event::Mode { mode: 2027, value: 5 }));
assert!(!c.apply_event(Event::Mode { mode: 2027, value: 255 }));
assert!(c.mode_2027 == MODE_2027_UNKNOWN && !c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Unicode);
// DECRPM 2027 values 0..4 update mode_2027, grapheme_clusters, and width_method.
assert!(c.apply_event(Event::Mode { mode: 2027, value: 0 }));
assert!(c.mode_2027 == 0 && !c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
assert!(c.apply_event(Event::Mode { mode: 2027, value: 1 }));
assert!(c.mode_2027 == 1 && c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(!c.apply_event(Event::Mode { mode: 2027, value: 255 }));
assert!(c.mode_2027 == 1 && c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(!c.apply_event(Event::Mode { mode: 2027, value: 2 }));
assert!(c.mode_2027 == 2 && c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(!c.apply_event(Event::Mode { mode: 2027, value: 3 }));
assert!(c.mode_2027 == 3 && c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Unicode);
assert!(c.apply_event(Event::Mode { mode: 2027, value: 4 }));
assert!(c.mode_2027 == 4 && !c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
assert!(!c.apply_event(Event::Mode { mode: 2027, value: 255 }));
assert!(c.mode_2027 == 4 && !c.grapheme_clusters && c.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
// In tmux without XTVERSION, unset uses the tmux version branch while 0/2/3 follow DECRPM 2027.
let mut tm35: Caps = Caps { color: ColorDepth::Truecolor, glyphs: Glyphs::Block, glyph_override: false, mux: Mux::Tmux, kind: Kind::Tmux, ver_major: 3, ver_minor: 5, osc8: false, osc52: false, rep: false, bce: true, grapheme_clusters: false, ver_patch: 0, from_xtversion: false, remote: false, in_screen: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, kitty_keyboard: true, explicit_cursor_pos: false, mode_2027: MODE_2027_UNKNOWN, force_width: None, width_method: heme_ui_tokens::WidthMethod::Unicode, notify: NotifyProto::None, force_truecolor: false, force_hyperlink: None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: Support::Unknown, image_protocol: ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: NotifyProto::None };
assert!(tm35.select_width_method() == heme_ui_tokens::WidthMethod::Wcwidth);
let _ = tm35.apply_event(Event::Mode { mode: 2027, value: 2 });
assert!(tm35.width_method == heme_ui_tokens::WidthMethod::Unicode);
let _ = tm35.apply_event(Event::Mode { mode: 2027, value: 0 });
assert!(tm35.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let mut tm36: Caps = Caps { color: ColorDepth::Truecolor, glyphs: Glyphs::Block, glyph_override: false, mux: Mux::Tmux, kind: Kind::Tmux, ver_major: 3, ver_minor: 6, osc8: false, osc52: false, rep: false, bce: true, grapheme_clusters: false, ver_patch: 0, from_xtversion: false, remote: false, in_screen: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, kitty_keyboard: true, explicit_cursor_pos: false, mode_2027: MODE_2027_UNKNOWN, force_width: None, width_method: heme_ui_tokens::WidthMethod::Unicode, notify: NotifyProto::None, force_truecolor: false, force_hyperlink: None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: Support::Unknown, image_protocol: ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: NotifyProto::None };
assert!(tm36.select_width_method() == heme_ui_tokens::WidthMethod::Unicode);
let _ = tm36.apply_event(Event::Mode { mode: 2027, value: 0 });
assert!(tm36.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
assert!(!tm36.apply_event(Event::Mode { mode: 2027, value: 255 }));
assert!(tm36.mode_2027 == 0 && tm36.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
Ok(())
});
}

#[test]
fn write_palette_skips_osc_4_output_on_c16_and_mono_while_writing_on_c256_and_truecolor() {
rt::testing::check(|| {
let mut e: Encoder = new_encoder(false);
let pal: [u32; 2] = [0xff0000, 0x00ff00];
let _ = palette_define(&mut e, &pal);
let mut out: Bytes = Bytes::with_capacity(128);
e.depth = ColorDepth::C16;
write_palette(&e, &mut out);
assert_eq!(out.len() as u64, 0);
e.depth = ColorDepth::Mono;
write_palette(&e, &mut out);
assert_eq!(out.len() as u64, 0);
e.depth = ColorDepth::C256;
write_palette(&e, &mut out);
assert!(!out.is_empty());
out.clear();
e.depth = ColorDepth::Truecolor;
write_palette(&e, &mut out);
assert!(!out.is_empty());
Ok(())
});
}

#[test]
fn xtversion_reconciles_inferred_alacritty_explicit_cursor_pos_while_keeping_mux_and_alacritty() {
rt::testing::check(|| {
let mut vte = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_vte: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(vte.explicit_cursor_pos && vte.env_wcwidth_hint);
assert!(vte.apply_reply_raw(b"\x1bP>|VTE(7600)\x1b\\"));
assert!(!vte.explicit_cursor_pos && vte.env_wcwidth_hint && vte.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let mut xt = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_xterm: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(xt.explicit_cursor_pos);
assert!(xt.apply_event(Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 }));
assert!(!xt.explicit_cursor_pos && xt.env_wcwidth_hint && xt.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let mut wt = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_wt_session: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(wt.explicit_cursor_pos);
assert!(wt.apply_event(Event::TermVersion { kind: Kind::WindowsTerminal, major: 1, minor: 21, patch: 0 }));
assert!(!wt.explicit_cursor_pos && wt.env_wcwidth_hint && wt.width_method == heme_ui_tokens::WidthMethod::Unicode);
let mut vhs = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_vhs: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(vhs.apply_reply_raw(b"\x1bP>|ghostty 1.0.0\x1b\\"));
assert!(!vhs.explicit_cursor_pos && vhs.env_wcwidth_hint);
let mut tx = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_termux: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tx.apply_event(Event::TermVersion { kind: Kind::Zellij, major: 0, minor: 40, patch: 0 }));
assert!(!tx.explicit_cursor_pos && tx.env_wcwidth_hint);
// Unknown XTVERSION keeps the inferred guard until a classified identity arrives.
let mut unk = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = unk.apply_event(Event::TermVersion { kind: Kind::Unknown, major: 0, minor: 0, patch: 0 });
assert!(unk.explicit_cursor_pos);
assert!(unk.apply_event(Event::TermVersion { kind: Kind::Vte, major: 0, minor: 76, patch: 0 }));
assert!(!unk.explicit_cursor_pos);
// Confirming Alacritty, tmux, or screen via XTVERSION keeps explicit_cursor_pos set.
for &confirmed in [Kind::Alacritty, Kind::Tmux, Kind::Screen].iter() {
let mut c = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_vte: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = c.apply_event(Event::TermVersion { kind: confirmed, major: 1, minor: 0, patch: 0 });
assert!(c.explicit_cursor_pos);
}
// Explicit Alacritty env stays set before XTVERSION and on Alacritty reply, and clears on a
// contradictory classified XTVERSION (matching other non-forced Caps fields).
let mut alac_term = caps_from_term_env(&Env { term_name: Str::lit("alacritty"), has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(alac_term.explicit_cursor_pos);
let _ = alac_term.apply_reply_raw(b"\x1bP>|alacritty 0.14.0\x1b\\");
assert!(alac_term.explicit_cursor_pos);
let mut alac_prog = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("alacritty")), has_alacritty: true, colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(alac_prog.explicit_cursor_pos);
assert!(alac_prog.apply_reply_raw(b"\x1bP>|VTE(7600)\x1b\\"));
assert!(!alac_prog.explicit_cursor_pos);
// Multiplexer requirements (tmux and GNU screen) stay set across a non-mux XTVERSION.
let mut tmux_c = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_tmux: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = tmux_c.apply_reply_raw(b"\x1bP>|VTE(7600)\x1b\\");
assert!(tmux_c.explicit_cursor_pos);
let mut scr_c = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, has_sty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = scr_c.apply_reply_raw(b"\x1bP>|VTE(7600)\x1b\\");
assert!(scr_c.explicit_cursor_pos);
// Screen.from_caps propagates the cleared flag into Look and Encoder.
let mut s1 = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
sc_heard(&mut s1, Event::TermVersion { kind: Kind::Vte, major: 0, minor: 76, patch: 0 });
assert!(!s1.caps.explicit_cursor_pos && !s1.look.explicit_cursor_pos && !s1.enc.explicit_cursor_pos);
// Settled XTVERSION replays (same kind and version triple) also reconcile explicit_cursor_pos.
let xt_ev = Event::TermVersion { kind: Kind::XTerm, major: 390, minor: 0, patch: 0 };
xt.explicit_cursor_pos = true;
assert!(xt.apply_event(xt_ev) && !xt.explicit_cursor_pos);
xt.in_screen = true;
assert!(xt.apply_event(xt_ev) && xt.explicit_cursor_pos);
xt.in_screen = false;
xt.mux = Mux::Tmux;
xt.explicit_cursor_pos = false;
assert!(xt.apply_event(xt_ev) && xt.explicit_cursor_pos);
xt.mux = Mux::None;
assert!(xt.apply_event(xt_ev) && !xt.explicit_cursor_pos);
assert!(!xt.apply_event(xt_ev));
alac_term.explicit_cursor_pos = false;
assert!(alac_term.apply_event(Event::TermVersion { kind: Kind::Alacritty, major: 0, minor: 14, patch: 0 }));
assert!(alac_term.explicit_cursor_pos);
// apply_reply_raw on Screen.caps followed by matching sc_heard clears stale Look/Encoder state.
let mut s2 = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_alacritty: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
assert!(s2.caps.apply_reply_raw(b"\x1bP>|XTerm(390)\x1b\\"));
assert!(s2.caps.from_xtversion && !s2.caps.explicit_cursor_pos && s2.look.explicit_cursor_pos);
sc_heard(&mut s2, xt_ev);
assert!(!s2.caps.explicit_cursor_pos && !s2.look.explicit_cursor_pos && !s2.enc.explicit_cursor_pos);
// Settled GNU Screen XTVERSION replay also clears bce, including after sc_sync_caps_in.
let scr_ev = Event::TermVersion { kind: Kind::Screen, major: 4, minor: 9, patch: 0 };
let mut scr_replay = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::lit("truecolor"), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(scr_replay.bce && scr_replay.apply_reply_raw(b"\x1bP>|screen 4.9.0\x1b\\") && !scr_replay.bce);
scr_replay.bce = true;
assert!(scr_replay.apply_event(scr_ev) && !scr_replay.bce);
assert!(!scr_replay.apply_event(scr_ev));
let mut s_scr = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::lit("truecolor"), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
assert!(s_scr.caps.apply_reply_raw(b"\x1bP>|screen 4.9.0\x1b\\"));
assert!(s_scr.caps.from_xtversion && !s_scr.caps.bce && s_scr.look.bce && s_scr.enc.bce);
sc_heard(&mut s_scr, scr_ev);
assert!(!s_scr.caps.bce && !s_scr.look.bce && !s_scr.enc.bce);
// Every visible field copied by sc_sync_caps_in matches whether sc_heard runs directly or after
// s.caps.apply_reply_raw across all Kind variants.
let all_kinds: [Kind; 19] = [Kind::Unknown, Kind::Ghostty, Kind::Libghostty, Kind::Kitty, Kind::WezTerm, Kind::Foot, Kind::ITerm2, Kind::Tmux, Kind::Screen, Kind::Zellij, Kind::Alacritty, Kind::Vte, Kind::XTerm, Kind::XTermJs, Kind::VSCode, Kind::WindowsTerminal, Kind::AppleTerminal, Kind::Konsole, Kind::Rxvt];
for &kind in all_kinds.iter() {
let name = if matches!(kind, Kind::Unknown) {
Str::lit("customterm")
} else {
cap_kind_canonical_name(kind)
};
let frame = rt::text(&[&"\u{1b}P>|", &name, &" 4.9.0\u{1b}\\"]);
let ev = Event::TermVersion { kind, major: 4, minor: 9, patch: 0 };
let mut s_dir = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::lit("truecolor"), has_alacritty: true, glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
let mut s_raw = Screen::from_caps(&caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), colorterm: Str::lit("truecolor"), has_alacritty: true, glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None }), heme_ui_tokens::Theme::Dark, 8, 2);
assert!(s_raw.caps.apply_reply_raw(frame.as_bytes()));
assert!(s_raw.caps.kind == kind && s_raw.caps.ver_major == 4 && s_raw.caps.ver_minor == 9 && s_raw.caps.ver_patch == 0);
sc_heard(&mut s_dir, ev);
sc_heard(&mut s_raw, ev);
assert!(s_raw.caps.color == s_dir.caps.color && s_raw.look.depth == s_dir.look.depth && s_raw.enc.depth == s_dir.enc.depth);
assert!(s_raw.caps.glyphs == s_dir.caps.glyphs && s_raw.look.glyphs == s_dir.look.glyphs && s_raw.grid.glyphs == s_dir.grid.glyphs);
assert!(s_raw.caps.osc8 == s_dir.caps.osc8 && s_raw.look.links == s_dir.look.links && s_raw.enc.osc8 == s_dir.enc.osc8);
assert!(s_raw.caps.bce == s_dir.caps.bce && s_raw.look.bce == s_dir.look.bce && s_raw.enc.bce == s_dir.enc.bce);
assert!(s_raw.caps.rep == s_dir.caps.rep && s_raw.enc.rep == s_dir.enc.rep);
assert!(s_raw.caps.explicit_cursor_pos == s_dir.caps.explicit_cursor_pos && s_raw.look.explicit_cursor_pos == s_dir.look.explicit_cursor_pos && s_raw.enc.explicit_cursor_pos == s_dir.enc.explicit_cursor_pos);
assert!(s_raw.caps.width_method == s_dir.caps.width_method && s_raw.look.width_method == s_dir.look.width_method && s_raw.grid.width_method == s_dir.grid.width_method);
assert!(s_raw.caps.in_screen == s_dir.caps.in_screen && s_raw.look.block_truecolor == s_dir.look.block_truecolor);
assert!(s_raw.caps.mux == s_dir.caps.mux);
}
Ok(())
});
}
