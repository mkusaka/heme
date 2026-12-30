//! `pkg/terminal/input_tests.blood`.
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
use crate::tests_host_modes::*;
#[allow(unused_imports)]
use crate::tests_host::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_input_options::*;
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

#[test]
fn extended_probe_asks_once_and_fences_the_batch_with_da1() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(128);
write_caps_probe(&mut out);
let dcs = "\u{1b}P+q524742\u{1b}\\\u{1b}P+q5463\u{1b}\\";
let tail = "\u{1b}[>q\u{1b}]11;?\u{1b}\\\u{1b}[?2031$p\u{1b}[?2027$p";
assert!(tit_is(&out, &rt::text(&[&dcs, &tail, &"\u{1b}[?1016$p\u{1b}[?2026$p\u{1b}[?u\u{1b}[c"])));
assert!(tit_one("\u{1b}P1+r524742=38\u{1b}\\", Event::Truecolor));
assert!(tit_one("\u{1b}P1+r5463\u{1b}\\", Event::Truecolor));
assert!(tit_one("\u{1b}P>|kitty(0.35)\u{1b}\\", Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 35, patch: 0 }));
assert!(tit_one("\u{1b}P>|Windows Terminal 1.22.0\u{1b}\\", Event::TermVersion { kind: Kind::WindowsTerminal, major: 1, minor: 22, patch: 0 }));
assert!(tit_one("\u{1b}P>|Windows Terminal (1.22.0)\u{1b}\\", Event::TermVersion { kind: Kind::WindowsTerminal, major: 1, minor: 22, patch: 0 }));
assert!(tit_one("\u{1b}P>|Windows Terminal v1.22.0\u{1b}\\", Event::TermVersion { kind: Kind::WindowsTerminal, major: 1, minor: 22, patch: 0 }));
assert!(tit_one("\u{1b}P>|alacritty 0.13.0\u{1b}\\", Event::TermVersion { kind: Kind::Alacritty, major: 0, minor: 13, patch: 0 }));
assert!(tit_one("\u{1b}P>|WezTerm 20240203-110809-5046fc22\u{1b}\\", Event::TermVersion { kind: Kind::WezTerm, major: 65535, minor: 0, patch: 0 }));
assert!(tit_one("\u{1b}P>|WezTerm nightly\u{1b}\\", Event::TermVersion { kind: Kind::WezTerm, major: 0, minor: 0, patch: 0 }));
assert!(tit_one("\u{1b}P>|tmux 3.4\u{1b}\\", Event::TermVersion { kind: Kind::Tmux, major: 3, minor: 4, patch: 0 }));
assert!(tit_one("\u{1b}P>|tmux next-3.6\u{1b}\\", Event::TermVersion { kind: Kind::Tmux, major: 3, minor: 6, patch: 0 }));
assert!(tit_one("\u{1b}P>|ghostty 1.0.0\u{1b}\\", Event::TermVersion { kind: Kind::Ghostty, major: 1, minor: 0, patch: 0 }));
assert!(tit_one("\u{1b}P>|foot(1.16.2)\u{1b}\\", Event::TermVersion { kind: Kind::Foot, major: 1, minor: 16, patch: 2 }));
assert!(tit_one("\u{1b}P>|iTerm2 3.5.0\u{1b}\\", Event::TermVersion { kind: Kind::ITerm2, major: 3, minor: 5, patch: 0 }));
assert!(tit_one("\u{1b}]11;rgb:0/00/0000\u{7}", Event::Background { light: false, rgb: Some(0) }));
assert!(tit_one("\u{1b}[?997;2n", Event::Background { light: true, rgb: None }));
assert!(tit_one("\u{1b}]11;rgb:f/zz/f\u{7}", Event::Unknown(tit_span(0, 16))));
Ok(())
});
}

pub(crate) fn tit_rx(d: &mut Decoder, rx: &Bytes, final_: bool) -> Event {
next_event(rx, d, final_)
}

pub(crate) fn tit_at(d: &mut Decoder, rx: &Bytes, final_: bool, now: u64) -> Event {
next_event_at(rx, d, final_, now)
}

#[test]
fn an_abandoned_osc_expires_independently_and_subsequent_keys_survive() {
rt::testing::check(|| {
let mut rx: Bytes = Bytes::with_capacity(64);
let mut d: Decoder = decoder();
rt::push_bytes(&mut rx, "\u{1b}]11;rgb:f/".as_bytes());
assert!(tit_at(&mut d, &rx, false, 1) == Event::None);
assert_eq!(decoder_deadline(d, rx.len() as u64, false, 1), 1 + REPLY_TIMEOUT_NS);
assert!(tit_at(&mut d, &rx, true, 1 + ESC_TIMEOUT_NS) == Event::None);
assert_eq!(decoder_deadline(d, rx.len() as u64, true, 1 + ESC_TIMEOUT_NS), 1 + REPLY_TIMEOUT_NS);
decoder_compact(&mut d, &mut rx);
rt::push_bytes(&mut rx, "k\u{3}".as_bytes());
assert!(tit_at(&mut d, &rx, false, 1 + REPLY_TIMEOUT_NS) == tit_k(107, 0));
assert!(tit_at(&mut d, &rx, false, 1 + REPLY_TIMEOUT_NS) == tit_k(99, MOD_CTRL));
assert_eq!(d.at, rx.len() as u64);
Ok(())
});
}

#[test]
fn ctrl_c_interrupts_a_string_even_before_its_deadline() {
rt::testing::check(|| {
let mut rx: Bytes = Bytes::with_capacity(64);
let mut d: Decoder = decoder();
rt::push_bytes(&mut rx, "\u{1b}P>|unfinished".as_bytes());
assert!(tit_at(&mut d, &rx, false, 1) == Event::None);
rt::push_bytes(&mut rx, "\u{3}k".as_bytes());
assert!(tit_at(&mut d, &rx, false, 2) == tit_k(99, MOD_CTRL));
assert!(tit_at(&mut d, &rx, false, 2) == tit_k(107, 0));
assert_eq!(d.at, rx.len() as u64);
Ok(())
});
}

#[test]
fn a_new_size_decodes_from_the_terminal_s_report_and_from_the_host_s() {
rt::testing::check(|| {
assert!(tit_one("\u{1b}[48;24;80;480;1600t", Event::Resize { cols: 80, rows: 24, width: 1600, height: 480, inband: true }));
assert!(tit_one("\u{1b}[48:1;24:9;80;0;0t", Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: true }));
assert!(tit_one_report("\u{1b}[=48;42;140;630;1260t", Event::Resize { cols: 140, rows: 42, width: 1260, height: 630, inband: false }));
assert!(tit_one("\u{1b}[=48;42;140;630;1260t", Event::Unknown(tit_span(0, 22))));
assert!(tit_one("\u{1b}[8;24;80t", Event::Unknown(tit_span(0, 10))));
assert!(tit_one("\u{1b}[=8;24;80t", Event::Unknown(tit_span(0, 11))));
Ok(())
});
}

#[test]
fn the_host_s_size_report_interrupts_a_key_at_every_byte_and_the_key_survives() {
rt::testing::check(|| {
for &key in ["\u{1b}[A", "\u{1b}[1;5C", "\u{1b}[97;5u", "\u{1b}OP", "\u{e9}", "\u{1b}[24;2~"].iter() {
assert!(tit_weave_in(key, "\u{1b}[=48;42;140;0;0t", Event::Resize { cols: 140, rows: 42, width: 0, height: 0, inband: false }, true));
}
Ok(())
});
}

#[test]
fn a_theme_reply_interrupts_and_resumes_ctrl_right() {
rt::testing::check(|| {
let mut rx: Bytes = Bytes::with_capacity(64);
let mut d: Decoder = decoder();
rt::push_bytes(&mut rx, "\u{1b}[1;5".as_bytes());
assert!(tit_rx(&mut d, &rx, false) == Event::None);
rt::push_bytes(&mut rx, "\u{1b}]11;rgb:f/f/f\u{7}Ck".as_bytes());
assert!(tit_rx(&mut d, &rx, false) == (Event::Background { light: true, rgb: Some(0xffffff) }));
decoder_compact(&mut d, &mut rx);
assert!(tit_rx(&mut d, &rx, false) == tit_k(KEY_RIGHT, MOD_CTRL));
assert!(tit_rx(&mut d, &rx, false) == tit_k(107, 0));
assert_eq!(d.at, rx.len() as u64);
Ok(())
});
}

pub(crate) fn tit_rx_in(d: &mut Decoder, rx: &Bytes, final_: bool, trusted: bool) -> Event {
ti_next_event_at(rx, d, final_, 0, trusted)
}

pub(crate) fn tit_weave_in(key: &str, reply: &str, report: Event, trusted: bool) -> bool {
let mut rx: Bytes = Bytes::with_capacity(96);
rt::push_bytes(&mut rx, key.as_bytes());
let mut plain: Decoder = decoder();
let want: Event = tit_rx(&mut plain, &rx, true);
matches!(want, Event::Key { .. }) && plain.at == rx.len() as u64 && {
let mut cut: u64 = 0;
loop {
if cut > key.len() as u64 {
break true;
}
rx.clear();
for i in 0..cut {
rt::push_byte(&mut rx, key.as_bytes()[i as usize]);
}
rt::push_bytes(&mut rx, reply.as_bytes());
for i in cut..key.len() as u64 {
rt::push_byte(&mut rx, key.as_bytes()[i as usize]);
}
let mut d: Decoder = decoder();
let first: Event = tit_rx_in(&mut d, &rx, true, trusted);
decoder_compact(&mut d, &mut rx);
let second: Event = tit_rx_in(&mut d, &rx, true, trusted);
if first != (if cut == key.len() as u64 {
want
} else {
report
}) || second != (if cut == key.len() as u64 {
report
} else {
want
}) || d.at != rx.len() as u64 {
break false;
}
{
cut = cut + 1;
continue;
};
}
}
}

pub(crate) fn tit_weave(key: &str, reply: &str, report: Event) -> bool {
tit_weave_in(key, reply, report, false)
}

#[test]
fn replies_at_every_byte_boundary_preserve_multibyte_keys() {
rt::testing::check(|| {
let keys: Vec<Str> = vec![Str::lit("é"), Str::lit("東"), Str::lit("🦀"), Str::lit("\u{1b}a"), Str::lit("\u{1b}\u{1}"), Str::lit("\u{1b}🦀"), Str::lit("\u{1b}\u{1b}"), Str::lit("\u{1b}]"), Str::lit("\u{1b}P"), Str::lit("\u{1b}OA"), Str::lit("\u{1b}OB"), Str::lit("\u{1b}OC"), Str::lit("\u{1b}OD"), Str::lit("\u{1b}OH"), Str::lit("\u{1b}OF"), Str::lit("\u{1b}OP"), Str::lit("\u{1b}OQ"), Str::lit("\u{1b}OR"), Str::lit("\u{1b}OS"), Str::lit("\u{1b}OM"), Str::lit("\u{1b}[A"), Str::lit("\u{1b}[B"), Str::lit("\u{1b}[1;5C"), Str::lit("\u{1b}[D"), Str::lit("\u{1b}[H"), Str::lit("\u{1b}[F"), Str::lit("\u{1b}[P"), Str::lit("\u{1b}[Q"), Str::lit("\u{1b}[R"), Str::lit("\u{1b}[S"), Str::lit("\u{1b}[Z"), Str::lit("\u{1b}[1~"), Str::lit("\u{1b}[2~"), Str::lit("\u{1b}[3~"), Str::lit("\u{1b}[4~"), Str::lit("\u{1b}[5~"), Str::lit("\u{1b}[6~"), Str::lit("\u{1b}[7~"), Str::lit("\u{1b}[8~"), Str::lit("\u{1b}[11~"), Str::lit("\u{1b}[12~"), Str::lit("\u{1b}[13;2:3~"), Str::lit("\u{1b}[14~"), Str::lit("\u{1b}[15~"), Str::lit("\u{1b}[17~"), Str::lit("\u{1b}[18~"), Str::lit("\u{1b}[19~"), Str::lit("\u{1b}[20~"), Str::lit("\u{1b}[21~"), Str::lit("\u{1b}[23~"), Str::lit("\u{1b}[24;2~"), Str::lit("\u{1b}[97:65;2u"), Str::lit("\u{1b}[1;3:2A"), Str::lit("\u{1b}[97;1:3u")];
for key in keys.iter() {
assert!(tit_weave(key, "\u{1b}]11;rgb:f/f/f\u{7}", Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(tit_weave(key, "\u{1b}P>|kitty\u{1b}\\", Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 0, patch: 0 }));
assert!(tit_weave(key, "\u{1b}[?62;1c", Event::DeviceAttrs));
}
Ok(())
});
}

#[test]
fn a_recognized_theme_reply_survives_esc_timeout_and_first_paint() {
rt::testing::check(|| {
let mut d: Decoder = decoder();
let mut rx: Bytes = Bytes::with_capacity(128);
rt::push_bytes(&mut rx, "\u{1b}]11;rgb:ffff/".as_bytes());
assert!(tit_rx(&mut d, &rx, false) == Event::None);
assert!(tit_rx(&mut d, &rx, true) == Event::None);
decoder_compact(&mut d, &mut rx);
rt::push_bytes(&mut rx, "ffff/ffff\u{7}k".as_bytes());
assert!(tit_rx(&mut d, &rx, false) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(tit_rx(&mut d, &rx, false) == tit_k(107, 0));
assert_eq!(d.at, rx.len() as u64);
Ok(())
});
}

pub(crate) fn tit_version_length(n: u64) -> bool {
let mut rx: Bytes = Bytes::with_capacity(256);
let mut d: Decoder = decoder();
rt::push_bytes(&mut rx, "\u{1b}P>|wezterm ".as_bytes());
for i in rx.len() as u64..(n - 2) {
rt::push_byte(&mut rx, 48);
}
rt::push_byte(&mut rx, 27);
let waiting: bool = tit_rx(&mut d, &rx, true) == Event::None;
decoder_compact(&mut d, &mut rx);
let bounded: bool = rx.len() <= 128;
rt::push_bytes(&mut rx, "\\k".as_bytes());
let framed: bool = match tit_rx(&mut d, &rx, false) {
Event::TermVersion { kind: Kind::WezTerm, major: _, minor: _, patch: _ } => n == 128,
Event::Unknown(_) => n > 128,
_ => false,
};
waiting && bounded && framed && tit_rx(&mut d, &rx, false) == tit_k(107, 0) && d.at == rx.len() as u64
}

#[test]
fn string_length_limit_drains_through_split_st_without_releasing_payload() {
rt::testing::check(|| {
assert!(tit_version_length(128));
assert!(tit_version_length(129));
assert!(tit_version_length(240));
Ok(())
});
}

#[test]
fn unmatched_probe_prefixes_frame_unknown_strings_instead_of_leaking_payload_as_keys() {
rt::testing::check(|| {
assert!(tit_one("\u{1b}P", Event::Key { code: 80, mods: MOD_ALT, kind: KEY_PRESS, key: 112, us_key: None }));
assert!(tit_one("\u{1b}]", tit_k(93, MOD_ALT)));
assert!(tit_two("\u{1b}Px\u{1b}\\\u{1b}]x\u{7}", Event::Unknown(tit_span(0, 5)), Event::Unknown(tit_span(5, 4))));
let mut rx: Bytes = Bytes::with_capacity(16);
rt::push_bytes(&mut rx, "\u{1b}Px".as_bytes());
let mut d: Decoder = decoder();
assert!(tit_at(&mut d, &rx, true, 1) == Event::None);
rt::push_bytes(&mut rx, "k".as_bytes());
assert!(tit_at(&mut d, &rx, false, 1 + REPLY_TIMEOUT_NS) == tit_k(b'k' as u32, 0));
Ok(())
});
}

pub(crate) fn tit_program_parity(override_name: &Option<Str>) -> bool {
// Use an xterm TERM so TERM_PROGRAM is not suppressed as an inherited outer terminal.
let env: Caps = caps_for("xterm-256color", "", override_name, &Some(Str::lit("wezterm")));
let mut rx: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut rx, "\u{1b}P>|wezterm 20240203\u{1b}\\".as_bytes());
let mut d: Decoder = decoder();
let event: Event = tit_rx(&mut d, &rx, false);
let is_oct: bool = match event {
Event::TermVersion { kind, major: _, minor: _, patch: _ } => term_kind_supports_octants(kind),
_ => false,
};
is_oct && (env.glyphs == Glyphs::Octant) == !env.glyph_override
}

#[test]
fn xtversion_and_term_program_share_the_octant_classifier_and_override() {
rt::testing::check(|| {
assert!(tit_program_parity(&None));
assert!(tit_program_parity(&Some(Str::lit("ascii"))));
Ok(())
});
}

pub(crate) fn tit_bytes(s: &str) -> Vec<u8> {
(0..s.len() as u64).map(|i| s.as_bytes()[i as usize]).collect::<Vec<_>>()
}

/// `out` holds exactly the bytes of `want`.
pub(crate) fn tit_is(out: &Bytes, want: &str) -> bool {
out.len() == want.len() && {
let mut i: u64 = 0;
loop {
if i >= want.len() as u64 {
break true;
} else if out[i as usize] == want.as_bytes()[i as usize] {
{
i = i + 1;
continue;
};
} else {
break false;
}
}
}
}

pub(crate) fn tit_k(code: u32, mods: u8) -> Event {
Event::Key { code, mods, kind: KEY_PRESS, key: code, us_key: None }
}

pub(crate) fn tit_span(off: u64, len: u64) -> Span {
Span { off: off as u32, len: len as u32 }
}

/// All of `s` decodes (as final input) to exactly the one event `want`.
pub(crate) fn tit_one(s: &str, want: Event) -> bool {
let raw: Vec<u8> = tit_bytes(s);
{
let input = &raw[..];
let mut d: Decoder = decoder();
let ev: Event = next_event(input, &mut d, true);
ev == want && d.at == input.len() as u64
}
}

/// Same as `tit_one` with `trusted_report = true` for synthetic host `CSI = 48/49 t` reports.
pub(crate) fn tit_one_report(s: &str, want: Event) -> bool {
let raw: Vec<u8> = tit_bytes(s);
{
let input = &raw[..];
let mut d: Decoder = decoder();
let ev: Event = ti_next_event_at(input, &mut d, true, 0, true);
ev == want && d.at == input.len() as u64
}
}

/// All of `s` decodes (as final input) to `w1` then `w2`.
pub(crate) fn tit_two(s: &str, w1: Event, w2: Event) -> bool {
let raw: Vec<u8> = tit_bytes(s);
{
let input = &raw[..];
let mut d: Decoder = decoder();
let e1: Event = next_event(input, &mut d, true);
let e2: Event = next_event(input, &mut d, true);
e1 == w1 && e2 == w2 && d.at == input.len() as u64
}
}

pub(crate) fn tit_prefixes_wait_raw(raw: &Vec<u8>) -> bool {
let _budget = AllocBudget::new(0);
{
let input = raw;
{
let mut n: u64 = 1;
loop {
if n >= input.len() as u64 {
break true;
} else {
let mut d: Decoder = decoder();
let ev: Event = next_event(&input[..n as usize], &mut d, false);
if ev == Event::None && d.at == 0 {
{
n = n + 1;
continue;
};
} else {
break false;
}
}
}
}
}
}

/// Every proper prefix of `s` is incomplete (no event, nothing read) without `final`.
pub(crate) fn tit_prefixes_wait(s: &str) -> bool {
let raw: Vec<u8> = tit_bytes(s);
tit_prefixes_wait_raw(&raw)
}

#[test]
fn utf8_widths_advance_to_the_next_key_and_reject_a_lone_continuation() {
rt::testing::check(|| {
let mut raw: Vec<u8> = tit_bytes("aé東🦀?");
raw[10] = 0x80;
{
let input = &raw[..];
let mut d: Decoder = decoder();
assert!(next_event(input, &mut d, false) == tit_k(97, 0));
assert!(next_event(input, &mut d, false) == tit_k(233, 0));
assert!(next_event(input, &mut d, false) == tit_k(0x6771, 0));
assert!(next_event(input, &mut d, false) == tit_k(0x1f980, 0));
assert!(next_event(input, &mut d, false) == Event::Unknown(tit_span(10, 1)));
assert_eq!(d.at, input.len() as u64);
Ok(())
}
});
}

/// `ED BC B9` is UTF-8's encoding of a surrogate, which no scalar may be: it used to decode as
/// `0xdf39` and hand an app a scalar `std.text.Char` traps on, killing a running TUI
/// (`apps/monitor/FINDINGS.md`). Each byte is now its own unknown span, and the input after it
/// still decodes.
#[test]
fn a_utf_8_surrogate_is_unknown_bytes_not_a_scalar_an_app_s_char_traps_on() {
rt::testing::check(|| {
let mut raw: Vec<u8> = Vec::new();
raw.push(0xed);
raw.push(0xbc);
raw.push(0xb9);
raw.push(107);
{
let input = &raw[..];
let mut d: Decoder = decoder();
assert!(next_event(input, &mut d, true) == Event::Unknown(tit_span(0, 1)));
assert!(next_event(input, &mut d, true) == Event::Unknown(tit_span(1, 1)));
assert!(next_event(input, &mut d, true) == Event::Unknown(tit_span(2, 1)));
assert!(next_event(input, &mut d, true) == tit_k(107, 0));
assert_eq!(d.at, input.len() as u64);
Ok(())
}
});
}

#[test]
fn legacy_keys_control_bytes_and_utf8_text() {
rt::testing::check(|| {
let text: bool = tit_one("a", tit_k(97, 0)) && tit_one("Q", Event::Key { code: 81, mods: 0, kind: KEY_PRESS, key: 113, us_key: None }) && tit_one("é", tit_k(233, 0)) && tit_one("東", tit_k(0x6771, 0)) && tit_one("🦀", tit_k(0x1f980, 0));
let controls: bool = tit_one("\r", tit_k(KEY_ENTER, 0)) && tit_one("\t", tit_k(KEY_TAB, 0)) && tit_one("\u{7f}", tit_k(KEY_BACKSPACE, 0)) && tit_one("\u{8}", tit_k(KEY_BACKSPACE, 0)) && tit_one("\u{1}", tit_k(97, MOD_CTRL)) && tit_one("\u{1a}", tit_k(122, MOD_CTRL)) && tit_one("\u{0}", tit_k(32, MOD_CTRL)) && tit_one("\u{1c}", tit_k(92, MOD_CTRL));
let alt: bool = tit_one("\u{1b}", tit_k(KEY_ESCAPE, 0)) && tit_one("\u{1b}a", tit_k(97, MOD_ALT)) && tit_one("\u{1b}\u{1}", tit_k(97, MOD_CTRL | MOD_ALT)) && tit_one("\u{1b}é", tit_k(233, MOD_ALT)) && tit_one("\u{1b}\u{1b}", tit_k(KEY_ESCAPE, MOD_ALT)) && tit_one("\u{1b}[", tit_k(91, MOD_ALT)) && tit_one("\u{1b}O", Event::Key { code: 79, mods: MOD_ALT, kind: KEY_PRESS, key: 111, us_key: None });
assert!(text);
assert!(controls);
assert!(alt);
Ok(())
});
}

#[test]
fn legacy_lf_decodes_as_ctrl_j_distinct_from_enter() {
rt::testing::check(|| {
let enter = ti_key(KEY_ENTER, 0);
let ctrl_j = ti_key(b'j' as u32, MOD_CTRL);
assert!(enter != ctrl_j);
assert!(tit_one("\r", enter));
assert!(tit_one("\u{1b}[13u", enter));
assert!(tit_one("\u{1b}OM", enter));
assert!(tit_one("\n", ctrl_j));
assert!(tit_one("\u{1b}[106;5u", ctrl_j));
assert!(tit_one("\u{1b}\r", ti_key(KEY_ENTER, MOD_ALT)));
assert!(tit_one("\u{1b}\n", ti_key(b'j' as u32, MOD_CTRL | MOD_ALT)));
let mut dm = Decoder::with_options(Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(b"\x8d\x8a", &mut dm, true) == ti_key(KEY_ENTER, MOD_ALT));
assert!(next_event(b"\x8d\x8a", &mut dm, true) == ti_key(b'j' as u32, MOD_CTRL | MOD_ALT));
let raw: &[u8] = b"\x1b[200~a\nb\x1b[201~";
let mut dp = decoder();
assert!(next_event(raw, &mut dp, true) == Event::Paste(tit_span(6, 3)));
assert!(&raw[6..9] == b"a\nb");
assert!(matches!(next_event(raw, &mut dp, true), Event::None));
Ok(())
});
}

#[test]
fn legacy_csi_and_ss3_keys_with_modifiers() {
rt::testing::check(|| {
let arrows: bool = tit_one("\u{1b}[A", tit_k(KEY_UP, 0)) && tit_one("\u{1b}[B", tit_k(KEY_DOWN, 0)) && tit_one("\u{1b}[1;5C", tit_k(KEY_RIGHT, MOD_CTRL)) && tit_one("\u{1b}[1;2D", tit_k(KEY_LEFT, MOD_SHIFT)) && tit_one("\u{1b}OA", tit_k(KEY_UP, 0)) && tit_one("\u{1b}[H", tit_k(KEY_HOME, 0)) && tit_one("\u{1b}OF", tit_k(KEY_END, 0));
let fkeys: bool = tit_one("\u{1b}OP", tit_k(KEY_F1, 0)) && tit_one("\u{1b}OS", tit_k(KEY_F1 + 3, 0)) && tit_one("\u{1b}[R", tit_k(KEY_F1 + 2, 0)) && tit_one("\u{1b}[1;3Q", tit_k(KEY_F1 + 1, MOD_ALT)) && tit_one("\u{1b}[15~", tit_k(KEY_F1 + 4, 0)) && tit_one("\u{1b}[21~", tit_k(KEY_F1 + 9, 0)) && tit_one("\u{1b}[24;2~", tit_k(KEY_F1 + 11, MOD_SHIFT)) && tit_one("\u{1b}[11~", tit_k(KEY_F1, 0));
let tilde: bool = tit_one("\u{1b}[2~", tit_k(KEY_INSERT, 0)) && tit_one("\u{1b}[3;5~", tit_k(KEY_DELETE, MOD_CTRL)) && tit_one("\u{1b}[1~", tit_k(KEY_HOME, 0)) && tit_one("\u{1b}[8~", tit_k(KEY_END, 0)) && tit_one("\u{1b}[5~", tit_k(KEY_PAGE_UP, 0)) && tit_one("\u{1b}[6~", tit_k(KEY_PAGE_DOWN, 0)) && tit_one("\u{1b}[Z", tit_k(KEY_TAB, MOD_SHIFT)) && tit_one("\u{1b}OM", tit_k(KEY_ENTER, 0));
assert!(arrows);
assert!(fkeys);
assert!(tilde);
Ok(())
});
}

#[test]
fn kitty_keys_report_mods_and_event_kinds() {
rt::testing::check(|| {
let keys: bool = tit_one("\u{1b}[97;5u", tit_k(97, MOD_CTRL)) && tit_one("\u{1b}[27u", tit_k(KEY_ESCAPE, 0)) && tit_one("\u{1b}[13;2u", tit_k(KEY_ENTER, MOD_SHIFT)) && tit_one("\u{1b}[97:65;2u", Event::Key { code: 65, mods: MOD_SHIFT, kind: KEY_PRESS, key: 97, us_key: None }) && tit_one("\u{1b}[57399;9u", tit_k(57399, MOD_SUPER)) && tit_one("\u{1b}[127;3u", tit_k(KEY_BACKSPACE, MOD_ALT));
let kinds: bool = tit_one("\u{1b}[97;1:3u", Event::Key { code: 97, mods: 0, kind: KEY_RELEASE, key: 97, us_key: None }) && tit_one("\u{1b}[1;3:2A", Event::Key { code: KEY_UP, mods: MOD_ALT, kind: KEY_REPEAT, key: KEY_UP, us_key: None }) && tit_one("\u{1b}[3;1:3~", Event::Key { code: KEY_DELETE, mods: 0, kind: KEY_RELEASE, key: KEY_DELETE, us_key: None }) && tit_one("\u{1b}[13~", tit_k(KEY_F1 + 2, 0));
assert!(keys);
assert!(kinds);
Ok(())
});
}

#[test]
fn probe_replies_focus_driver_waits_and_unknown_sequences() {
rt::testing::check(|| {
let replies: bool = tit_one("\u{1b}[?1u", Event::KittyFlags(1)) && tit_one("\u{1b}[?62;22c", Event::DeviceAttrs) && tit_one("\u{1b}[?1;2c", Event::DeviceAttrs) && tit_one("\u{1b}[?2026;2$y", Event::Mode { mode: 2026, value: 2 }) && tit_one("\u{1b}[?2026;0$y", Event::Mode { mode: 2026, value: 0 });
let focus: bool = tit_one("\u{1b}[I", Event::Focus(true)) && tit_one("\u{1b}[O", Event::Focus(false));
let unknown: bool = tit_two("\u{1b}[5xq", Event::Unknown(tit_span(0, 4)), tit_k(113, 0)) && tit_two("\u{1b}OZq", Event::Unknown(tit_span(0, 3)), tit_k(113, 0)) && tit_two("\u{1b}[201~a", Event::Unknown(tit_span(0, 6)), tit_k(97, 0)) && tit_two("\u{1b}[1\u{1b}a", Event::Unknown(tit_span(0, 3)), tit_k(97, MOD_ALT));
let waits: bool = tit_one("\u{1b}[=3;7w", Event::Frames { n: 3, mark: 7 }) && tit_one("\u{1b}[=2w", Event::Frames { n: 2, mark: 0 });
assert!(replies);
assert!(focus);
assert!(unknown);
assert!(waits);
Ok(())
});
}

#[test]
fn the_probe_replies_drive_the_encoder() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(64);
write_probe(&mut out);
let probe_ok: bool = tit_is(&out, "\u{1b}[?2026$p\u{1b}[?u\u{1b}[c");
out.clear();
write_kitty_keyboard(&mut out, 1);
write_kitty_keyboard(&mut out, 0);
let kitty_ok: bool = tit_is(&out, "\u{1b}[>1u\u{1b}[<u");
let mut e: Encoder = new_encoder(false);
let probe_raw: Vec<u8> = tit_bytes("\u{1b}[?2026;1$y\u{1b}[?0u\u{1b}[?62c");
let seen: u64 = {
let input = &probe_raw[..];
let mut d: Decoder = decoder();
{
let mut n: u64 = 0;
loop {
match next_event(input, &mut d, false) {
Event::None => break n,
Event::Mode { mode, value } => {
encoder_on_mode(&mut e, mode as u64, value as u64);
{
n = n + 1;
continue;
};
},
Event::KittyFlags(flags) => {
n = n + 10;
continue;
},
Event::DeviceAttrs => {
n = n + 100;
continue;
},
_ => break 0,
}
}
}
};
assert!(probe_ok);
assert!(kitty_ok);
assert_eq!(seen, 111);
assert!(e.sync);
Ok(())
});
}

#[test]
fn sgr_mouse_press_release_drag_move_and_wheel() {
rt::testing::check(|| {
let press: bool = tit_one("\u{1b}[<0;10;5M", Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 9, row: 4, mods: 0, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<2;1;1m", Event::Mouse { kind: MOUSE_RELEASE, button: 2, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<20;300;200M", Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 299, row: 199, mods: MOD_CTRL | MOD_SHIFT, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<129;4;4M", Event::Mouse { kind: MOUSE_PRESS, button: 5, col: 3, row: 3, mods: 0, sub_x: 128, sub_y: 128 });
let motion: bool = tit_one("\u{1b}[<32;11;5M", Event::Mouse { kind: MOUSE_DRAG, button: 0, col: 10, row: 4, mods: 0, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<35;7;2M", Event::Mouse { kind: MOUSE_MOVE, button: 3, col: 6, row: 1, mods: 0, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<40;7;2M", Event::Mouse { kind: MOUSE_DRAG, button: 0, col: 6, row: 1, mods: MOD_ALT, sub_x: 128, sub_y: 128 });
let wheel: bool = tit_one("\u{1b}[<64;3;3M", Event::Mouse { kind: MOUSE_SCROLL_UP, button: 0, col: 2, row: 2, mods: 0, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<65;3;3M", Event::Mouse { kind: MOUSE_SCROLL_DOWN, button: 1, col: 2, row: 2, mods: 0, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<66;3;3M", Event::Mouse { kind: MOUSE_SCROLL_LEFT, button: 2, col: 2, row: 2, mods: 0, sub_x: 128, sub_y: 128 }) && tit_one("\u{1b}[<67;3;3M", Event::Mouse { kind: MOUSE_SCROLL_RIGHT, button: 3, col: 2, row: 2, mods: 0, sub_x: 128, sub_y: 128 });
assert!(press);
assert!(motion);
assert!(wheel);
Ok(())
});
}

#[test]
fn bracketed_paste_is_one_span_and_waits_for_its_end() {
rt::testing::check(|| {
let whole: bool = tit_two("\u{1b}[200~hi\u{1b}[Ax\u{1b}[201~q", Event::Paste(tit_span(6, 6)), tit_k(113, 0)) && tit_one("\u{1b}[200~\u{1b}[201~", Event::Paste(tit_span(6, 0))) && tit_one("\u{1b}[200~cut", Event::Paste(tit_span(6, 3)));
let mut buf: Bytes = Bytes::with_capacity(64);
let mut d: Decoder = decoder();
rt::push_bytes(&mut buf, "z\u{1b}[200~ab\u{1b}[2".as_bytes());
let e1: Event = next_event(&buf, &mut d, false);
let e2: Event = next_event(&buf, &mut d, false);
let waits: bool = e1 == tit_k(122, 0) && e2 == Event::None && d.at == 1 && d.scan == 7;
decoder_compact(&mut d, &mut buf);
let compacted: bool = d.at == 0 && d.scan == 6 && buf.len() == 11;
rt::push_bytes(&mut buf, "01~!".as_bytes());
let e3: Event = next_event(&buf, &mut d, false);
let e4: Event = next_event(&buf, &mut d, false);
let done: bool = e3 == Event::Paste(tit_span(6, 2)) && e4 == tit_k(33, 0) && d.scan == 0;
assert!(whole);
assert!(waits);
assert!(compacted);
assert!(done);
Ok(())
});
}

/// At `let cut_utf8: bool = {`: The first two bytes of "東" (e6 9d b1), then a bad lead byte
/// 0xff.
#[test]
fn split_sequences_wait_for_the_rest() {
rt::testing::check(|| {
let csi: bool = tit_prefixes_wait("\u{1b}[1;5C") && tit_prefixes_wait("\u{1b}[<35;100;20M") && tit_prefixes_wait("\u{1b}[?2026;2$y") && tit_prefixes_wait("\u{1b}OP");
let text: bool = tit_prefixes_wait("東") && tit_prefixes_wait("🦀") && tit_prefixes_wait("\u{1b}é");
let final_bits: bool = tit_two("\u{1b}[1;5", Event::Unknown(tit_span(0, 5)), Event::None);
let raw_ok: Vec<u8> = tit_bytes("東");
let mut raw_broken: Vec<u8> = tit_bytes("東");
raw_broken[1] = 255;
let cut_utf8: bool = {
let input = &raw_ok[..];
let cut = &input[..2];
let mut d: Decoder = decoder();
let waits: bool = next_event(cut, &mut d, false) == Event::None;
let gives_up: bool = next_event(cut, &mut d, true) == Event::Unknown(tit_span(0, 2));
let broken = &raw_broken[..];
let mut d2: Decoder = decoder();
let bad: bool = next_event(broken, &mut d2, false) == Event::Unknown(tit_span(0, 1)) && next_event(broken, &mut d2, false) == Event::Unknown(tit_span(1, 1)) && next_event(broken, &mut d2, false) == Event::Unknown(tit_span(2, 1));
waits && gives_up && bad && d.at == 2
};
assert!(csi);
assert!(text);
assert!(final_bits);
assert!(cut_utf8);
Ok(())
});
}

#[test]
fn long_csi_and_huge_numbers_cannot_overflow_or_stall() {
rt::testing::check(|| {
let long_ok: bool = {
let input = &mut rt::filled::<u8>(57, 320)[..];
input[0] = 27;
input[1] = 91;
input[318] = b'm';
input[319] = b'k';
let mut d: Decoder = decoder();
let first: bool = next_event(input, &mut d, false) == Event::Unknown(tit_span(0, 319));
first && next_event(input, &mut d, false) == tit_k(b'k' as u32, 0) && d.at == 320
};
let huge_ok: bool = tit_one("\u{1b}[99999999999999999999999;5u", Event::Unknown(tit_span(0, 28)));
assert!(long_ok);
assert!(huge_ok);
Ok(())
});
}

pub(crate) fn tit_count_events(input: &[u8]) -> u64 {
let _budget = AllocBudget::new(0);
let mut d: Decoder = decoder();
{
let mut n: u64 = 0;
loop {
match next_event(input, &mut d, true) {
Event::None => break n,
_ => {
n = n + 1;
continue;
},
}
}
}
}

#[test]
fn decoding_makes_zero_heap_allocations() {
rt::testing::check(|| {
let mut input: Bytes = Bytes::with_capacity(128);
rt::push_bytes(&mut input, "ab東\u{1b}[1;5C\u{1b}[97;5u\u{1b}[<0;10;5M\u{1b}[200~paste\u{1b}[201~\u{1b}[I\u{1b}OP\u{1b}[?2026;1$y\u{1b}".as_bytes());
let ok: bool = {
let bytes = &input[..];
{
let mut i: u64 = 0;
loop {
if i == 16 {
break true;
} else if tit_count_events(bytes) != 11 {
break false;
} else {
{
i = i + 1;
continue;
};
}
}
}
};
assert!(ok);
// XTVERSION names of 24..=64 bytes exceed 23-byte inline str storage and must still not allocate.
assert_eq!(tit_count_events(b"\x1bP>|Windows Terminal Preview 1.22\x1b\\"), 1);
assert_eq!(tit_count_events(b"\x1bP>|aaaaaaaaaaaaaaaaaaaaaaaa b(1.0)\x1b\\"), 1);
Ok(())
});
}

/// At `input[i] = if b < 64 { 27 } else if b < 96 { 91 } else if b < 112 { 60 …`: Bias toward the
/// bytes sequences are made of, so the decoder's branches get hit.
#[test]
fn random_bytes_always_make_progress() {
rt::testing::prop("terminal.random bytes always make progress", Some(0), 8, || {
let cut: u8 = rt::testing::Gen::argument("arg0");
let raw: [u8; 32] = rt::testing::Gen::any::<[u8; 32]>();
{
let n: u64 = 1 + cut as u64 % 32;
let input = &mut rt::filled::<u8>(0, n)[..];
for i in 0..n {
let b: u8 = raw[i as usize];
input[i as usize] = if b < b'@' {
27
} else if b < b'`' {
91
} else if b < b'p' {
60
} else if b < 128 {
59
} else {
b
};
}
let mut d: Decoder = decoder();
assert!({
let (mut steps, mut prev): (u64, u64) = (0, 0);
loop {
let ev: Event = next_event(input, &mut d, true);
if ev == Event::None {
break d.at == n;
} else if d.at <= prev && steps > 0 || d.at > n || steps > n {
break false;
} else {
{
(steps, prev) = (steps + 1, d.at);
continue;
};
}
}
});
Ok(())
}
});
}

/// Every event `rx` decodes to as final input, compacting after each as a host does.
pub(crate) fn tit_all(src: &Bytes) -> Vec<Event> {
let mut rx: Bytes = Bytes::with_capacity(src.len() + 1);
for i in 0..src.len() as u64 {
rt::push_byte(&mut rx, src[i as usize]);
}
let mut d: Decoder = decoder();
let mut out: Vec<Event> = Vec::new();
loop {
let ev: Event = tit_rx(&mut d, &rx, true);
if matches!(ev, Event::None) {
break;
}
out.push(ev);
decoder_compact(&mut d, &mut rx);
continue;
}
out
}

/// A Kitty key whose text is more than one scalar (`e` and a combining acute; a family emoji
/// joined by ZWJ, as text with no key) arrives whole: the key with the first scalar, then each
/// other one as text (key 0) with the key's mods and kind, before what follows; also when a reply
/// interrupts the key at any byte, so part of it sits in the decoder's saved prefix.
#[test]
fn a_kitty_key_s_text_of_several_scalars_arrives_whole() {
rt::testing::check(|| {
let key: Str = Str::lit("\u{1b}[101;3:2;101:769u");
let want: Vec<Event> = vec![Event::Key { code: 101, mods: MOD_ALT, kind: KEY_REPEAT, key: 101, us_key: None }, Event::Key { code: 769, mods: MOD_ALT, kind: KEY_REPEAT, key: 0, us_key: None }, tit_k(120, 0)];
let mut rx: Bytes = Bytes::with_capacity(128);
rt::push_bytes(&mut rx, key.as_bytes());
rt::push_bytes(&mut rx, "x".as_bytes());
assert!(tit_all(&rx) == want);
rx.clear();
rt::push_bytes(&mut rx, "\u{1b}[0;;128104:8205:128105u".as_bytes());
let family: Vec<Event> = tit_all(&rx);
assert!(family.len() == 3 && family[0].types(128104) && family[1].types(8205) && family[2].types(128105));
let reply: Event = Event::DeviceAttrs;
for cut in 1..key.len() as u64 {
rx.clear();
for i in 0..cut {
rt::push_byte(&mut rx, key.as_bytes()[i as usize]);
}
rt::push_bytes(&mut rx, "\u{1b}[?62;1c".as_bytes());
for i in cut..key.len() as u64 {
rt::push_byte(&mut rx, key.as_bytes()[i as usize]);
}
rt::push_bytes(&mut rx, "x".as_bytes());
let got: Vec<Event> = tit_all(&rx);
assert!(got.len() == 4 && got[0] == reply && got[1] == want[0] && got[2] == want[1] && got[3] == want[2]);
}
Ok(())
});
}

#[test]
fn oversized_resize_reports_clamp_cell_dimensions_and_csi_8_reports_stay_unknown() {
rt::testing::check(|| {
assert!(tit_one("\u{1b}[8;65535;65535t", Event::Unknown(tit_span(0, 16))));
assert!(tit_one("\u{1b}[48;65535;65535;0;0t", Event::Resize { cols: MAX_TERM_COLS, rows: MAX_TERM_ROWS, width: 0, height: 0, inband: true }));
assert!(tit_one_report("\u{1b}[=48;65535;65535;0;0t", Event::Resize { cols: MAX_TERM_COLS, rows: MAX_TERM_ROWS, width: 0, height: 0, inband: false }));
Ok(())
});
}

#[test]
fn adversarial_csi_overflow_decstbm_and_malformed_ecma_48_ordering() {
rt::testing::check(|| {
assert!(tit_one("\u{1b}[99999999999999999999A", tit_k(KEY_UP, 0)));
assert!(tit_one("\u{1b}[0;0r", Event::Unknown(tit_span(0, 6))));
assert!(tit_one("\u{1b}[1?2u", Event::Unknown(tit_span(0, 6))));
assert!(tit_one("\u{1b}[?2026;1!$y", Event::Unknown(tit_span(0, 12))));
assert!(tit_one("\u{1b}[?2026;1$2y", Event::Unknown(tit_span(0, 12))));
assert!(tit_two("\u{1b}[200?~a", Event::Unknown(tit_span(0, 7)), tit_k(97, 0)));
Ok(())
});
}

#[test]
fn adversarial_kitty_keys_reject_utf_16_surrogates_across_key_text_shifted_and_base() {
rt::testing::check(|| {
assert!(tit_one("\u{1b}[55296u", Event::Unknown(tit_span(0, 8))));
assert!(tit_one("\u{1b}[57343u", Event::Unknown(tit_span(0, 8))));
assert!(tit_one("\u{1b}[97;1;55296u", tit_k(97, 0)));
assert!(tit_one("\u{1b}[97:55296;2u", Event::Key { code: 97, mods: MOD_SHIFT, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(tit_one("\u{1b}[97:65:57343;1u", Event::Key { code: 97, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
let mut rx: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut rx, "\u{1b}[97;1;65:55296:66u".as_bytes());
let evs: Vec<Event> = tit_all(&rx);
assert!(evs.len() == 2 && evs[0].types(65) && evs[1].types(66));
Ok(())
});
}

#[test]
fn adversarial_unterminated_osc_and_dcs_stay_memory_bounded_and_saturate_deadlines() {
rt::testing::check(|| {
let mut d: Decoder = decoder();
let mut rx: Bytes = Bytes::with_capacity(512);
rt::push_bytes(&mut rx, "\u{1b}]11;rgb:".as_bytes());
for _chunk in 0u64..16 {
for _i in 0u64..256 {
rt::push_byte(&mut rx, 48);
}
assert!(tit_at(&mut d, &rx, false, 10) == Event::None);
decoder_compact(&mut d, &mut rx);
assert!(rx.len() <= 128);
}
rt::push_bytes(&mut rx, "z".as_bytes());
assert!(tit_at(&mut d, &rx, false, 10 + REPLY_TIMEOUT_NS) == tit_k(122, 0));
// Unterminated DCS expires cleanly too.
let mut d2: Decoder = decoder();
let mut rx2: Bytes = Bytes::with_capacity(512);
rt::push_bytes(&mut rx2, "\u{1b}P>|".as_bytes());
for _i in 0u64..300 {
rt::push_byte(&mut rx2, 97);
}
assert!(tit_at(&mut d2, &rx2, false, 5) == Event::None);
decoder_compact(&mut d2, &mut rx2);
assert_eq!(rx2.len() as u64, 0);
rt::push_bytes(&mut rx2, "q".as_bytes());
assert!(tit_at(&mut d2, &rx2, false, 5 + REPLY_TIMEOUT_NS) == tit_k(113, 0));
// Near-u64::MAX monotonic clock saturates instead of trapping.
let mut d3: Decoder = decoder();
let mut rx3: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut rx3, "\u{1b}]11;rgb:f/".as_bytes());
let huge_now: u64 = 0xffff_ffff_ffff_fff0;
assert!(tit_at(&mut d3, &rx3, false, huge_now) == Event::None);
assert_eq!(decoder_deadline(d3, rx3.len() as u64, false, huge_now), 0xffff_ffff_ffff_ffff);
let d4: Decoder = decoder();
let mut rx4: Bytes = Bytes::with_capacity(8);
rt::push_byte(&mut rx4, 27);
assert_eq!(decoder_deadline(d4, rx4.len() as u64, false, huge_now), 0xffff_ffff_ffff_ffff);
Ok(())
});
}

#[test]
fn adversarial_split_multibyte_utf_8_across_1_byte_chunks_and_overlong_forms() {
rt::testing::check(|| {
let raw: Vec<u8> = tit_bytes("é東🦀\u{1b}🦀e\u{301}");
let mut d: Decoder = decoder();
let mut rx: Bytes = Bytes::with_capacity(32);
let mut got: Vec<Event> = Vec::new();
for i in 0..raw.len() as u64 {
rt::push_byte(&mut rx, raw[i as usize]);
loop {
let ev: Event = tit_at(&mut d, &rx, false, i + 1);
if matches!(ev, Event::None) {
break;
}
got.push(ev);
decoder_compact(&mut d, &mut rx);
continue;
}
}
assert_eq!(got.len() as u64, 6);
assert!(got[0] == tit_k(233, 0));
assert!(got[1] == tit_k(0x6771, 0));
assert!(got[2] == tit_k(0x1f980, 0));
assert!(got[3] == tit_k(0x1f980, MOD_ALT));
assert!(got[4] == tit_k(101, 0));
assert!(got[5] == tit_k(0x301, 0));
// Overlong 2/3-byte slash and >U+10FFFF rejected cleanly, following 'k' survives.
let bad: Vec<u8> = vec![0xc0, 0xaf, 0xe0, 0x80, 0xaf, 0xf4, 0x90, 0x80, 0x80, 107];
let mut bad_rx: Bytes = Bytes::with_capacity(16);
for &b in bad.iter() {
rt::push_byte(&mut bad_rx, b);
}
let bad_evs: Vec<Event> = tit_all(&bad_rx);
assert!(bad_evs.len() == 10 && bad_evs[9] == tit_k(107, 0));
for i in 0u64..9 {
assert!(matches!(bad_evs[i as usize], Event::Unknown(_)));
}
Ok(())
});
}

#[test]
fn paste_scan_skips_stray_esc_bytes_and_long_osc_skips_stray_esc_before_st() {
rt::testing::check(|| {
let mut raw = Bytes::with_capacity(256);
rt::push_bytes(&mut raw, "\u{1b}[200~hello ".as_bytes());
rt::push_byte(&mut raw, 27);
rt::push_bytes(&mut raw, "[202~ mid ".as_bytes());
rt::push_byte(&mut raw, 27);
rt::push_bytes(&mut raw, "X tail\u{1b}[201~\u{1b}]11;".as_bytes());
for _i in 0u64..140 {
rt::push_byte(&mut raw, b'a');
}
rt::push_byte(&mut raw, 27);
rt::push_byte(&mut raw, b'x');
rt::push_byte(&mut raw, 27);
rt::push_byte(&mut raw, 27);
rt::push_byte(&mut raw, b'\\');
rt::push_bytes(&mut raw, "z".as_bytes());
{
let view = &raw[..];
let mut d = decoder();
let ev1 = next_event_at(view, &mut d, false, 100);
assert!(matches!(ev1, Event::Paste(span) if span.len == 24));
let ev2 = next_event_at(view, &mut d, false, 100);
assert!(matches!(ev2, Event::Unknown(..)));
let ev3 = next_event_at(view, &mut d, false, 100);
assert!(ev3 == tit_k(b'z' as u32, 0));
Ok(())
}
});
}

#[test]
fn p0_term_1_unknown_osc_dcs_apc_pm_sos_strings_are_framed_and_never_leak_as_keystrokes() {
rt::testing::check(|| {
// OSC 10 foreground reply decodes cleanly; unknown OSCs (52, 0, empty ST/BEL) stay Unknown.
assert!(tit_two("\u{1b}]10;rgb:ffff/ffff/ffff\u{7}q", Event::Foreground(0xffffff), tit_k(b'q' as u32, 0)));
assert!(tit_two("\u{1b}]52;c;SGVsbG8=\u{1b}\\q", Event::Unknown(tit_span(0, 17)), tit_k(b'q' as u32, 0)));
assert!(tit_two("\u{1b}]0;rm -rf /\u{7}k", Event::Unknown(tit_span(0, 13)), tit_k(b'k' as u32, 0)));
assert!(tit_two("\u{1b}]\u{1b}\\k", Event::Unknown(tit_span(0, 4)), tit_k(b'k' as u32, 0)));
assert!(tit_two("\u{1b}]\u{7}k", Event::Unknown(tit_span(0, 3)), tit_k(b'k' as u32, 0)));
// Unknown DCS (unrecognized XTGETTCAP, DECRQSS).
assert!(tit_two("\u{1b}P1+r544e=787465726d\u{1b}\\q", Event::Unknown(tit_span(0, 22)), tit_k(b'q' as u32, 0)));
assert!(tit_two("\u{1b}P1$r0m\u{1b}\\k", Event::Unknown(tit_span(0, 9)), tit_k(b'k' as u32, 0)));
// Unknown APC (Kitty graphics), PM, and SOS.
assert!(tit_two("\u{1b}_Gi=1;OK\u{1b}\\q", Event::Unknown(tit_span(0, 11)), tit_k(b'q' as u32, 0)));
assert!(tit_two("\u{1b}^delete-all\u{1b}\\k", Event::Unknown(tit_span(0, 14)), tit_k(b'k' as u32, 0)));
assert!(tit_two("\u{1b}Xsecret-payload\u{1b}\\m", Event::Unknown(tit_span(0, 18)), tit_k(b'm' as u32, 0)));
// Bare 2-byte ESC introducers with final=true still decode as Alt keys.
assert!(tit_one("\u{1b}]", tit_k(b']' as u32, MOD_ALT)));
assert!(tit_one("\u{1b}P", Event::Key { code: b'P' as u32, mods: MOD_ALT, kind: KEY_PRESS, key: b'p' as u32, us_key: None }));
assert!(tit_one("\u{1b}_", tit_k(b'_' as u32, MOD_ALT)));
assert!(tit_one("\u{1b}^", tit_k(b'^' as u32, MOD_ALT)));
assert!(tit_one("\u{1b}X", Event::Key { code: b'X' as u32, mods: MOD_ALT, kind: KEY_PRESS, key: b'x' as u32, us_key: None }));
// Streaming >128 B unknown APC stays memory-bounded and swallows through split ST.
let mut rx = Bytes::with_capacity(512);
let mut d = decoder();
rt::push_bytes(&mut rx, "\u{1b}_Ga=T,q=2;".as_bytes());
for _c in 0u64..8 {
for _i in 0u64..200 {
rt::push_byte(&mut rx, b'y');
}
assert!(tit_at(&mut d, &rx, false, 100) == Event::None);
decoder_compact(&mut d, &mut rx);
assert!(rx.len() <= 128);
}
rt::push_byte(&mut rx, 27);
assert!(tit_at(&mut d, &rx, false, 101) == Event::None);
decoder_compact(&mut d, &mut rx);
rt::push_bytes(&mut rx, "\\z".as_bytes());
assert!(matches!(tit_at(&mut d, &rx, false, 102), Event::Unknown(_)));
assert!(tit_at(&mut d, &rx, false, 102) == tit_k(b'z' as u32, 0));
// Unknown APC interrupting a partial key preserves the key.
rx.clear();
let mut d2 = decoder();
rt::push_bytes(&mut rx, "\u{1b}[1;5\u{1b}_Gi=7;OK\u{1b}\\C".as_bytes());
assert!(matches!(tit_at(&mut d2, &rx, false, 10), Event::Unknown(_)));
decoder_compact(&mut d2, &mut rx);
assert!(tit_at(&mut d2, &rx, false, 10) == tit_k(KEY_RIGHT, MOD_CTRL));
Ok(())
});
}

#[test]
fn p0_term_1_valid_64b_kitty_csi_decodes_and_256b_csi_drains_through_final_byte_without_leaking() {
rt::testing::check(|| {
// 16-scalar Kitty text (~130 B > old 64 B cap, <= 256 B TI_CSI_MAX).
let mut kbuf = Bytes::with_capacity(200);
rt::push_bytes(&mut kbuf, "\u{1b}[0;;".as_bytes());
for i in 0u64..16 {
if i > 0 {
rt::push_byte(&mut kbuf, b':');
}
rt::bytes::bytes_::push_u64(&mut kbuf, 128512 + i);
}
rt::push_byte(&mut kbuf, b'u');
rt::push_byte(&mut kbuf, b'k');
assert!(kbuf.len() > 64 && kbuf.len() <= 256);
let kevs = tit_all(&kbuf);
assert_eq!(kevs.len() as u64, 17);
for i in 0u64..16 {
assert!(kevs[i as usize].types((128512 + i) as u32));
}
assert!(kevs[16] == tit_k(b'k' as u32, 0));
// Single-shot 400 B CSI drains completely through final 'm'; only following 'q' emerges.
let mut cbuf = Bytes::with_capacity(420);
rt::push_bytes(&mut cbuf, "\u{1b}[".as_bytes());
for _i in 0u64..400 {
rt::push_byte(&mut cbuf, b'9');
}
rt::push_bytes(&mut cbuf, "mq".as_bytes());
let cevs = tit_all(&cbuf);
assert!(cevs.len() == 2 && matches!(cevs[0], Event::Unknown(_)) && cevs[1] == tit_k(b'q' as u32, 0));
// Multi-chunk streaming 1000 B CSI stays O(1) bounded after compact and never leaks digits.
let mut sbuf = Bytes::with_capacity(300);
let mut sd = decoder();
rt::push_bytes(&mut sbuf, "\u{1b}[".as_bytes());
for _c in 0u64..5 {
for _i in 0u64..200 {
rt::push_byte(&mut sbuf, b'5');
}
assert!(tit_at(&mut sd, &sbuf, false, 50) == Event::None);
decoder_compact(&mut sd, &mut sbuf);
assert!((sbuf.len() as u64) <= TI_CSI_MAX);
}
rt::push_bytes(&mut sbuf, "uz".as_bytes());
assert!(matches!(tit_at(&mut sd, &sbuf, false, 51), Event::Unknown(_)));
assert!(tit_at(&mut sd, &sbuf, false, 51) == tit_k(b'z' as u32, 0));
// Ctrl-C interrupts an overlong CSI drain immediately after compact without dropping progress.
sbuf.clear();
let mut sd2 = decoder();
rt::push_bytes(&mut sbuf, "\u{1b}[".as_bytes());
for _i in 0u64..300 {
rt::push_byte(&mut sbuf, b'7');
}
assert!(tit_at(&mut sd2, &sbuf, false, 10) == Event::None);
decoder_compact(&mut sd2, &mut sbuf);
assert_eq!(sbuf.len() as u64, 0);
rt::push_bytes(&mut sbuf, "\u{3}x".as_bytes());
assert!(tit_at(&mut sd2, &sbuf, false, 11) == tit_k(b'c' as u32, MOD_CTRL));
assert!(tit_at(&mut sd2, &sbuf, false, 11) == tit_k(b'x' as u32, 0));
Ok(())
});
}

#[test]
fn p0_term_2_bracketed_paste_cap_streaming_bound_etx_drain_timeout_and_p1_0() {
rt::testing::check(|| {
// CSI 200;1~ must not enter paste mode.
assert!(tit_two("\u{1b}[200;1~a", Event::Unknown(tit_span(0, 8)), tit_k(b'a' as u32, 0)));
// ETX inside paste aborts the whole paste through CSI 201 ~, never leaking payload as keys.
assert!(tit_two("\u{1b}[200~abc\u{3}rm\u{1b}[201~k", Event::Unknown(tit_span(0, 18)), tit_k(b'k' as u32, 0)));
assert!(tit_one("\u{1b}[200~abc\u{3}k", Event::Unknown(tit_span(0, 11))));
let uf: Vec<u8> = tit_bytes("\u{1b}[200~abc\u{3}k");
{
let input = &uf[..];
let mut ud: Decoder = decoder();
assert!(next_event(input, &mut ud, true) == Event::Unknown(tit_span(0, 11)));
assert!(next_event(input, &mut ud, true) == Event::None);
}
// Streaming ETX-aborted paste stays bounded through compact and a split CSI 201 ~.
let mut sr: Bytes = Bytes::with_capacity(64);
let mut sdm = decoder();
rt::push_bytes(&mut sr, "\u{1b}[200~abc\u{3}".as_bytes());
assert!(tit_at(&mut sdm, &sr, false, 50) == Event::None);
decoder_compact(&mut sdm, &mut sr);
assert!(sr.len() == 4 && tit_is(&sr, "abc\u{3}"));
rt::push_bytes(&mut sr, "danger\u{1b}[2".as_bytes());
assert!(tit_at(&mut sdm, &sr, false, 50) == Event::None);
decoder_compact(&mut sdm, &mut sr);
assert!(sr.len() <= 5);
rt::push_bytes(&mut sr, "01~z".as_bytes());
assert!(matches!(tit_at(&mut sdm, &sr, false, 51), Event::Unknown(_)));
assert!(tit_at(&mut sdm, &sr, false, 51) == tit_k(b'z' as u32, 0));
let mut sd_short = decoder();
let short_in: [u8; 3] = *b"0~\x03";
assert!(ti_paste(&short_in, &mut sd_short, 2, TiStreamEnd::More) == Event::None);
assert!(sd_short.at == 2 && sd_short.scan == 2 && sd_short.overflow);
let mut fr: Bytes = Bytes::with_capacity(64);
let mut fd = decoder();
rt::push_bytes(&mut fr, "\u{1b}[200~abc\u{3}".as_bytes());
assert!(tit_at(&mut fd, &fr, false, 50) == Event::None);
decoder_compact(&mut fd, &mut fr);
assert!(fr.len() == 4 && tit_is(&fr, "abc\u{3}"));
assert!(tit_at(&mut fd, &fr, true, 50) == Event::Unknown(tit_span(0, 4)));
assert!(!fd.overflow && matches!(fd.mode, InputMode::Key));
assert!(tit_at(&mut fd, &fr, true, 50) == Event::None);
// An unclosed streaming ETX-aborted paste expires cleanly and resets overflow for later pastes.
let mut er: Bytes = Bytes::with_capacity(64);
let mut ed = decoder();
rt::push_bytes(&mut er, "\u{1b}[200~abc\u{3}danger".as_bytes());
assert!(tit_at(&mut ed, &er, false, 100) == Event::None);
assert_eq!(decoder_deadline(ed, er.len() as u64, false, 100), 100 + PASTE_TIMEOUT_NS);
decoder_expire(&mut ed, 100 + PASTE_TIMEOUT_NS);
assert!(matches!(ed.mode, InputMode::Key));
assert!(!ed.overflow);
assert!(tit_at(&mut ed, &er, false, 100 + PASTE_TIMEOUT_NS) == Event::None);
decoder_compact(&mut ed, &mut er);
rt::push_bytes(&mut er, "\u{1b}[200~ok\u{1b}[201~".as_bytes());
let pev: Event = tit_at(&mut ed, &er, false, 100 + PASTE_TIMEOUT_NS);
assert!(matches!(pev, Event::Paste(span) if span.off == 6 && span.len == 2));
// Unclosed paste expires at PASTE_TIMEOUT_NS without leaking any payload bytes.
let mut prx = Bytes::with_capacity(64);
let mut pd = decoder();
rt::push_bytes(&mut prx, "\u{1b}[200~danger".as_bytes());
assert!(tit_at(&mut pd, &prx, false, 100) == Event::None);
assert_eq!(decoder_deadline(pd, prx.len() as u64, false, 100), 100 + PASTE_TIMEOUT_NS);
rt::push_bytes(&mut prx, "q".as_bytes());
assert!(tit_at(&mut pd, &prx, false, 100 + PASTE_TIMEOUT_NS) == tit_k(b'q' as u32, 0));
// Streaming paste > PASTE_MAX_BYTES drains bounded (<= 5 trailing bytes) through split CSI 201 ~.
let mut big = Bytes::with_capacity(65536 + 16);
let mut bd = decoder();
rt::push_bytes(&mut big, "\u{1b}[200~".as_bytes());
let over_chunks = PASTE_MAX_BYTES / 65536 + 1;
for _chunk in 0..over_chunks {
big.resize(big.len() + 65536, b'a');
assert!(tit_at(&mut bd, &big, false, 200) == Event::None);
decoder_compact(&mut bd, &mut big);
}
assert!(big.len() <= 5);
rt::push_bytes(&mut big, "\u{1b}[201".as_bytes());
assert!(tit_at(&mut bd, &big, false, 201) == Event::None);
decoder_compact(&mut bd, &mut big);
assert_eq!(big.len() as u64, 5);
rt::push_bytes(&mut big, "~k".as_bytes());
assert!(matches!(tit_at(&mut bd, &big, false, 202), Event::Unknown(_)));
assert!(tit_at(&mut bd, &big, false, 202) == tit_k(b'k' as u32, 0));
// A 2 MiB bracketed paste (above the old 1 MiB cap, within 4 MiB) is accepted intact.
let two_mib: u64 = 2 * 1_048_576;
let mut mid = Bytes::with_capacity((two_mib + 16) as usize);
rt::push_bytes(&mut mid, "\u{1b}[200~".as_bytes());
mid.resize((6 + two_mib) as usize, b'b');
rt::push_bytes(&mut mid, "\u{1b}[201~".as_bytes());
let mut md = decoder();
let mev = tit_at(&mut md, &mid, false, 300);
let Event::Paste(span) = mev else {
assert!(false);
return Ok(());
};
assert_eq!(span.len as u64, two_mib);
assert_eq!(PASTE_MAX_BYTES, 4_194_304);
Ok(())
});
}

#[test]
fn p0_term_2_kitty_0x10ffff_guard_negative_sgr_mouse_coords_extra_button_drag_and_rgb_8_8_8() {
rt::testing::check(|| {
// Unicode scalar upper bound on Kitty CSI key u.
assert!(tit_one("\u{1b}[1114111u", tit_k(0x10ffff, 0)));
assert!(tit_one("\u{1b}[1114112u", Event::Unknown(tit_span(0, 10))));
assert!(tit_one("\u{1b}[99999999u", Event::Unknown(tit_span(0, 11))));
// Negative SGR mouse coords clamp cleanly to 0; releases do not stick drag state.
assert!(tit_one("\u{1b}[<32;-5;-10M", Event::Mouse { kind: MOUSE_DRAG, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(tit_one("\u{1b}[<0;-1;5m", Event::Mouse { kind: MOUSE_RELEASE, button: 0, col: 0, row: 4, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(tit_one("\u{1b}[<0;5;-2M", Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 4, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
// Extra button 7 drag (128 + 32 + 3 = 163) is MOUSE_DRAG, not MOUSE_MOVE.
assert!(tit_one("\u{1b}[<163;4;4M", Event::Mouse { kind: MOUSE_DRAG, button: 7, col: 3, row: 3, mods: 0, sub_x: 128, sub_y: 128 }));
// Malformed minus signs stay Event.Unknown.
assert!(tit_one("\u{1b}[<0;-;3M", Event::Unknown(tit_span(0, 9))));
assert!(tit_one("\u{1b}[<0;--5;3M", Event::Unknown(tit_span(0, 11))));
assert!(tit_one("\u{1b}[<0;5-2;3M", Event::Unknown(tit_span(0, 11))));
assert!(tit_one("\u{1b}[<-1;5;3M", Event::Unknown(tit_span(0, 10))));
assert!(tit_one("\u{1b}[-5A", Event::Unknown(tit_span(0, 5))));
// XTGETTCAP RGB=8/8/8 (upper, lower, mixed case) and empty body.
assert!(tit_one("\u{1b}P1+r524742\u{1b}\\", Event::Truecolor));
assert!(tit_one("\u{1b}P1+r524742=382F382F38\u{1b}\\", Event::Truecolor));
assert!(tit_one("\u{1b}P1+r524742=382f382f38\u{1b}\\", Event::Truecolor));
assert!(tit_one("\u{1b}P1+r524742=382f382F38\u{1b}\\", Event::Truecolor));
assert!(tit_one("\u{1b}P1+r524742=39\u{1b}\\", Event::Unknown(tit_span(0, 16))));
// 16-bit XParseColor rounds 0x8000 -> 0x80 (not 0x7f).
assert!(tit_one("\u{1b}]4;17;rgb:ffff/8000/0000\u{1b}\\", Event::Palette { slot: 17, rgb: 0xff8000 }));
Ok(())
});
}

#[test]
fn r4_oversized_and_malformed_ss3_parameter_runs_drain_through_final_without_leaking_keys() {
rt::testing::check(|| {
// ESC O + 17 '1' bytes + 'A' + 'x': only 'x' survives as a key.
let mut buf: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut buf, "\u{1b}O".as_bytes());
for _i in 0u64..17 {
rt::push_byte(&mut buf, b'1');
}
rt::push_bytes(&mut buf, "Ax".as_bytes());
let evs = tit_all(&buf);
assert!(evs.len() == 2 && matches!(evs[0], Event::Unknown(_)) && evs[1] == tit_k(b'x' as u32, 0));
// Every single split boundary preserves 'x' as the sole key.
for sp in 1..buf.len() as u64 {
let mut d: Decoder = decoder();
let mut rx: Bytes = Bytes::with_capacity(32);
for i in 0..sp {
rt::push_byte(&mut rx, buf[i as usize]);
}
let mut keys: Vec<Event> = Vec::new();
loop {
let ev: Event = tit_at(&mut d, &rx, false, 10);
if matches!(ev, Event::None) {
break;
}
if matches!(ev, Event::Key { .. }) {
keys.push(ev);
}
decoder_compact(&mut d, &mut rx);
}
for i in sp..buf.len() as u64 {
rt::push_byte(&mut rx, buf[i as usize]);
}
loop {
let ev: Event = tit_at(&mut d, &rx, true, 11);
if matches!(ev, Event::None) {
break;
}
if matches!(ev, Event::Key { .. }) {
keys.push(ev);
}
decoder_compact(&mut d, &mut rx);
}
assert!(keys.len() == 1 && keys[0] == tit_k(b'x' as u32, 0));
}
// Streaming compaction stays O(1) while draining oversized SS3 across 3 chunks.
let mut sd: Decoder = decoder();
let mut srx: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut srx, "\u{1b}O1111111111".as_bytes());
assert!(tit_at(&mut sd, &srx, false, 20) == Event::None);
rt::push_bytes(&mut srx, "1111111".as_bytes());
assert!(tit_at(&mut sd, &srx, false, 21) == Event::None);
decoder_compact(&mut sd, &mut srx);
assert_eq!(srx.len() as u64, 0);
rt::push_bytes(&mut srx, "Ax".as_bytes());
assert!(matches!(tit_at(&mut sd, &srx, false, 22), Event::Unknown(_)));
assert!(tit_at(&mut sd, &srx, false, 22) == tit_k(b'x' as u32, 0));
// Malformed extra semicolon and interrupting Ctrl-C never leak trailing SS3 bytes.
assert!(tit_two("\u{1b}O1;2;3Ax", Event::Unknown(tit_span(0, 8)), tit_k(b'x' as u32, 0)));
let mut cbuf: Bytes = Bytes::with_capacity(32);
rt::push_bytes(&mut cbuf, "\u{1b}O".as_bytes());
for _i in 0u64..17 {
rt::push_byte(&mut cbuf, b'1');
}
rt::push_bytes(&mut cbuf, "\u{3}x".as_bytes());
let cevs = tit_all(&cbuf);
assert!(cevs.len() == 3 && matches!(cevs[0], Event::Unknown(_)) && cevs[1] == tit_k(b'c' as u32, MOD_CTRL) && cevs[2] == tit_k(b'x' as u32, 0));
Ok(())
});
}

#[test]
fn decoder_clamps_out_of_range_saved_len_and_text_counters_without_trapping() {
rt::testing::check(|| {
let mut d: Decoder = decoder();
d.saved[0] = b'a';
d.saved[1] = b'b';
d.saved_len = TI_SAVED_MAX;
assert!(next_event_at(b"x", &mut d, false, 1) == tit_k(b'a' as u32, 0));
assert_eq!(d.saved_len, TI_SAVED_CAP - 1);
let mut dk: Decoder = decoder();
dk.saved[0] = b'q';
dk.saved_len = TI_SAVED_MAX;
let kp: TiPiece = ti_key_piece(dk, b"", false, false);
assert!(kp.ev == tit_k(b'q' as u32, 0) && kp.n == 1);
let mut dc: Decoder = decoder();
dc.saved[0] = b'm';
dc.saved[1] = b'n';
dc.saved_len = 500;
assert!(ti_commit_piece(b"", &mut dc, TiPiece { ev: tit_k(b'm' as u32, 0), n: 1, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }, false, 1, false) == tit_k(b'm' as u32, 0));
assert!(dc.saved_len == TI_SAVED_CAP - 1 && dc.saved[0] == b'n');
let mut du: Decoder = decoder();
du.saved[0] = 27;
du.saved[1] = b'[';
du.saved[2] = b'A';
du.saved_len = 9999;
assert!(next_event_at(b"", &mut du, false, 1) == ti_key(KEY_UP, 0));
assert_eq!(du.saved_len, TI_SAVED_CAP - 3);
let mut dt: Decoder = decoder();
dt.text[127] = b'z' as u32;
dt.text_i = 127;
dt.text_n = 200;
assert!(next_event_at(b"k", &mut dt, false, 1) == (Event::Key { code: b'z' as u32, mods: 0, kind: 0, key: 0, us_key: None }));
assert!(dt.text_i == TI_TEXT_MAX && dt.text_n == TI_TEXT_MAX);
assert!(next_event_at(b"k", &mut dt, false, 1) == tit_k(b'k' as u32, 0));
let mut dt2: Decoder = decoder();
dt2.text_i = 150;
dt2.text_n = 200;
assert!(next_event_at(b"k", &mut dt2, false, 1) == tit_k(b'k' as u32, 0));
assert!(dt2.text_i == TI_TEXT_MAX && dt2.text_n == TI_TEXT_MAX);
let mut dp: Decoder = decoder();
dp.saved[0] = 27;
dp.saved_len = 300;
let _ = ti_has_promotable_str(dp, b"x", 0);
let mut dm: Decoder = decoder();
dm.saved[(TI_SAVED_CAP - 1) as usize] = b'6';
ti_queue_kitty_text(b"5", &mut dm, 0, TI_SAVED_MAX, TI_SAVED_CAP - 1, TI_SAVED_MAX + 2, 0, KEY_PRESS, TiTextQueue::All);
assert_eq!(dm.text_n, 1);
assert_eq!(dm.text[0], 65);
Ok(())
});
}

#[test]
fn alt_prefixed_malformed_bytes_keep_the_leading_esc_in_event_unknown_spans() {
rt::testing::check(|| {
let bad1: [u8; 2] = [0x1b, 0xff];
let mut d1: Decoder = decoder();
assert!(next_event_at(&bad1, &mut d1, false, 1) == Event::Unknown(tit_span(0, 2)));
assert_eq!(d1.at, 2);
let mut d1f: Decoder = decoder();
assert!(next_event_at(&bad1, &mut d1f, true, 1) == Event::Unknown(tit_span(0, 2)));
let cut: [u8; 3] = [0x1b, 0xe2, 0x82];
let mut d2: Decoder = decoder();
assert!(next_event_at(&cut, &mut d2, false, 1) == Event::None);
assert!(next_event_at(&cut, &mut d2, true, 1) == Event::Unknown(tit_span(0, 3)));
assert_eq!(d2.at, 3);
let bad_cont: [u8; 3] = [0x1b, 0xe2, 0x20];
let mut d3: Decoder = decoder();
assert!(next_event_at(&bad_cont, &mut d3, false, 1) == Event::Unknown(tit_span(0, 2)));
assert!(next_event_at(&bad_cont, &mut d3, false, 1) == tit_k(b' ' as u32, 0));
let bad_full: [u8; 4] = [0x1b, 0xe2, 0x82, 0x20];
let mut d4: Decoder = decoder();
assert!(next_event_at(&bad_full, &mut d4, false, 1) == Event::Unknown(tit_span(0, 2)));
assert_eq!(d4.at, 2);
let mid: [u8; 4] = [b'x', 0x1b, 0xff, b'y'];
let mut d5: Decoder = decoder();
assert!(next_event_at(&mid, &mut d5, false, 1) == tit_k(b'x' as u32, 0));
assert!(next_event_at(&mid, &mut d5, false, 1) == Event::Unknown(tit_span(1, 2)));
assert!(next_event_at(&mid, &mut d5, false, 1) == tit_k(b'y' as u32, 0));
let alt_ok: [u8; 3] = [0x1b, 0xc3, 0xa9];
let mut d6: Decoder = decoder();
assert!(next_event_at(&alt_ok, &mut d6, false, 1) == tit_k(0xe9, MOD_ALT));
Ok(())
});
}

#[test]
fn c1_control_scalars_u_0080_u_009f_emit_event_unknown_across_plain_stream_and_kitty_paths() {
rt::testing::check(|| {
let lo: [u8; 3] = [0xc2, 0x80, b'k'];
let mut d1: Decoder = decoder();
assert!(next_event_at(&lo, &mut d1, false, 1) == Event::Unknown(tit_span(0, 2)));
assert!(next_event_at(&lo, &mut d1, false, 1) == tit_k(b'k' as u32, 0));
let csi8: [u8; 3] = [0xc2, 0x9b, b'k'];
let mut d2: Decoder = decoder();
assert!(next_event_at(&csi8, &mut d2, false, 1) == Event::Unknown(tit_span(0, 2)));
assert!(next_event_at(&csi8, &mut d2, false, 1) == tit_k(b'k' as u32, 0));
let hi: [u8; 2] = [0xc2, 0x9f];
let mut d3: Decoder = decoder();
assert!(next_event_at(&hi, &mut d3, false, 1) == Event::Unknown(tit_span(0, 2)));
let nbsp: [u8; 2] = [0xc2, 0xa0];
let mut d4: Decoder = decoder();
assert!(next_event_at(&nbsp, &mut d4, false, 1) == tit_k(0xa0, 0));
let alt_c1: [u8; 3] = [0x1b, 0xc2, 0x9b];
let mut d5: Decoder = decoder();
assert!(next_event_at(&alt_c1, &mut d5, false, 1) == Event::Unknown(tit_span(0, 3)));
let mut d6: Decoder = decoder();
d6.saved[0] = 0xc2;
d6.saved_len = 1;
let tail_c1: [u8; 2] = [0x80, b'k'];
assert!(next_event_at(&tail_c1, &mut d6, false, 1) == Event::Unknown(tit_span(0, 1)));
assert!(next_event_at(&tail_c1, &mut d6, false, 1) == tit_k(b'k' as u32, 0));
let mut at: u64 = 0;
assert!(ti_plain(&hi, &mut at, 0, false, Options { esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false }) == Event::Unknown(tit_span(0, 2)) && at == 2);
assert!(tit_one("\u{1b}[128u", Event::Unknown(tit_span(0, 6))));
assert!(tit_one("\u{1b}[155u", Event::Unknown(tit_span(0, 6))));
assert!(tit_one("\u{1b}[159u", Event::Unknown(tit_span(0, 6))));
assert!(tit_one("\u{1b}[155;1;97u", Event::Unknown(tit_span(0, 11))));
assert!(tit_one("\u{1b}[160u", tit_k(160, 0)));
assert!(tit_one("\u{1b}[27u", ti_key(KEY_ESCAPE, 0)));
assert!(tit_one("\u{1b}[13u", ti_key(KEY_ENTER, 0)));
assert!(tit_one("\u{1b}[9u", ti_key(KEY_TAB, 0)));
assert!(tit_one("\u{1b}[127u", ti_key(KEY_BACKSPACE, 0)));
assert!(tit_one("\r", ti_key(KEY_ENTER, 0)));
assert!(tit_one("\u{3}", ti_key(b'c' as u32, MOD_CTRL)));
Ok(())
});
}

pub(crate) fn tit_key_piece_no_alloc(d: Decoder, tail: &[u8], final_: bool, trusted_report: bool) -> TiPiece {
let _budget = AllocBudget::new(0);
ti_key_piece(d, tail, final_, trusted_report)
}

#[test]
fn ti_key_piece_makes_zero_heap_allocations() {
rt::testing::check(|| {
let d: Decoder = decoder();
let utf8: [u8; 2] = [0xc3, 0xa9];
let arrow: [u8; 3] = [0x1b, b'[', b'A'];
let kitty: [u8; 7] = [0x1b, b'[', b'9', b'7', b';', b'5', b'u'];
let esc: [u8; 1] = [0x1b];
let ascii: TiPiece = tit_key_piece_no_alloc(d, b"a", false, false);
assert!(ascii.ev == tit_k(97, 0) && ascii.n == 1);
let scalar: TiPiece = tit_key_piece_no_alloc(d, &utf8, false, false);
assert!(scalar.ev == tit_k(233, 0) && scalar.n == 2);
let csi: TiPiece = tit_key_piece_no_alloc(d, &arrow, true, false);
assert!(csi.ev == ti_key(KEY_UP, 0) && csi.n == 3);
let key: TiPiece = tit_key_piece_no_alloc(d, &kitty, true, false);
assert!(key.ev == tit_k(97, MOD_CTRL) && key.n == 7);
let incomplete: TiPiece = tit_key_piece_no_alloc(d, &esc, false, false);
assert!(matches!(incomplete.ev, Event::None));
let empty: TiPiece = tit_key_piece_no_alloc(d, b"", false, false);
assert!(matches!(empty.ev, Event::None) && empty.n == 0);
let mut ds: Decoder = decoder();
ds.saved[0] = 27;
ds.saved[1] = b'[';
ds.saved_len = 2;
let completed: TiPiece = tit_key_piece_no_alloc(ds, b"A", false, false);
assert!(completed.ev == ti_key(KEY_UP, 0) && completed.n == 3);
let mut dc: Decoder = decoder();
dc.saved[0] = b'q';
dc.saved_len = TI_SAVED_MAX;
let clamped: TiPiece = tit_key_piece_no_alloc(dc, b"", false, false);
assert!(clamped.ev == tit_k(b'q' as u32, 0) && clamped.n == 1);
let rep: [u8; 22] = [0x1b, b'[', b'=', b'4', b'8', b';', b'4', b'2', b';', b'1', b'4', b'0', b';', b'6', b'3', b'0', b';', b'1', b'2', b'6', b'0', b't'];
let host_resize: TiPiece = tit_key_piece_no_alloc(d, &rep, true, true);
assert!(host_resize.ev == (Event::Resize { cols: 140, rows: 42, width: 1260, height: 630, inband: false }) && host_resize.n == 22);
let mut df: Decoder = decoder();
df.form = InputForm { pixels: true, w: 800, h: 600, us_keys: true, kitty_active: true, expect_cpr: false, held_buttons: 0 };
let us_key: TiPiece = tit_key_piece_no_alloc(df, &kitty, true, false);
assert!(us_key.ev == (Event::Key { code: 97, mods: MOD_CTRL, kind: KEY_PRESS, key: 97, us_key: Some(97) }) && us_key.n == 7);
let px_mouse: [u8; 13] = [0x1b, b'[', b'<', b'0', b';', b'8', b'0', b'5', b';', b'6', b'0', b'5', b'M'];
let px: TiPiece = tit_key_piece_no_alloc(df, &px_mouse, true, false);
assert!(px.ev == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 1, row: 1, mods: 0, sub_x: 1, sub_y: 1 }) && px.n == 13);
let mut dt: Decoder = decoder();
dt.saved[0] = b'q';
dt.saved_len = TI_SAVED_CAP;
let clamped_tail: TiPiece = tit_key_piece_no_alloc(dt, b"xyz", false, false);
assert!(clamped_tail.ev == tit_k(b'q' as u32, 0) && clamped_tail.n == 1);
let mut dl: Decoder = decoder();
dl.saved[0] = 27;
dl.saved[1] = b'[';
for i in 2..TI_SAVED_CAP {
dl.saved[i as usize] = b'1';
}
dl.saved_len = TI_SAVED_CAP;
let over: TiPiece = tit_key_piece_no_alloc(dl, b"22", false, false);
assert!(over.drain_proto == Some(RawProtocol::Csi));
Ok(())
});
}

#[test]
fn overdue_string_promotion_does_not_drop_a_deferred_ctrl_c() {
rt::testing::check(|| {
let mut d = decoder();
d.saved[0] = 0x1b;
d.saved[1] = b'[';
d.saved[2] = b'M';
d.saved_len = 3;
d.deferred_etx = true;
let raw = *b"\x03\x1b]1";
assert!(!ti_has_promotable_str(d, &raw, 10));
ti_commit_queued_string(b"\x03\x1b]0;hi", &mut d, 5);
assert!(matches!(d.mode, InputMode::Key));
let mut observed: u64 = raw.len() as u64;
let mut deadline: u64 = 10;
let ev = ti_decode_step(&raw, &mut d, &mut observed, &mut deadline, 20, false);
assert!(ev == ti_control(3));
assert!(!d.deferred_etx);
assert_eq!(d.at, 1);
Ok(())
});
}

#[test]
fn bare_escape_before_a_csi_or_ss3_sequence_emits_escape_without_leaking_the_sequence() {
rt::testing::check(|| {
let esc = tit_k(KEY_ESCAPE, 0);
let cases: [(Str, Event, RawProtocol); 10] = [(Str::lit("\u{1b}\u{1b}[<35;10;5M"), Event::Mouse { kind: MOUSE_MOVE, button: 3, col: 9, row: 4, mods: 0, sub_x: 128, sub_y: 128 }, RawProtocol::Csi), (Str::lit("\u{1b}\u{1b}[M <2"), Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 27, row: 17, mods: 0, sub_x: 128, sub_y: 128 }, RawProtocol::Csi), (Str::lit("\u{1b}\u{1b}[A"), tit_k(KEY_UP, 0), RawProtocol::Csi), (Str::lit("\u{1b}\u{1b}[1;5C"), tit_k(KEY_RIGHT, MOD_CTRL), RawProtocol::Csi), (Str::lit("\u{1b}\u{1b}OP"), tit_k(KEY_F1, 0), RawProtocol::Ss3), (Str::lit("\u{1b}\u{1b}O1;2A"), tit_k(KEY_UP, MOD_SHIFT), RawProtocol::Ss3), (Str::lit("\u{1b}\u{1b}[200~hi\u{1b}[201~"), Event::Paste(tit_span(7, 2)), RawProtocol::Csi), (Str::lit("\u{1b}\u{1b}[I"), Event::Focus(true), RawProtocol::Csi), (Str::lit("\u{1b}\u{1b}[O"), Event::Focus(false), RawProtocol::Csi), (Str::lit("\u{1b}\u{1b}[12;1R"), Event::Unknown(tit_span(1, 7)), RawProtocol::Csi)];
for (raw, want, proto) in cases.iter() {
let bytes = raw.as_bytes();
let mut dw = decoder();
assert!(next_event_at(bytes, &mut dw, false, 1) == esc);
assert!(dw.last_span == tit_span(0, 1) && matches!(dw.last_raw_protocol, None));
assert!(next_event_at(bytes, &mut dw, false, 1) == *want);
assert!(dw.last_span == tit_span(1, bytes.len() as u64 - 1) && dw.last_raw_protocol == Some(*proto));
assert!(dw.at == bytes.len() as u64 && next_event_at(bytes, &mut dw, true, 1) == Event::None);
let mut ds = decoder();
let mut got: Vec<Event> = Vec::new();
for n in 1..=bytes.len() as u64 {
loop {
let ev = next_event_at(&bytes[..n as usize], &mut ds, false, 1);
if matches!(ev, Event::None) {
break;
}
got.push(ev);
}
}
assert!(got.len() == 2 && got[0] == esc && got[1] == *want);
assert!(ds.last_span == tit_span(1, bytes.len() as u64 - 1) && ds.last_raw_protocol == Some(*proto));
assert_eq!(ds.at, bytes.len() as u64);
}
// Lone ESC ESC and bare 3-byte introducers wait until final/timeout; non-sequence tails stay Alt+Escape.
let alt_esc = tit_k(KEY_ESCAPE, MOD_ALT);
assert!(tit_one("\u{1b}\u{1b}", alt_esc));
assert!(tit_prefixes_wait("\u{1b}\u{1b}[A") && tit_prefixes_wait("\u{1b}\u{1b}OP"));
assert!(tit_two("\u{1b}\u{1b}[", alt_esc, tit_k(b'[' as u32, 0)));
assert!(tit_two("\u{1b}\u{1b}O", alt_esc, ti_typed(b'O' as u32, 0)));
assert!(tit_two("\u{1b}\u{1b}a", alt_esc, tit_k(b'a' as u32, 0)));
let mut s = input_stream();
assert!(decode(&mut s, b"\x1b", 100) == Event::None);
assert!(decode(&mut s, b"\x1b\x1b", 200) == Event::None);
assert!(decode(&mut s, b"\x1b\x1b", 200 + ESC_TIMEOUT_NS) == alt_esc);
// Saved ESC prefixes across an interrupting reply still split before a following CSI/SS3 key.
let bg: Event = Event::Background { light: true, rgb: Some(0xffffff) };
let mut d1 = decoder();
let r1: &[u8] = b"\x1b\x1b]11;rgb:f/f/f\x07\x1b[A";
assert!(next_event_at(r1, &mut d1, false, 1) == bg);
assert!(next_event_at(r1, &mut d1, false, 1) == esc);
assert!(next_event_at(r1, &mut d1, false, 1) == tit_k(KEY_UP, 0));
let mut d2 = decoder();
let r2: &[u8] = b"\x1b\x1bO\x1b]11;rgb:f/f/f\x07P";
assert!(next_event_at(r2, &mut d2, false, 1) == bg);
assert!(next_event_at(r2, &mut d2, false, 1) == esc);
assert!(next_event_at(r2, &mut d2, false, 1) == tit_k(KEY_F1, 0));
let mut d3 = decoder();
assert!(next_event_at(b"\x1b\x1b[\x1b[A", &mut d3, false, 1) == alt_esc);
assert!(next_event_at(b"\x1b\x1b[\x1b[A", &mut d3, false, 1) == tit_k(b'[' as u32, 0));
assert!(next_event_at(b"\x1b\x1b[\x1b[A", &mut d3, false, 1) == tit_k(KEY_UP, 0));
let kp = tit_key_piece_no_alloc(decoder(), b"\x1b\x1b[A", false, false);
assert!(kp.ev == esc && kp.n == 1);
Ok(())
});
}

#[test]
fn x10_mouse_framing_button_bits_cell_coords_and_unpaired_release() {
rt::testing::check(|| {
// C0 bytes abort at pos 0 (0x00..=0x1f) and pos 1..2 (0x01..=0x1f; 0x1b after reply-first check).
for pos in 0u64..3 {
let lo: u64 = if pos == 0 {
0
} else {
1
};
for c in lo..=0x1f {
let ctrl: u8 = c as u8;
let mut buf: [u8; 8] = [0x1b, b'[', b'M', b' ', b'!', b'!', 0, 0];
buf[(3 + pos) as usize] = ctrl;
buf[(4 + pos) as usize] = b'[';
buf[(5 + pos) as usize] = b'A';
let end: u64 = if ctrl == 0x1b {
6 + pos
} else {
4 + pos
};
let want = if ctrl == 0 {
tit_k(b' ' as u32, MOD_CTRL)
} else if ctrl == 0x1b {
tit_k(KEY_UP, 0)
} else if ctrl == 0x03 {
tit_k(b'c' as u32, MOD_CTRL)
} else if ctrl == 0x0d {
tit_k(KEY_ENTER, 0)
} else {
ti_control(ctrl)
};
let unk: Event = Event::Unknown(tit_span(0, 3 + pos));
let mut dw = decoder();
assert!(next_event_at(&buf[..end as usize], &mut dw, false, 1) == unk && dw.last_raw_protocol == Some(RawProtocol::Csi));
assert!(next_event_at(&buf[..end as usize], &mut dw, false, 1) == want && dw.at == end);
if ctrl == 0 || ctrl == 0x1b || ctrl == 0x03 || ctrl == 0x0d {
let mut ds = decoder();
let mut got: Vec<Event> = Vec::new();
for n in 1..=end {
loop {
let ev = next_event_at(&buf[..n as usize], &mut ds, false, 1);
if matches!(ev, Event::None) {
break;
}
got.push(ev);
}
}
assert!(got.len() == 2 && got[0] == unk && got[1] == want);
}
}
}
let mut de = decoder();
assert!(matches!(next_event_at(b"\x1b[M \x1b", &mut de, false, 1), Event::None));
assert!(next_event_at(b"\x1b[M \x1b", &mut de, true, 1) == Event::Unknown(tit_span(0, 4)));
assert!(next_event_at(b"\x1b[M \x1b", &mut de, true, 1) == tit_k(KEY_ESCAPE, 0));
let mut dr = decoder();
assert!(next_event_at(b"\x1b[M \x1b[?1u!!", &mut dr, false, 1) == Event::KittyFlags(1));
assert!(next_event_at(b"\x1b[M \x1b[?1u!!", &mut dr, false, 1) == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
// Boundary coords, extra/motion/wheel button bits, cell-only coords, and release resolution.
let cases: [([u8; 3], u8, u8, u8, u32, u32, u8); 13] = [([0x20, 0x00, 0x00], 0, MOUSE_PRESS, 0, 223, 223, 0), ([0x20, 0x20, 0x21], 0, MOUSE_PRESS, 0, 255, 0, 0), ([0x20, 0x7f, 0x7f], 0, MOUSE_PRESS, 0, 94, 94, 0), ([0x20, 0x80, 0xff], 0, MOUSE_PRESS, 0, 95, 222, 0), ([0x20, b'+', b'5'], 0, MOUSE_PRESS, 0, 10, 20, 0), ([0xa3, b'!', b'!'], 0, MOUSE_PRESS, 7, 0, 0, 0), ([0xa7, b'!', b'!'], 0, MOUSE_PRESS, 7, 0, 0, MOD_SHIFT), ([0x43, b'!', b'!'], 0, MOUSE_MOVE, 3, 0, 0, 0), ([0x63, b'!', b'!'], 0, MOUSE_SCROLL_RIGHT, 3, 0, 0, 0), ([0x23, b'!', b'!'], 0, MOUSE_RELEASE, 0, 0, 0, 0), ([0x27, b'!', b'!'], 8, MOUSE_RELEASE, 0, 0, 0, MOD_SHIFT), ([0x23, b'!', b'!'], 6, MOUSE_RELEASE, 1, 0, 0, 0), ([0x23, b'!', b'!'], 16, MOUSE_RELEASE, 4, 0, 0, 0)];
for &(p, held, kind, button, col, row, mods) in cases.iter() {
let raw: [u8; 6] = [0x1b, b'[', b'M', p[0], p[1], p[2]];
let want: Event = Event::Mouse { kind, button, col, row, mods, sub_x: 128, sub_y: 128 };
for &form in [InputForm { held_buttons: held, pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false }, InputForm { pixels: true, w: 10, h: 20, held_buttons: held, us_keys: false, kitty_active: false, expect_cpr: false }, InputForm { pixels: true, held_buttons: held, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false }].iter() {
let mut d = decoder();
d.form = form;
assert!(next_event_at(&raw, &mut d, false, 1) == want && d.at == 6 && d.form.pixels == form.pixels && (kind != MOUSE_RELEASE || d.form.held_buttons == (held & (255 ^ (1u8 << button)))));
}
}
// Paired extra-button X10 press+release tracks bits 4..7 instead of emitting a button-0 release.
let extra_pairs: [(u8, u8, u8); 4] = [(0xa0, 4, 16), (0xa1, 5, 32), (0xa2, 6, 64), (0xa3, 7, 128)];
for &(cb, button, bit) in extra_pairs.iter() {
let seq: [u8; 12] = [0x1b, b'[', b'M', cb, b'!', b'!', 0x1b, b'[', b'M', b'#', b'!', b'!'];
let mut dp = decoder();
assert!(next_event_at(&seq, &mut dp, false, 1) == (Event::Mouse { kind: MOUSE_PRESS, button, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }) && dp.form.held_buttons == bit);
assert!(next_event_at(&seq, &mut dp, false, 1) == (Event::Mouse { kind: MOUSE_RELEASE, button, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }) && dp.form.held_buttons == 0);
}
let mut sgr = decoder();
assert!(next_event_at(b"\x1b[<3;5;5m", &mut sgr, false, 1) == Event::Unknown(tit_span(0, 9)));
let mut sgr_ext = decoder();
let ext_seq: &[u8] = b"\x1b[<128;4;4M\x1b[<96;4;4M\x1b[<3;5;5m\x1b[<3;5;5m";
assert!(next_event_at(ext_seq, &mut sgr_ext, false, 1) == (Event::Mouse { kind: MOUSE_PRESS, button: 4, col: 3, row: 3, mods: 0, sub_x: 128, sub_y: 128 }) && sgr_ext.form.held_buttons == 16);
assert!(next_event_at(ext_seq, &mut sgr_ext, false, 1) == (Event::Mouse { kind: MOUSE_MOVE, button: 3, col: 3, row: 3, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(next_event_at(ext_seq, &mut sgr_ext, false, 1) == (Event::Mouse { kind: MOUSE_RELEASE, button: 4, col: 4, row: 4, mods: 0, sub_x: 128, sub_y: 128 }) && sgr_ext.form.held_buttons == 0);
assert!(matches!(next_event_at(ext_seq, &mut sgr_ext, false, 1), Event::Unknown(_)));
assert!(tit_key_piece_no_alloc(decoder(), b"\x1b[M \x03", false, false).n == 4 && tit_key_piece_no_alloc(decoder(), b"\x1b[M\xa3!!", false, false).n == 6);
Ok(())
});
}
