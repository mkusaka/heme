//! `pkg/terminal/opentui_conformance_tests.blood`.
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
use crate::tests_input::*;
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

pub(crate) fn ot_decode_all(raw: &[u8]) -> Vec<Event> {
let mut d: Decoder = decoder();
let mut out: Vec<Event> = Vec::with_capacity(8);
loop {
let ev: Event = next_event(raw, &mut d, true);
if matches!(ev, Event::None) {
break;
}
out.push(ev);
}
out
}

pub(crate) fn ot_bytes_str(b: &Bytes) -> Str {
rt::text::from_utf8_lossy(b)
}

pub(crate) fn ot_feed(s: &mut InputStream, buf: &mut Bytes, chunk: &[u8], t: &mut u64, leaked: &mut u64) {
rt::push_bytes(buf, chunk);
*t = *t + 1_000_000;
loop {
let ev: Event = decode(s, buf, *t);
if matches!(ev, Event::None) {
break;
}
if matches!(ev, Event::Key { .. }) {
*leaked = *leaked + 1;
}
}
compact_input(s, buf);
}

pub(crate) fn ot_finish(s: &mut InputStream, buf: &mut Bytes, t: u64, leaked: &mut u64) {
let end_t: u64 = t + 1_000_000_000;
loop {
let ev: Event = decode(s, buf, end_t);
if matches!(ev, Event::None) {
break;
}
if matches!(ev, Event::Key { .. }) {
*leaked = *leaked + 1;
}
}
}

#[test]
fn opentui_input_modifyotherkeys_rxvt_linux_console_ss3_mods_keypad_and_shift_f3() {
rt::testing::check(|| {
// xterm modifyOtherKeys CSI 27;mods;code~
let evs = ot_decode_all(b"\x1b[27;9;127~\x1b[27;5;13~\x1b[27;2;13~\x1b[27;6;9~\x1b[27;9;27~\x1b[27;9;97~");
assert_eq!(evs.len() as u64, 6);
assert!(evs[0] == ti_key(KEY_BACKSPACE, MOD_SUPER));
assert!(evs[1] == ti_key(KEY_ENTER, MOD_CTRL));
assert!(evs[2] == ti_key(KEY_ENTER, MOD_SHIFT));
assert!(evs[3] == ti_key(KEY_TAB, MOD_SHIFT | MOD_CTRL));
assert!(evs[4] == ti_key(KEY_ESCAPE, MOD_SUPER));
assert!(evs[5] == (Event::Key { code: 97, mods: MOD_SUPER, kind: KEY_PRESS, key: 97, us_key: None }));
// rxvt $, ^, @ tilde finals and lowercase arrows
let rxvt = ot_decode_all(b"\x1b[7\x24\x1b[8^\x1b[3@\x1b[a\x1b[b\x1b[c\x1b[d");
assert_eq!(rxvt.len() as u64, 7);
assert!(rxvt[0] == ti_key(KEY_HOME, MOD_SHIFT));
assert!(rxvt[1] == ti_key(KEY_END, MOD_CTRL));
assert!(rxvt[2] == ti_key(KEY_DELETE, MOD_SHIFT | MOD_CTRL));
assert!(rxvt[3] == ti_key(KEY_UP, MOD_SHIFT));
assert!(rxvt[4] == ti_key(KEY_DOWN, MOD_SHIFT));
assert!(rxvt[5] == ti_key(KEY_RIGHT, MOD_SHIFT));
assert!(rxvt[6] == ti_key(KEY_LEFT, MOD_SHIFT));
// Linux console F1..F5
let lc = ot_decode_all(b"\x1b[[A\x1b[[E");
assert_eq!(lc.len() as u64, 2);
assert!(lc[0] == ti_key(KEY_F1, 0));
assert!(lc[1] == ti_key(KEY_F1 + 4, 0));
// SS3 with modifier prefix, keypad characters, and rxvt Ctrl arrows (zero leaked bytes)
let ss3 = ot_decode_all(b"\x1bO1;2A\x1bO5P\x1bOj\x1bOp\x1bOa\x1bOM");
assert_eq!(ss3.len() as u64, 6);
assert!(ss3[0] == ti_key(KEY_UP, MOD_SHIFT));
assert!(ss3[1] == ti_key(KEY_F1, MOD_CTRL));
assert!(ss3[2] == ti_typed(42, 0));
assert!(ss3[3] == ti_typed(48, 0));
assert!(ss3[4] == ti_key(KEY_UP, MOD_CTRL));
assert!(ss3[5] == ti_key(KEY_ENTER, 0));
// Extended tilde keys F13..F20
let ext = ot_decode_all(b"\x1b[25~\x1b[26~\x1b[28~\x1b[29~\x1b[31~\x1b[32~\x1b[33~\x1b[34~\x1b[29;5~");
assert_eq!(ext.len() as u64, 9);
assert!(ext[0] == ti_key(KEY_F1 + 12, 0));
assert!(ext[1] == ti_key(KEY_F1 + 13, 0));
assert!(ext[2] == ti_key(KEY_F1 + 14, 0));
assert!(ext[3] == ti_key(KEY_F1 + 15, 0));
assert!(ext[4] == ti_key(KEY_F1 + 16, 0));
assert!(ext[5] == ti_key(KEY_F1 + 17, 0));
assert!(ext[6] == ti_key(KEY_F1 + 18, 0));
assert!(ext[7] == ti_key(KEY_F1 + 19, 0));
assert!(ext[8] == ti_key(KEY_F1 + 15, MOD_CTRL));
// While expect_cpr is set, CSI 1;5R stays a cursor report (Unknown) until DA1 clears expect_cpr
let mut dc = decoder();
dc.form.expect_cpr = true;
assert!(matches!(next_event(b"\x1b[1;5R\x1b[?62;1c\x1b[1;2R", &mut dc, true), Event::Unknown(..)));
assert!(next_event(b"\x1b[1;5R\x1b[?62;1c\x1b[1;2R", &mut dc, true) == Event::DeviceAttrs);
assert!(next_event(b"\x1b[1;5R\x1b[?62;1c\x1b[1;2R", &mut dc, true) == ti_key(KEY_F1 + 2, MOD_SHIFT));
// Legacy Shift+F3 (CSI 1;2R) works without Kitty, suppressed after CSI ? 1 u; CPR 1;1R / 2;2R stay Unknown
let f3_leg = ot_decode_all(b"\x1b[R\x1b[1;2R\x1b[1;1R\x1b[2;2R\x1b[?1u\x1b[1;2R");
assert!(f3_leg[0] == ti_key(KEY_F1 + 2, 0));
assert!(f3_leg[1] == ti_key(KEY_F1 + 2, MOD_SHIFT));
assert!(matches!(f3_leg[2], Event::Unknown(..)));
assert!(matches!(f3_leg[3], Event::Unknown(..)));
assert!(f3_leg[4] == Event::KittyFlags(1));
assert!(matches!(f3_leg[5], Event::Unknown(..)));
// Kitty key 0 with no text is Unknown (not a null key)
let k0 = ot_decode_all(b"\x1b[0u\x1b[0;1u");
assert!(k0.len() == 2 && matches!(k0[0], Event::Unknown(..)) && matches!(k0[1], Event::Unknown(..)));
Ok(())
});
}

#[test]
fn opentui_mouse_sgr_wheel_release_urxvt_wheel_in_motion_conemu_x10_button_3_release_and_x10_framing() {
rt::testing::check(|| {
// Wheel release is dropped; wheel press still scrolls
let w = ot_decode_all(b"\x1b[<64;5;5m\x1b[<64;5;5M");
assert!(w.len() == 2 && matches!(w[0], Event::Unknown(..)));
assert!(w[1] == (Event::Mouse { kind: MOUSE_SCROLL_UP, button: 0, col: 4, row: 4, mods: 0, sub_x: 128, sub_y: 128 }));
// URxvt wheel-in-motion (32 | 64 = 96): move when unheld, drag when button 1 held
let um = ot_decode_all(b"\x1b[<96;4;4M\x1b[<1;4;4M\x1b[<96;5;5M\x1b[<3;5;5m\x1b[<3;5;5m");
assert_eq!(um.len() as u64, 5);
assert!(um[0] == (Event::Mouse { kind: MOUSE_MOVE, button: 3, col: 3, row: 3, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(um[1] == (Event::Mouse { kind: MOUSE_PRESS, button: 1, col: 3, row: 3, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(um[2] == (Event::Mouse { kind: MOUSE_DRAG, button: 1, col: 4, row: 4, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(um[3] == (Event::Mouse { kind: MOUSE_RELEASE, button: 1, col: 4, row: 4, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(matches!(um[4], Event::Unknown(..)));
// X10 legacy mouse press + release + trailing key (never leaks coordinate bytes)
let x10 = ot_decode_all(b"\x1b[M ! \x1b[M !#\x1b[M#!#k");
assert_eq!(x10.len() as u64, 4);
assert!(x10[0] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 255, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(x10[1] == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 2, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(x10[2] == (Event::Mouse { kind: MOUSE_RELEASE, button: 0, col: 0, row: 2, mods: 0, sub_x: 128, sub_y: 128 }));
assert!(x10[3] == ti_typed(107, 0));
// Split X10 mouse waits until all 3 trailing bytes arrive
let mut d = decoder();
assert!(matches!(next_event(b"\x1b[M !", &mut d, false), Event::None));
assert!(next_event(b"\x1b[M !!", &mut d, false) == (Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }));
Ok(())
});
}

#[test]
fn opentui_caps_screen_256_cap_ssh_isolation_tmux_zellij_ghostty_vscode_quirks_and_decrpm_2027() {
rt::testing::check(|| {
// GNU screen ignores inherited COLORTERM=truecolor, WT_SESSION, and XTGETTCAP RGB unless forced
let mut scr = caps_from_term_env(&Env { term_name: Str::lit("screen-256color"), colorterm: Str::lit("truecolor"), has_sty: true, has_wt_session: true, glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_zellij: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(scr.color == ColorDepth::C256 && scr.in_screen && !scr.bce && scr.mux == Mux::Screen && scr.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
assert!(!scr.apply_event(Event::Truecolor));
assert!(scr.color == ColorDepth::C256);
let scr_f = caps_from_term_env(&Env { term_name: Str::lit("screen-256color"), has_sty: true, force_truecolor: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_tmux: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(scr_f.color == ColorDepth::Truecolor);
// SSH/mosh remote isolates local TERM_PROGRAM / WT_SESSION / VTE_VERSION
let rem = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("ghostty")), program_version: Some(Str::lit("1.3.1")), has_wt_session: true, remote: true, colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(rem.remote && rem.color == ColorDepth::C256 && rem.kind == Kind::Unknown && rem.width_method == heme_ui_tokens::WidthMethod::Unicode);
// Ghostty >= 1.3 chooses UnicodeWide; XTVERSION kitty overrides env even when 2027 is unknown (0)
let mut gh = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("ghostty")), program_version: Some(Str::lit("1.3.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(gh.width_method == heme_ui_tokens::WidthMethod::UnicodeWide);
let _ = gh.apply_event(Event::Mode { mode: 2027, value: 0 });
assert!(gh.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let _ = gh.apply_event(Event::TermVersion { kind: Kind::Kitty, major: 0, minor: 48, patch: 2 });
assert!(gh.width_method == heme_ui_tokens::WidthMethod::Unicode);
// tmux < 3.6 vs >= 3.6 (including next-3.8) vs Zellij overriding inherited tmux
let mut tm = caps_from_term_env(&Env { term_name: Str::lit("tmux-256color"), has_tmux: true, colorterm: Str::new(), glyph: None, program: None, program_version: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(tm.mux == Mux::Tmux && tm.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let _ = tm.apply_event(Event::TermVersion { kind: Kind::Tmux, major: 3, minor: 5, patch: 0 });
assert!(tm.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let _ = tm.apply_event(Event::TermVersion { kind: Kind::Tmux, major: 3, minor: 6, patch: 0 });
assert!(tm.width_method == heme_ui_tokens::WidthMethod::Unicode);
let (nmaj, nmin, _npat) = parse_version_triple("next-3.8");
assert!(nmaj == 3 && nmin == 8);
let (omaj, _omin, _opat) = parse_version_triple("openbsd-7.8");
assert_eq!(omaj, 0);
let mut zj = caps_from_term_env(&Env { term_name: Str::lit("screen-256color"), has_tmux: true, program: Some(Str::lit("ghostty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
let _ = zj.apply_event(Event::TermVersion { kind: Kind::Zellij, major: 0, minor: 44, patch: 1 });
assert!(zj.mux == Mux::Zellij && zj.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
// VS Code disables Kitty keyboard protocol
let vsc = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("vscode")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(!vsc.kitty_keyboard && vsc.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
// Modes enables DEC 2027 only when DECRPM reports 2 (reset, settable); leaves 1 (already set) alone
let mut m1 = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
m1.hear(Event::Mode { mode: 2027, value: 1 }, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(m1.want, 0);
m1.hear(Event::Mode { mode: 2027, value: 2 }, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert!((m1.want & MODE_UNICODE) != 0);
Ok(())
});
}

#[test]
fn opentui_output_osc_52_passthrough_chunking_osc_9_777_99_sanitization_osc_66_and_cursor_color() {
rt::testing::check(|| {
assert_eq!(&*clip_seq_for("hi", Mux::None), "\u{1b}]52;c;aGk=\u{7}");
assert_eq!(&*clip_seq_for("hi", Mux::Tmux), "\u{1b}Ptmux;\u{1b}\u{1b}]52;c;aGk=\u{7}\u{1b}\\");
assert_eq!(&*clip_seq_for("hi", Mux::Screen), "\u{1b}P\u{1b}]52;c;aGk=\u{7}\u{1b}\\");
// GNU screen chunks at 252 bytes without splitting a trailing ESC across a boundary
let mut raw = Bytes::with_capacity(260);
for _i in 0u64..251 {
rt::push_byte(&mut raw, b'A');
}
rt::push_byte(&mut raw, 27);
rt::push_byte(&mut raw, b']');
rt::push_byte(&mut raw, b'B');
let mut wrapped = Bytes::with_capacity(300);
write_passthrough(&mut wrapped, &raw, Mux::Screen);
// First chunk has 251 bytes (ESC deferred to second chunk): ESC P (2) + 251 + ESC \ (2) = 255
assert!(wrapped[253] == 27 && wrapped[254] == b'\\');
assert!(wrapped[255] == 27 && wrapped[256] == b'P' && wrapped[257] == 27 && wrapped[258] == b']');
// Notifications: OSC 9 leading-digit space, OSC 777 semicolon/control stripping, screen ASCII fold, OSC 99 base64
let mut n9 = Bytes::with_capacity(64);
assert!(write_notification(&mut n9, NotifyProto::Osc9, Mux::None, "2 files", "done\u{07}\u{9c}!", 1));
assert_eq!(&*ot_bytes_str(&n9), "\u{1b}]9; 2 files: done  !\u{1b}\\");
let mut n7 = Bytes::with_capacity(64);
assert!(write_notification(&mut n7, NotifyProto::Osc777, Mux::None, "a;b", "c\x1bd", 1));
assert_eq!(&*ot_bytes_str(&n7), "\u{1b}]777;notify;a b;c d\u{1b}\\");
let mut n7s = Bytes::with_capacity(64);
assert!(write_notification(&mut n7s, NotifyProto::Osc777, Mux::Screen, "hi", "a\u{4E07}b", 1));
assert_eq!(&*ot_bytes_str(&n7s), "\u{1b}P\u{1b}]777;notify;hi;a b\u{7}\u{1b}\\");
let mut n99 = Bytes::with_capacity(128);
assert!(write_notification(&mut n99, NotifyProto::Osc99, Mux::None, "T", "hi", 7));
assert_eq!(&*ot_bytes_str(&n99), "\u{1b}]99;i=blood-7:p=title:e=1:d=0;VA==\u{1b}\\\u{1b}]99;i=blood-7:p=body:e=1:d=1;aGk=\u{1b}\\");
// OSC 66 explicit width clamps to 7 and pads remaining spaces; OSC 12/112 cursor color
let mut o66 = Bytes::with_capacity(32);
write_explicit_width(&mut o66, 2, "X");
write_explicit_width(&mut o66, 9, "Y");
assert_eq!(&*ot_bytes_str(&o66), "\u{1b}]66;w=2;X\u{1b}\\\u{1b}]66;w=7;Y\u{1b}\\  ");
let mut cc = Bytes::with_capacity(32);
write_cursor_color(&mut cc, 0x0a, 0xff, 0x10);
write_cursor_color_reset(&mut cc);
assert_eq!(&*ot_bytes_str(&cc), "\u{1b}]12;#0aff10\u{7}\u{1b}]112\u{7}");
Ok(())
});
}

#[test]
fn opentui_output_sim_deterministic_partial_writes_eagain_eintr_bursts_epipe_eio_and_real_closed_pipe_sigpipe() {
rt::testing::check(|| {
let mut payload = Bytes::with_capacity(100);
for i in 0u64..100 {
rt::push_byte(&mut payload, (33 + (i % 90)) as u8);
}
// 1. Short writes capped at 3 bytes + EAGAIN every 4th call + EINTR bursts on write and poll
let mut recv = Bytes::with_capacity(100);
let mut wcalls: u64 = 0;
let mut pcalls: u64 = 0;
let ok1: bool = 0 == (host_write_loop(&payload, |chunk| {
wcalls = wcalls + 1;
if wcalls % 5 == 0 {
return -(libc::EINTR as i64);
}
if wcalls % 4 == 0 {
return -(libc::EAGAIN as i64);
}
let take: u64 = if chunk.len() > 3 {
3
} else {
chunk.len() as u64
};
rt::push_bytes(&mut recv, &chunk[..take as usize]);
take as i64
}, || {
pcalls = pcalls + 1;
if pcalls % 3 == 0 {
-libc::EINTR
} else {
1
}
}));
assert!(ok1 && recv.len() == 100 && pcalls > 0);
for i in 0u64..100 {
assert_eq!(recv[i as usize], payload[i as usize]);
}
// 2. EPIPE and EIO at byte offset 17 terminate cleanly without retrying
let mut sent2: u64 = 0;
let err2: i32 = host_write_loop(&payload, |chunk| {
if sent2 >= 17 {
return -(libc::EPIPE as i64);
}
let take: u64 = (chunk.len() as u64).min(17 - sent2);
sent2 = sent2 + take;
take as i64
}, || 1);
assert!(err2 == libc::EPIPE && sent2 == 17);
let err3: i32 = host_write_loop(&payload, |_| -(libc::EIO as i64), || 1);
assert_eq!(err3, libc::EIO);
// 3. Real closed-pipe write via Host.write returns false cleanly without killing the process via SIGPIPE
{
let pipe_ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
if (match 'try_7: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }) {
let _ = match 'try_8: {
match rt::os::close(rt::os::from_raw(fds.read)) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let wrote: bool = h.write(b"ping");
let stopped: bool = !h.is_tty();
let _ = Host::close(h);
let _ = match 'try_9: {
match rt::os::close(rt::os::from_raw(fds.write)) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
!wrote && stopped
} else {
false
}
};
assert!(pipe_ok);
Ok(())
}
});
}

#[test]
fn opentui_draw_grid_width_method_advances_devanagari_conjuncts_by_2_in_unicode_and_splits_zwj_in_wcwidth() {
rt::testing::check(|| {
let mut g = new_grid(16, 1);
assert_eq!(put_str(&mut g, 0, 0, "\u{0915}\u{094D}\u{0924}!", default_style()), 3);
assert!(cell_width(&g, 0, 0) == 2 && cell_width(&g, 1, 0) == 0 && cell_width(&g, 2, 0) == 1);
let mut gw = new_grid(16, 1);
gw.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
assert_eq!(put_str(&mut gw, 0, 0, "\u{1F468}\u{200D}\u{1F469}!", default_style()), 5);
Ok(())
});
}

#[test]
fn opentui_terminal_replies_zero_leaked_event_key_across_all_reply_fixture_rows() {
rt::testing::check(|| {
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.40.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION kitty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|ghostty 1.1.3\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION ghostty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|terminology 1.14.0\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION terminology
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.5a\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[1;1R\x1bP>|tmux 3.5a\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION after a cursor report in the same read
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|wezterm\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION with a name only
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // empty XTVERSION
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|alacritty 0.13.0\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION alacritty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|xterm.js(6.0.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION xterm.js
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot 1.17.2\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION foot without parentheses
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.2.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.2.0)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.1.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.1.0)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.10.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.10.0)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.2.3)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.2.3)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(next)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(next)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.2)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.2.invalid)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.2.invalid)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.2.0-rc1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.2.0-rc1)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.2.0-36-g7db8e06f)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION foot(1.2.0-36-g7db8e06f)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620-160318-e00b076c\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620-160318-e00b076c
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200619-000000-old\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200619-000000-old
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm nightly\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm nightly
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620invalid\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620invalid
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20201340-160318-abcdef12\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20201340-160318-abcdef12
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620-256199-abcdef12\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620-256199-abcdef12
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620-160318-invalid!\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620-160318-invalid!
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620-160318-abcdef12-extra\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620-160318-abcdef12-extra
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620-160318-abcdef12-\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620-160318-abcdef12-
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620.160318.abcdef12.package\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620.160318.abcdef12.package
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20200620_160318_abcdef12_package\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Sixel from XTVERSION WezTerm 20200620_160318_abcdef12_package
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|notkitty(1.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION names Kitty exactly
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|KITTY(0.47.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION Kitty in capitals
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|ghostty-wrapper 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION names Ghostty exactly
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|libghostty\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION libghostty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|Zellij 0.41.2\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION Zellij
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|Zellij(0.44.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION Zellij in parentheses
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|ghostty 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // 24-bit color from XTVERSION ghostty 1.3.1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|WezTerm 20260716-195552-76b606ec\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // 24-bit color from XTVERSION WezTerm 20260716-195552-76b606ec
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.28.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // 24-bit color from XTVERSION foot(1.28.0)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|XTerm(411)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // 24-bit color from XTVERSION XTerm(411)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.8\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // 24-bit color from XTVERSION tmux 3.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.46.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // notifications from XTVERSION kitty(0.46.2)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|ghostty 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // notifications from XTVERSION ghostty 1.3.1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|iTerm2 3.6.9\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // notifications from XTVERSION iTerm2 3.6.9
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|ConEmu 230724\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // notifications from XTVERSION ConEmu 230724
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.49.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION kitty(0.49.2) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.40.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION kitty(0.40.0) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.39.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION kitty(0.39.1) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(1.0.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION kitty(1.0.0) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.9.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION kitty(0.9.0) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.49.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION kitty(0.49.2) on the main screen, forced off
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.28.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION foot(1.28.0) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.21.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION foot(1.21.0) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.20.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION foot(1.20.2) on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.28.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION foot(1.28.0) on the main screen, forced off
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.5a\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // text sizing from XTVERSION tmux 3.5a on the main screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.40.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION replaces the environment identity
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // malformed XTVERSION keeps no environment version
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.40.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // FORCE_HYPERLINK=0 wins over XTVERSION kitty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|rex 0.0.1793047680-g2db882\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION rex
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.40.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION kitty in a forwarded tmux environment
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.5a\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 3.5a
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.6\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 3.6
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.6a\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 3.6a
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.6-rc\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 3.6-rc
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.10\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 3.10
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 4.0\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 4.0
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux next-3.8\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux next-3.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux next-3.5\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux next-3.5
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 2.9\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 2.9
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux \x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux (no version)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux openbsd-7.8\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux openbsd-7.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 3
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.x\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 3.x
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux x.6\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux x.6
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 99999999999.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method from XTVERSION tmux 99999999999.1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b_Gi=31337;OK\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Kitty graphics reply with the query id
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b_Gi=313370;OK\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Kitty graphics reply with another id
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b_Gi=31337;OK\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Kitty graphics reply inside tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b_Gi=31337;OK\x1b\\\x1bP>|tmux 3.5a\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Kitty graphics reply, then XTVERSION tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|unknown 1.0\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b_Gi=31337;OK\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP>|another-unknown 2.0\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Kitty graphics reply upgrades an unknown terminal
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.47.2)\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP>|unknown 1.0\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // a new XTVERSION drops identity graphics
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.47.2)\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b_Gi=31337;OK\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OPENTUI_GRAPHICS=0 ignores Kitty graphics
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.20.2)\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?62;1;2;4;6c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OPENTUI_GRAPHICS=0 ignores Sixel
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1;2;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 with Sixel
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?62;22c\x1b[?62;1;2;4;6c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // a later DA1 with Sixel
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?62;14;40c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 without Sixel
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1;2;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 with Sixel inside tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1;2c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 without Sixel inside tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1;2;4c\x1bP>|tmux 3.7b\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 with Sixel, then XTVERSION tmux, in one read
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1;2;4c", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.7b\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 with Sixel, then XTVERSION tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.7b\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?1;2;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION tmux, then DA1 with Sixel
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|foot(1.1.0)\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?62;1;2;4;6c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 upgrades an old foot to Sixel
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.5a\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?62;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // tmux DA1 does not describe the Sixel endpoint
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?0u", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Kitty keyboard flags 0
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1u", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Kitty keyboard flags 1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1016;2$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 1016;2
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1016;1$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 1016;1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2031;1$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2031;1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2031;2$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2031;2
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2031;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2031;0
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1004;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 1004;0
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2026;1$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2026;1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2026;2$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2026;2
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2026;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2026;0
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2004;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2004;0
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1016;1$y\x1b[?2027;1$y\x1b[?2031;2$y\x1b[?1004;1$y\x1b[?2004;2$y\x1b[?2026;2$y\x1b[1;1R\x1b[1;1R\x1bP>|ghostty 1.1.3\x1b\\\x1b[?0u\x1b_Gi=1;OK\x1b\\\x1b[?62;22c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Ghostty startup replies in one read
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.7c\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: tmux 3.5a environment, XTVERSION tmux 3.7c
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.5a\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: tmux 3.7c environment, XTVERSION tmux 3.5a
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y\x1bP>|tmux 3.7c\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: DECRPM 2027 unknown, XTVERSION tmux 3.7c
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]0;tmux\x07\x1bP>|kitty(0.40.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: a title naming tmux, XTVERSION kitty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Alacritty DECRPM 2027 unknown
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: DECRPM 2027 unknown
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y\x1bP>|XTerm(411)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTerm with DECRPM 2027 unknown
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|XTerm(411)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION XTerm
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|VTE(7800)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION VTE
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|xterm.js(5.5.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: xterm.js 5
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;2$y\x1bP>|xterm.js(7.0.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: xterm.js 7 with DECRPM 2027 reset
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|Zellij(4501)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION Zellij
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;4$y\x1bP>|foot(1.28.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: foot with DECRPM 2027 permanently reset
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;1$y\x1bP>|foot(1.28.0)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: foot with DECRPM 2027 set
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Ghostty environment in kitty, DECRPM 2027 unknown
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Ghostty environment, DECRPM 2027 unknown
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.48.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Ghostty environment, DECRPM 2027 unknown, XTVERSION kitty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;2$y\x1bP>|WezTerm 20240203-110809-5046fc22\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Ghostty environment, XTVERSION WezTerm
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;2$y\x1bP>|ghostty 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION Ghostty 1.3.1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;2$y\x1bP>|ghostty 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION Ghostty 1.3.1 with OPENTUI_FORCE_WCWIDTH
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;1$y\x1bP>|ghostty 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION Ghostty 1.3.1 over SSH
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;1$y\x1bP>|ghostty 1.1.3\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION Ghostty 1.1.3
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;2$y\x1bP>|libghostty\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: XTVERSION libghostty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;4$y\x1bP>|iTerm2 3.7.6\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: iTerm2
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;3$y\x1bP>|WezTerm 20260716-195552-76b606ec\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: WezTerm
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;3$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Windows Terminal, DECRPM 2027 permanently set
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.48.2)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: OPENTUI_FORCE_WCWIDTH over XTVERSION kitty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: OPENTUI_FORCE_UNICODE over DECRPM 2027 unknown
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.7c\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: OPENTUI_FORCE_NOZWJ in tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.8\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: OPENTUI_FORCE_WCWIDTH in tmux 3.8 over SSH
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;1$y\x1bP>|ghostty 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: OPENTUI_FORCE_WCWIDTH, Ghostty over SSH
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: OPENTUI_FORCE_UNICODE, Alacritty over SSH
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: OPENTUI_FORCE_NOZWJ over SSH
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.8\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: tmux 3.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?1;2c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: screen inside tmux 3.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|Zellij(4501)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Zellij inside tmux 3.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y\x1b[?6c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: Alacritty inside tmux 3.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;0$y\x1b[?1;2c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: urxvt inside tmux 3.8
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.8\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: tmux 3.8 inside screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.8\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: tmux 3.8 inside Zellij
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;2$y", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[1;1R\x1b[2;2R\x1b[2;3R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: explicit widths with DECRPM 2027 reset
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2027;1$y", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[1;1R\x1b[2;2R\x1b[2;3R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // width method: explicit widths with DECRPM 2027 set
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r4d73=2570312573\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP Ms
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|iTerm2 3.5.0\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP0+r\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP all negative keeps the iTerm2 heuristics
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.40.1)\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP0+r4D73\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP Ms negative keeps the kitty heuristics
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r4d73\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r4d73=\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r4d73=abc\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r4d73=zz\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r544e=787465726d\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // malformed XTGETTCAP Ms
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r524742=38\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP RGB
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r5463\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP Tc
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r4D73=1B5D35323B25703125733B257032257307\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r524742=382F382F38\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP Ms and RGB from WezTerm
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r5463=31\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP Tc with a value
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP0+r524742\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP0+r5463\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP0+r\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP negative RGB and Tc
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r524742=zz\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r524742=3\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r52474\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r5463524742\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP2+r5463\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r524742=\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP1+r5463=\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // malformed XTGETTCAP RGB and Tc
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r524742\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP RGB without a value
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|alacritty 0.13.0\x1b\\\x1bP1+r5463\x1b\\\x1b[?6c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Alacritty XTVERSION, Tc and DA1 in one read
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?62;22c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // an inherited TERM_PROGRAM does not name the terminal
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r524742=38\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP>|kitty(0.40.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // no reply counts for 24-bit color inside screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r5463\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP>|ghostty 1.3.1\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // no reply counts for 24-bit color behind a screen TERM
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP1+r5463\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTGETTCAP Tc in tmux with a screen TERM
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|tmux 3.4\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION tmux behind a screen TERM
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always:u=0,1,2\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 99 notification reply
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]99;i=other:p=?;p=title,body\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 99 reply for another identifier
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]1337;Capabilities=T2NoH\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // iTerm2 feature report with notifications
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]1337;Capabilities=T2H\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // iTerm2 feature report without notifications
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]1337;Capabilities=T2NoH\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Zellij ignores an iTerm2 feature report
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]1337;Capabilities=T2NoH\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // Zellij takes an OSC 99 reply
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|Zellij(0.44.1)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION Zellij in an inherited tmux environment
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1bP>|Zellij(0.44.1)\x1b\\", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // XTVERSION Zellij, then an OSC 99 reply
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?62;4c", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1bP>|XTerm(390)\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DA1 with Sixel, then XTVERSION XTerm, in an inherited tmux environment
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // notifications turned off ignore an OSC 99 reply
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]7501;?\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 7501 ?
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]7501;?\x07", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 7501 ? ended by BEL
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]7501; ? : states=idle,working,done,blocked,error : kinds=permission,question,auth\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 7501 ? with spaced fields
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 7501 ? with fields
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]7501;state=idle\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 7501 state report
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]7501;??\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 7501 ??
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]7501;\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 7501 empty
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]75010;?\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 75010 is not program status
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]99;?\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 99 query echo is not program status
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R\x1b[2;2R\x1b[2;3R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // startup cursor report and both probe reports
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[1;5R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;2R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;3R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // startup cursor report on row 1, then the probes
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[1;5R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // a lone cursor report is no probe answer
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R\x1b[2;12R\x1b[2;8R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // probe reports in the wrong columns
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[2;2R\x1b[2;2R\x1b[2;1R\x1b[2;1R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // repeated reports that did not move
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R\x1b[2;2R\x1b[2;2R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // foot probe reports (width only)
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R\x1b[2;2R\x1b[2;2R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OPENTUI_FORCE_EXPLICIT_WIDTH=0 sends no probe
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R\x1b[2;2R\x1b[2;2R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OPENTUI_FORCE_EXPLICIT_WIDTH=true
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;2R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;3R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?62;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // probe reports, then the sentinel DA1
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R\x1b[2;2R\x1b[2;3R\x1b[?62;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // probe reports and the sentinel DA1 in one read
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?62;4c", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;2R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;3R", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // the sentinel DA1 ends the probe reports
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;2R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;3R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?62;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // probe reports, then the sentinel DA1, inside tmux
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[7;11R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;2R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[2;3R", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b[?62;4c", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // probe reports, then the sentinel DA1, inside screen
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]11;rgb:0000/0000/0000\x07", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 11 background reply
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 11 background reply ended by ST
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]10;rgb:ffff/ffff/ffff\x07", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 10 foreground reply
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b]11;#1e1e1e\x07", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // OSC 11 background reply in #rrggbb
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?2031;2$y", &mut t, &mut leaked);
ot_feed(&mut s, &mut buf, b"\x1b]10;rgb:ffff/ffff/ffff\x07\x1b]11;rgb:0000/0000/0000\x07", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // DECRPM 2031 and the OSC 10 and 11 replies
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[?997;1n", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
} // color scheme notice
{
let mut s = input_stream();
s.cursor.form.expect_cpr = true;
let mut buf = Bytes::with_capacity(64);
let mut t: u64 = 1_000_000;
let mut leaked: u64 = 0;
ot_feed(&mut s, &mut buf, b"\x1b[4;800;1200t", &mut t, &mut leaked);
ot_finish(&mut s, &mut buf, t, &mut leaked);
assert_eq!(leaked, 0);
Ok(())
} // pixel size reply
});
}

pub(crate) fn ot_row_text(g: &Grid, row: u64) -> Str {
let mut out: Str = Str::with_capacity((g.cols * 4) as usize);
for c in 0u64..g.cols {
if cell_width(g, c, row) != 0 {
out.push_str(&cell_text(g, c, row));
}
}
let mut end: u64 = out.len() as u64;
while end > 0 && out.as_bytes()[(end - 1) as usize] == b' ' {
end = end - 1;
}
if end == 0 {
Str::new()
} else {
Str::from(&out[..end as usize])
}
}

pub(crate) fn ot_str_has(hay: &str, needle: &str) -> bool {
if needle.is_empty() || hay.len() < needle.len() {
return false;
}
let lim: u64 = hay.len() as u64 - needle.len() as u64;
for i in 0u64..(lim + 1) {
let mut ok: bool = true;
for j in 0u64..needle.len() as u64 {
if hay.as_bytes()[(i + j) as usize] != needle.as_bytes()[j as usize] {
ok = false;
break;
}
}
if ok {
return true;
}
}
false
}

#[test]
fn opentui_draw_wcwidth_retains_combining_marks_without_quadratic_cluster_scans() {
rt::testing::check(|| {
let mut g = new_grid(32, 4);
g.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
assert_eq!(put_str(&mut g, 0, 0, "cafe\u{0301}", default_style()), 4);
assert_eq!(&*ot_row_text(&g, 0), "cafe\u{0301}");
assert_eq!(put_str(&mut g, 0, 1, "\u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947}", default_style()), 4);
assert_eq!(&*ot_row_text(&g, 1), "\u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947}");
assert_eq!(put_str(&mut g, 0, 2, "\u{1112}\u{1161}\u{11AB}", default_style()), 2);
assert_eq!(&*ot_row_text(&g, 2), "\u{1112}\u{1161}\u{11AB}");
assert_eq!(put_str(&mut g, 0, 3, "1\u{FE0F}\u{20E3}", default_style()), 1);
assert_eq!(&*ot_row_text(&g, 3), "1\u{FE0F}\u{20E3}");
assert!(verify_invariants(&g));
// Long run of combining marks finishes well under 1s (linear, not quadratic)
let mut marks = Bytes::with_capacity(4096);
rt::push_byte(&mut marks, b'e');
for _i in 0u64..2000 {
rt::push_bytes(&mut marks, b"\xcc\x81");
}
let ms = ot_bytes_str(&marks);
let mut gl = new_grid(8, 1);
gl.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
let t0: u64 = now_ns();
assert_eq!(put_str(&mut gl, 0, 0, &ms, default_style()), 1);
assert!(now_ns() - t0 < 1_000_000_000);
assert_eq!(cell_text(&gl, 0, 0).len() as u64, ms.len() as u64);
Ok(())
});
}

#[test]
fn opentui_draw_nozwj_splits_on_zwj_and_cw_2_uses_width_0_continuations_without_overwriting_spaces() {
rt::testing::check(|| {
// NoZwj: U+1F468 U+200D U+1F469 splits into two 2-cell glyphs
let mut gnz = new_grid(12, 1);
gnz.width_method = heme_ui_tokens::WidthMethod::NoZwj;
let st = style_fg_bg(rgb(255, 255, 255), rgb(10, 20, 30));
assert_eq!(put_str(&mut gnz, 0, 0, "\u{1F468}\u{200D}\u{1F469}!", st), 5);
assert!(cell_width(&gnz, 0, 0) == 2 && cell_text(&gnz, 0, 0) == "\u{1F468}");
assert!(cell_width(&gnz, 2, 0) == 2 && cell_text(&gnz, 2, 0) == "\u{1F469}");
assert!(cell_text(&gnz, 4, 0) == "!" && verify_invariants(&gnz));
// Unicode cw = 3 conjunct (क्त्त): leader width 2 + two width-0 continuations, never emits overwriting space at col 2
let mut gu = new_grid(8, 1);
assert_eq!(put_str(&mut gu, 0, 0, "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}X", st), 4);
assert!(cell_width(&gu, 0, 0) == 2 && cell_width(&gu, 1, 0) == 0 && cell_width(&gu, 2, 0) == 0 && cell_width(&gu, 3, 0) == 1);
assert_eq!(&*ot_row_text(&gu, 0), "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}X");
assert!(verify_invariants(&gu));
let mut e = new_encoder(false);
let mut out = Bytes::with_capacity(128);
redraw(&mut gu, &mut e);
let _ = diff(&mut gu, &mut e, &mut out);
let wire = ot_bytes_str(&out);
assert!(ot_str_has(&wire, "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}"));
assert!(ot_str_has(&wire, "\u{1b}[1;4HX"));
// Overwriting middle col 1 blanks both leader col 0 and trailing continuation col 2
put_char(&mut gu, 1, 0, rt::text::Char(89), default_style());
assert!(cell_text(&gu, 0, 0) == " " && cell_text(&gu, 1, 0) == "Y" && cell_text(&gu, 2, 0) == " ");
assert!(verify_invariants(&gu));
// Resizing past col 2 of a 3-cell glyph blanks it cleanly
let mut gr = new_grid(6, 1);
assert_eq!(put_str(&mut gr, 0, 0, "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}", default_style()), 3);
resize(&mut gr, 2, 1);
assert!(verify_invariants(&gr) && cell_text(&gr, 0, 0) == " " && cell_text(&gr, 1, 0) == " ");
// Clipping a straddling 3-cell glyph blanks visible columns
let mut gc = new_grid(6, 1);
let _ = push_clip(&mut gc, rect(0, 0, 2, 1));
assert_eq!(put_str(&mut gc, 0, 0, "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}", default_style()), 3);
assert!(verify_invariants(&gc) && cell_text(&gc, 0, 0) == " " && cell_text(&gc, 1, 0) == " ");
Ok(())
});
}

#[test]
fn opentui_draw_sibling_helpers_and_lone_ri_truncated_slice_agree_with_grid_width_method() {
rt::testing::check(|| {
let mut g = new_grid(8, 2);
assert_eq!(put_str(&mut g, 0, 0, "\u{1F1FA}!", default_style()), 2);
assert_eq!(heme_ui_tokens::str_width_with("\u{1F1FA}!", heme_ui_tokens::WidthMethod::Unicode), 2);
// Truncated U+2764 U+FE0F slice [0..3] matches str_width_range_with (1, not 2)
let heart: Str = Str::lit("\u{2764}\u{FE0F}");
assert_eq!(put_str_range(&mut g, 0, 1, 8, &heart, 0, 3, default_style()), 1);
assert_eq!(heme_ui_tokens::str_width_range_with(&heart, 0, 3, heme_ui_tokens::WidthMethod::Unicode, 0), 1);
// Clipped row and off-screen put_str_signed return 2 for क्त (matching visible row)
let kta: Str = Str::lit("\u{0915}\u{094D}\u{0924}");
assert_eq!(put_str(&mut g, 0, 5, &kta, default_style()), 2);
assert_eq!(put_str_signed(&mut g, 0, -1, &kta, default_style()), 2);
assert_eq!(put_str_signed(&mut g, -1, 5, &kta, default_style()), 1);
// Negative-x put_str_signed splits Wcwidth ZWJ cleanly at x = -2
let mut gs = new_grid(8, 1);
gs.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
assert_eq!(put_str_signed(&mut gs, -2, 0, "\u{1F468}\u{200D}\u{1F469}!", default_style()), 3);
assert!(cell_text(&gs, 0, 0) == "\u{1F469}" && cell_text(&gs, 2, 0) == "!");
// put_grapheme and put_str_fit obey width_method
let mut gp = new_grid(8, 1);
put_grapheme(&mut gp, 0, 0, &kta, default_style());
assert!(cell_width(&gp, 0, 0) == 2 && cell_width(&gp, 1, 0) == 0);
let mut gf = new_grid(8, 1);
gf.width_method = heme_ui_tokens::WidthMethod::Wcwidth;
assert_eq!(put_str_fit(&mut gf, 0, 0, 2, "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", default_style(), heme_ui_tokens::Cut::Right), 1);
assert_eq!(&*cell_text(&gf, 0, 0), "…");
// put_char lone RI is width 1
let mut gch = new_grid(4, 1);
put_char(&mut gch, 0, 0, rt::text::Char(0x1F1FA), default_style());
assert_eq!(cell_width(&gch, 0, 0), 1);
Ok(())
});
}

#[test]
fn opentui_encode_explicit_cursor_pos_covers_wide_cjk_osc8_non_ascii_and_td_through_cost_osc_66_sanitizes() {
rt::testing::check(|| {
let mut g = new_grid(6, 1);
let mut e = new_encoder(false);
e.explicit_cursor_pos = true;
e.osc8 = true;
let _ = put_str(&mut g, 0, 0, "中AéB", default_style());
let mut out = Bytes::with_capacity(128);
let _ = diff(&mut g, &mut e, &mut out);
let w1 = ot_bytes_str(&out);
assert!(ot_str_has(&w1, "\u{1b}[1;3HA") && ot_str_has(&w1, "\u{1b}[1;5HB"));
// Unchanged non-ASCII 'é' must not be printed through when explicit_cursor_pos is set
put_char(&mut g, 2, 0, rt::text::Char(49), default_style());
put_char(&mut g, 4, 0, rt::text::Char(50), default_style());
out.clear();
let _ = diff(&mut g, &mut e, &mut out);
let w2 = ot_bytes_str(&out);
assert!(!ot_str_has(&w2, "é"));
// OSC 66 strips ESC / BEL / C1 ST escape injections
let mut o66 = Bytes::with_capacity(64);
write_explicit_width(&mut o66, 2, "x\u{1b}\\\u{1b}]52;c;YQ==\u{07}\u{9c}y");
let s66 = ot_bytes_str(&o66);
assert!(!ot_str_has(&s66, "]52;") && !ot_str_has(&s66, "\u{07}") && ot_str_has(&s66, "xy\u{1b}\\"));
Ok(())
});
}

#[test]
fn opentui_input_csi_0_u_leaves_kitty_active_false_and_unknown_csi_n_dollar_does_not_leak_final_byte() {
rt::testing::check(|| {
let evs = ot_decode_all(b"\x1b[?0u\x1b[1;2R\x1b[?1u\x1b[1;2R\x1b[?0u\x1b[1;2R");
assert_eq!(evs.len() as u64, 6);
assert!(evs[1] == ti_key(KEY_F1 + 2, MOD_SHIFT));
assert!(matches!(evs[3], Event::Unknown(..)));
assert!(evs[5] == ti_key(KEY_F1 + 2, MOD_SHIFT));
let unk = ot_decode_all(b"\x1b[99\x24q\x1b[0\x24y\x1b[10\x24p\x1b[80\x24|\x1b[7\x24");
assert_eq!(unk.len() as u64, 5);
assert!(matches!(unk[0], Event::Unknown(..)));
assert!(matches!(unk[1], Event::Unknown(..)));
assert!(matches!(unk[2], Event::Unknown(..)));
assert!(matches!(unk[3], Event::Unknown(..)));
assert!(unk[4] == ti_key(KEY_HOME, MOD_SHIFT));
Ok(())
});
}

#[test]
fn opentui_caps_screen_inherited_term_program_cleared_and_screen_sc_heard_applies_caps_updates() {
rt::testing::check(|| {
let s_gh = caps_from_term_env(&Env { term_name: Str::lit("screen-256color"), has_sty: true, program: Some(Str::lit("ghostty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(s_gh.kind == Kind::Unknown && s_gh.glyphs == Glyphs::Block && !s_gh.osc8 && !s_gh.rep && s_gh.notify == NotifyProto::None);
let t_gh = caps_from_term_env(&Env { term_name: Str::lit("tmux-256color"), has_tmux: true, program: Some(Str::lit("ghostty")), program_version: Some(Str::lit("4.0.0")), colorterm: Str::new(), glyph: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(t_gh.kind == Kind::Unknown && t_gh.glyphs == Glyphs::Block && !t_gh.osc8 && t_gh.osc52 && !t_gh.rep && t_gh.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let a_ki = caps_from_term_env(&Env { term_name: Str::lit("alacritty"), program: Some(Str::lit("kitty")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(a_ki.kind == Kind::Unknown && a_ki.glyphs == Glyphs::Block && a_ki.osc8 && a_ki.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let w_wz = caps_from_term_env(&Env { term_name: Str::lit("wezterm"), program: Some(Str::lit("wezterm")), colorterm: Str::new(), glyph: None, program_version: None, no_color: false, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(w_wz.kind == Kind::WezTerm && w_wz.glyphs == Glyphs::Octant && w_wz.osc8);
// Screen.sc_heard handles DECRPM 2027, TermVersion (tmux 3.6, Ghostty 1.3, VSCode), and Screen truecolor downgrade/force
let mut u = Screen::from_caps(&t_gh, heme_ui_tokens::Theme::Dark, 16, 4);
assert!(u.grid.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
sc_heard(&mut u, Event::TermVersion { kind: Kind::Tmux, major: 3, minor: 6, patch: 0 });
assert!(u.look.width_method == heme_ui_tokens::WidthMethod::Unicode && u.grid.width_method == heme_ui_tokens::WidthMethod::Unicode);
let mut ug = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 16, 4);
sc_heard(&mut ug, Event::Mode { mode: 2027, value: 0 });
assert!(ug.grid.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
sc_heard(&mut ug, Event::TermVersion { kind: Kind::Ghostty, major: 1, minor: 3, patch: 0 });
sc_heard(&mut ug, Event::Mode { mode: 2027, value: 1 });
assert!(ug.grid.width_method == heme_ui_tokens::WidthMethod::UnicodeWide);
sc_heard(&mut ug, Event::TermVersion { kind: Kind::VSCode, major: 1, minor: 0, patch: 0 });
assert_eq!(ug.modes.kitty, 0);
sc_heard(&mut ug, Event::TermVersion { kind: Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(ug.look.depth == ColorDepth::C256 && ug.look.block_truecolor);
let mut uf = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, force_truecolor: true, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 8, 2);
sc_heard(&mut uf, Event::TermVersion { kind: Kind::Screen, major: 4, minor: 9, patch: 0 });
assert!(uf.look.depth == ColorDepth::Truecolor && !uf.look.block_truecolor);
Ok(())
});
}

pub(crate) fn ot_read_avail(fd: i32) -> Str {
let mut acc = Bytes::with_capacity(256);
let tmp = &mut rt::filled::<u8>(0, 4096)[..];
loop {
if rt::os::term_poll(fd, rt::os::POLLIN, 0) <= 0 {
break;
}
let n: i64 = match rt::host::os::libc::read(fd, tmp) { Ok(v) => v, Err(Errno { .. }) => 0, };
if n <= 0 {
break;
}
rt::push_bytes(&mut acc, &tmp[..n as u64 as usize]);
}
ot_bytes_str(&acc)
}

#[test]
fn opentui_draw_put_lanes_right_clips_3_cell_glyphs_and_nozwj_prefix_draw_stay_strictly_bounded() {
rt::testing::check(|| {
// 3-cell glyph [2, 0, 0] right-clipped via put_lanes (g.clip, g.cols, and shorter b) blanks cleanly preserving bg
let mut src = new_grid(6, 1);
let st = style_fg_bg(rgb(200, 200, 200), rgb(12, 34, 56));
assert_eq!(put_str(&mut src, 0, 0, "\u{0915}\u{094D}\u{0924}\u{094D}\u{0924}", st), 3);
let la = &src.next_a[..3];
let lb = &src.next_b[..3];
let mut dst = new_grid(4, 1);
let _ = push_clip(&mut dst, rect(0, 0, 2, 1));
assert_eq!(put_lanes(&mut dst, 0, 0, la, lb), 2);
assert!(verify_invariants(&dst) && cell_text(&dst, 0, 0) == " " && cell_text(&dst, 1, 0) == " ");
assert_eq!(unpack_bg_raw(dst.next_b[0]), unpack_bg_raw(src.next_b[0]));
assert_eq!(unpack_bg_raw(dst.next_b[1]), unpack_bg_raw(src.next_b[1]));
let mut dst_b = new_grid(4, 1);
let lb2 = &src.next_b[..2];
assert_eq!(put_lanes(&mut dst_b, 0, 0, la, lb2), 2);
assert!(verify_invariants(&dst_b) && cell_text(&dst_b, 0, 0) == " " && cell_text(&dst_b, 1, 0) == " ");
// NoZwj paints U+2764 U+FE0E as width 1 inside U+2764 U+FE0E U+200D U+1F525
let mut gnz = new_grid(8, 1);
gnz.width_method = heme_ui_tokens::WidthMethod::NoZwj;
assert_eq!(put_str(&mut gnz, 0, 0, "\u{2764}\u{FE0E}\u{200D}\u{1F525}", default_style()), 3);
assert!(cell_width(&gnz, 0, 0) == 1 && cell_text(&gnz, 0, 0) == "\u{2764}\u{FE0E}");
assert!(cell_width(&gnz, 1, 0) == 2 && cell_text(&gnz, 1, 0) == "\u{1F525}");
// Truncated Unicode prefix e + U+0301 of e + U+0301 + U+FE0F stays width 1
let mut gp = new_grid(4, 1);
assert_eq!(put_str_range(&mut gp, 0, 0, 4, "e\u{0301}\u{FE0F}", 0, 3, default_style()), 1);
Ok(())
});
}

#[test]
fn opentui_host_cursor_shape_color_register_one_inverse_and_replay_only_latest_value_on_resume() {
rt::testing::check(|| {
{
// Without an ExitCleanup slot, calls fail and must not latch cursor_*_set
let mut hf = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
assert!(!hf.set_cursor_shape(CursorShape::Bar) && !hf.cursor_shape_set);
assert!(!hf.set_cursor_color(1, 2, 3) && !hf.cursor_color_set);
let _ = Host::close(hf);
}
{
let ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
if (match 'try_16: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }) {
let reg_ok: bool = match 'try_17: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"\x1b[?1049l", -1, 0) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !reg_ok {
let _ = match 'try_18: {
match rt::os::close(rt::os::from_raw(fds.write)) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let _ = match 'try_19: {
match rt::os::close(rt::os::from_raw(fds.read)) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let mut all_ok: bool = rt::os::exit_cleanup::step(b"\x1b[?25l", b"\x1b[?25h") == 0;
for i in 0u64..1600 {
if !h.set_cursor_shape(if i == 1599 {
CursorShape::Underline
} else {
CursorShape::Bar
}) {
all_ok = false;
break;
}
if !h.set_cursor_color(i as u8, 0, 255) {
all_ok = false;
break;
}
if (i % 64) == 63 {
let _ = ot_read_avail(fds.read);
}
}
if all_ok {
if !h.set_cursor_color(0x12, 0x34, 0x56) {
all_ok = false;
}
}
let _ = ot_read_avail(fds.read);
// Simulate SIGCONT resume replay: ordinary on_bytes + only the latest shape and color
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let replayed: Str = ot_read_avail(fds.read);
// Teardown writes each inverse exactly once (bounded, never 1600x)
let _ = Host::close(h);
let teardown: Str = ot_read_avail(fds.read);
let _ = match 'try_21: {
match rt::os::close(rt::os::from_raw(fds.write)) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let _ = match 'try_22: {
match rt::os::close(rt::os::from_raw(fds.read)) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
all_ok && rep_rc == 0 && replayed == "\u{1b}[?25l\u{1b}[4 q\u{1b}]12;#123456\u{7}" && teardown == "\u{1b}]112\u{7}\u{1b}[0 q\u{1b}[?25h\u{1b}[?1049l"
}
} else {
false
}
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r10_host_set_inline_rows_updates_sigcont_on_bytes_replay_in_place_without_writing() {
rt::testing::check(|| {
let ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
if !rt::host::sys::proc_sys::pipe(&mut fds).is_ok() {
false
} else {
let reg_ok: bool = rt::os::exit_cleanup::register(fds.write, b"", -1, 0).is_ok();
let res: bool = if !reg_ok {
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, opts: HostOptions { inline: 8, mouse: true, kitty: true, probes: true }, owns_cleanup: true, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let pre_ok: bool = rt::os::exit_cleanup::step(b"\x1b[?25l", b"\x1b[?25h") == 0;
host_inline_reserve(&mut h, 4);
let post_ok: bool = h.is_tty() && h.inline_rows() == 4 && rt::os::exit_cleanup::step(b"\x1b[?2031h", b"\x1b[?2031l") == 0;
let _ = ot_read_avail(fds.read);
// Grow 4 -> 6: no wire output written; replay_resume emits 6-row reservation between prefix and suffix.
let grow_ok: bool = h.set_inline_rows(6) && h.inline_rows() == 6 && ot_read_avail(fds.read) == "";
let rep_grow: i32 = rt::os::term_exit_replay_resume();
let got_grow: Str = ot_read_avail(fds.read);
// Shrink 6 -> 1: no wire output written; replay_resume emits 1-row reservation (no LFs or CUU).
let shrink_ok: bool = h.set_inline_rows(1) && h.inline_rows() == 1 && ot_read_avail(fds.read) == "";
let rep_shrink: i32 = rt::os::term_exit_replay_resume();
let got_shrink: Str = ot_read_avail(fds.read);
let close_rc: i32 = Host::close(h);
let teardown: Str = ot_read_avail(fds.read);
pre_ok && post_ok && grow_ok && shrink_ok && rep_grow == 0 && got_grow == "\u{1b}[?25l\r\u{1b}[J\n\n\n\n\n\u{1b}[5A\u{1b}7\u{1b}[?2031h" && rep_shrink == 0 && got_shrink == "\u{1b}[?25l\r\u{1b}[J\u{1b}7\u{1b}[?2031h" && close_rc == 0 && teardown == "\u{1b}[?2031l\u{1b}8\u{1b}[0m\r\n\u{1b}[?25h"
};
let _ = rt::os::exit_cleanup::clear();
let _ = rt::os::close(rt::os::from_raw(fds.write)).ok();
let _ = rt::os::close(rt::os::from_raw(fds.read)).ok();
res
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r4_caps_from_term_env_ignores_orphan_program_version_when_inferring_mux_identity() {
rt::testing::check(|| {
let orphan_tmux = caps_from_term_env(&Env { term_name: Str::lit("tmux-256color"), has_tmux: true, program_version: Some(Str::lit("3.6.0")), colorterm: Str::new(), glyph: None, program: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(orphan_tmux.kind == Kind::Tmux && orphan_tmux.ver_major == 0 && orphan_tmux.ver_minor == 0);
assert!(orphan_tmux.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let unknown_prog = caps_from_term_env(&Env { term_name: Str::lit("tmux-256color"), has_tmux: true, program: Some(Str::lit("custom-term")), program_version: Some(Str::lit("3.6.0")), colorterm: Str::new(), glyph: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(unknown_prog.kind == Kind::Tmux && unknown_prog.ver_major == 0 && unknown_prog.ver_minor == 0);
assert!(unknown_prog.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
let real_tmux = caps_from_term_env(&Env { term_name: Str::lit("tmux-256color"), has_tmux: true, program: Some(Str::lit("tmux")), program_version: Some(Str::lit("3.6.0")), colorterm: Str::new(), glyph: None, no_color: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(real_tmux.kind == Kind::Tmux && real_tmux.ver_major == 3 && real_tmux.ver_minor == 6);
assert!(real_tmux.width_method == heme_ui_tokens::WidthMethod::Unicode);
let zj_override = caps_from_term_env(&Env { term_name: Str::lit("xterm-256color"), has_zellij: true, program: Some(Str::lit("ghostty")), program_version: Some(Str::lit("1.3.1")), colorterm: Str::new(), glyph: None, no_color: false, has_tmux: false, has_sty: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None });
assert!(zj_override.kind == Kind::Zellij && zj_override.ver_major == 0 && zj_override.ver_minor == 0);
assert!(zj_override.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
Ok(())
});
}
