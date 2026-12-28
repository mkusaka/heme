//! `pkg/terminal/host_modes_tests.blood`.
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
use crate::tests_ground::*;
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

/// The one event in `s`, read with the mouse counted as `form`.
pub(crate) fn hmt_one(s: &str, form: InputForm) -> Event {
{
let input = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
input[i as usize] = s.as_bytes()[i as usize];
}
let mut d: Decoder = decoder();
d.form = form;
next_event(input, &mut d, true)
}
}

pub(crate) fn hmt_key(s: &str) -> Event {
hmt_one(s, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 })
}

/// Every event in `s` read by one decoder, the mouse reports among them in order.
pub(crate) fn hmt_mice_in(s: &str, form: InputForm, trusted: bool) -> Vec<Event> {
{
let input = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
input[i as usize] = s.as_bytes()[i as usize];
}
let mut d: Decoder = decoder();
d.form = form;
let mut out: Vec<Event> = Vec::new();
loop {
let ev = ti_next_event_at(input, &mut d, true, 0, trusted);
if matches!(ev, Event::None) {
break;
}
if matches!(ev, Event::Mouse { .. }) {
out.push(ev);
}
continue;
}
out
}
}

pub(crate) fn hmt_mice(s: &str, form: InputForm) -> Vec<Event> {
hmt_mice_in(s, form, false)
}

/// Caps lock's bit is dropped from the shortcut (what it changed is the text); key 0 is text with no
/// key, as from an input method; the keypad's Enter and cursor keys mean what the legacy encoding
/// sends for them; and the same key in both encodings is the same event.
#[test]
fn kitty_keys_with_every_flag_pushed_read_as_the_legacy_keys_do_with_their_release_and_text() {
rt::testing::check(|| {
assert!(hmt_key("\u{1b}[97;;97u") == (Event::Key { code: 97, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(hmt_key("\u{1b}[97;2;65u") == (Event::Key { code: 65, mods: MOD_SHIFT, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(hmt_key("\u{1b}[97;2:3u") == (Event::Key { code: 97, mods: MOD_SHIFT, kind: KEY_RELEASE, key: 97, us_key: None }));
assert!(hmt_key("\u{1b}[97;1:2;97u") == (Event::Key { code: 97, mods: 0, kind: KEY_REPEAT, key: 97, us_key: None }));
assert!(hmt_key("\u{1b}[97;65;65u") == (Event::Key { code: 65, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(hmt_key("\u{1b}[0;;229u") == (Event::Key { code: 229, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(hmt_key("\u{1b}[57441;2u") == (Event::Key { code: 57441, mods: MOD_SHIFT, kind: KEY_PRESS, key: 57441, us_key: None }));
assert!(hmt_key("\u{1b}[13;1:3u") == (Event::Key { code: KEY_ENTER, mods: 0, kind: KEY_RELEASE, key: KEY_ENTER, us_key: None }));
assert!(hmt_key("\u{1b}[32;;32u") == hmt_key(" "));
assert!(hmt_key("\u{1b}[57414u") == (Event::Key { code: KEY_ENTER, mods: 0, kind: KEY_PRESS, key: 57414, us_key: None }));
assert!(hmt_key("\u{1b}[57417;5u") == (Event::Key { code: KEY_LEFT, mods: MOD_CTRL, kind: KEY_PRESS, key: 57417, us_key: None }));
assert!(hmt_key("\u{1b}[57426u") == (Event::Key { code: KEY_DELETE, mods: 0, kind: KEY_PRESS, key: 57426, us_key: None }));
assert!(hmt_key("\u{1b}[99;5u") == hmt_key("\u{3}"));
assert!(hmt_key("\u{1b}[9;2u") == hmt_key("\u{1b}[Z"));
assert!(hmt_key("\u{1b}[113;;113u") == hmt_key("q"));
assert!(hmt_key("\u{1b}[97;3;97u") == hmt_key("\u{1b}a"));
assert!(hmt_key("\u{1b}[27u") == (Event::Key { code: KEY_ESCAPE, mods: 0, kind: KEY_PRESS, key: KEY_ESCAPE, us_key: None }));
Ok(())
});
}

/// The last line is a canvas of two dots a cell across and four down taking the dot under the
/// pointer.
#[test]
fn a_pixel_mouse_report_is_a_cell_and_a_place_in_it_and_cells_sit_in_the_middle() {
rt::testing::check(|| {
let cell = InputForm { pixels: true, w: 10, h: 20, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 };
assert!(hmt_one("\u{1b}[<0;25;45M", cell) == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 2, row: 2, mods: 0, sub_x: 102, sub_y: 51 }));
assert!(hmt_one("\u{1b}[<0;1;1m", cell) == (Event::Mouse { kind: MOUSE_RELEASE, button: 0, col: 0, row: 0, mods: 0, sub_x: 0, sub_y: 0 }));
assert!(hmt_one("\u{1b}[<32;800;480M", cell) == (Event::Mouse { kind: MOUSE_DRAG, button: 0, col: 79, row: 23, mods: 0, sub_x: 230, sub_y: 243 }));
assert!(hmt_one("\u{1b}[<0;25;45M", InputForm { pixels: true, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }) == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(hmt_one("\u{1b}[<0;3;3M", InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }) == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 2, row: 2, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(hmt_one("\u{1b}[<259;5;5M", cell) == (Event::Mouse { kind: MOUSE_LEAVE, button: 3, col: 0, row: 0, mods: 0, sub_x: 102, sub_y: 51 }));
let e = hmt_one("\u{1b}[<0;25;45M", cell);
assert!(matches!(e, Event::Mouse { col, row, sub_x, sub_y, .. } if col as u64 * 2 + sub_x as u64 * 2 / 256 == 4 && row as u64 * 4 + sub_y as u64 * 4 / 256 == 8));
Ok(())
});
}

#[test]
fn the_decoder_counts_pixels_from_the_terminal_s_report_of_mode_1016_in_order_with_the_reports() {
rt::testing::check(|| {
let s = "\u{1b}[<0;3;3M\u{1b}[?1016;1$y\u{1b}[<0;25;45M\u{1b}[48;24;80;960;1600t\u{1b}[<0;25;45M\u{1b}[?1016;2$y\u{1b}[<0;3;3M";
let got = hmt_mice(s, InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(got.len() as u64, 4);
assert!(got[0] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 2, row: 2, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(got[1] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 2, row: 2, mods: 0, sub_x: 102, sub_y: 51 }));
assert!(got[2] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 1, row: 1, mods: 0, sub_x: 51, sub_y: 25 }));
assert!(got[3] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 2, row: 2, mods: 0, sub_x: 128, sub_y: 128 }));
Ok(())
});
}

/// After the first want, the test does what `Host.apply` does (all of it on, nothing wanted); the
/// reply to the second 1016 question and a second flags reply then ask for nothing again.
#[test]
fn modes_are_wanted_only_once_the_terminal_says_it_has_them_and_once() {
rt::testing::check(|| {
let cell = InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 };
let mut m = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
m.hear(Event::Mode { mode: 1016, value: 2 }, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
m.hear(Event::Mode { mode: 2031, value: 0 }, cell);
m.hear(Event::Mode { mode: 1016, value: 4 }, cell);
m.hear(Event::Background { light: true, rgb: None }, cell);
m.hear(Event::DeviceAttrs, cell);
assert!(m == (Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false }));
m.hear(Event::KittyFlags(0), cell);
m.hear(Event::Mode { mode: 1016, value: 2 }, cell);
m.hear(Event::Mode { mode: 2031, value: 2 }, cell);
assert_eq!(m.want, MODE_KITTY | MODE_PIXELS | MODE_THEME);
m.on = m.want;
m.want = 0;
m.hear(Event::Mode { mode: 1016, value: 1 }, cell);
m.hear(Event::KittyFlags(27), cell);
assert_eq!(m.want, 0);
m.hear(Event::Background { light: true, rgb: None }, cell);
assert_eq!(m.want, ASK_GROUND);
m.want = 0;
m.hear(Event::Background { light: true, rgb: Some(0xfdf6e3) }, cell);
assert_eq!(m.want, 0);
Ok(())
});
}

#[test]
fn a_screen_notes_focus_and_what_its_terminal_s_answers_allow() {
rt::testing::check(|| {
let mut u = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 24);
u.keys.form = InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 };
{
let s = "\u{1b}[?1016;2$y\u{1b}[?2031;2$y\u{1b}[?0u\u{1b}[O";
let rx = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
rx[i as usize] = s.as_bytes()[i as usize];
}
u.keys_from_start();
loop {
if matches!(u.read_event(rx), Event::None) {
break;
} else {
continue;
}
}
}
assert!(u.modes.want == MODE_KITTY | MODE_PIXELS | MODE_THEME && !u.focused && !u.keys.form.pixels);
Ok(())
});
}

pub(crate) fn hmt_us(s: &str) -> Event {
hmt_one(s, InputForm { us_keys: true, pixels: false, w: 0, h: 0, kitty_active: false, expect_cpr: false, held_buttons: 0 })
}

pub(crate) fn hmt_k(code: u32, mods: u8, kind: u8, key: u32, us: u32) -> Event {
Event::Key { code, mods, kind, key, us_key: if us == 0 {
None
} else {
Some(us)
} }
}

/// The Dvorak bytes are what Ghostty's encoder (`src/input/key_encode.zig`) sends for the key a US
/// keyboard has as W, which types `,` there: press, release, and with shift (typing `<`). The ru
/// and hu lines are Ghostty's own test vectors. A missing base-layout key means the key's own place
/// once the terminal has said it reports them, and nothing before.
#[test]
fn kitty_alternate_keys_the_shifted_and_base_layout_sub_fields_each_present_or_not() {
rt::testing::check(|| {
assert!(hmt_us("\u{1b}[44::119;;44u") == hmt_k(44, 0, KEY_PRESS, 44, 119));
assert!(hmt_us("\u{1b}[44::119;1:3u") == hmt_k(44, 0, KEY_RELEASE, 44, 119));
assert!(hmt_us("\u{1b}[44:60:119;2;60u") == hmt_k(60, MOD_SHIFT, KEY_PRESS, 44, 119));
assert!(hmt_us("\u{1b}[44::119;2:3u") == hmt_k(44, MOD_SHIFT, KEY_RELEASE, 44, 119));
assert!(hmt_us("\u{1b}[44:60:119;2:2;60u") == hmt_k(60, MOD_SHIFT, KEY_REPEAT, 44, 119));
assert!(hmt_us("\u{1b}[97:65;2;65u") == hmt_k(65, MOD_SHIFT, KEY_PRESS, 97, 97));
assert!(hmt_us("\u{1b}[97:65;2u") == hmt_k(65, MOD_SHIFT, KEY_PRESS, 97, 97));
assert!(hmt_us("\u{1b}[97;;97u") == hmt_k(97, 0, KEY_PRESS, 97, 97));
assert!(hmt_key("\u{1b}[97;;97u") == hmt_k(97, 0, KEY_PRESS, 97, 0));
assert!(hmt_key("\u{1b}[44::119;;44u") == hmt_k(44, 0, KEY_PRESS, 44, 119));
assert!(hmt_us("\u{1b}[1095::59;;1095u") == hmt_k(1095, 0, KEY_PRESS, 1095, 59));
assert!(hmt_us("\u{1b}[1095:1063:59;2;1063u") == hmt_k(1063, MOD_SHIFT, KEY_PRESS, 1095, 59));
assert!(hmt_us("\u{1b}[337::91;5:3u") == hmt_k(337, MOD_CTRL, KEY_RELEASE, 337, 91));
assert!(hmt_us("\u{1b}[106;65;74u") == hmt_k(74, 0, KEY_PRESS, 106, 106));
assert!(hmt_us("\u{1b}[0;;229u") == hmt_k(229, 0, KEY_PRESS, 0, 0));
assert!(hmt_us("\u{1b}[1;5A") == hmt_k(KEY_UP, MOD_CTRL, KEY_PRESS, KEY_UP, KEY_UP));
assert!(hmt_key("w") == hmt_k(119, 0, KEY_PRESS, 119, 0));
Ok(())
});
}

/// On Dvorak the key a US keyboard has as W types `,`: by character it is `,`, by place it is W.
/// The press, the release and the shifted press all match by place; the character form takes the
/// release by its key. Where the terminal does not say, the place falls back to the character.
#[test]
fn a_key_matches_by_the_character_it_types_or_by_its_place_on_a_us_layout_and_the_two_never_mix() {
rt::testing::check(|| {
let w = hmt_us("\u{1b}[44::119;;44u");
assert!(w.at_us_key(b'w' as u32) && w.types(b',' as u32) && !w.types(b'w' as u32) && !w.at_us_key(b',' as u32));
assert!(hmt_us("\u{1b}[44::119;1:3u").at_us_key(b'w' as u32) && hmt_us("\u{1b}[44::119;1:3u").types(b',' as u32));
assert!(hmt_us("\u{1b}[44:60:119;2;60u").at_us_key(b'w' as u32) && hmt_us("\u{1b}[44:60:119;2;60u").types(b'<' as u32));
assert!(hmt_us("\u{1b}[97;2:3u").types(b'A' as u32) && hmt_us("\u{1b}[97;2:3u").types(b'a' as u32) && !hmt_us("\u{1b}[97;2;65u").types(b'a' as u32));
let q = hmt_key("q");
assert!(q.types(b'q' as u32) && q.at_us_key(b'q' as u32) && hmt_key("Q").at_us_key(b'q' as u32) && !hmt_key("Q").types(b'q' as u32));
assert!(!Event::Focus(true).types(b'q' as u32) && !Event::Focus(true).at_us_key(b'q' as u32));
Ok(())
});
}

/// The flags reply after the push says which flags took: 31 has the alternates (4), a terminal that
/// keeps only 27 does not, and keys after each reply read accordingly.
#[test]
fn the_decoder_learns_from_the_kitty_flags_reply_whether_keys_carry_their_us_place() {
rt::testing::check(|| {
let s = "\u{1b}[?0u\u{1b}[97;;97u\u{1b}[?31u\u{1b}[97;;97u\u{1b}[?27u\u{1b}[97;;97u";
let keys = {
let input = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
input[i as usize] = s.as_bytes()[i as usize];
}
let mut d: Decoder = decoder();
let mut out: Vec<Event> = Vec::new();
loop {
let ev = next_event(input, &mut d, true);
if matches!(ev, Event::None) {
break;
}
if matches!(ev, Event::Key { .. }) {
out.push(ev);
}
continue;
}
out
};
assert_eq!(keys.len() as u64, 3);
assert!(keys[0] == hmt_k(97, 0, KEY_PRESS, 97, 0) && keys[1] == hmt_k(97, 0, KEY_PRESS, 97, 97) && keys[2] == hmt_k(97, 0, KEY_PRESS, 97, 0));
Ok(())
});
}

/// Forward, left, back and right by place at US w a s d, and `e` for a scene by character. On
/// Dvorak the key at US `d` types `e`: it strafes and never opens the scene; the key that types `e`
/// there (at US `.`) opens it. Where the terminal does not say where keys are, places fall back to
/// characters, so the key typing `e` opens the scene.
#[test]
fn a_key_a_binding_takes_by_place_never_also_counts_as_the_character_it_types() {
rt::testing::check(|| {
let binds: Vec<KeyBind> = vec![KeyBind::AtUsKey(b'w' as u32), KeyBind::AtUsKey(b'a' as u32), KeyBind::AtUsKey(b's' as u32), KeyBind::AtUsKey(b'd' as u32), KeyBind::Types(b'e' as u32)];
let at_d = hmt_us("\u{1b}[101::100;;101u");
assert!(at_d.types(b'e' as u32) && at_d.binding(&binds) == Some(3));
assert!(hmt_us("\u{1b}[101::100;1:3u").binding(&binds) == Some(3));
assert!(hmt_us("\u{1b}[44::119;;44u").binding(&binds) == Some(0));
assert!(hmt_us("\u{1b}[101::46;;101u").binding(&binds) == Some(4));
assert!(hmt_us("\u{1b}[97;;97u").binding(&binds) == Some(1));
assert!(hmt_us("\u{1b}[113::120;;113u").binding(&binds) == None);
assert!(hmt_key("e").binding(&binds) == Some(4) && hmt_key("d").binding(&binds) == Some(3));
assert!(Event::Focus(true).binding(&binds) == None);
Ok(())
});
}

/// The bytes Ghostty 1.4.0 sent with flags 31 pushed and the Dvorak layout selected, for physical
/// keys pressed on a macOS VM (captured from Ghostty on macOS, Dvorak layout): its flags reply, then
/// US W (types `,`), shift+W (`<`, with left shift's own press and release), US A, US Q (`'`),
/// US D (`e`) and US W held, each case after a digit. Every key decodes, W reads as forward by
/// place in all its forms, and D strafes rather than counting as `e`.
#[test]
fn ghostty_on_dvorak_recorded_every_key_decodes_and_movement_goes_by_place() {
rt::testing::check(|| {
let s = "\u{1b}[?31u\u{1b}[49;;49u\u{1b}[49;1:3u\u{1b}[44::119;;44u\u{1b}[44::119;1:3u\u{1b}[50;;50u\u{1b}[50;1:3u\u{1b}[57441;2u\u{1b}[44:60:119;2;60u\u{1b}[44::119;2:3u\u{1b}[57441;1:3u\u{1b}[51;;51u\u{1b}[51;1:3u\u{1b}[97;;97u\u{1b}[97;1:3u\u{1b}[52;;52u\u{1b}[52;1:3u\u{1b}[39::113;;39u\u{1b}[39::113;1:3u\u{1b}[53;;53u\u{1b}[53;1:3u\u{1b}[101::100;;101u\u{1b}[101::100;1:3u\u{1b}[54;;54u\u{1b}[54;1:3u\u{1b}[44::119;;44u\u{1b}[44::119;1:2;44u\u{1b}[44::119;1:2;44u\u{1b}[44::119;1:2;44u\u{1b}[44::119;1:2;44u\u{1b}[44::119;1:2;44u\u{1b}[44::119;1:3u\u{1b}[55;;55u\u{1b}[55;1:3u";
assert_eq!(s.len() as u64, 403);
let keys = {
let input = &mut rt::filled::<u8>(0, s.len() as u64)[..];
for i in 0..s.len() as u64 {
input[i as usize] = s.as_bytes()[i as usize];
}
let mut d: Decoder = decoder();
let mut out: Vec<Event> = Vec::new();
loop {
let ev = next_event(input, &mut d, true);
if matches!(ev, Event::None) {
break;
}
assert!((ev == Event::KittyFlags(31) || matches!(ev, Event::Key { .. })));
if matches!(ev, Event::Key { .. }) {
out.push(ev);
}
continue;
}
assert!(d.at == input.len() as u64 && d.form.us_keys);
out
};
assert_eq!(keys.len() as u64, 33);
assert!(keys[2] == hmt_k(44, 0, KEY_PRESS, 44, 119) && keys[3] == hmt_k(44, 0, KEY_RELEASE, 44, 119));
assert!(keys[6] == hmt_k(57441, MOD_SHIFT, KEY_PRESS, 57441, 57441) && keys[7] == hmt_k(60, MOD_SHIFT, KEY_PRESS, 44, 119));
assert!(keys[8] == hmt_k(44, MOD_SHIFT, KEY_RELEASE, 44, 119) && keys[9] == hmt_k(57441, 0, KEY_RELEASE, 57441, 57441));
assert!(keys[12] == hmt_k(97, 0, KEY_PRESS, 97, 97) && keys[16] == hmt_k(39, 0, KEY_PRESS, 39, 113));
assert!(keys[20] == hmt_k(101, 0, KEY_PRESS, 101, 100) && keys[25] == hmt_k(44, 0, KEY_REPEAT, 44, 119));
let binds: Vec<KeyBind> = vec![KeyBind::AtUsKey(b'w' as u32), KeyBind::AtUsKey(b'a' as u32), KeyBind::AtUsKey(b's' as u32), KeyBind::AtUsKey(b'd' as u32), KeyBind::Types(b'e' as u32), KeyBind::Types(b'q' as u32)];
for &i in [2u64, 3, 7, 8, 24, 25, 30].iter() {
assert!(keys[i as usize].binding(&binds) == Some(0));
}
assert!(keys[20].binding(&binds) == Some(3) && keys[21].binding(&binds) == Some(3));
assert!(keys[16].binding(&binds) == None && keys[16].types(b'\'' as u32));
Ok(())
});
}

#[test]
fn r5_in_band_zero_pixel_size_clears_cached_cell_dimensions_while_duplicate_synthetic_report_keeps_them() {
rt::testing::check(|| {
let cleared = hmt_mice("\u{1b}[?1016;1$y\u{1b}[48;24;80;960;1600t\u{1b}[48;24;80;0;0t\u{1b}[<0;25;45M", InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(cleared.len() as u64, 1);
assert!(cleared[0] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
let kept = hmt_mice_in("\u{1b}[?1016;1$y\u{1b}[48;24;80;960;1600t\u{1b}[=48;24;80;0;0t\u{1b}[<0;25;45M", InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, true);
assert_eq!(kept.len() as u64, 1);
assert!(matches!(kept[0], Event::Mouse { col, row, .. } if col == 1 && row == 1));
let synth_cleared = hmt_mice_in("\u{1b}[?1016;1$y\u{1b}[=48;24;80;960;1600t\u{1b}[=48;24;80;0;0t\u{1b}[<0;25;45M", InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, true);
assert_eq!(synth_cleared.len() as u64, 1);
assert!(synth_cleared[0] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
Ok(())
});
}

#[test]
fn r6_valid_synthetic_size_report_updates_pixels_source_so_a_later_synthetic_zero_report_clears_it() {
rt::testing::check(|| {
let seq: &[u8] = b"\x1b[?1016;1$y\x1b[48;24;80;960;1600t\x1b[=48;24;80;480;800t\x1b[=48;24;80;0;0t\x1b[<0;25;45M";
let mut d: Decoder = decoder();
assert!(next_event(seq, &mut d, true) == (Event::Mode { mode: 1016, value: 1 }));
assert!(next_event(seq, &mut d, true) == (Event::Resize { cols: 80, rows: 24, width: 1600, height: 960, inband: true }));
assert!(d.form.w == 20 && d.form.h == 40 && d.pixels_source == 2);
assert!(ti_next_event_at(seq, &mut d, true, 0, true) == (Event::Resize { cols: 80, rows: 24, width: 800, height: 480, inband: false }));
assert!(d.form.w == 10 && d.form.h == 20 && d.pixels_source == 1);
assert!(ti_next_event_at(seq, &mut d, true, 0, true) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
assert!(d.form.w == 0 && d.form.h == 0 && d.pixels_source == 0);
assert!(next_event(seq, &mut d, true) == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(matches!(next_event(seq, &mut d, true), Event::None));
let mid = hmt_mice_in("\u{1b}[?1016;1$y\u{1b}[48;24;80;960;1600t\u{1b}[=48;24;80;480;800t\u{1b}[<0;25;45M\u{1b}[=48;24;80;0;0t\u{1b}[<0;25;45M", InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, true);
assert_eq!(mid.len() as u64, 2);
assert!(mid[0] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 2, row: 2, mods: 0, sub_x: 102, sub_y: 51 }));
assert!(mid[1] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
Ok(())
});
}

#[test]
fn r5_event_types_normalizes_functional_keypad_identities_on_release_while_keeping_physical_key() {
rt::testing::check(|| {
let kp_left_p = hmt_key("\u{1b}[57417;1u");
let kp_left_r = hmt_key("\u{1b}[57417;1:3u");
assert!(kp_left_p.types(KEY_LEFT) && kp_left_r.types(KEY_LEFT));
assert!(!kp_left_p.types(57417) && !kp_left_r.types(57417));
assert!(matches!(kp_left_r, Event::Key { key, kind, .. } if key == 57417 && kind == KEY_RELEASE));
assert!(kp_left_r.at_us_key(57417));
let kp_enter_p = hmt_key("\u{1b}[57414;1u");
let kp_enter_r = hmt_key("\u{1b}[57414;1:3u");
assert!(kp_enter_p.types(KEY_ENTER) && kp_enter_r.types(KEY_ENTER));
assert!(!kp_enter_p.types(57414) && !kp_enter_r.types(57414));
assert!(matches!(kp_enter_r, Event::Key { key, kind, .. } if key == 57414 && kind == KEY_RELEASE));
assert!(kp_enter_r.at_us_key(57414));
Ok(())
});
}
