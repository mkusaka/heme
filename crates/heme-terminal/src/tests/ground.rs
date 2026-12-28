//! `pkg/terminal/ground_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bulk::*;
#[allow(unused_imports)]
use crate::tests_caps_encoder::*;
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

pub(crate) fn grt_near(a: u32, b: u32, by: u32) -> bool {
'find_1: { for &sh in [16u32, 8u32, 0u32].iter() {
let x = (a >> sh) & 255;
let y = (b >> sh) & 255;
if (if x > y {
x - y
} else {
y - x
}) > by {
break 'find_1 false;
}
}
true
 }
}

pub(crate) fn grt_look(th: heme_ui_tokens::Theme, depth: ColorDepth, rgb: Option<u32>) -> Look {
let mut look = Look { theme: th, depth, ground: Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None };
if let Some(value) = rgb {
look.ground = look.ground.heard(value, th, &cap_palette());
}
look
}

#[test]
fn a_ground_that_is_the_theme_s_own_base_steps_to_the_theme_s_own_surfaces() {
rt::testing::check(|| {
for &th in [heme_ui_tokens::Theme::Dark, heme_ui_tokens::Theme::Light].iter() {
let look = grt_look(th, ColorDepth::Truecolor, Some(th.tone(heme_ui_tokens::Tone::Base).rgb));
for &t in heme_ui_tokens::TONE_SLOTS.iter() {
assert!(grt_near(look.ground.tones[t.slot() as usize], th.tone(t).rgb, 1));
}
}
Ok(())
});
}

#[test]
fn the_base_of_a_following_ground_is_the_terminal_s_own_colour_at_every_depth() {
rt::testing::check(|| {
for &depth in [ColorDepth::Truecolor, ColorDepth::C256, ColorDepth::C16].iter() {
assert!(tone_color(grt_look(heme_ui_tokens::Theme::Dark, depth, None), heme_ui_tokens::Tone::Base) == Color::Default);
assert!(tone_color(grt_look(heme_ui_tokens::Theme::Dark, depth, Some(0x002b36)), heme_ui_tokens::Tone::Inherit) == Color::Default);
}
assert!(tone_color(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, heme_ui_tokens::Tone::Base) == hex_color(0x0f1216));
Ok(())
});
}

#[test]
fn a_terminal_that_never_says_its_colour_gets_the_theme_s_surfaces_on_its_own_base() {
rt::testing::check(|| {
let look = grt_look(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor, None);
assert!(tone_color(look, heme_ui_tokens::Tone::Raised) == hex_color(0x15191e));
let sel256 = tone_color(grt_look(heme_ui_tokens::Theme::Dark, ColorDepth::C256, None), heme_ui_tokens::Tone::Selected);
let mut e256: Encoder = new_encoder(false);
e256.depth = ColorDepth::C256;
assert!(sel256 == c256_color(236) && td_color_nearest(&mut e256, pack_color(sel256), false) == 236);
assert_eq!(ground_rgb(look), 0x0f1216);
Ok(())
});
}

#[test]
fn surfaces_keep_the_ground_s_hue_and_take_the_theme_s_steps_in_lightness() {
rt::testing::check(|| {
let look = grt_look(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor, Some(0x002b36));
let base = gr_lab(0x002b36);
let want: [f64; 5] = [-0.032, 0.0, 0.032, 0.065, 0.098];
for &t in heme_ui_tokens::TONE_SLOTS.iter() {
let i = t.slot();
let got = gr_lab(look.ground.tones[i as usize]);
assert!((got.l - base.l - want[i as usize]).abs() < 0.006);
if i != 1 {
assert!(tone_color(look, t) == hex_color(look.ground.tones[i as usize]));
}
assert!((got.a * base.b - got.b * base.a).abs() < 0.0004);
}
assert_eq!(ground_rgb(look), 0x002b36);
let light = grt_look(heme_ui_tokens::Theme::Light, ColorDepth::Truecolor, Some(0xfdf6e3));
assert!(cap_lab(light.ground.tones[2]).l < cap_lab(0xfdf6e3).l && cap_lab(light.ground.tones[4]).l < cap_lab(light.ground.tones[3]).l);
let c256 = grt_look(heme_ui_tokens::Theme::Dark, ColorDepth::C256, Some(0x1e1e2e));
let raised256: Color = tone_color(c256, heme_ui_tokens::Tone::Raised);
let mut e256: Encoder = new_encoder(false);
e256.depth = ColorDepth::C256;
assert!(raised256 == hex_color(c256.ground.tones[2]) && c256.ground.c256[2] >= 16 && td_color_nearest(&mut e256, pack_color(raised256), false) == c256.ground.c256[2]);
Ok(())
});
}

#[test]
fn black_and_white_grounds_stay_in_range() {
rt::testing::check(|| {
let dark = grt_look(heme_ui_tokens::Theme::Dark, ColorDepth::Truecolor, Some(0));
assert!(dark.ground.tones[0] == 0 && gr_lab(dark.ground.tones[4]).l > 0.08);
let light = grt_look(heme_ui_tokens::Theme::Light, ColorDepth::Truecolor, Some(0xffffff));
assert!(light.ground.tones[0] == 0xffffff && gr_lab(light.ground.tones[4]).l < 0.95);
Ok(())
});
}

#[test]
fn the_stamp_of_a_ground_changes_with_what_a_frame_is_drawn_from() {
rt::testing::check(|| {
let off = Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] };
let on = Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] };
let said = on.heard(0x101010, heme_ui_tokens::Theme::Dark, &cap_palette());
assert!(ground_stamp(off) == 0 && ground_stamp(on) != 0 && ground_stamp(said) != ground_stamp(on));
assert!(ground_stamp(said) != ground_stamp(on.heard(0x101011, heme_ui_tokens::Theme::Dark, &cap_palette())));
Ok(())
});
}

#[test]
fn setting_the_terminal_s_background_writes_osc_11_with_two_hex_digits_a_channel() {
rt::testing::check(|| {
let mut out = Bytes::with_capacity(32);
write_ground(&mut out, 0x0f1216);
assert_eq!(&*bytes_to_str(&out)?, "\u{1b}]11;rgb:0f/12/16\u{1b}\\");
Ok(())
});
}

#[test]
fn r4_ground_heard_cap_nearest_and_c16_td_color_params_guard_empty_and_short_cappalette() {
rt::testing::check(|| {
let empty: CapPalette = CapPalette { entries: Vec::new() };
assert_eq!(cap_nearest(&empty, cap_lab(0xff0000), 16, 256), 0);
let empty2: CapPalette = CapPalette { entries: Vec::new() };
let heard: Ground = (Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }).heard(0x101010, heme_ui_tokens::Theme::Dark, &empty2);
assert!(heard.rgb == Some(0x101010));
for &t in heme_ui_tokens::TONE_SLOTS.iter() {
assert_eq!(heard.c256[t.slot() as usize], 0);
}
let mut entries: Vec<CapLab> = Vec::new();
for i in 0u64..18 {
entries.push(cap_lab(cap_rgb(i as u32)));
}
let short_pal: CapPalette = CapPalette { entries };
let near: u8 = cap_nearest(&short_pal, cap_lab(0x00005f), 16, 256);
assert!(near >= 16 && near < 18);
assert_eq!(cap_nearest(&short_pal, cap_lab(0x00005f), 18, 256), 0);
assert_eq!(cap_nearest(&short_pal, cap_lab(0x00005f), 10, 5), b'\n');
let mut e: Encoder = new_encoder(false);
e.depth = ColorDepth::C16;
e.palette = CapPalette { entries: Vec::new() };
let mut out: Bytes = Bytes::with_capacity(32);
write_sgr(&mut e, pack_cell_a(b'a' as u32, ATTR_NONE, 1), pack_cell_b(palette(42), Color::Default), &mut out);
assert!(!out.is_empty());
Ok(())
});
}

pub(crate) fn grt_bg_tok(idx: u8) -> Str {
let mut b: Bytes = Bytes::with_capacity(16);
rt::push_bytes(&mut b, "48;5;".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, idx as u64);
rt::push_byte(&mut b, b'm');
ot_bytes_str(&b)
}

#[test]
fn r6_c256_followed_ground_stays_rgb_so_dynamic_240_red_palette_remaps_sunken() {
rt::testing::check(|| {
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, ground: Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None }, 4, 1);
sc_heard(&mut u, Event::Background { light: false, rgb: Some(0x1e1e2e) });
let static_idx: u8 = u.look.ground.c256[0];
let sunk: Color = tone_color(u.look, heme_ui_tokens::Tone::Sunken);
assert!(static_idx >= 16 && sunk == hex_color(u.look.ground.tones[0]));
assert_eq!(td_color_nearest(&mut u.enc, pack_color(sunk), false), static_idx);
let mut reds: Vec<u32> = Vec::new();
for i in 0u32..240 {
reds.push(0x100000 + i * 0x010000);
}
assert_eq!(tpt_define(&mut u.enc, &reds), 240);
let pending_idx: u8 = td_color_nearest(&mut u.enc, pack_color(sunk), false);
assert!(pending_idx < 16 && pending_idx != static_idx);
let mut out: Bytes = Bytes::with_capacity(64);
u.enc.pen_known = false;
write_sgr(&mut u.enc, pack_cell_a(b' ' as u32, ATTR_NONE, 1), pack_cell_b(Color::Default, sunk), &mut out);
let pending_wire: Str = ot_bytes_str(&out);
assert!(pending_wire.contains(&*grt_bg_tok(pending_idx)) && !pending_wire.contains(&*grt_bg_tok(static_idx)));
out.clear();
u.enc.pen_known = false;
write_sgr(&mut u.enc, pack_cell_a(b' ' as u32, ATTR_NONE, 1), pack_cell_b(Color::Default, palette(static_idx)), &mut out);
assert!(ot_bytes_str(&out).contains(&*grt_bg_tok(static_idx)));
palette_heard(&mut u.enc, Event::Palette { slot: 255, rgb: 0xff0000 });
let conf_idx: u8 = td_color_nearest(&mut u.enc, pack_color(sunk), false);
assert!(u.enc.pal_on && conf_idx != static_idx);
out.clear();
u.enc.pen_known = false;
write_sgr(&mut u.enc, pack_cell_a(b' ' as u32, ATTR_NONE, 1), pack_cell_b(Color::Default, sunk), &mut out);
let conf_wire: Str = ot_bytes_str(&out);
assert!(conf_wire.contains(&*grt_bg_tok(conf_idx)) && !conf_wire.contains(&*grt_bg_tok(static_idx)));
out.clear();
u.enc.pen_known = false;
write_sgr(&mut u.enc, pack_cell_a(b' ' as u32, ATTR_NONE, 1), pack_cell_b(Color::Default, palette(static_idx)), &mut out);
assert!(ot_bytes_str(&out).contains(&*grt_bg_tok(static_idx)));
// A subsequent OSC 11 report quantizes Ground.c256 against the live encoder palette.
sc_heard(&mut u, Event::Background { light: false, rgb: Some(0x1e1e2e) });
assert_eq!(u.look.ground.c256[0], conf_idx);
Ok(())
});
}
