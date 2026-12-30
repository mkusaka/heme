//! `pkg/terminal/input_options_tests.blood`.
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

pub(crate) fn span_of(off: u32, len: u32) -> Span {
Span { off, len }
}

pub(crate) fn span_bytes(raw: &[u8], sp: Span) -> &[u8] {
let off = sp.off as u64;
&raw[off as usize..(off + sp.len as u64) as usize]
}

pub(crate) fn assert_paste(ev: Event, raw: &[u8], want: &[u8]) {
match ev {
Event::Paste(span) => { assert!(span_bytes(raw, span) == want); },
_ => { assert!(false); },
}
}

pub(crate) fn decode_all_opts(raw: &[u8], options: Options) -> Vec<Event> {
let mut d = Decoder::with_options(options);
let mut out = Vec::with_capacity(8);
loop {
let ev = next_event(raw, &mut d, true);
if matches!(ev, Event::None) {
break;
}
out.push(ev);
}
out
}

pub(crate) fn decode_all(raw: &[u8]) -> Vec<Event> {
decode_all_opts(raw, Options { esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false })
}

pub(crate) fn unknown_then_key(prefix: &str) -> bool {
let mut raw = Bytes::with_capacity(128);
rt::push_bytes(&mut raw, prefix.as_bytes());
rt::push_byte(&mut raw, b'k');
let evs = decode_all(&raw);
if evs.len() != 2 {
return false;
}
let first_ok = match evs[0] {
Event::Unknown(span) => span == span_of(0, prefix.len() as u64 as u32),
_ => false,
};
first_ok && evs[1] == ti_typed(b'k' as u32, 0)
}

pub(crate) fn decode_stream(s: &mut InputStream, bytes: &Bytes, now: u64) -> Event {
decode(s, bytes, now)
}

pub(crate) fn decode_report_stream(s: &mut InputStream, bytes: &Bytes, now: u64) -> Event {
decode_host_report(s, bytes, now)
}

#[test]
fn input_constants_alias_ui_tokens_and_grammar_covers_kp_begin_putty_rxvt_and_xterm_27() {
rt::testing::check(|| {
assert!(MOD_HYPER == heme_ui_tokens::MOD_HYPER && MOD_HYPER == 16);
assert!(MOD_META == heme_ui_tokens::MOD_META && MOD_META == 32);
assert!(MOD_CAPS_LOCK == heme_ui_tokens::MOD_CAPS_LOCK && MOD_CAPS_LOCK == 64);
assert!(MOD_NUM_LOCK == heme_ui_tokens::MOD_NUM_LOCK && MOD_NUM_LOCK == 128);
assert!(KEY_MENU == heme_ui_tokens::KEY_MENU && KEY_MENU == 57363);
assert!(KEY_KP_BEGIN == heme_ui_tokens::KEY_KP_BEGIN && KEY_KP_BEGIN == 57427);
assert!(PASTE_START == 1 && PASTE_END == 2);
assert_eq!((Options { esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false }).esc_timeout_ns, ESC_TIMEOUT_NS);
// Keypad Begin via CSI 57427~, CSI E, SS3 E, rxvt CSI e / CSI 1;5 e, and SS3 e.
let kp = decode_all(b"\x1b[57427~\x1b[E\x1bOE\x1b[e\x1bOe\x1b[5a\x1b[1;5e");
assert_eq!(kp.len() as u64, 7);
assert!(kp[0] == ti_key(KEY_KP_BEGIN, 0));
assert!(kp[1] == ti_key(KEY_KP_BEGIN, 0));
assert!(kp[2] == ti_key(KEY_KP_BEGIN, 0));
assert!(kp[3] == ti_key(KEY_KP_BEGIN, MOD_SHIFT));
assert!(kp[4] == ti_key(KEY_KP_BEGIN, MOD_CTRL));
assert!(kp[5] == ti_key(KEY_UP, MOD_CTRL | MOD_SHIFT));
assert!(kp[6] == ti_key(KEY_KP_BEGIN, MOD_CTRL | MOD_SHIFT));
let not_kp = decode_all(b"\x1b[57347~");
assert!(not_kp.len() == 1 && matches!(not_kp[0], Event::Unknown(_)));
// PuTTY ESC[[5~ / ESC[[6~ and Linux console F1..F5.
let putty = decode_all(b"\x1b[[5~\x1b[[6~\x1b[[A");
assert_eq!(putty.len() as u64, 3);
assert!(putty[0] == ti_key(KEY_PAGE_UP, 0));
assert!(putty[1] == ti_key(KEY_PAGE_DOWN, 0));
assert!(putty[2] == ti_key(KEY_F1, 0));
// Exact 257-byte PuTTY sequence exceeds TI_CSI_MAX (256) and enters overlong drain, not PageUp.
let mut putty_257 = Bytes::with_capacity(264);
rt::push_bytes(&mut putty_257, "\u{1b}[[".as_bytes());
for _i in 0u64..252 {
rt::push_byte(&mut putty_257, b'0');
}
rt::push_bytes(&mut putty_257, "5~".as_bytes());
assert_eq!(putty_257.len() as u64, 257);
let mut d_p257 = decoder();
assert!(matches!(next_event(&putty_257, &mut d_p257, true), Event::Unknown(_)));
assert!(d_p257.discarded_count == 1 && d_p257.last_raw_protocol == Some(RawProtocol::Csi));
// Overlong interrupted PuTTY ESC[[ drains cleanly rather than stalling.
let mut long_putty = Bytes::with_capacity(320);
rt::push_bytes(&mut long_putty, "\u{1b}[[".as_bytes());
rt::push_bytes(&mut long_putty, "\u{1b}]11;rgb:f/f/f\u{07}".as_bytes());
for _i in 0u64..270 {
rt::push_byte(&mut long_putty, b'1');
}
rt::push_bytes(&mut long_putty, "~Z".as_bytes());
let mut d_lp = decoder();
assert!(next_event_at(&long_putty, &mut d_lp, false, 0) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(matches!(next_event_at(&long_putty, &mut d_lp, false, 0), Event::Unknown(_)));
assert!(d_lp.discarded_count == 1 && d_lp.last_raw_protocol == Some(RawProtocol::Csi));
assert!(next_event_at(&long_putty, &mut d_lp, false, 0) == ti_typed(b'Z' as u32, 0));
// Single-field modifier-in-p0 letter keys (including CSI 1 R as unmodified F3).
let mods = decode_all(b"\x1b[5A\x1b[3A\x1b[5D\x1b[1R\x1b[5R\x1b[5Z");
assert_eq!(mods.len() as u64, 6);
assert!(mods[0] == ti_key(KEY_UP, MOD_CTRL));
assert!(mods[1] == ti_key(KEY_UP, MOD_ALT));
assert!(mods[2] == ti_key(KEY_LEFT, MOD_CTRL));
assert!(mods[3] == ti_key(KEY_F1 + 2, 0));
assert!(mods[4] == ti_key(KEY_F1 + 2, MOD_CTRL));
assert!(mods[5] == ti_key(KEY_TAB, MOD_SHIFT | MOD_CTRL));
// Explicit second field with 0 does not fall back to p0; out-of-range CSI R modifiers stay Unknown.
let explicit_zero = decode_all(b"\x1b[5;0A\x1b[5;0R\x1b[5;0Z\x1b[5;0a");
assert_eq!(explicit_zero.len() as u64, 4);
assert!(explicit_zero[0] == ti_key(KEY_UP, 0));
assert!(matches!(explicit_zero[1], Event::Unknown(_)));
assert!(explicit_zero[2] == ti_key(KEY_TAB, MOD_SHIFT));
assert!(explicit_zero[3] == ti_key(KEY_UP, MOD_SHIFT));
let mut d_r300 = decoder();
assert!(matches!(next_event(b"\x1b[300R", &mut d_r300, true), Event::Unknown(_)));
assert!(!d_r300.last_is_cpr && d_r300.last_raw_protocol == Some(RawProtocol::Csi));
let mut d_r1_300 = decoder();
assert!(matches!(next_event(b"\x1b[1;300R", &mut d_r1_300, true), Event::Unknown(_)));
assert!(d_r1_300.last_is_cpr && d_r1_300.last_raw_protocol == Some(RawProtocol::Csi));
let mut d_r00 = decoder();
assert!(matches!(next_event(b"\x1b[0;0R", &mut d_r00, true), Event::Unknown(_)));
assert!(!d_r00.last_is_cpr && d_r00.last_raw_protocol == Some(RawProtocol::Csi));
let mut d_rsemi = decoder();
assert!(matches!(next_event(b"\x1b[;R", &mut d_rsemi, true), Event::Unknown(_)));
assert!(!d_rsemi.last_is_cpr && d_rsemi.last_raw_protocol == Some(RawProtocol::Csi));
// xterm modifyOtherKeys CSI 27;mods;code~: C0/DEL map to functional keys; private-use scalars stay typed.
let codes = decode_all(b"\x1b[27;5;57344~\x1b[27;5;57345~\x1b[27;5;57346~\x1b[27;5;57347~\x1b[27;2;127~\x1b[27;5;27~\x1b[27;5;13~\x1b[27;5;9~\x1b[27;5;8~");
assert_eq!(codes.len() as u64, 9);
assert!(codes[0] == ti_typed(57344, MOD_CTRL));
assert!(codes[1] == ti_typed(57345, MOD_CTRL));
assert!(codes[2] == ti_typed(57346, MOD_CTRL));
assert!(codes[3] == ti_typed(57347, MOD_CTRL));
assert!(codes[4] == ti_key(KEY_BACKSPACE, MOD_SHIFT));
assert!(codes[5] == ti_key(KEY_ESCAPE, MOD_CTRL));
assert!(codes[6] == ti_key(KEY_ENTER, MOD_CTRL));
assert!(codes[7] == ti_key(KEY_TAB, MOD_CTRL));
assert!(codes[8] == ti_key(KEY_BACKSPACE, MOD_CTRL));
Ok(())
});
}

#[test]
fn decoder_options_menu_on_29_lock_mods_ti_mods_256_257_bounds_and_esc_timeout_ns() {
rt::testing::check(|| {
let mut d_menu = decoder();
assert!(next_event(b"\x1b[29~", &mut d_menu, true) == ti_key(KEY_F1 + 15, 0));
let mut d_menu2 = Decoder::with_options(Options { menu_on_29: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false });
assert!(next_event(b"\x1b[29~", &mut d_menu2, true) == ti_key(KEY_MENU, 0));
let lock_default = decode_all_opts(b"\x1b[97;65u\x1b[97;129u", Options { esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(lock_default[0] == ti_typed(97, 0));
assert!(lock_default[1] == ti_typed(97, 0));
let lock_keep = decode_all_opts(b"\x1b[97;65u\x1b[97;129u", Options { keep_lock_mods: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, menu_on_29: false });
assert!(lock_keep[0] == ti_typed(97, MOD_CAPS_LOCK));
assert!(lock_keep[1] == ti_typed(97, MOD_NUM_LOCK));
// Modifier parameter bounds: 256 keeps all 8 bits (or 6 base bits), 257+ becomes 0.
let mod_256_base = decode_all_opts(b"\x1b[97;256u\x1b[97;257u\x1b[97;258u", Options { esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_eq!(mod_256_base.len() as u64, 3);
assert!(mod_256_base[0] == ti_typed(97, MOD_SHIFT | MOD_ALT | MOD_CTRL | MOD_SUPER | MOD_HYPER | MOD_META));
assert!(mod_256_base[1] == ti_typed(97, 0));
assert!(mod_256_base[2] == ti_typed(97, 0));
let mod_256_all = decode_all_opts(b"\x1b[97;256u\x1b[97;257u", Options { keep_lock_mods: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, menu_on_29: false });
assert_eq!(mod_256_all.len() as u64, 2);
assert!(mod_256_all[0] == ti_typed(97, 255));
assert!(mod_256_all[1] == ti_typed(97, 0));
// esc_timeout_ns drives the decoder deadline and flushes at the exact boundary; 0 clamps to >= 1.
let mut d_time = Decoder::with_options(Options { esc_timeout_ns: 777, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event_at(b"\x1b", &mut d_time, false, 10) == Event::None);
assert_eq!(decoder_deadline(d_time, 1, false, 10), 787);
let mut s_time = InputStream::with_options(Options { esc_timeout_ns: 777, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(decode(&mut s_time, b"\x1b", 10) == Event::None);
assert_eq!(s_time.deadline, 787);
assert!(decode(&mut s_time, b"\x1b", 786) == Event::None);
assert!(decode(&mut s_time, b"\x1b", 787) == ti_key(KEY_ESCAPE, 0));
let d_zero = Decoder::with_options(Options { esc_timeout_ns: 0, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_eq!(decoder_deadline(d_zero, 1, false, 0), 1);
Ok(())
});
}

#[test]
fn decoder_options_eight_bit_meta_decodes_high_bit_bytes_while_preserving_valid_utf_8() {
rt::testing::check(|| {
let meta_default = decode_all(b"\xe1");
assert!(meta_default.len() == 1 && matches!(meta_default[0], Event::Unknown(_)));
let meta_pair = decode_all_opts(b"\xe1\x81", Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_eq!(meta_pair.len() as u64, 2);
assert!(meta_pair[0] == ti_typed(97, MOD_ALT));
assert!(meta_pair[1] == ti_typed(97, MOD_CTRL | MOD_ALT));
let meta_edges = decode_all_opts(b"\x9b\xff\xc0\xf5", Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_eq!(meta_edges.len() as u64, 4);
assert!(meta_edges[0] == ti_key(KEY_ESCAPE, MOD_ALT));
assert!(meta_edges[1] == ti_key(KEY_BACKSPACE, MOD_ALT));
assert!(meta_edges[2] == ti_typed(b'@' as u32, MOD_ALT));
assert!(meta_edges[3] == ti_typed(b'u' as u32, MOD_ALT));
// Valid multi-byte UTF-8 is preserved under eight_bit_meta; C1 scalar stays Unknown.
let utf8_ok = decode_all_opts(b"\xe1\x81\x8a\xc2\xa0\xc2\x80", Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_eq!(utf8_ok.len() as u64, 3);
assert!(utf8_ok[0] == ti_typed(0x104a, 0));
assert!(utf8_ok[1] == ti_typed(0x00a0, 0));
assert!(matches!(utf8_ok[2], Event::Unknown(_)));
// Invalid continuation with final=false immediately decodes the lead byte as Alt+ASCII.
let mut d_inv = Decoder::with_options(Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event_at(b"\xe1A", &mut d_inv, false, 0) == ti_typed(b'a' as u32, MOD_ALT));
assert!(next_event_at(b"\xe1A", &mut d_inv, false, 0) == ti_typed(b'A' as u32, 0));
// Valid UTF-8 prefix waits when final=false and flushes as Alt+ASCII at timeout / final=true.
let mut d_wait = Decoder::with_options(Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event_at(b"\xe1", &mut d_wait, false, 0) == Event::None);
assert!(next_event_at(b"\xe1", &mut d_wait, true, 0) == ti_typed(b'a' as u32, MOD_ALT));
Ok(())
});
}

#[test]
fn decoder_options_preserve_kitty_code_exposes_raw_text_spans_and_queues_interrupted_text() {
rt::testing::check(|| {
let raw: &[u8] = b"\x1b[97;1;104:105u";
let mut d_keep = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
let ev = next_event(raw, &mut d_keep, true);
assert!(ev == (Event::Key { code: 97, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(d_keep.last_text == span_of(7, 7));
assert!(span_bytes(raw, d_keep.last_text) == b"104:105");
// Extra trailing semicolon stops last_text at field 2; empty field 2 before 3rd semicolon returns (0, 0).
let raw_extra: &[u8] = b"\x1b[97;1;104:105;99u";
let mut d_extra = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(raw_extra, &mut d_extra, true) == (Event::Key { code: 97, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(span_bytes(raw_extra, d_extra.last_text) == b"104:105");
let raw_empty: &[u8] = b"\x1b[97;1;;99u";
let mut d_empty = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(raw_empty, &mut d_empty, true) == (Event::Key { code: 97, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(d_empty.last_text == span_of(0, 0));
// Interrupted Kitty text-only key recovers associated text span and protocol from the post-reply tail.
let intr: &[u8] = b"\x1b[0;1;\x1b]11;rgb:f/f/f\x07104:105u";
let mut d_intr = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(intr, &mut d_intr, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(intr, &mut d_intr, true) == (Event::Key { code: 0, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(d_intr.last_raw_protocol == Some(RawProtocol::Csi));
assert!(span_bytes(intr, d_intr.last_text) == b"104:105");
// Mid-text-field interruption (after scalar and mid-decimal) queues all text scalars without data loss.
let mid1: &[u8] = b"\x1b[0;1;104:\x1b]11;rgb:f/f/f\x07105u";
let mut d_mid1 = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(mid1, &mut d_mid1, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(mid1, &mut d_mid1, true) == (Event::Key { code: 0, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(d_mid1.last_raw_protocol == Some(RawProtocol::Csi) && d_mid1.last_text == span_of(0, 0));
assert!(next_event(mid1, &mut d_mid1, true) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(next_event(mid1, &mut d_mid1, true) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
let mid2: &[u8] = b"\x1b[0;1;10\x1b]11;rgb:f/f/f\x074:105u";
let mut d_mid2 = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(mid2, &mut d_mid2, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(mid2, &mut d_mid2, true) == (Event::Key { code: 0, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(next_event(mid2, &mut d_mid2, true) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(next_event(mid2, &mut d_mid2, true) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
// Interruption immediately after lone ESC still recovers Kitty associated text and CSI protocol.
let lone_esc_intr: &[u8] = b"\x1b\x1b]11;rgb:f/f/f\x07[0;1;104:105u";
let mut d_lone = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(lone_esc_intr, &mut d_lone, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(lone_esc_intr, &mut d_lone, true) == (Event::Key { code: 0, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(d_lone.last_raw_protocol == Some(RawProtocol::Csi));
assert!(span_bytes(lone_esc_intr, d_lone.last_text) == b"104:105");
Ok(())
});
}

#[test]
fn raw_protocol_metadata_covers_interrupted_keys_etx_aborts_queued_text_and_compaction() {
rt::testing::check(|| {
// Interrupted SS3 key preserves Ss3 across an interrupting reply.
let ss3_intr: &[u8] = b"\x1bO\x1b]11;rgb:f/f/f\x07A";
let mut d_ss3i = decoder();
assert!(next_event(ss3_intr, &mut d_ss3i, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(d_ss3i.last_raw_protocol == Some(RawProtocol::Osc));
assert!(next_event(ss3_intr, &mut d_ss3i, true) == ti_key(KEY_UP, 0));
assert!(d_ss3i.last_raw_protocol == Some(RawProtocol::Ss3));
// Interrupted CSI focus report preserves Csi across an interrupting reply.
let foc_intr: &[u8] = b"\x1b[\x1b]11;rgb:f/f/f\x07I";
let mut d_foci = decoder();
assert!(next_event(foc_intr, &mut d_foci, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(foc_intr, &mut d_foci, true) == Event::Focus(true));
assert!(d_foci.last_raw_protocol == Some(RawProtocol::Csi));
// ETX aborting a control string records only the ETX byte with protocol .None.
let mut d_etx = decoder();
assert!(next_event(b"\x1b]11;x\x03", &mut d_etx, true) == ti_typed(b'c' as u32, MOD_CTRL));
assert!(d_etx.last_span == span_of(6, 1) && d_etx.last_raw_protocol == None);
let mut d_etx2 = decoder();
let etx_key: &[u8] = b"\x1b[\x1b]11;x\x03A";
assert!(next_event(etx_key, &mut d_etx2, true) == ti_typed(b'c' as u32, MOD_CTRL));
assert!(d_etx2.last_span == span_of(8, 1) && d_etx2.last_raw_protocol == None);
assert!(next_event(etx_key, &mut d_etx2, true) == ti_key(KEY_UP, 0) && d_etx2.last_raw_protocol == Some(RawProtocol::Csi));
// Two replies interrupting the same key each record their own Osc protocol span accurately.
let dbl: &[u8] = b"\x1b[\x1b]11;rgb:f/f/f\x071;\x1b]10;rgb:0/0/0\x075A";
let mut d_dbl = decoder();
assert!(next_event(dbl, &mut d_dbl, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(d_dbl.last_raw_protocol == Some(RawProtocol::Osc));
assert!(next_event(dbl, &mut d_dbl, true) == Event::Foreground(0));
assert!(d_dbl.last_raw_protocol == Some(RawProtocol::Osc));
assert!(next_event(dbl, &mut d_dbl, true) == ti_key(KEY_UP, MOD_CTRL));
assert!(d_dbl.last_raw_protocol == Some(RawProtocol::Csi));
// Expired incomplete OSC string does not contaminate the next decoded key's span/protocol.
let mut exp_buf = Bytes::with_capacity(32);
rt::push_bytes(&mut exp_buf, "\u{1b}]11;rgb:f/".as_bytes());
let mut d_exp = decoder();
assert!(next_event_at(&exp_buf, &mut d_exp, false, 10) == Event::None);
rt::push_byte(&mut exp_buf, b'Z');
assert!(next_event_at(&exp_buf, &mut d_exp, false, 10 + REPLY_TIMEOUT_NS) == ti_typed(b'Z' as u32, 0));
assert!(d_exp.last_raw_protocol == None && d_exp.last_span == span_of(11, 1));
// Queued multi-scalar Kitty text keys preserve originating span metadata; compaction invalidates it.
let queued_raw: &[u8] = b"\x1b[97;1;104:105uZ";
let mut d_q = decoder();
assert!(next_event(queued_raw, &mut d_q, true) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(d_q.last_span == span_of(0, 15) && d_q.last_raw_protocol == Some(RawProtocol::Csi));
assert!(next_event(queued_raw, &mut d_q, true) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(d_q.last_span == span_of(0, 15) && d_q.last_raw_protocol == Some(RawProtocol::Csi));
assert!(next_event(queued_raw, &mut d_q, true) == ti_typed(b'Z' as u32, 0));
assert!(d_q.last_span == span_of(15, 1) && d_q.last_raw_protocol == None);
let mut cbuf = Bytes::with_capacity(32);
rt::push_bytes(&mut cbuf, "\u{1b}[97;1;104:105uZ".as_bytes());
let mut d_qc = decoder();
assert!(next_event(&cbuf, &mut d_qc, true) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(d_qc.last_span == span_of(0, 15));
decoder_compact(&mut d_qc, &mut cbuf);
assert!(cbuf.len() == 1 && d_qc.last_span == span_of(0, 0));
assert!(next_event(&cbuf, &mut d_qc, true) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(d_qc.last_span == span_of(0, 0));
// Protocol classification for each escape family.
let mut d_key = decoder();
let _ = next_event(b"A", &mut d_key, true);
assert!(d_key.last_raw_protocol == None && d_key.last_span == span_of(0, 1));
let mut d_ss3 = decoder();
let _ = next_event(b"\x1bOA", &mut d_ss3, true);
assert!(d_ss3.last_raw_protocol == Some(RawProtocol::Ss3) && d_ss3.last_span == span_of(0, 3));
let mut d_osc = decoder();
let _ = next_event(b"\x1b]11;rgb:f/f/f\x07", &mut d_osc, true);
assert!(d_osc.last_raw_protocol == Some(RawProtocol::Osc));
let mut d_dcs = decoder();
let _ = next_event(b"\x1bP>|kitty(0.40.1)\x1b\\", &mut d_dcs, true);
assert!(d_dcs.last_raw_protocol == Some(RawProtocol::Dcs));
let mut d_apc = decoder();
assert!(matches!(next_event(b"\x1b_Gi=31337;OK\x1b\\", &mut d_apc, true), Event::Unknown(_)) && d_apc.last_raw_protocol == Some(RawProtocol::Apc));
// Legacy 2-byte Alt keys (contiguous and interrupted after ESC or after 2nd byte) report protocol .None.
let alt_cases: [u8; 7] = [b'[', b'O', b']', b'P', b'_', b'^', b'X'];
for &ch in alt_cases.iter() {
let pair: [u8; 2] = [27, ch];
let mut d_alt = decoder();
let ev_alt = next_event(&pair, &mut d_alt, true);
assert!(matches!(ev_alt, Event::Key { .. }) && d_alt.last_raw_protocol == None);
}
let alt_intr_csi: &[u8] = b"\x1b[\x1b]11;rgb:f/f/f\x07";
let mut d_aic = decoder();
assert!(next_event(alt_intr_csi, &mut d_aic, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(alt_intr_csi, &mut d_aic, true) == ti_key(b'[' as u32, MOD_ALT) && d_aic.last_raw_protocol == None);
let alt_intr_ss3: &[u8] = b"\x1bO\x1b]11;rgb:f/f/f\x07";
let mut d_ais = decoder();
assert!(next_event(alt_intr_ss3, &mut d_ais, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(alt_intr_ss3, &mut d_ais, true) == ti_typed(b'O' as u32, MOD_ALT) && d_ais.last_raw_protocol == None);
let alt_lone_csi: &[u8] = b"\x1b\x1b]11;rgb:f/f/f\x07[";
let mut d_alc = decoder();
assert!(next_event(alt_lone_csi, &mut d_alc, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(alt_lone_csi, &mut d_alc, true) == ti_key(b'[' as u32, MOD_ALT) && d_alc.last_raw_protocol == None);
let alt_lone_ss3: &[u8] = b"\x1b\x1b]11;rgb:f/f/f\x07O";
let mut d_als = decoder();
assert!(next_event(alt_lone_ss3, &mut d_als, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(alt_lone_ss3, &mut d_als, true) == ti_typed(b'O' as u32, MOD_ALT) && d_als.last_raw_protocol == None);
Ok(())
});
}

#[test]
fn decoder_reset_modes_and_csidrain_overflow_protocols() {
rt::testing::check(|| {
let mut d = Decoder::with_options(Options { preserve_kitty_code: true, menu_on_29: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false });
d.form.us_keys = true;
d.form.held_buttons = 3;
let ev = next_event(b"\x1b[A", &mut d, true);
assert!(ev == (Event::Key { code: KEY_UP, mods: 0, kind: KEY_PRESS, key: KEY_UP, us_key: Some(KEY_UP) }));
assert!(d.last_span == span_of(0, 3) && d.last_raw_protocol == Some(RawProtocol::Csi) && !d.last_is_cpr);
d.reset(ResetMode::ClearAll);
assert!(d.at == 0 && d.scan == 0 && matches!(d.mode, InputMode::Key));
assert!(d.form.held_buttons == 0 && d.form.us_keys);
assert!(d.options.preserve_kitty_code && d.options.menu_on_29);
assert!(d.last_span == span_of(0, 0) && d.last_raw_protocol == None);
// KeepPendingReply resumes an unfinished control string across reset, but drops active paste.
let mut buf = Bytes::with_capacity(64);
rt::push_bytes(&mut buf, "\u{1b}]11;rgb:f/".as_bytes());
let mut d2 = decoder();
assert!(next_event_at(&buf, &mut d2, false, 0) == Event::None);
assert!(matches!(d2.mode, InputMode::String { .. }));
d2.reset(ResetMode::KeepPendingReply);
assert!(matches!(d2.mode, InputMode::String { .. }));
rt::push_bytes(&mut buf, "f/f\u{07}".as_bytes());
assert!(next_event_at(&buf, &mut d2, false, 0) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(matches!(d2.mode, InputMode::Key) && d2.last_raw_protocol == Some(RawProtocol::Osc));
// KeepPendingReply preserves an active CsiDrain and its originating protocol (Csi / Ss3).
let mut drain_buf = Bytes::with_capacity(320);
rt::push_bytes(&mut drain_buf, "\u{1b}[".as_bytes());
for _i in 0u64..270 {
rt::push_byte(&mut drain_buf, b'1');
}
let mut d_dr = decoder();
assert!(next_event_at(&drain_buf, &mut d_dr, false, 10) == Event::None);
assert!(matches!(d_dr.mode, InputMode::CsiDrain(_)) && d_dr.discarded_count == 1);
d_dr.reset(ResetMode::KeepPendingReply);
assert!(matches!(d_dr.mode, InputMode::CsiDrain(_)) && d_dr.discarded_count == 1);
rt::push_bytes(&mut drain_buf, "~Q".as_bytes());
assert!(matches!(next_event_at(&drain_buf, &mut d_dr, false, 20), Event::Unknown(_)));
assert!(d_dr.last_raw_protocol == Some(RawProtocol::Csi));
assert!(matches!(d_dr.mode, InputMode::Key) && next_event_at(&drain_buf, &mut d_dr, false, 20) == ti_typed(b'Q' as u32, 0));
let mut ss3_drain = Bytes::with_capacity(64);
rt::push_bytes(&mut ss3_drain, "\u{1b}O123456789012345678".as_bytes());
let mut d_ss3d = decoder();
assert!(next_event_at(&ss3_drain, &mut d_ss3d, false, 10) == Event::None);
assert!(matches!(d_ss3d.mode, InputMode::CsiDrain(_)) && d_ss3d.discarded_count == 1);
d_ss3d.reset(ResetMode::KeepPendingReply);
assert!(matches!(d_ss3d.mode, InputMode::CsiDrain(_)));
assert_eq!(d_ss3d.discarded_count, 1);
rt::push_bytes(&mut ss3_drain, "A".as_bytes());
assert!(matches!(next_event_at(&ss3_drain, &mut d_ss3d, false, 20), Event::Unknown(_)));
assert!(d_ss3d.last_raw_protocol == Some(RawProtocol::Ss3));
// Interrupted CsiDrain followed in the next read by a new Unknown token records the new token's protocol.
let mut ss3_osc = Bytes::with_capacity(64);
rt::push_bytes(&mut ss3_osc, "\u{1b}O123456789012345678".as_bytes());
let mut d_ss3_osc = decoder();
assert!(next_event_at(&ss3_osc, &mut d_ss3_osc, false, 10) == Event::None);
decoder_compact(&mut d_ss3_osc, &mut ss3_osc);
rt::push_bytes(&mut ss3_osc, "\u{1b}]99;x\u{07}".as_bytes());
assert!(matches!(next_event_at(&ss3_osc, &mut d_ss3_osc, false, 20), Event::Unknown(_)));
assert!(d_ss3_osc.last_raw_protocol == Some(RawProtocol::Osc));
let mut csi_bad = Bytes::with_capacity(320);
rt::push_bytes(&mut csi_bad, "\u{1b}[".as_bytes());
for _i in 0u64..270 {
rt::push_byte(&mut csi_bad, b'1');
}
let mut d_csi_bad = decoder();
assert!(next_event_at(&csi_bad, &mut d_csi_bad, false, 10) == Event::None);
decoder_compact(&mut d_csi_bad, &mut csi_bad);
rt::push_byte(&mut csi_bad, 0xff);
assert!(matches!(next_event_at(&csi_bad, &mut d_csi_bad, false, 20), Event::Unknown(_)));
assert!(d_csi_bad.last_raw_protocol == None);
// Overflowing DCS split across reads preserves Dcs protocol even if surviving chunk starts with ESC ].
let mut dcs_over = Bytes::with_capacity(200);
rt::push_bytes(&mut dcs_over, "\u{1b}P".as_bytes());
for _i in 0u64..140 {
rt::push_byte(&mut dcs_over, b'a');
}
let mut d_dcso = decoder();
assert!(next_event_at(&dcs_over, &mut d_dcso, false, 0) == Event::None);
decoder_compact(&mut d_dcso, &mut dcs_over);
rt::push_bytes(&mut dcs_over, "\u{1b}]fake\u{1b}\\".as_bytes());
assert!(matches!(next_event_at(&dcs_over, &mut d_dcso, false, 0), Event::Unknown(_)));
assert!(d_dcso.last_raw_protocol == Some(RawProtocol::Dcs) && d_dcso.discarded_count == 1);
let mut dp = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_paste(next_event_at(b"\x1b[200~hi", &mut dp, false, 0), b"\x1b[200~hi", b"hi");
assert!(matches!(dp.mode, InputMode::Paste { .. }) && dp.paste_flags == PASTE_START);
dp.reset(ResetMode::KeepPendingReply);
assert!(matches!(dp.mode, InputMode::Key) && dp.paste_flags == 0);
// Overlong CSI is drained once and counted; an overflowing OSC string counts too.
let mut long_csi = Bytes::with_capacity(320);
rt::push_bytes(&mut long_csi, "\u{1b}[".as_bytes());
for _i in 0u64..300 {
rt::push_byte(&mut long_csi, b'1');
}
rt::push_byte(&mut long_csi, b'~');
let mut d_long = decoder();
assert!(matches!(next_event(&long_csi, &mut d_long, true), Event::Unknown(_)));
assert!(d_long.discarded_count == 1 && d_long.last_span == span_of(0, long_csi.len() as u64 as u32));
let mut long_osc = Bytes::with_capacity(160);
rt::push_bytes(&mut long_osc, "\u{1b}]11;".as_bytes());
for _i in 0u64..140 {
rt::push_byte(&mut long_osc, b'a');
}
rt::push_bytes(&mut long_osc, "\u{1b}\\".as_bytes());
let mut d_osc_long = decoder();
assert!(matches!(next_event(&long_osc, &mut d_osc_long, true), Event::Unknown(_)) && d_osc_long.discarded_count == 1 && d_osc_long.last_raw_protocol == Some(RawProtocol::Osc));
// Delegated token after 256-byte interrupted CSI prefix does not inherit CSI protocol or stale Kitty text.
let mut del_buf = Bytes::with_capacity(300);
rt::push_bytes(&mut del_buf, "\u{1b}[".as_bytes());
for _i in 0u64..254 {
rt::push_byte(&mut del_buf, b'1');
}
rt::push_bytes(&mut del_buf, "\u{1b}]11;rgb:f/f/f\u{07}\u{01}".as_bytes());
let mut d_del = decoder();
assert!(next_event(&del_buf, &mut d_del, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(&del_buf, &mut d_del, true) == ti_key(b'a' as u32, MOD_CTRL));
assert!(d_del.last_raw_protocol == None);
let mut del_kitty = Bytes::with_capacity(340);
rt::push_bytes(&mut del_kitty, "\u{1b}[97;1;104:105:".as_bytes());
for _i in 0u64..241 {
rt::push_byte(&mut del_kitty, b'0');
}
assert_eq!(del_kitty.len() as u64, 256);
rt::push_bytes(&mut del_kitty, "\u{1b}]11;rgb:f/f/f\u{07}\u{1b}[98;1;120u".as_bytes());
let mut d_dk1 = decoder();
assert!(next_event(&del_kitty, &mut d_dk1, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(&del_kitty, &mut d_dk1, true) == (Event::Key { code: 120, mods: 0, kind: KEY_PRESS, key: 98, us_key: None }));
assert!(next_event(&del_kitty, &mut d_dk1, true) == Event::None);
let mut d_dk2 = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(&del_kitty, &mut d_dk2, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(&del_kitty, &mut d_dk2, true) == (Event::Key { code: 98, mods: 0, kind: KEY_PRESS, key: 98, us_key: None }));
assert!(rt::vec_::view_span(&del_kitty, d_dk2.last_text) == b"120");
assert!(next_event(&del_kitty, &mut d_dk2, true) == Event::None);
let mut del_kitty_m = Bytes::with_capacity(340);
rt::push_bytes(&mut del_kitty_m, "\u{1b}[1;1;".as_bytes());
for _i in 0u64..249 {
rt::push_byte(&mut del_kitty_m, b'0');
}
rt::push_byte(&mut del_kitty_m, b'9');
assert_eq!(del_kitty_m.len() as u64, 256);
rt::push_bytes(&mut del_kitty_m, "\u{1b}]11;rgb:f/f/f\u{07}\u{1b}[97;1;104:105u".as_bytes());
let mut d_dkm = decoder();
assert!(next_event(&del_kitty_m, &mut d_dkm, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(&del_kitty_m, &mut d_dkm, true) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(next_event(&del_kitty_m, &mut d_dkm, true) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(next_event(&del_kitty_m, &mut d_dkm, true) == Event::None);
let mut d_dkmp = Decoder::with_options(Options { preserve_kitty_code: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, keep_lock_mods: false, menu_on_29: false });
assert!(next_event(&del_kitty_m, &mut d_dkmp, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(&del_kitty_m, &mut d_dkmp, true) == (Event::Key { code: 97, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert!(rt::vec_::view_span(&del_kitty_m, d_dkmp.last_text) == b"104:105");
assert!(next_event(&del_kitty_m, &mut d_dkmp, true) == Event::None);
// Delegated drain followed by a fresh key interrupted by OSC records only the OSC span and protocol Osc.
let mut del_intr = Bytes::with_capacity(340);
rt::push_bytes(&mut del_intr, "\u{1b}[".as_bytes());
for _i in 0u64..254 {
rt::push_byte(&mut del_intr, b'1');
}
rt::push_bytes(&mut del_intr, "\u{1b}]11;rgb:f/f/f\u{07}\u{1b}[97".as_bytes());
let osc2_off = del_intr.len() as u64;
rt::push_bytes(&mut del_intr, "\u{1b}]11;rgb:0/0/0\u{07}".as_bytes());
let osc2_len = del_intr.len() as u64 - osc2_off;
rt::push_byte(&mut del_intr, b'u');
let mut d_di = decoder();
assert!(next_event(&del_intr, &mut d_di, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(next_event(&del_intr, &mut d_di, true) == (Event::Background { light: false, rgb: Some(0) }));
assert!(d_di.last_raw_protocol == Some(RawProtocol::Osc) && d_di.last_span == span_of(osc2_off as u32, osc2_len as u32));
assert!(next_event(&del_intr, &mut d_di, true) == (Event::Key { code: 97, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
// Clamping oversized public text_i/text_n counters records metadata for the fresh key.
let mut d_cl = decoder();
d_cl.text_i = 150;
d_cl.text_n = 200;
assert!(next_event(b"\x1b[A", &mut d_cl, true) == ti_key(KEY_UP, 0));
assert!(d_cl.last_span == span_of(0, 3) && d_cl.last_raw_protocol == Some(RawProtocol::Csi));
Ok(())
});
}

#[test]
fn cpr_metadata_enforces_1_65535_bounds_handles_interruptions_and_preserves_paste_openers() {
rt::testing::check(|| {
// Valid 1-based CPR coordinates (including 65535;65535) set last_is_cpr; 0 and >65535 do not.
let mut d_cpr = decoder();
d_cpr.form.expect_cpr = true;
assert!(matches!(next_event(b"\x1b[12;34R", &mut d_cpr, true), Event::Unknown(_)) && d_cpr.last_is_cpr && d_cpr.last_raw_protocol == Some(RawProtocol::Csi));
let mut d_max = decoder();
d_max.form.expect_cpr = true;
assert!(matches!(next_event(b"\x1b[65535;65535R", &mut d_max, true), Event::Unknown(_)) && d_max.last_is_cpr);
for &bad_cpr in ["\u{1b}[0;1R", "\u{1b}[1;0R", "\u{1b}[65536;1R", "\u{1b}[1;65536R", "\u{1b}[?999z"].iter() {
let mut d_bad = decoder();
d_bad.form.expect_cpr = true;
let raw_bad = bad_cpr.as_bytes();
assert!(matches!(next_event(raw_bad, &mut d_bad, true), Event::Unknown(_)) && !d_bad.last_is_cpr);
}
// Interrupted CPR and >64-byte zero-padded interrupted CPR classify identically to contiguous CPR.
let cpr_intr: &[u8] = b"\x1b[2;\x1b]11;rgb:f/f/f\x073R";
let mut d_cpri = decoder();
d_cpri.form.expect_cpr = true;
assert!(next_event(cpr_intr, &mut d_cpri, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(matches!(next_event(cpr_intr, &mut d_cpri, true), Event::Unknown(_)) && d_cpri.last_raw_protocol == Some(RawProtocol::Csi) && d_cpri.last_is_cpr);
let mut long_cpr = Bytes::with_capacity(128);
rt::push_bytes(&mut long_cpr, "\u{1b}[".as_bytes());
for _i in 0u64..70 {
rt::push_byte(&mut long_cpr, b'0');
}
rt::push_bytes(&mut long_cpr, "1;\u{1b}]11;rgb:f/f/f\u{07}2R".as_bytes());
let mut d_lcpr = decoder();
d_lcpr.form.expect_cpr = true;
assert!(next_event(&long_cpr, &mut d_lcpr, true) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(matches!(next_event(&long_cpr, &mut d_lcpr, true), Event::Unknown(_)) && d_lcpr.last_raw_protocol == Some(RawProtocol::Csi) && d_lcpr.last_is_cpr);
// Overlong >256-byte contiguous CPR enters CsiDrain and is excluded from last_is_cpr.
let mut over_cpr = Bytes::with_capacity(280);
rt::push_bytes(&mut over_cpr, "\u{1b}[".as_bytes());
for _i in 0u64..260 {
rt::push_byte(&mut over_cpr, b'0');
}
rt::push_bytes(&mut over_cpr, "1;2R".as_bytes());
let mut d_ocpr = decoder();
d_ocpr.form.expect_cpr = true;
assert!(matches!(next_event(&over_cpr, &mut d_ocpr, true), Event::Unknown(_)));
assert!(d_ocpr.discarded_count == 1 && !d_ocpr.last_is_cpr && d_ocpr.last_raw_protocol == Some(RawProtocol::Csi));
// Expected CPR interrupting a bracketed-paste opener preserves opener and Csi protocol (bounded & streaming).
let mut d_cpr_paste = decoder();
d_cpr_paste.form.expect_cpr = true;
let cpr_paste_raw: &[u8] = b"\x1b[20\x1b[12;34R0~payload\x1b[201~";
assert!(matches!(next_event(cpr_paste_raw, &mut d_cpr_paste, true), Event::Unknown(_)) && d_cpr_paste.last_is_cpr && d_cpr_paste.last_raw_protocol == Some(RawProtocol::Csi));
assert_paste(next_event(cpr_paste_raw, &mut d_cpr_paste, true), cpr_paste_raw, b"payload");
assert!(d_cpr_paste.last_raw_protocol == Some(RawProtocol::Csi));
let mut d_cpr_sp = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
d_cpr_sp.form.expect_cpr = true;
assert!(matches!(next_event(cpr_paste_raw, &mut d_cpr_sp, true), Event::Unknown(_)));
assert_paste(next_event(cpr_paste_raw, &mut d_cpr_sp, true), cpr_paste_raw, b"payload");
assert!(d_cpr_sp.last_raw_protocol == Some(RawProtocol::Csi) && d_cpr_sp.paste_flags == (PASTE_START | PASTE_END));
// Split expected CPR interrupting a paste opener.
let mut d_cpr_split = decoder();
d_cpr_split.form.expect_cpr = true;
let mut cpr_sbuf = Bytes::with_capacity(64);
rt::push_bytes(&mut cpr_sbuf, "\u{1b}[20\u{1b}[12;".as_bytes());
assert!(next_event_at(&cpr_sbuf, &mut d_cpr_split, false, 0) == Event::None);
rt::push_bytes(&mut cpr_sbuf, "34R0~ok\u{1b}[201~".as_bytes());
assert!(matches!(next_event_at(&cpr_sbuf, &mut d_cpr_split, false, 0), Event::Unknown(_)) && d_cpr_split.last_is_cpr);
assert_paste(next_event_at(&cpr_sbuf, &mut d_cpr_split, false, 0), &cpr_sbuf, b"ok");
// Multi-call interrupted paste openers retain Csi protocol for bounded and streaming modes.
let mut db_mc = decoder();
db_mc.form.expect_cpr = true;
let mut b_mc = Bytes::with_capacity(64);
rt::push_bytes(&mut b_mc, "\u{1b}[20\u{1b}[12;34R0~abc".as_bytes());
assert!(matches!(next_event_at(&b_mc, &mut db_mc, false, 0), Event::Unknown(_)));
assert!(next_event_at(&b_mc, &mut db_mc, false, 0) == Event::None);
rt::push_bytes(&mut b_mc, "def\u{1b}[201~".as_bytes());
assert_paste(next_event_at(&b_mc, &mut db_mc, false, 0), &b_mc, b"abcdef");
assert!(db_mc.last_raw_protocol == Some(RawProtocol::Csi));
let mut ds_mc = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
ds_mc.form.expect_cpr = true;
let mut bs_mc = Bytes::with_capacity(64);
rt::push_bytes(&mut bs_mc, "\u{1b}[20\u{1b}[12;34R0~\u{1b}[2".as_bytes());
assert!(matches!(next_event_at(&bs_mc, &mut ds_mc, false, 0), Event::Unknown(_)));
assert!(next_event_at(&bs_mc, &mut ds_mc, false, 0) == Event::None);
rt::push_bytes(&mut bs_mc, "01~".as_bytes());
assert_paste(next_event_at(&bs_mc, &mut ds_mc, false, 0), &bs_mc, b"");
assert!(ds_mc.last_raw_protocol == Some(RawProtocol::Csi) && ds_mc.paste_flags == (PASTE_START | PASTE_END));
// Split ETX-aborted bounded paste keeps Csi protocol and cannot spoof last_is_cpr from payload.
let mut d_posc = decoder();
let mut b_posc = Bytes::with_capacity(32);
rt::push_bytes(&mut b_posc, "\u{1b}[200~\u{03}\u{1b}]abc".as_bytes());
assert!(next_event_at(&b_posc, &mut d_posc, false, 0) == Event::None);
rt::push_bytes(&mut b_posc, "\u{1b}[201~".as_bytes());
assert!(matches!(next_event_at(&b_posc, &mut d_posc, false, 0), Event::Unknown(_)));
assert!(d_posc.last_raw_protocol == Some(RawProtocol::Csi) && !d_posc.last_is_cpr);
let mut d_pcpr = decoder();
let mut b_pcpr = Bytes::with_capacity(32);
rt::push_bytes(&mut b_pcpr, "\u{1b}[200~\u{03}\u{1b}[1;2".as_bytes());
assert!(next_event_at(&b_pcpr, &mut d_pcpr, false, 0) == Event::None);
decoder_compact(&mut d_pcpr, &mut b_pcpr);
rt::push_byte(&mut b_pcpr, b'R');
assert!(matches!(next_event_at(&b_pcpr, &mut d_pcpr, true, 0), Event::Unknown(_)));
assert!(d_pcpr.last_raw_protocol == Some(RawProtocol::Csi) && !d_pcpr.last_is_cpr);
Ok(())
});
}

#[test]
fn streaming_paste_chunks_flags_etx_payload_latching_and_inputstream_reset() {
rt::testing::check(|| {
let mut d = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut buf = Bytes::with_capacity(64);
rt::push_bytes(&mut buf, "\u{1b}[200~hel".as_bytes());
assert_paste(next_event_at(&buf, &mut d, false, 0), &buf, b"hel");
assert!(d.paste_flags == PASTE_START && matches!(d.mode, InputMode::Paste { .. }) && d.last_raw_protocol == Some(RawProtocol::Csi));
// Continuation chunk beginning with ESC ] stays protocol .None (not misclassified as Osc).
rt::push_bytes(&mut buf, "\u{1b}]lo\u{03}".as_bytes());
assert_paste(next_event_at(&buf, &mut d, false, 0), &buf, b"\x1b]lo\x03");
assert!(d.paste_flags == 0 && d.last_raw_protocol == None);
rt::push_bytes(&mut buf, "\u{1b}[20".as_bytes());
assert!(next_event_at(&buf, &mut d, false, 0) == Event::None);
assert!(matches!(d.mode, InputMode::Paste { .. }));
rt::push_bytes(&mut buf, "1~Z".as_bytes());
assert_paste(next_event_at(&buf, &mut d, false, 0), &buf, b"");
assert!(d.paste_flags == PASTE_END && matches!(d.mode, InputMode::Key));
assert!(next_event_at(&buf, &mut d, false, 0) == ti_typed(b'Z' as u32, 0));
assert_eq!(d.paste_flags, 0);
// Streaming paste preserves PASTE_START when the first read ends in a prefix of CSI 201 ~.
let mut ds = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut bsplit = Bytes::with_capacity(32);
rt::push_bytes(&mut bsplit, "\u{1b}[200~\u{1b}[2".as_bytes());
assert!(next_event_at(&bsplit, &mut ds, false, 0) == Event::None);
assert!(matches!(ds.mode, InputMode::Paste { .. }));
rt::push_bytes(&mut bsplit, "01~".as_bytes());
assert_paste(next_event_at(&bsplit, &mut ds, false, 0), &bsplit, b"");
assert!(ds.paste_flags == (PASTE_START | PASTE_END) && matches!(ds.mode, InputMode::Key));
// Non-empty continuation after a deferred partial end marker still emits PASTE_START once.
let mut ds2 = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut bsplit2 = Bytes::with_capacity(32);
rt::push_bytes(&mut bsplit2, "\u{1b}[200~\u{1b}[2".as_bytes());
assert!(next_event_at(&bsplit2, &mut ds2, false, 0) == Event::None);
rt::push_bytes(&mut bsplit2, "x".as_bytes());
assert_paste(next_event_at(&bsplit2, &mut ds2, false, 0), &bsplit2, b"\x1b[2x");
assert_eq!(ds2.paste_flags, PASTE_START);
rt::push_bytes(&mut bsplit2, "\u{1b}[201~".as_bytes());
assert_paste(next_event_at(&bsplit2, &mut ds2, false, 0), &bsplit2, b"");
assert_eq!(ds2.paste_flags, PASTE_END);
// Split start marker ESC[2 + 00~hi enters streaming paste cleanly.
let mut dstart = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut bstart = Bytes::with_capacity(32);
rt::push_bytes(&mut bstart, "\u{1b}[2".as_bytes());
assert!(next_event_at(&bstart, &mut dstart, false, 0) == Event::None);
rt::push_bytes(&mut bstart, "00~hi\u{1b}[201~".as_bytes());
assert_paste(next_event_at(&bstart, &mut dstart, false, 0), &bstart, b"hi");
assert_eq!(dstart.paste_flags, (PASTE_START | PASTE_END));
// Unterminated streaming paste closes cleanly with PASTE_END on final input (first chunk and continuation).
let mut d_eof1 = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_paste(next_event_at(b"\x1b[200~hello", &mut d_eof1, true, 0), b"\x1b[200~hello", b"hello");
assert!(d_eof1.paste_flags == (PASTE_START | PASTE_END) && matches!(d_eof1.mode, InputMode::Key));
let mut d_eof2 = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut b_eof2 = Bytes::with_capacity(32);
rt::push_bytes(&mut b_eof2, "\u{1b}[200~hi".as_bytes());
assert_paste(next_event_at(&b_eof2, &mut d_eof2, false, 0), &b_eof2, b"hi");
assert!(d_eof2.paste_flags == PASTE_START && matches!(d_eof2.mode, InputMode::Paste { .. }));
assert_paste(next_event_at(&b_eof2, &mut d_eof2, true, 0), &b_eof2, b"");
assert!(d_eof2.paste_flags == PASTE_END && matches!(d_eof2.mode, InputMode::Key));
// Paste framing policy latches on opener: toggling options mid-paste keeps balanced PASTE_END and blocks ETX resurrection.
let mut d_sw = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut b_sw = Bytes::with_capacity(32);
rt::push_bytes(&mut b_sw, "\u{1b}[200~a".as_bytes());
assert_paste(next_event_at(&b_sw, &mut d_sw, false, 0), &b_sw, b"a");
assert_eq!(d_sw.paste_flags, PASTE_START);
rt::push_bytes(&mut b_sw, "b\u{1b}[201~".as_bytes());
d_sw.options = Options { streaming_paste: false, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false };
assert_paste(next_event_at(&b_sw, &mut d_sw, false, 0), &b_sw, b"b");
assert!(d_sw.paste_flags == PASTE_END && matches!(d_sw.mode, InputMode::Key));
let mut d_ab = decoder();
let mut b_ab = Bytes::with_capacity(32);
rt::push_bytes(&mut b_ab, "\u{1b}[200~bad\u{03}".as_bytes());
assert!(next_event_at(&b_ab, &mut d_ab, false, 10) == Event::None);
assert!(d_ab.overflow && d_ab.discarded_count == 1 && matches!(d_ab.mode, InputMode::Paste { .. }));
rt::push_bytes(&mut b_ab, "more\u{1b}[201~".as_bytes());
d_ab.options = Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false };
assert!(matches!(next_event_at(&b_ab, &mut d_ab, false, 20), Event::Unknown(_)) && matches!(d_ab.mode, InputMode::Key));
// Manually resetting d.mode = .Key mid-streaming-paste clears stale paste/scan/overflow state cleanly.
let mut d_mut = Decoder::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert_paste(next_event_at(b"\x1b[200~hi", &mut d_mut, false, 0), b"\x1b[200~hi", b"hi");
d_mut.mode = InputMode::Key;
d_mut.at = 0;
d_mut.overflow = true;
d_mut.options = Options { streaming_paste: false, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false };
let fresh_paste: &[u8] = b"\x1b[200~\x1b[201~Z";
assert_paste(next_event_at(fresh_paste, &mut d_mut, false, 0), fresh_paste, b"");
assert!(next_event_at(fresh_paste, &mut d_mut, false, 0) == ti_typed(b'Z' as u32, 0));
assert!(!d_mut.paste_streaming && !d_mut.paste_started);
// InputStream.with_options + ResetMode.KeepPendingReply (preserves observed/deadline) and ClearAll.
let mut s = InputStream::with_options(Options { menu_on_29: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false });
assert!(decode(&mut s, b"\x1b[29~", 100) == ti_key(KEY_MENU, 0));
let mut s2 = input_stream();
let mut sb = Bytes::with_capacity(64);
rt::push_bytes(&mut sb, "\u{1b}]11;rgb:f/".as_bytes());
assert!(decode_stream(&mut s2, &sb, 50) == Event::None);
let old_deadline = s2.deadline;
assert!(old_deadline == 50 + REPLY_TIMEOUT_NS && s2.observed == 11);
s2.reset(ResetMode::KeepPendingReply);
assert!(s2.observed == 11 && s2.deadline == old_deadline && matches!(s2.cursor.mode, InputMode::String { .. }));
rt::push_bytes(&mut sb, "f/f\u{07}".as_bytes());
assert!(decode_stream(&mut s2, &sb, 60) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert_eq!(s2.deadline, 0);
let mut s2r = input_stream();
let mut sb2r = Bytes::with_capacity(64);
rt::push_bytes(&mut sb2r, "\u{1b}]11;rgb:f/".as_bytes());
assert!(decode_stream(&mut s2r, &sb2r, 50) == Event::None);
s2r.reset(ResetMode::KeepPendingReply);
rt::push_bytes(&mut sb2r, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert!(decode_report_stream(&mut s2r, &sb2r, 60) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
let mut s3 = input_stream();
let mut sb3 = Bytes::with_capacity(16);
rt::push_bytes(&mut sb3, "\u{1b}]11;rgb:f/".as_bytes());
assert!(decode_stream(&mut s3, &sb3, 50) == Event::None);
s3.reset(ResetMode::ClearAll);
assert!(s3.observed == 0 && s3.deadline == 0 && matches!(s3.cursor.mode, InputMode::Key));
assert!(decode(&mut s3, b"Z", 60) == ti_typed(b'Z' as u32, 0));
Ok(())
});
}

#[test]
fn streaming_paste_delivers_out_of_band_host_reports_and_preserves_held_terminators_losslessly() {
rt::testing::check(|| {
// Mid-paste resize + held partial CSI 201 ~ + resize + "01~Z".
let mut s_rep = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut rbuf = Bytes::with_capacity(64);
rt::push_bytes(&mut rbuf, "\u{1b}[200~hi".as_bytes());
assert_paste(decode_stream(&mut s_rep, &rbuf, 10), &rbuf, b"hi");
assert!(s_rep.cursor.paste_flags == PASTE_START && s_rep.deadline == 0);
compact_input(&mut s_rep, &mut rbuf);
rt::push_bytes(&mut rbuf, "\u{1b}[=48;30;100;0;0t".as_bytes());
assert!(decode_report_stream(&mut s_rep, &rbuf, 6_000_000_000) == (Event::Resize { cols: 100, rows: 30, width: 0, height: 0, inband: false }));
assert!(matches!(s_rep.cursor.mode, InputMode::Paste { .. }) && s_rep.deadline == 0);
compact_input(&mut s_rep, &mut rbuf);
rt::push_bytes(&mut rbuf, "yo\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut s_rep, &rbuf, 6_000_000_010), &rbuf, b"yo");
assert_eq!(s_rep.cursor.paste_flags, 0);
compact_input(&mut s_rep, &mut rbuf);
assert!(&rbuf == b"\x1b[2");
rt::push_bytes(&mut rbuf, "\u{1b}[=48;40;120;0;0t".as_bytes());
assert!(decode_report_stream(&mut s_rep, &rbuf, 12_000_000_000) == (Event::Resize { cols: 120, rows: 40, width: 0, height: 0, inband: false }));
assert!(matches!(s_rep.cursor.mode, InputMode::Paste { .. }));
compact_input(&mut s_rep, &mut rbuf);
rt::push_bytes(&mut rbuf, "01~Z".as_bytes());
assert_paste(decode_stream(&mut s_rep, &rbuf, 12_000_000_010), &rbuf, b"");
assert!(s_rep.cursor.paste_flags == PASTE_END && matches!(s_rep.cursor.mode, InputMode::Key));
assert!(decode_stream(&mut s_rep, &rbuf, 12_000_000_010) == ti_typed(b'Z' as u32, 0));
// Multiple host reports interrupting one CSI 201 ~ with compaction between reads.
let mut s_m = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut mbuf = Bytes::with_capacity(128);
rt::push_bytes(&mut mbuf, "\u{1b}[200~abc\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut s_m, &mbuf, 10), &mbuf, b"abc");
compact_input(&mut s_m, &mut mbuf);
rt::push_bytes(&mut mbuf, "\u{1b}[=48;25;80;0;0t".as_bytes());
assert!(decode_report_stream(&mut s_m, &mbuf, 6_000_000_000) == (Event::Resize { cols: 80, rows: 25, width: 0, height: 0, inband: false }));
compact_input(&mut s_m, &mut mbuf);
rt::push_bytes(&mut mbuf, "0".as_bytes());
assert!(decode_stream(&mut s_m, &mbuf, 6_000_000_010) == Event::None);
compact_input(&mut s_m, &mut mbuf);
rt::push_bytes(&mut mbuf, "\u{1b}[=48;30;90;0;0t".as_bytes());
assert!(decode_report_stream(&mut s_m, &mbuf, 12_000_000_000) == (Event::Resize { cols: 90, rows: 30, width: 0, height: 0, inband: false }));
compact_input(&mut s_m, &mut mbuf);
rt::push_bytes(&mut mbuf, "1~Z".as_bytes());
assert_paste(decode_stream(&mut s_m, &mbuf, 12_000_000_010), &mbuf, b"");
assert!(s_m.cursor.paste_flags == PASTE_END && matches!(s_m.cursor.mode, InputMode::Key));
assert!(decode_stream(&mut s_m, &mbuf, 12_000_000_010) == ti_typed(b'Z' as u32, 0));
// Mismatched partial CSI 201 ~ across two host reports emits every held byte losslessly.
let mut s_mm = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut mmbuf = Bytes::with_capacity(128);
rt::push_bytes(&mut mmbuf, "\u{1b}[200~abc\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut s_mm, &mmbuf, 10), &mmbuf, b"abc");
compact_input(&mut s_mm, &mut mmbuf);
rt::push_bytes(&mut mmbuf, "\u{1b}[=48;25;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut s_mm, &mmbuf, 6_000_000_000), Event::Resize { .. }));
compact_input(&mut s_mm, &mut mmbuf);
rt::push_bytes(&mut mmbuf, "0".as_bytes());
assert!(decode_stream(&mut s_mm, &mmbuf, 6_000_000_010) == Event::None);
rt::push_bytes(&mut mmbuf, "\u{1b}[=48;30;90;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut s_mm, &mmbuf, 12_000_000_000), Event::Resize { .. }));
compact_input(&mut s_mm, &mut mmbuf);
rt::push_bytes(&mut mmbuf, "x\u{1b}[201~".as_bytes());
let mut out_mm = Bytes::with_capacity(32);
loop {
let ev_mm = decode_stream(&mut s_mm, &mmbuf, 12_000_000_010);
if matches!(ev_mm, Event::None) {
break;
}
match ev_mm {
Event::Paste(span) => rt::push_bytes(&mut out_mm, rt::vec_::view_span(&mmbuf, span)),
_ => { assert!(false); },
}
compact_input(&mut s_mm, &mut mmbuf);
}
assert!(&out_mm == b"\x1b[20x");
assert!(s_mm.cursor.paste_flags == PASTE_END && matches!(s_mm.cursor.mode, InputMode::Key));
// EOF after held partial CSI 201 ~ WITHOUT calling compact_input first exercises held-segment EOF flush directly.
let mut s_eof_raw = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut ebuf_raw = Bytes::with_capacity(64);
rt::push_bytes(&mut ebuf_raw, "\u{1b}[200~hi\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut s_eof_raw, &ebuf_raw, 10), &ebuf_raw, b"hi");
rt::push_bytes(&mut ebuf_raw, "\u{1b}[=48;25;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut s_eof_raw, &ebuf_raw, 6_000_000_000), Event::Resize { .. }));
assert_eq!(s_eof_raw.cursor.paste_seg_n, 1);
let ev_eof_raw = next_event_at(&ebuf_raw, &mut s_eof_raw.cursor, true, 6_000_000_010);
assert_paste(ev_eof_raw, &ebuf_raw, b"\x1b[2");
assert!(s_eof_raw.cursor.paste_flags == PASTE_END && matches!(s_eof_raw.cursor.mode, InputMode::Key));
// Same EOF case after compact_input.
let mut s_eof = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut ebuf = Bytes::with_capacity(64);
rt::push_bytes(&mut ebuf, "\u{1b}[200~hi\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut s_eof, &ebuf, 10), &ebuf, b"hi");
compact_input(&mut s_eof, &mut ebuf);
rt::push_bytes(&mut ebuf, "\u{1b}[=48;25;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut s_eof, &ebuf, 6_000_000_000), Event::Resize { .. }));
compact_input(&mut s_eof, &mut ebuf);
assert_paste(next_event_at(&ebuf, &mut s_eof.cursor, true, 6_000_000_010), &ebuf, b"\x1b[2");
assert!(s_eof.cursor.paste_flags == PASTE_END && matches!(s_eof.cursor.mode, InputMode::Key));
// Repeated host reports while ESC[2 is held stay O(1) memory after compact_input.
let mut s_pack = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut pbuf = Bytes::with_capacity(64);
rt::push_bytes(&mut pbuf, "\u{1b}[200~hi\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut s_pack, &pbuf, 10), &pbuf, b"hi");
compact_input(&mut s_pack, &mut pbuf);
for k in 0u64..10 {
rt::push_bytes(&mut pbuf, "\u{1b}[=48;25;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut s_pack, &pbuf, 20 + k), Event::Resize { .. }));
compact_input(&mut s_pack, &mut pbuf);
assert!(pbuf.len() == 3 && &pbuf == b"\x1b[2");
}
rt::push_bytes(&mut pbuf, "01~Z".as_bytes());
assert_paste(decode_stream(&mut s_pack, &pbuf, 100), &pbuf, b"");
assert_eq!(s_pack.cursor.paste_flags, PASTE_END);
assert!(decode_stream(&mut s_pack, &pbuf, 100) == ti_typed(b'Z' as u32, 0));
// Uncompacted segmented paste closure records the consumed terminator suffix in last_span.
let mut s_sc = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut b_sc = Bytes::with_capacity(64);
rt::push_bytes(&mut b_sc, "\u{1b}[200~hi\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut s_sc, &b_sc, 10), &b_sc, b"hi");
rt::push_bytes(&mut b_sc, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut s_sc, &b_sc, 20), Event::Resize { .. }));
let term_off = b_sc.len() as u64;
rt::push_bytes(&mut b_sc, "01~Z".as_bytes());
assert_paste(decode_stream(&mut s_sc, &b_sc, 30), &b_sc, b"");
assert!(s_sc.cursor.paste_flags == PASTE_END && matches!(s_sc.cursor.mode, InputMode::Key));
assert!(s_sc.cursor.last_span == span_of(term_off as u32, 3));
assert!(rt::vec_::view_span(&b_sc, s_sc.cursor.last_span) == b"01~");
assert!(decode_stream(&mut s_sc, &b_sc, 30) == ti_typed(b'Z' as u32, 0));
Ok(())
});
}

#[test]
fn streaming_paste_pre_report_flush_and_mid_flush_host_reports_preserve_every_byte_and_span() {
rt::testing::check(|| {
// Streaming paste opening during pre-report flush preserves both paste and host resize (InputStream & Screen).
let mut s1 = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut b1 = Bytes::with_capacity(64);
rt::push_bytes(&mut b1, "A\u{1b}[200~hi".as_bytes());
assert!(decode_stream(&mut s1, &b1, 10) == ti_typed(b'A' as u32, 0));
rt::push_bytes(&mut b1, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert_paste(decode_report_stream(&mut s1, &b1, 20), &b1, b"hi");
assert!(s1.cursor.paste_flags == PASTE_START && matches!(s1.cursor.mode, InputMode::Paste { .. }));
assert!(decode_report_stream(&mut s1, &b1, 20) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
assert!(matches!(s1.cursor.mode, InputMode::Paste { .. }));
compact_input(&mut s1, &mut b1);
rt::push_bytes(&mut b1, "\u{1b}[201~Z".as_bytes());
assert_paste(decode_stream(&mut s1, &b1, 30), &b1, b"");
assert_eq!(s1.cursor.paste_flags, PASTE_END);
assert!(decode_stream(&mut s1, &b1, 30) == ti_typed(b'Z' as u32, 0));
let mut s2 = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut b2 = Bytes::with_capacity(64);
rt::push_bytes(&mut b2, "A\u{1b}[200~\u{1b}[2".as_bytes());
assert!(decode_stream(&mut s2, &b2, 10) == ti_typed(b'A' as u32, 0));
rt::push_bytes(&mut b2, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert!(decode_report_stream(&mut s2, &b2, 20) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
assert!(matches!(s2.cursor.mode, InputMode::Paste { .. }));
compact_input(&mut s2, &mut b2);
assert!(&b2 == b"\x1b[2");
rt::push_bytes(&mut b2, "01~Z".as_bytes());
assert_paste(decode_stream(&mut s2, &b2, 30), &b2, b"");
assert!(s2.cursor.paste_flags == (PASTE_START | PASTE_END) && matches!(s2.cursor.mode, InputMode::Key));
assert!(decode_stream(&mut s2, &b2, 30) == ti_typed(b'Z' as u32, 0));
let mut sc1 = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 40, 12);
sc1.keys.options = Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false };
sc1.keys_from_start();
assert!(sc1.read_event_at(b"A\x1b[200~hi", 10) == ti_typed(b'A' as u32, 0));
sc1.keys_from_start();
sc1.fresh_report = true;
assert_paste(sc1.read_event_at(b"\x1b[=48;24;80;0;0t", 20), &sc1.rx, b"hi");
assert_eq!(sc1.keys.paste_flags, PASTE_START);
assert!(sc1.read_event_at(b"", 20) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
assert!(matches!(sc1.keys.mode, InputMode::Paste { .. }));
let mut sc2 = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 40, 12);
sc2.keys.options = Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false };
sc2.keys_from_start();
assert!(sc2.read_event_at(b"A\x1b[200~\x1b[2", 10) == ti_typed(b'A' as u32, 0));
sc2.keys_from_start();
sc2.fresh_report = true;
assert!(sc2.read_event_at(b"\x1b[=48;24;80;0;0t", 20) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
assert!(matches!(sc2.keys.mode, InputMode::Paste { .. }));
// One-event-per-call mismatch followed by another host report drains pre-report payload first, preserving last_span.
let mut sm1 = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut bm1 = Bytes::with_capacity(128);
rt::push_bytes(&mut bm1, "\u{1b}[200~abc\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut sm1, &bm1, 10), &bm1, b"abc");
rt::push_bytes(&mut bm1, "\u{1b}[=48;25;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut sm1, &bm1, 20), Event::Resize { .. }));
rt::push_bytes(&mut bm1, "x\u{1b}[201~".as_bytes());
let f1 = decode_stream(&mut sm1, &bm1, 30);
match f1 {
Event::Paste(span) => { assert!(sm1.cursor.last_span == span && rt::vec_::view_span(&bm1, span) == b"\x1b[2"); },
_ => { assert!(false); },
}
rt::push_bytes(&mut bm1, "\u{1b}[=48;30;90;0;0t".as_bytes());
assert_paste(decode_report_stream(&mut sm1, &bm1, 40), &bm1, b"x");
assert!(sm1.cursor.paste_flags == PASTE_END && matches!(sm1.cursor.mode, InputMode::Key));
assert!(decode_report_stream(&mut sm1, &bm1, 40) == (Event::Resize { cols: 90, rows: 30, width: 0, height: 0, inband: false }));
// Multi-segment mismatch interrupted by another host report mid-flush preserves every byte and last_span.
let mut sm2 = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut bm2 = Bytes::with_capacity(160);
rt::push_bytes(&mut bm2, "\u{1b}[200~a\u{1b}[2".as_bytes());
assert_paste(decode_stream(&mut sm2, &bm2, 10), &bm2, b"a");
rt::push_bytes(&mut bm2, "\u{1b}[=48;25;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut sm2, &bm2, 20), Event::Resize { .. }));
rt::push_bytes(&mut bm2, "0".as_bytes());
assert!(decode_stream(&mut sm2, &bm2, 25) == Event::None);
rt::push_bytes(&mut bm2, "\u{1b}[=48;26;81;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut sm2, &bm2, 30), Event::Resize { .. }));
rt::push_bytes(&mut bm2, "x\u{1b}[201~".as_bytes());
let mf1 = decode_stream(&mut sm2, &bm2, 35);
match mf1 {
Event::Paste(span) => { assert!(sm2.cursor.last_span == span && rt::vec_::view_span(&bm2, span) == b"\x1b[2"); },
_ => { assert!(false); },
}
rt::push_bytes(&mut bm2, "\u{1b}[=48;27;82;0;0t".as_bytes());
let mf2 = decode_report_stream(&mut sm2, &bm2, 40);
match mf2 {
Event::Paste(span) => { assert!(sm2.cursor.last_span == span && rt::vec_::view_span(&bm2, span) == b"0"); },
_ => { assert!(false); },
}
assert_paste(decode_report_stream(&mut sm2, &bm2, 40), &bm2, b"x");
assert!(sm2.cursor.paste_flags == PASTE_END && matches!(sm2.cursor.mode, InputMode::Key));
assert!(decode_report_stream(&mut sm2, &bm2, 40) == (Event::Resize { cols: 82, rows: 27, width: 0, height: 0, inband: false }));
Ok(())
});
}

#[test]
fn queued_kitty_text_preserves_deadlines_trusted_boundaries_and_promotable_string_expiry() {
rt::testing::check(|| {
// 1. Raw reads refresh observed and deadline on queued scalar return so a later trusted resize stays aligned.
let mut sq = InputStream::with_options(Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let mut bq = Bytes::with_capacity(64);
rt::push_bytes(&mut bq, "\u{1b}[97;1;104:105u".as_bytes());
assert!(decode_stream(&mut sq, &bq, 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bq, "\u{1b}[200~hi".as_bytes());
assert!(decode_stream(&mut sq, &bq, 20) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert_eq!(sq.observed, bq.len() as u64);
rt::push_bytes(&mut bq, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert_paste(decode_report_stream(&mut sq, &bq, 30), &bq, b"hi");
assert!(decode_report_stream(&mut sq, &bq, 30) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
let mut scq = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 40, 12);
scq.keys.options = Options { streaming_paste: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false };
scq.keys_from_start();
assert!(scq.read_event_at(b"\x1b[97;1;104:105u", 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
scq.keys_from_start();
assert!(scq.read_event_at(b"\x1b[200~hi", 20) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
scq.keys_from_start();
scq.fresh_report = true;
assert_paste(scq.read_event_at(b"\x1b[=48;24;80;0;0t", 30), &scq.rx, b"hi");
assert!(scq.read_event_at(b"", 30) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
// 2. Refreshing deadline on newly appended Escape prefix avoids flushing Alt+[ prematurely.
let mut sqd = input_stream();
let mut bqd = Bytes::with_capacity(64);
rt::push_bytes(&mut bqd, "\u{1b}[97;1;104:105u\u{1b}".as_bytes());
assert!(decode_stream(&mut sqd, &bqd, 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert_eq!(sqd.deadline, 10 + ESC_TIMEOUT_NS);
rt::push_byte(&mut bqd, b'[');
assert!(decode_stream(&mut sqd, &bqd, 30_000_000) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert_eq!(sqd.deadline, 30_000_000 + ESC_TIMEOUT_NS);
assert!(decode_stream(&mut sqd, &bqd, 30_000_000) == Event::None);
rt::push_byte(&mut bqd, b'A');
assert!(decode_stream(&mut sqd, &bqd, 30_000_010) == ti_key(KEY_UP, 0));
let mut scqd = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 40, 12);
scqd.keys_from_start();
assert!(scqd.read_event_at(b"\x1b[97;1;104:105u\x1b", 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
scqd.keys_from_start();
assert!(scqd.read_event_at(b"[", 30_000_000) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(scqd.read_event_at(b"", 30_000_000) == Event::None);
scqd.keys_from_start();
assert!(scqd.read_event_at(b"A", 30_000_010) == ti_key(KEY_UP, 0));
// 3. Trusted reads returning a queued scalar preserve both observed and deadline unchanged.
let mut sqt = input_stream();
let mut bqt = Bytes::with_capacity(64);
rt::push_bytes(&mut bqt, "\u{1b}[97;1;104:105u\u{1b}".as_bytes());
assert!(decode_stream(&mut sqt, &bqt, 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
let obs_t0 = sqt.observed;
let due_t0 = sqt.deadline;
assert_eq!(due_t0, 10 + ESC_TIMEOUT_NS);
rt::push_bytes(&mut bqt, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert!(decode_report_stream(&mut sqt, &bqt, 30_000_000) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(sqt.observed == obs_t0 && sqt.deadline == due_t0);
assert!(decode_report_stream(&mut sqt, &bqt, 30_000_000) == ti_key(KEY_ESCAPE, 0));
assert!(decode_report_stream(&mut sqt, &bqt, 30_000_000) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
let mut scqt = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 40, 12);
scqt.keys_from_start();
assert!(scqt.read_event_at(b"\x1b[97;1;104:105u\x1b", 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
let sc_due0 = scqt.esc_due;
assert_eq!(sc_due0, 10 + ESC_TIMEOUT_NS);
scqt.keys_from_start();
scqt.fresh_report = true;
assert!(scqt.read_event_at(b"\x1b[=48;24;80;0;0t", 30_000_000) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert_eq!(scqt.esc_due, sc_due0);
assert!(scqt.read_event_at(b"", 30_000_000) == ti_key(KEY_ESCAPE, 0));
assert!(scqt.read_event_at(b"", 30_000_000) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
// 4. Overdue promotable string prefix (ESC ] 1) behind 1 or 2 queued Kitty scalars promotes and expires
//    rather than swallowing a newly appended key 'Z' into a fresh UnknownOsc (InputStream & Screen).
let t_exp = 10 + ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS + 1;
let mut sp1 = input_stream();
let mut bp1 = Bytes::with_capacity(64);
rt::push_bytes(&mut bp1, "\u{1b}[97;1;104:105u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sp1, &bp1, 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_byte(&mut bp1, b'Z');
assert!(decode_stream(&mut sp1, &bp1, t_exp) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sp1, &bp1, t_exp) == ti_typed(b'Z' as u32, 0));
let mut sp2 = input_stream();
let mut bp2 = Bytes::with_capacity(64);
rt::push_bytes(&mut bp2, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sp2, &bp2, 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_byte(&mut bp2, b'Z');
assert!(decode_stream(&mut sp2, &bp2, t_exp) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sp2, &bp2, t_exp) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sp2, &bp2, t_exp) == ti_typed(b'Z' as u32, 0));
let mut scp = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 40, 12);
scp.keys_from_start();
assert!(scp.read_event_at(b"\x1b[97;1;104:105:106u\x1b]1", 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
scp.keys_from_start();
assert!(scp.read_event_at(b"Z", t_exp) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(scp.read_event_at(b"", t_exp) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(scp.read_event_at(b"", t_exp) == ti_typed(b'Z' as u32, 0));
// 5. Same overdue promotion for DCS (ESC P 1) across 1 and 2 queued scalars.
let mut sd1 = input_stream();
let mut bd1 = Bytes::with_capacity(64);
rt::push_bytes(&mut bd1, "\u{1b}[97;1;104:105u\u{1b}P1".as_bytes());
assert!(decode_stream(&mut sd1, &bd1, 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_byte(&mut bd1, b'Z');
assert!(decode_stream(&mut sd1, &bd1, t_exp) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sd1, &bd1, t_exp) == ti_typed(b'Z' as u32, 0));
let mut sd2 = input_stream();
let mut bd2 = Bytes::with_capacity(64);
rt::push_bytes(&mut bd2, "\u{1b}[97;1;104:105:106u\u{1b}P1".as_bytes());
assert!(decode_stream(&mut sd2, &bd2, 10) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_byte(&mut bd2, b'Z');
assert!(decode_stream(&mut sd2, &bd2, t_exp) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sd2, &bd2, t_exp) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sd2, &bd2, t_exp) == ti_typed(b'Z' as u32, 0));
// 6. Mid-window bytes (100 ms, before 275 ms expiry) arriving during queued Kitty drain are
//    scanned as string payload so expiry at 280 ms discards them (OSC & DCS, including embedded ESC[200~).
let t_mid: u64 = 100_000_000;
let t_late: u64 = 280_000_000;
let mut sm_osc = input_stream();
let mut bm_osc = Bytes::with_capacity(64);
rt::push_bytes(&mut bm_osc, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sm_osc, &bm_osc, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bm_osc, "q\u{1b}[200~".as_bytes());
assert!(decode_stream(&mut sm_osc, &bm_osc, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
rt::push_byte(&mut bm_osc, b'Z');
assert!(decode_stream(&mut sm_osc, &bm_osc, t_late) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sm_osc, &bm_osc, t_late) == ti_typed(b'Z' as u32, 0));
let mut sm_dcs = input_stream();
let mut bm_dcs = Bytes::with_capacity(64);
rt::push_bytes(&mut bm_dcs, "\u{1b}[97;1;104:105:106u\u{1b}P1".as_bytes());
assert!(decode_stream(&mut sm_dcs, &bm_dcs, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bm_dcs, "q\u{1b}[200~".as_bytes());
assert!(decode_stream(&mut sm_dcs, &bm_dcs, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
rt::push_byte(&mut bm_dcs, b'Z');
assert!(decode_stream(&mut sm_dcs, &bm_dcs, t_late) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sm_dcs, &bm_dcs, t_late) == ti_typed(b'Z' as u32, 0));
// 7. Completed reply (BEL, ST, or ETX with saved ESC) arriving mid-window during queued drain is
//    NOT expired at t_late and never leaks its terminator as a phantom key (including under trusted resize).
let mut sm_bel = input_stream();
let mut bm_bel = Bytes::with_capacity(64);
rt::push_bytes(&mut bm_bel, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sm_bel, &bm_bel, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bm_bel, "x\u{07}".as_bytes());
assert!(decode_stream(&mut sm_bel, &bm_bel, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sm_bel, &bm_bel, t_late) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(matches!(decode_stream(&mut sm_bel, &bm_bel, t_late), Event::Unknown(_)) && sm_bel.cursor.last_raw_protocol == Some(RawProtocol::Osc));
assert!(decode_stream(&mut sm_bel, &bm_bel, t_late) == Event::None);
let mut sm_st = input_stream();
let mut bm_st = Bytes::with_capacity(64);
rt::push_bytes(&mut bm_st, "\u{1b}[97;1;104:105:106u\u{1b}P1".as_bytes());
assert!(decode_stream(&mut sm_st, &bm_st, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bm_st, "x\u{1b}\\".as_bytes());
assert!(decode_stream(&mut sm_st, &bm_st, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sm_st, &bm_st, t_late) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(matches!(decode_stream(&mut sm_st, &bm_st, t_late), Event::Unknown(_)) && sm_st.cursor.last_raw_protocol == Some(RawProtocol::Dcs));
assert!(decode_stream(&mut sm_st, &bm_st, t_late) == Event::None);
let mut sm_etx = input_stream();
let mut bm_etx = Bytes::with_capacity(64);
rt::push_bytes(&mut bm_etx, "\u{1b}[97;1;104:105:106u\u{1b}\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sm_etx, &bm_etx, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bm_etx, "1;x\u{03}A".as_bytes());
assert!(decode_stream(&mut sm_etx, &bm_etx, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sm_etx, &bm_etx, t_late) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sm_etx, &bm_etx, t_late) == ti_typed(b'c' as u32, MOD_CTRL));
assert!(decode_stream(&mut sm_etx, &bm_etx, t_late) == ti_typed(b'A' as u32, MOD_ALT));
// Trusted host resize arriving after a completed reply during queued drain delivers reply before Resize.
let mut sm_tr = input_stream();
let mut bm_tr = Bytes::with_capacity(96);
rt::push_bytes(&mut bm_tr, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sm_tr, &bm_tr, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bm_tr, "x\u{07}".as_bytes());
assert!(decode_stream(&mut sm_tr, &bm_tr, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
rt::push_bytes(&mut bm_tr, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert!(decode_report_stream(&mut sm_tr, &bm_tr, t_mid + 10) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(matches!(decode_report_stream(&mut sm_tr, &bm_tr, t_mid + 10), Event::Unknown(_)) && sm_tr.cursor.last_raw_protocol == Some(RawProtocol::Osc));
assert!(decode_report_stream(&mut sm_tr, &bm_tr, t_mid + 10) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
// 8. Newly committed OSC / DCS string arriving at t=10ms (before ESC timeout) anchors its 250ms
//    deadline at 10ms so expiry at 280ms discards the string and preserves newly appended 'Z'.
let t_early: u64 = 10_000_000;
let mut sc_osc = input_stream();
let mut bc_osc = Bytes::with_capacity(64);
rt::push_bytes(&mut bc_osc, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sc_osc, &bc_osc, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bc_osc, "1;x".as_bytes());
assert!(decode_stream(&mut sc_osc, &bc_osc, t_early) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert_eq!(sc_osc.deadline, t_early + REPLY_TIMEOUT_NS);
rt::push_byte(&mut bc_osc, b'Z');
assert!(decode_stream(&mut sc_osc, &bc_osc, t_late) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sc_osc, &bc_osc, t_late) == ti_typed(b'Z' as u32, 0));
let mut sc_dcs = input_stream();
let mut bc_dcs = Bytes::with_capacity(64);
rt::push_bytes(&mut bc_dcs, "\u{1b}[97;1;104:105:106u\u{1b}P1".as_bytes());
assert!(decode_stream(&mut sc_dcs, &bc_dcs, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut bc_dcs, "+r00".as_bytes());
assert!(decode_stream(&mut sc_dcs, &bc_dcs, t_early) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert_eq!(sc_dcs.deadline, t_early + REPLY_TIMEOUT_NS);
rt::push_byte(&mut bc_dcs, b'Z');
assert!(decode_stream(&mut sc_dcs, &bc_dcs, t_late) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sc_dcs, &bc_dcs, t_late) == ti_typed(b'Z' as u32, 0));
// 9. Speculative string scanner counts 129-byte ESC+x overflow identically to ti_string.
let mut s_ov = input_stream();
let mut b_ov = Bytes::with_capacity(200);
rt::push_bytes(&mut b_ov, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut s_ov, &b_ov, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
for _i in 0u64..124 {
rt::push_byte(&mut b_ov, b'a');
}
rt::push_bytes(&mut b_ov, "\u{1b}x".as_bytes());
assert!(decode_stream(&mut s_ov, &b_ov, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(s_ov.cursor.overflow && s_ov.cursor.discarded_count == 1);
// 10. Committed trailing OSC / DCS in the SAME initial read as a multi-scalar Kitty key anchors its
//     250ms deadline immediately so expiry at 280ms does not swallow a later paste opener or key.
let mut s_same_osc = input_stream();
let mut b_same_osc = Bytes::with_capacity(64);
rt::push_bytes(&mut b_same_osc, "\u{1b}[97;1;104:105u\u{1b}]11;x".as_bytes());
assert!(decode_stream(&mut s_same_osc, &b_same_osc, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert_eq!(s_same_osc.deadline, REPLY_TIMEOUT_NS);
rt::push_bytes(&mut b_same_osc, "\u{1b}[200~hi\u{1b}[201~".as_bytes());
assert!(decode_stream(&mut s_same_osc, &b_same_osc, t_late) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert_paste(decode_stream(&mut s_same_osc, &b_same_osc, t_late), &b_same_osc, b"hi");
let mut s_same_dcs = input_stream();
let mut b_same_dcs = Bytes::with_capacity(64);
rt::push_bytes(&mut b_same_dcs, "\u{1b}[97;1;104:105u\u{1b}P1+r00".as_bytes());
assert!(decode_stream(&mut s_same_dcs, &b_same_dcs, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
assert_eq!(s_same_dcs.deadline, REPLY_TIMEOUT_NS);
rt::push_byte(&mut b_same_dcs, b'Z');
assert!(decode_stream(&mut s_same_dcs, &b_same_dcs, t_late) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut s_same_dcs, &b_same_dcs, t_late) == ti_typed(b'Z' as u32, 0));
// 11. ResetMode.KeepPendingReply preserves string_ready on buffered BEL/ST across expiry and trusted resize.
let mut sr_bel = input_stream();
let mut br_bel = Bytes::with_capacity(64);
rt::push_bytes(&mut br_bel, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sr_bel, &br_bel, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut br_bel, "x\u{07}".as_bytes());
assert!(decode_stream(&mut sr_bel, &br_bel, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
sr_bel.reset(ResetMode::KeepPendingReply);
assert!(matches!(decode_stream(&mut sr_bel, &br_bel, t_late), Event::Unknown(_)) && sr_bel.cursor.last_raw_protocol == Some(RawProtocol::Osc));
assert!(decode_stream(&mut sr_bel, &br_bel, t_late) == Event::None);
let mut sr_st = input_stream();
let mut br_st = Bytes::with_capacity(96);
rt::push_bytes(&mut br_st, "\u{1b}[97;1;104:105:106u\u{1b}P1".as_bytes());
assert!(decode_stream(&mut sr_st, &br_st, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut br_st, "x\u{1b}\\".as_bytes());
assert!(decode_stream(&mut sr_st, &br_st, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
sr_st.reset(ResetMode::KeepPendingReply);
rt::push_bytes(&mut br_st, "\u{1b}[=48;24;80;0;0t".as_bytes());
assert!(matches!(decode_report_stream(&mut sr_st, &br_st, t_mid + 10), Event::Unknown(_)) && sr_st.cursor.last_raw_protocol == Some(RawProtocol::Dcs));
assert!(decode_report_stream(&mut sr_st, &br_st, t_mid + 10) == (Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: false }));
// 12. Dropping buffered bytes clears a stale string_ready latch in ti_clamp so expiry recovers cleanly.
let mut sr_drop = input_stream();
let mut br_drop = Bytes::with_capacity(64);
rt::push_bytes(&mut br_drop, "\u{1b}[97;1;104:105:106u\u{1b}]1".as_bytes());
assert!(decode_stream(&mut sr_drop, &br_drop, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut br_drop, "x\u{07}".as_bytes());
assert!(decode_stream(&mut sr_drop, &br_drop, t_mid) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut sr_drop, &br_drop, t_mid) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(sr_drop.cursor.string_ready);
// Caller drops buffer without reset; decoding past the deadline clamps, expires, and decodes 'Z'.
assert!(next_event_at(b"Z", &mut sr_drop.cursor, false, t_late) == Event::None);
assert!(!sr_drop.cursor.string_ready && matches!(sr_drop.cursor.mode, InputMode::Key));
sr_drop.cursor.at = 0;
assert!(next_event_at(b"Z", &mut sr_drop.cursor, false, t_late) == ti_typed(b'Z' as u32, 0));
// 13. Consecutive expiring OSC strings across multiple queued Kitty text reads both expire on schedule.
let mut s_ce = input_stream();
let mut b_ce = Bytes::with_capacity(64);
rt::push_bytes(&mut b_ce, "\u{1b}[97;1;104:105:106u\u{1b}]11;x".as_bytes());
assert!(decode_stream(&mut s_ce, &b_ce, 0) == (Event::Key { code: 104, mods: 0, kind: KEY_PRESS, key: 97, us_key: None }));
rt::push_bytes(&mut b_ce, "\u{1b}]11;y".as_bytes());
assert!(decode_stream(&mut s_ce, &b_ce, 280_000_000) == (Event::Key { code: 105, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert_eq!(s_ce.deadline, 280_000_000 + REPLY_TIMEOUT_NS);
rt::push_byte(&mut b_ce, b'Z');
assert!(decode_stream(&mut s_ce, &b_ce, 560_000_000) == (Event::Key { code: 106, mods: 0, kind: KEY_PRESS, key: 0, us_key: None }));
assert!(decode_stream(&mut s_ce, &b_ce, 560_000_000) == ti_typed(b'Z' as u32, 0));
Ok(())
});
}

#[test]
fn terminal_reply_framing_owns_payloads_validates_xtgettcap_tc_and_counts_etx_overflow() {
rt::testing::check(|| {
assert!(unknown_then_key("\u{1b}P1+r4d73=2570312573\u{1b}\\"));
assert!(unknown_then_key("\u{1b}P1+r4D73=2570312573\u{1b}\\"));
assert!(unknown_then_key("\u{1b}Pforeign\u{1b}\\"));
assert!(unknown_then_key("\u{1b}]99;i=opentui-notifications:p=?;p=title,body\u{1b}\\"));
assert!(unknown_then_key("\u{1b}]1337;Capabilities=T2NoH\u{1b}\\"));
assert!(unknown_then_key("\u{1b}]7501;?\u{1b}\\"));
assert!(unknown_then_key("\u{1b}_Gi=31337;OK\u{1b}\\"));
let tc_ok = decode_all(b"\x1bP1+r5463=382f382f38\x1b\\");
assert!(tc_ok.len() == 1 && tc_ok[0] == Event::Truecolor);
let tc_empty = decode_all(b"\x1bP1+r5463\x1b\\");
assert!(tc_empty.len() == 1 && tc_empty[0] == Event::Truecolor);
let tc_eq_empty = decode_all(b"\x1bP1+r5463=\x1b\\");
assert!(tc_eq_empty.len() == 1 && matches!(tc_eq_empty[0], Event::Unknown(_)));
let tc_bad = decode_all(b"\x1bP1+r5463=nothex\x1b\\");
assert!(tc_bad.len() == 1 && matches!(tc_bad[0], Event::Unknown(_)));
let tc_odd = decode_all(b"\x1bP1+r5463=F\x1b\\");
assert!(tc_odd.len() == 1 && matches!(tc_odd[0], Event::Unknown(_)));
// EOF-truncated CSI emits Unknown; unterminated OSC enters String and expires at REPLY_TIMEOUT_NS.
let eof_csi = decode_all(b"\x1b[27;5;");
assert!(eof_csi.len() == 1 && matches!(eof_csi[0], Event::Unknown(_)));
let mut d_osc_eof = decoder();
assert!(next_event_at(b"\x1b]52;c", &mut d_osc_eof, true, 10) == Event::None);
assert!(matches!(d_osc_eof.mode, InputMode::String { .. }));
decoder_expire(&mut d_osc_eof, 10 + REPLY_TIMEOUT_NS);
assert!(matches!(d_osc_eof.mode, InputMode::Key));
// >128-byte OSC aborted by ETX counts as overflow identically in one read or split before ETX.
let mut short_etx = Bytes::with_capacity(32);
rt::push_bytes(&mut short_etx, "\u{1b}]11;abc\u{03}".as_bytes());
let mut d_se = decoder();
assert!(next_event(&short_etx, &mut d_se, true) == ti_typed(b'c' as u32, MOD_CTRL));
assert_eq!(d_se.discarded_count, 0);
let mut big_one = Bytes::with_capacity(160);
rt::push_bytes(&mut big_one, "\u{1b}]11;".as_bytes());
for _i in 0u64..135 {
rt::push_byte(&mut big_one, b'a');
}
rt::push_byte(&mut big_one, 3);
let mut d_bo = decoder();
assert!(next_event(&big_one, &mut d_bo, true) == ti_typed(b'c' as u32, MOD_CTRL));
assert_eq!(d_bo.discarded_count, 1);
let mut big_sp = Bytes::with_capacity(160);
rt::push_bytes(&mut big_sp, "\u{1b}]11;".as_bytes());
for _i in 0u64..135 {
rt::push_byte(&mut big_sp, b'a');
}
let mut d_bs = decoder();
assert!(next_event_at(&big_sp, &mut d_bs, false, 0) == Event::None);
rt::push_byte(&mut big_sp, 3);
assert!(next_event_at(&big_sp, &mut d_bs, false, 0) == ti_typed(b'c' as u32, MOD_CTRL));
assert_eq!(d_bs.discarded_count, 1);
Ok(())
});
}

#[test]
fn decoder_needs_compact_ti_span_max_boundaries_resumed_clearing_and_deferred_etx_deadline() {
rt::testing::check(|| {
let mut d = decoder();
assert!(!d.needs_compact());
d.at = TI_SPAN_MAX - TI_CSI_MAX;
assert!(!d.needs_compact());
d.at = TI_SPAN_MAX - TI_CSI_MAX + 1;
assert!(d.needs_compact());
// Non-Key modes allow up to TI_SPAN_MAX before requiring compaction.
d.mode = InputMode::Paste { body: TI_SPAN_MAX, deadline: 0, seen: TI_SPAN_MAX };
d.at = TI_SPAN_MAX;
assert!(!d.needs_compact());
d.at = TI_SPAN_MAX + 1;
assert!(d.needs_compact());
// Held paste segment resume offset past TI_SPAN_MAX also requires compaction.
d.at = 0;
d.paste_seg_n = 1;
d.paste_resume_at = TI_SPAN_MAX;
assert!(!d.needs_compact());
d.paste_resume_at = TI_SPAN_MAX + 1;
assert!(d.needs_compact());
// Clamping to a short buffer clears out-of-range offsets before needs_compact; blocked report_needs_compact clears resumed on early None.
let mut s = input_stream();
s.cursor.at = TI_SPAN_MAX + 10;
s.cursor.resumed = true;
assert!(decode(&mut s, b"A", 0) == Event::None);
assert!(!s.cursor.resumed && s.cursor.at == 1);
let mut s_nc = input_stream();
s_nc.cursor.report_needs_compact = true;
s_nc.observed = TI_SPAN_MAX + 1;
s_nc.cursor.resumed = true;
assert!(decode(&mut s_nc, b"A", 0) == Event::None);
assert!(!s_nc.cursor.resumed && s_nc.cursor.needs_compact() && s_nc.cursor.at == 0);
// ti_string_etx past TI_SPAN_MAX clears string_ready (so expiry remains active) AND delivers Ctrl+C
// independently of any saved ESC prefix even if the string expires before retry.
let mut d_etx = decoder();
d_etx.saved[0] = 27;
d_etx.saved_len = 1;
d_etx.string_ready = true;
d_etx.mode = InputMode::String { kind: ReplyKind::UnknownOsc, deadline: 100 + REPLY_TIMEOUT_NS };
assert!(ti_string_etx(&mut d_etx, 0, TI_SPAN_MAX + 1) == Event::None);
assert!(!d_etx.string_ready);
match d_etx.mode {
InputMode::String { kind: _, deadline } => { assert_eq!(deadline, 100 + REPLY_TIMEOUT_NS); },
_ => { assert!(false); },
}
assert!(d_etx.at == TI_SPAN_MAX + 1 && d_etx.scan == TI_SPAN_MAX + 1 && d_etx.discarded_count == 1);
assert!(d_etx.needs_compact());
// Simulate compaction to offset 0 followed by retry past the original deadline.
d_etx.at = 0;
d_etx.scan = 0;
assert!(next_event_at(b"\x03A", &mut d_etx, false, 100 + REPLY_TIMEOUT_NS) == ti_typed(b'c' as u32, MOD_CTRL));
assert!(d_etx.last_span == span_of(0, 1) && d_etx.last_raw_protocol == None);
assert!(next_event_at(b"\x03A", &mut d_etx, false, 100 + REPLY_TIMEOUT_NS) == ti_typed(b'A' as u32, MOD_ALT));
// Blocked report boundary sets report_needs_compact and exposes it via needs_compact().
let mut d_rep = decoder();
d_rep.report_needs_compact = true;
assert!(d_rep.needs_compact());
let mut b_rep = Bytes::with_capacity(8);
decoder_compact(&mut d_rep, &mut b_rep);
assert!(!d_rep.needs_compact());
Ok(())
});
}

pub(crate) fn decode_event_no_alloc(raw: &[u8], d: &mut Decoder) -> Event {
let _budget = AllocBudget::new(0);
next_event_at(raw, d, false, 1)
}

#[test]
fn sgr_mouse_requires_three_non_empty_decimal_fields_and_clamps_negative_coordinates() {
rt::testing::check(|| {
let bad: [Str; 25] = [Str::lit("\u{1b}[<M"), Str::lit("\u{1b}[<m"), Str::lit("\u{1b}[<0M"), Str::lit("\u{1b}[<0m"), Str::lit("\u{1b}[<0;1M"), Str::lit("\u{1b}[<0;1m"), Str::lit("\u{1b}[<0;1;2;3M"), Str::lit("\u{1b}[<0;1;2;3m"), Str::lit("\u{1b}[<0;1;1;M"), Str::lit("\u{1b}[<;;M"), Str::lit("\u{1b}[<;1;1M"), Str::lit("\u{1b}[<;1;1m"), Str::lit("\u{1b}[<0;;1M"), Str::lit("\u{1b}[<0;1;M"), Str::lit("\u{1b}[<0:1;1;1M"), Str::lit("\u{1b}[<0:0;1;1M"), Str::lit("\u{1b}[<0;1:0;1M"), Str::lit("\u{1b}[<0;1;1:0M"), Str::lit("\u{1b}[<0;-1:0;1M"), Str::lit("\u{1b}[<-1;5;3M"), Str::lit("\u{1b}[<0;-;1M"), Str::lit("\u{1b}[<0;1;-M"), Str::lit("\u{1b}[<0;--1;1M"), Str::lit("\u{1b}[<0;1;2 M"), Str::lit("\u{1b}[<0;1;2x")];
for raw in bad.iter() {
let bytes = raw.as_bytes();
let want: Event = Event::Unknown(span_of(0, bytes.len() as u64 as u32));
let mut d = decoder();
assert!(decode_event_no_alloc(bytes, &mut d) == want);
assert!(d.last_raw_protocol == Some(RawProtocol::Csi) && d.at == bytes.len() as u64 && d.form.held_buttons == 0);
assert!(next_event_at(bytes, &mut d, true, 1) == Event::None);
let mut ds = decoder();
for n in 1..bytes.len() as u64 {
assert!(decode_event_no_alloc(&bytes[..n as usize], &mut ds) == Event::None);
}
assert!(decode_event_no_alloc(bytes, &mut ds) == want && ds.at == bytes.len() as u64);
}
let mut dt = decoder();
dt.form.held_buttons = 1;
assert!(decode_event_no_alloc(b"\x1b[<0;1mq", &mut dt) == Event::Unknown(span_of(0, 7)));
assert!(dt.form.held_buttons == 1 && decode_event_no_alloc(b"\x1b[<0;1mq", &mut dt) == ti_typed(b'q' as u32, 0));
let good: [(Str, Event); 8] = [(Str::lit("\u{1b}[<0;10;5M"), Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 9, row: 4, mods: 0, sub_x: 128, sub_y: 128 }), (Str::lit("\u{1b}[<0;10;5m"), Event::Mouse { kind: MOUSE_RELEASE, button: 0, col: 9, row: 4, mods: 0, sub_x: 128, sub_y: 128 }), (Str::lit("\u{1b}[<35;7;2M"), Event::Mouse { kind: MOUSE_MOVE, button: 3, col: 6, row: 1, mods: 0, sub_x: 128, sub_y: 128 }), (Str::lit("\u{1b}[<64;3;4M"), Event::Mouse { kind: MOUSE_SCROLL_UP, button: 0, col: 2, row: 3, mods: 0, sub_x: 128, sub_y: 128 }), (Str::lit("\u{1b}[<0;0;0M"), Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }), (Str::lit("\u{1b}[<32;-5;-2M"), Event::Mouse { kind: MOUSE_DRAG, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }), (Str::lit("\u{1b}[<0;-0;-0M"), Event::Mouse { kind: MOUSE_PRESS, button: 0, col: 0, row: 0, mods: 0, sub_x: 128, sub_y: 128 }), (Str::lit("\u{1b}[<0;-1;5m"), Event::Mouse { kind: MOUSE_RELEASE, button: 0, col: 0, row: 4, mods: 0, sub_x: 128, sub_y: 128 })];
for (raw, want) in good.iter() {
let mut d = decoder();
assert!(decode_event_no_alloc(raw.as_bytes(), &mut d) == *want && d.at == raw.len() as u64);
}
let mut dp = decoder();
dp.form = InputForm { pixels: true, w: 10, h: 20, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 };
let px: &[u8] = b"\x1b[<32;-5;-2M\x1b[<0;-1;5m";
assert!(decode_event_no_alloc(px, &mut dp) == (Event::Mouse { kind: MOUSE_DRAG, button: 0, col: 0, row: 0, mods: 0, sub_x: 0, sub_y: 0 }));
assert!(decode_event_no_alloc(px, &mut dp) == (Event::Mouse { kind: MOUSE_RELEASE, button: 0, col: 0, row: 0, mods: 0, sub_x: 0, sub_y: 51 }) && dp.at == px.len() as u64);
Ok(())
});
}
