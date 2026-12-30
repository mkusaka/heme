//! `pkg/terminal/decode_tests.blood`.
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

pub(crate) fn read_escape(d: &mut InputStream, now: u64) -> Event {
decode(d, &mut rt::filled::<u8>(27, 1)[..], now)
}

pub(crate) fn dt_key(code: u32, mods: u8) -> Event {
Event::Key { code, mods, kind: KEY_PRESS, key: code, us_key: None }
}

pub(crate) fn dt_decode(d: &mut InputStream, rx: &Bytes, now: u64) -> Event {
decode(d, rx, now)
}

#[test]
fn intervening_frame_wakes_never_postpone_a_pending_escape() {
rt::testing::check(|| {
let mut d = input_stream();
assert!(matches!(read_escape(&mut d, 100), Event::None));
assert_eq!(d.deadline, 25_000_100);
assert!(matches!(read_escape(&mut d, 20_000_100), Event::None));
assert_eq!(d.deadline, 25_000_100);
assert!(read_escape(&mut d, 25_000_100) == dt_key(KEY_ESCAPE, 0));
assert_eq!(d.deadline, 0);
Ok(())
});
}

#[test]
fn inputstream_wait_deadline_caps_infinite_and_idle_waits_to_pending_escape_and_flushes_at_25_ms() {
rt::testing::check(|| {
let mut d = input_stream();
assert_eq!(d.wait_deadline(0), 0);
assert_eq!(d.wait_deadline(900_000_000), 900_000_000);
let mut rx = Bytes::with_capacity(16);
rt::push_byte(&mut rx, 27);
assert!(matches!(dt_decode(&mut d, &rx, 100), Event::None));
assert_eq!(d.deadline, 100 + ESC_TIMEOUT_NS);
assert_eq!(d.wait_deadline(0), 100 + ESC_TIMEOUT_NS);
assert_eq!(d.wait_deadline(1_000_000_000), 100 + ESC_TIMEOUT_NS);
assert_eq!(d.wait_deadline(10_000_100), 10_000_100);
// Still pending at 20 ms; flushes deterministically at 25 ms with no further input.
assert!(matches!(dt_decode(&mut d, &rx, 20_000_100), Event::None));
assert_eq!(d.wait_deadline(0), 25_000_100);
assert!(dt_decode(&mut d, &rx, 25_000_100) == dt_key(KEY_ESCAPE, 0));
assert!(d.deadline == 0 && d.wait_deadline(0) == 0);
Ok(())
});
}

#[test]
fn inputstream_split_csi_ss3_and_alt_arriving_within_20_ms_decode_whole_without_splitting() {
rt::testing::check(|| {
// One-read CSI decodes immediately with zero deadline.
let mut s0 = input_stream();
let mut b0 = Bytes::with_capacity(16);
rt::push_bytes(&mut b0, "\u{1b}[A".as_bytes());
assert!(dt_decode(&mut s0, &b0, 100) == dt_key(KEY_UP, 0));
assert_eq!(s0.deadline, 0);
// Split CSI: ESC at t=100, "[A" at t=20_000_100 (20 ms later).
let mut s1 = input_stream();
let mut b1 = Bytes::with_capacity(16);
rt::push_byte(&mut b1, 27);
assert!(matches!(dt_decode(&mut s1, &b1, 100), Event::None));
assert_eq!(s1.wait_deadline(0), 25_000_100);
rt::push_bytes(&mut b1, "[A".as_bytes());
assert!(dt_decode(&mut s1, &b1, 20_000_100) == dt_key(KEY_UP, 0));
assert_eq!(s1.deadline, 0);
assert!(matches!(dt_decode(&mut s1, &b1, 20_000_100), Event::None));
// Three-chunk split CSI: ESC -> '[' -> 'B' within 20 ms.
let mut s2 = input_stream();
let mut b2 = Bytes::with_capacity(16);
rt::push_byte(&mut b2, 27);
assert!(matches!(dt_decode(&mut s2, &b2, 100), Event::None));
rt::push_byte(&mut b2, b'[');
assert!(matches!(dt_decode(&mut s2, &b2, 10_000_100), Event::None));
rt::push_byte(&mut b2, b'B');
assert!(dt_decode(&mut s2, &b2, 20_000_100) == dt_key(KEY_DOWN, 0));
assert_eq!(s2.deadline, 0);
// Split SS3: ESC -> 'O' -> 'P' (F1).
let mut s3 = input_stream();
let mut b3 = Bytes::with_capacity(16);
rt::push_byte(&mut b3, 27);
assert!(matches!(dt_decode(&mut s3, &b3, 100), Event::None));
rt::push_byte(&mut b3, b'O');
assert!(matches!(dt_decode(&mut s3, &b3, 10_000_100), Event::None));
rt::push_byte(&mut b3, b'P');
assert!(dt_decode(&mut s3, &b3, 20_000_100) == dt_key(KEY_F1, 0));
assert_eq!(s3.deadline, 0);
// Split Alt: ESC at t=100, 'x' at t=20_000_100.
let mut s4 = input_stream();
let mut b4 = Bytes::with_capacity(16);
rt::push_byte(&mut b4, 27);
assert!(matches!(dt_decode(&mut s4, &b4, 100), Event::None));
rt::push_byte(&mut b4, b'x');
assert!(dt_decode(&mut s4, &b4, 20_000_100) == dt_key(b'x' as u32, MOD_ALT));
assert_eq!(s4.deadline, 0);
Ok(())
});
}

#[test]
fn inputstream_key_plus_trailing_esc_and_expired_prefix_plus_trailing_esc_both_arm_deadline() {
rt::testing::check(|| {
// "a" + lone ESC in one read: returning 'a' immediately arms the ESC deadline and survives compact_input.
let mut s1 = input_stream();
let mut b1 = Bytes::with_capacity(16);
rt::push_bytes(&mut b1, "a\u{1b}".as_bytes());
assert!(dt_decode(&mut s1, &b1, 100) == dt_key(b'a' as u32, 0));
assert_eq!(s1.wait_deadline(0), 25_000_100);
assert!(matches!(dt_decode(&mut s1, &b1, 100), Event::None));
compact_input(&mut s1, &mut b1);
assert!(b1.len() == 1 && s1.wait_deadline(0) == 25_000_100);
assert!(dt_decode(&mut s1, &b1, 25_000_100) == dt_key(KEY_ESCAPE, 0));
assert_eq!(s1.deadline, 0);
// Interrupted incomplete CSI followed by lone ESC: expiring the prefix still arms a deadline for the trailing ESC.
let mut s2 = input_stream();
let mut b2 = Bytes::with_capacity(16);
rt::push_bytes(&mut b2, "\u{1b}[\u{1b}".as_bytes());
assert!(matches!(dt_decode(&mut s2, &b2, 100), Event::None));
assert_eq!(s2.wait_deadline(0), 25_000_100);
assert!(matches!(dt_decode(&mut s2, &b2, 25_000_100), Event::Unknown(_)));
assert_eq!(s2.wait_deadline(0), 50_000_100);
assert!(matches!(dt_decode(&mut s2, &b2, 45_000_100), Event::None));
assert!(dt_decode(&mut s2, &b2, 50_000_100) == dt_key(KEY_ESCAPE, 0));
assert_eq!(s2.deadline, 0);
Ok(())
});
}

pub(crate) fn decode_csi_r_no_alloc(raw: &[u8], d: &mut Decoder) -> Event {
let _budget = AllocBudget::new(0);
next_event(raw, d, false)
}

#[test]
fn bare_and_single_field_csi_r_decode_as_f3_when_expect_cpr_is_set() {
rt::testing::check(|| {
let cases: [(Str, Option<u8>, bool); 11] = [(Str::lit("\u{1b}[R"), Some(0), false), (Str::lit("\u{1b}[1R"), Some(0), false), (Str::lit("\u{1b}[5R"), Some(MOD_CTRL), false), (Str::lit("\u{1b}[256R"), Some(MOD_BASE_MASK as u8), false), (Str::lit("\u{1b}[257R"), None, false), (Str::lit("\u{1b}[;R"), None, false), (Str::lit("\u{1b}[1;1R"), None, true), (Str::lit("\u{1b}[1;2R"), Some(MOD_SHIFT), true), (Str::lit("\u{1b}[1;256R"), Some(MOD_BASE_MASK as u8), true), (Str::lit("\u{1b}[1;257R"), None, true), (Str::lit("\u{1b}[12;34R"), None, true)];
for (seq, f3_mods, is_cpr) in cases.iter() {
let raw = seq.as_bytes();
for mode in 0u64..4 {
let mut d = decoder();
d.form = InputForm { expect_cpr: (mode & 1) != 0, kitty_active: (mode & 2) != 0, pixels: false, w: 0, h: 0, us_keys: false, held_buttons: 0 };
let mut ds = d;
for n in 1..raw.len() as u64 {
assert!(matches!(decode_csi_r_no_alloc(&raw[..n as usize], &mut ds), Event::None) && ds.at == 0);
}
let ev = decode_csi_r_no_alloc(raw, &mut d);
assert!(decode_csi_r_no_alloc(raw, &mut ds) == ev && ds.last_is_cpr == d.last_is_cpr);
let as_f3 = !d.form.kitty_active && !(*is_cpr && d.form.expect_cpr);
let want_cpr = *is_cpr && (!as_f3 || matches!(*f3_mods, None));
if as_f3 && let Some(mods) = *f3_mods {
assert!(ev == dt_key(KEY_F1 + 2, mods));
} else {
assert!(matches!(ev, Event::Unknown(_)));
}
assert!(d.at == raw.len() as u64 && d.last_is_cpr == want_cpr && d.last_raw_protocol == Some(RawProtocol::Csi));
}
}
// Interrupted CSI 1;2R reassembles past ti_lead and must stay CPR while expect_cpr is set.
let mut di = decoder();
di.form.expect_cpr = true;
let intr: &[u8] = b"\x1b[1;\x1b]11;rgb:f/f/f\x072R";
assert!(decode_csi_r_no_alloc(intr, &mut di) == (Event::Background { light: true, rgb: Some(0xffffff) }));
assert!(matches!(decode_csi_r_no_alloc(intr, &mut di), Event::Unknown(_)) && di.last_is_cpr && di.at == intr.len() as u64);
Ok(())
});
}

#[test]
fn split_parameterized_csi_holds_for_anchored_reply_timeout_and_cuts_non_key_finals() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let hold: u64 = REPLY_TIMEOUT_NS;
let mouse = ti_mouse(0, 10, 5, false, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, Event::None);
let cases: [(Str, u64, Event); 6] = [(Str::lit("\u{1b}[1;5A"), 5, dt_key(KEY_UP, MOD_CTRL)), (Str::lit("\u{1b}[200~hi\u{1b}[201~"), 4, Event::Paste(ti_span(6, 8))), (Str::lit("\u{1b}[<0;10;5M"), 7, mouse), (Str::lit("\u{1b}[97;5u"), 6, ti_typed(b'a' as u32, MOD_CTRL)), (Str::lit("\u{1b}[?1u"), 4, Event::KittyFlags(1)), (Str::lit("\u{1b}[12;34R"), 6, Event::Unknown(ti_span(0, 8)))];
for (seq, cut, want) in cases.iter() {
let raw = seq.as_bytes();
for &gap in [30 * ms, 200 * ms].iter() {
let mut s = input_stream();
s.cursor.form.expect_cpr = raw[raw.len() - 1] == b'R';
assert!(matches!(decode_no_alloc(&mut s, &raw[..*cut as usize], 0), Event::None));
assert_eq!(s.deadline, hold);
assert!(matches!(decode_no_alloc(&mut s, &raw[..*cut as usize], gap), Event::None));
assert_eq!(s.deadline, hold);
assert!(decode_no_alloc(&mut s, raw, gap) == *want);
assert_eq!(s.deadline, 0);
if s.cursor.form.expect_cpr {
assert!(s.cursor.last_is_cpr);
}
}
}
for &seq in ["\u{1b}[118;5a", "\u{1b}[118;5A", "\u{1b}[118;5 "].iter() {
let raw = seq.as_bytes();
let mut sc = input_stream();
assert!(matches!(decode_no_alloc(&mut sc, &raw[..7], 0), Event::None));
assert!(decode_no_alloc(&mut sc, raw, 30 * ms) == Event::Unknown(ti_span(0, 7)));
assert!(decode_no_alloc(&mut sc, raw, 30 * ms) == ti_typed(raw[7] as u32, 0));
assert_eq!(sc.deadline, 0);
}
for &seq in ["\u{1b}", "\u{1b}[", "\u{1b}]", "\u{1b}O", "\u{1b}[M", "\u{1b}[["].iter() {
let raw = seq.as_bytes();
let mut st = input_stream();
assert!(matches!(decode_no_alloc(&mut st, raw, 0), Event::None));
assert_eq!(st.deadline, ESC_TIMEOUT_NS);
assert!(!matches!(decode_no_alloc(&mut st, raw, ESC_TIMEOUT_NS), Event::None));
assert_eq!(st.deadline, 0);
}
let mut slow = input_stream();
let slow_raw: &[u8] = b"\x1b[1;5;";
for &(n, at) in [(3u64, 0u64), (4, 100 * ms), (5, 200 * ms), (6, 249 * ms)].iter() {
assert!(matches!(decode_no_alloc(&mut slow, &slow_raw[..n as usize], at), Event::None));
assert_eq!(slow.deadline, hold);
}
let mut early = input_stream();
assert!(matches!(decode_no_alloc(&mut early, b"\x1b[1;5", 0), Event::None));
assert_eq!(early.deadline, hold);
assert!(decode_no_alloc(&mut early, b"\x1b[1;5a", 10 * ms) == dt_key(KEY_UP, MOD_CTRL | MOD_SHIFT));
assert_eq!(early.deadline, 0);
assert!(decode_no_alloc(&mut slow, slow_raw, hold) == Event::Unknown(ti_span(0, 6)));
assert_eq!(slow.deadline, 0);
let mut drip = input_stream();
let drip_raw: &[u8] = b"\x1b[<0000000000000";
for k in 0u64..14 {
assert!(matches!(decode_no_alloc(&mut drip, &drip_raw[..(3 + k) as usize], k * 19 * ms), Event::None));
}
assert_eq!(drip.deadline, hold);
assert!(decode_no_alloc(&mut drip, drip_raw, hold) == Event::Unknown(ti_span(0, 16)));
assert_eq!(drip.deadline, 0);
let mut sgr = input_stream();
assert!(matches!(decode_no_alloc(&mut sgr, b"\x1b[<0;1;2", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut sgr, b"\x1b[<0;1;2", ESC_TIMEOUT_NS), Event::None));
assert!(decode_no_alloc(&mut sgr, b"\x1b[<0;1;2;3", 30 * ms) == Event::Unknown(ti_span(0, 8)));
assert!(decode_no_alloc(&mut sgr, b"\x1b[<0;1;2;3", 30 * ms) == ti_typed(b';' as u32, 0));
assert!(decode_no_alloc(&mut sgr, b"\x1b[<0;1;2;3", 30 * ms) == ti_typed(b'3' as u32, 0));
assert_eq!(sgr.deadline, 0);
let mut late = input_stream();
assert!(matches!(decode_no_alloc(&mut late, b"\x1b[1;5", 0), Event::None));
assert!(decode_no_alloc(&mut late, b"\x1b[1;5A", 300 * ms) == dt_key(KEY_UP, MOD_CTRL));
let mut split = input_stream();
assert!(matches!(decode_no_alloc(&mut split, b"\x1b[1", 0), Event::None));
assert!(decode_no_alloc(&mut split, b"\x1b[1\x1b[?1u", 240 * ms) == Event::KittyFlags(1));
assert_eq!(split.deadline, hold);
assert!(decode_no_alloc(&mut split, b"\x1b[1\x1b[?1u", hold) == Event::Unknown(ti_span(8, 8)));
assert_eq!(split.deadline, 0);
let mut trail = input_stream();
assert!(matches!(decode_no_alloc(&mut trail, b"\x1b[1;5", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut trail, b"\x1b[1;5\x1b]1", 249 * ms), Event::None));
assert_eq!(trail.deadline, 249 * ms + ESC_TIMEOUT_NS);
assert!(matches!(decode_no_alloc(&mut trail, b"\x1b[1;5\x1b]1", hold), Event::None));
// Dripping bytes into a trailing 3+ byte CSI ?/= reply cannot slide a held prefix past hold.
let mut drip_csi = input_stream();
assert!(matches!(decode_no_alloc(&mut drip_csi, b"\x1b[1;5", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut drip_csi, b"\x1b[1;5\x1b[?", 240 * ms), Event::None));
assert_eq!(drip_csi.deadline, hold);
assert!(matches!(decode_no_alloc(&mut drip_csi, b"\x1b[1;5\x1b[?1", 245 * ms), Event::None));
assert_eq!(drip_csi.deadline, hold);
assert!(decode_no_alloc(&mut drip_csi, b"\x1b[1;5\x1b[?12", hold) == Event::Unknown(ti_span(0, 5)));
assert!(matches!(decode_no_alloc(&mut drip_csi, b"\x1b[1;5\x1b[?12", hold), Event::None));
assert_eq!(drip_csi.deadline, hold + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut drip_csi, b"\x1b[1;5\x1b[?12u", hold + 10 * ms) == Event::KittyFlags(12));
let mut drip_utf = input_stream();
assert!(matches!(decode_no_alloc(&mut drip_utf, b"\xe2\x82", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut drip_utf, b"\xe2\x82\x1b[?", 240 * ms), Event::None));
assert_eq!(drip_utf.deadline, hold);
assert!(matches!(decode_no_alloc(&mut drip_utf, b"\xe2\x82\x1b[?1", 248 * ms), Event::None));
assert_eq!(drip_utf.deadline, hold);
assert!(decode_no_alloc(&mut drip_utf, b"\xe2\x82\x1b[?1", hold) == Event::Unknown(ti_span(0, 2)));
assert!(matches!(decode_no_alloc(&mut drip_utf, b"\xe2\x82\x1b[?1", hold), Event::None));
assert_eq!(drip_utf.deadline, hold + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut drip_utf, b"\xe2\x82\x1b[?1u", hold + 5 * ms) == Event::KittyFlags(1));
let mut drip_eq = input_stream();
assert!(matches!(decode_no_alloc(&mut drip_eq, b"\x1b\xe2\x82", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut drip_eq, b"\x1b\xe2\x82\x1b[=48;", 240 * ms), Event::None));
assert_eq!(drip_eq.deadline, hold);
assert!(decode_no_alloc(&mut drip_eq, b"\x1b\xe2\x82\x1b[=48;24;", hold) == Event::Unknown(ti_span(0, 3)));
assert!(matches!(decode_no_alloc(&mut drip_eq, b"\x1b\xe2\x82\x1b[=48;24;", hold), Event::None));
assert_eq!(drip_eq.deadline, hold + REPLY_TIMEOUT_NS);
// Saved held prefix (d.saved_len > 0), eight_bit_meta, and expect_cpr before trailing CSI.
let mut drip_saved = input_stream();
assert!(matches!(decode_no_alloc(&mut drip_saved, b"\x1b[1", 0), Event::None));
assert!(decode_no_alloc(&mut drip_saved, b"\x1b[1\x1b[?1u", 10 * ms) == Event::KittyFlags(1));
assert!(matches!(decode_no_alloc(&mut drip_saved, b"\x1b[1\x1b[?1u\x1b[?2", 240 * ms), Event::None));
assert_eq!(drip_saved.deadline, hold);
assert!(decode_no_alloc(&mut drip_saved, b"\x1b[1\x1b[?1u\x1b[?23", hold) == Event::Unknown(ti_span(8, 8)));
assert!(matches!(decode_no_alloc(&mut drip_saved, b"\x1b[1\x1b[?1u\x1b[?23", hold), Event::None));
assert_eq!(drip_saved.deadline, hold + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut drip_saved, b"\x1b[1\x1b[?1u\x1b[?23u", hold + 5 * ms) == Event::KittyFlags(23));
let mut drip_ebm = InputStream::with_options(Options { eight_bit_meta: true, esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(decode_no_alloc(&mut drip_ebm, b"\xe2\x9c", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut drip_ebm, b"\xe2\x9c\x1b[?1", 240 * ms), Event::None));
assert_eq!(drip_ebm.deadline, hold);
assert!(decode_no_alloc(&mut drip_ebm, b"\xe2\x9c\x1b[?1", hold) == ti_typed(b'b' as u32, MOD_ALT));
assert!(decode_no_alloc(&mut drip_ebm, b"\xe2\x9c\x1b[?1", hold) == ti_alt_ascii(0x9c, 0));
assert!(matches!(decode_no_alloc(&mut drip_ebm, b"\xe2\x9c\x1b[?1", hold), Event::None));
assert_eq!(drip_ebm.deadline, hold + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut drip_ebm, b"\xe2\x9c\x1b[?1u", hold + 5 * ms) == Event::KittyFlags(1));
let mut drip_cpr = input_stream();
drip_cpr.cursor.form.expect_cpr = true;
assert!(matches!(decode_no_alloc(&mut drip_cpr, b"\x1b[1;5", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut drip_cpr, b"\x1b[1;5\x1b[1", 240 * ms), Event::None));
assert_eq!(drip_cpr.deadline, hold);
assert!(matches!(decode_no_alloc(&mut drip_cpr, b"\x1b[1;5\x1b[12;", 245 * ms), Event::None));
assert_eq!(drip_cpr.deadline, hold);
assert!(decode_no_alloc(&mut drip_cpr, b"\x1b[1;5\x1b[12;3", hold) == Event::Unknown(ti_span(0, 5)));
assert!(matches!(decode_no_alloc(&mut drip_cpr, b"\x1b[1;5\x1b[12;3", hold), Event::None));
assert_eq!(drip_cpr.deadline, hold + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut drip_cpr, b"\x1b[1;5\x1b[12;3R", hold + 5 * ms) == Event::Unknown(ti_span(5, 12)));
assert!(drip_cpr.cursor.last_is_cpr);
// Fragmented non-CSI OSC/DCS introducers behind held CSI and UTF-8 anchor one grace deadline.
let grace = 249 * ms + ESC_TIMEOUT_NS;
assert!(matches!(decode_no_alloc(&mut trail, b"\x1b[1;5\x1b]11", 260 * ms), Event::None));
assert_eq!(trail.deadline, grace);
assert!(matches!(decode_no_alloc(&mut trail, b"\x1b[1;5\x1b]11;", 270 * ms), Event::None));
assert_eq!(trail.deadline, 270 * ms + REPLY_TIMEOUT_NS);
let mut dcs_csi = input_stream();
let dcs_raw: &[u8] = b"\x1b[1;5\x1bP1+r524";
assert!(matches!(decode_no_alloc(&mut dcs_csi, &dcs_raw[..5], 0), Event::None));
for step in 0u64..5 {
assert!(matches!(decode_no_alloc(&mut dcs_csi, &dcs_raw[..(8 + step) as usize], (249 + step * 5) * ms), Event::None));
assert_eq!(dcs_csi.deadline, grace);
}
assert!(matches!(decode_no_alloc(&mut dcs_csi, dcs_raw, grace), Event::None));
assert_eq!(dcs_csi.deadline, grace + REPLY_TIMEOUT_NS);
let mut osc_utf = input_stream();
assert!(matches!(decode_no_alloc(&mut osc_utf, b"\xe2\x82", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut osc_utf, b"\xe2\x82\x1b", 249 * ms), Event::None));
assert_eq!(osc_utf.deadline, grace);
assert!(matches!(decode_no_alloc(&mut osc_utf, b"\xe2\x82\x1b]", 260 * ms), Event::None));
assert_eq!(osc_utf.deadline, grace);
assert!(matches!(decode_no_alloc(&mut osc_utf, b"\xe2\x82\x1b]1", 270 * ms), Event::None));
assert_eq!(osc_utf.deadline, grace);
assert!(matches!(decode_no_alloc(&mut osc_utf, b"\xe2\x82\x1b]11", grace), Event::None));
assert_eq!(osc_utf.deadline, grace + REPLY_TIMEOUT_NS);
let mut bare_osc = input_stream();
assert!(matches!(decode_no_alloc(&mut bare_osc, b"\xe2\x82", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut bare_osc, b"\xe2\x82\x1b", 249 * ms), Event::None));
assert!(decode_no_alloc(&mut bare_osc, b"\xe2\x82\x1b]", grace) == Event::Unknown(ti_span(0, 1)));
assert!(decode_no_alloc(&mut bare_osc, b"\xe2\x82\x1b]", grace) == Event::Unknown(ti_span(1, 2)));
assert!(matches!(decode_no_alloc(&mut bare_osc, b"\xe2\x82\x1b]", grace), Event::None));
assert_eq!(bare_osc.deadline, grace + ESC_TIMEOUT_NS);
// Unheld short Escape, CSI, SS3, and ESC [[ prefixes keep one short deadline before trailing CSI.
let short_due = 10 * ms + ESC_TIMEOUT_NS;
let short_cases: [(&[u8], u64, Event); 5] = [(&b"\x1b\x1b[?12u"[..], 1, dt_key(KEY_ESCAPE, 0)), (&b"\x1b[\x1b[?12u"[..], 2, dt_key(91, MOD_ALT)), (&b"\x1bO\x1b[?12u"[..], 2, ti_typed(79, MOD_ALT)), (&b"\x1bO1;\x1b[?12u"[..], 4, Event::Unknown(ti_span(0, 4))), (&b"\x1b[[1\x1b[?12u"[..], 4, Event::Unknown(ti_span(0, 4)))];
for &(raw, plen, want) in short_cases.iter() {
let mut s = input_stream();
assert!(matches!(decode_no_alloc(&mut s, &raw[..plen as usize], 0), Event::None));
assert!(matches!(decode_no_alloc(&mut s, &raw[..(plen + 3) as usize], 10 * ms), Event::None));
assert_eq!(s.deadline, short_due);
assert!(matches!(decode_no_alloc(&mut s, &raw[..(plen + 4) as usize], 25 * ms), Event::None));
assert_eq!(s.deadline, short_due);
assert!(decode_no_alloc(&mut s, &raw[..(plen + 5) as usize], short_due) == want);
assert!(matches!(decode_no_alloc(&mut s, &raw[..(plen + 5) as usize], short_due), Event::None));
assert_eq!(s.deadline, short_due + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut s, raw, short_due + 5 * ms) == Event::KittyFlags(12));
}
let mut short_cpr = input_stream();
short_cpr.cursor.form.expect_cpr = true;
assert!(matches!(decode_no_alloc(&mut short_cpr, b"\x1b", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut short_cpr, b"\x1b\x1b[1", 10 * ms), Event::None));
assert!(matches!(decode_no_alloc(&mut short_cpr, b"\x1b\x1b[1;2", 30 * ms), Event::None));
assert_eq!(short_cpr.deadline, short_due);
assert!(decode_no_alloc(&mut short_cpr, b"\x1b\x1b[1;2", short_due) == dt_key(KEY_ESCAPE, 0));
assert!(matches!(decode_no_alloc(&mut short_cpr, b"\x1b\x1b[1;2", short_due), Event::None));
assert_eq!(short_cpr.deadline, short_due + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut short_cpr, b"\x1b\x1b[1;2R", short_due + 5 * ms) == Event::Unknown(ti_span(1, 7)));
assert!(short_cpr.cursor.last_is_cpr);
let mut bad = input_stream();
assert!(decode_no_alloc(&mut bad, b"\x1b[1\x03", 0) == Event::Unknown(ti_span(0, 3)));
assert!(decode_no_alloc(&mut bad, b"\x1b[1\x03", 0) == ti_control(3));
assert_eq!(bad.deadline, 0);
let mut etx = input_stream();
assert!(matches!(decode_no_alloc(&mut etx, b"\x1b[1;5", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut etx, b"\x1b[1;5", ESC_TIMEOUT_NS), Event::None));
assert!(decode_no_alloc(&mut etx, b"\x1b[1;5\x03", 30 * ms) == Event::Unknown(ti_span(0, 5)));
assert!(decode_no_alloc(&mut etx, b"\x1b[1;5\x03", 30 * ms) == ti_control(3));
assert_eq!(etx.deadline, 0);
{
let mut h = host_from_fds(-1, -1);
h.pending_resize = true;
host_note_input_bytes_at(&mut h, b"\x1b[<35;", 0, false);
assert_eq!(host_effective_deadline(&h, 0), hold);
assert!(!host_continue_after_timeout_at(&mut h, 0, true, ESC_TIMEOUT_NS));
assert!(host_defer_report(&h));
assert!(host_continue_after_timeout_at(&mut h, 0, true, hold));
assert!(!host_defer_report(&h));
let mut s_csi = input_stream();
host_note_input_bytes_at(&mut h, b"\x1b[1;5", 0, false);
assert!(matches!(decode_no_alloc(&mut s_csi, b"\x1b[1;5", 20 * ms), Event::None));
assert_eq!(s_csi.deadline, hold + 20 * ms);
h.sync_input_deadline(s_csi.deadline);
assert_eq!(h.frame_stream.cursor.key_hold_due, s_csi.deadline);
host_note_input_bytes_at(&mut h, b" ", 30 * ms, false);
assert!(matches!(decode_no_alloc(&mut s_csi, b"\x1b[1;5 ", 30 * ms), Event::None));
assert!(host_defer_report(&h));
host_expire_framing_at(&mut h, 30 * ms + ESC_TIMEOUT_NS);
assert!(!host_defer_report(&h));
let mut s_paste = input_stream();
host_note_input_bytes_at(&mut h, b"\x1b[20", 0, false);
assert!(matches!(decode_no_alloc(&mut s_paste, b"\x1b[20", 20 * ms), Event::None));
h.sync_input_deadline(s_paste.deadline);
host_note_input_bytes_at(&mut h, b"0", hold + 10 * ms, false);
assert!(host_defer_report(&h));
assert_eq!(host_effective_deadline(&h, 0), hold + 20 * ms);
assert!(host_continue_after_timeout_at(&mut h, 0, true, hold + 20 * ms));
assert!(!host_defer_report(&h));
let mut s_trail = input_stream();
host_note_input_bytes_at(&mut h, b"\x1b[1;5", 0, false);
assert!(matches!(decode_no_alloc(&mut s_trail, b"\x1b[1;5", 0), Event::None));
host_note_input_bytes_at(&mut h, b"\x1b]1", 249 * ms, false);
assert!(matches!(decode_no_alloc(&mut s_trail, b"\x1b[1;5\x1b]1", 249 * ms), Event::None));
h.sync_input_deadline(s_trail.deadline);
assert_eq!(h.frame_stream.cursor.key_hold_due, hold);
assert_eq!(host_effective_deadline(&h, 0), 249 * ms + ESC_TIMEOUT_NS);
host_note_input_bytes_at(&mut h, b"1;rgb:0000/0000/0000\x07", 251 * ms, false);
assert!(!host_defer_report(&h));
// Host also keeps the first grace deadline across fragmented DCS and short-prefix CSI drips.
host_note_input_bytes_at(&mut h, b"\xe2\x82", 0, false);
host_note_input_bytes_at(&mut h, b"\x1bP1", 249 * ms, false);
assert_eq!(host_effective_deadline(&h, 0), grace);
host_note_input_bytes_at(&mut h, b"+", 260 * ms, false);
assert_eq!(host_effective_deadline(&h, 0), grace);
h.sync_input_deadline(grace + 5 * ms);
assert_eq!(h.frame_stream.cursor.key_hold_due, hold);
host_note_input_bytes_at(&mut h, b"r", 270 * ms, false);
assert_eq!(host_effective_deadline(&h, 0), grace + 5 * ms);
host_note_input_bytes_at(&mut h, b"5", grace + 5 * ms, false);
assert_eq!(host_effective_deadline(&h, 0), grace + 5 * ms + REPLY_TIMEOUT_NS);
host_expire_framing_at(&mut h, grace + 5 * ms + REPLY_TIMEOUT_NS);
assert!(!host_defer_report(&h));
host_note_input_bytes_at(&mut h, b"\x1b", 0, false);
host_note_input_bytes_at(&mut h, b"\x1b[?", 10 * ms, false);
assert_eq!(host_effective_deadline(&h, 0), short_due);
host_note_input_bytes_at(&mut h, b"1", 25 * ms, false);
assert_eq!(host_effective_deadline(&h, 0), short_due);
host_note_input_bytes_at(&mut h, b"2", short_due, false);
assert!(host_defer_report(&h) && host_effective_deadline(&h, 0) == short_due + REPLY_TIMEOUT_NS);
host_note_input_bytes_at(&mut h, b"u", short_due + 5 * ms, false);
assert!(!host_defer_report(&h));
host_disarm(&mut h);
let _ = Host::close(h);
Ok(())
}
});
}

#[test]
fn deferred_csi_keeps_cutting_after_interrupting_replies_and_expired_strings() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let cut_ev = Event::Unknown(ti_span(12, 12));
let rep_raw: &[u8] = b"\x1b[118;5\x1b[?1uA";
let mut s1 = input_stream();
assert!(matches!(decode_no_alloc(&mut s1, &rep_raw[..7], 0), Event::None));
assert!(matches!(decode_no_alloc(&mut s1, &rep_raw[..7], ESC_TIMEOUT_NS), Event::None));
assert!(decode_no_alloc(&mut s1, &rep_raw[..12], 30 * ms) == Event::KittyFlags(1));
assert!(decode_no_alloc(&mut s1, rep_raw, 35 * ms) == cut_ev);
assert!(decode_no_alloc(&mut s1, rep_raw, 35 * ms) == ti_typed(b'A' as u32, 0));
assert_eq!(s1.deadline, 0);
let mut s2 = input_stream();
assert!(matches!(decode_no_alloc(&mut s2, &rep_raw[..7], 0), Event::None));
assert!(decode_no_alloc(&mut s2, rep_raw, 300 * ms) == Event::KittyFlags(1));
assert!(decode_no_alloc(&mut s2, rep_raw, 300 * ms) == cut_ev);
assert!(decode_no_alloc(&mut s2, rep_raw, 300 * ms) == ti_typed(b'A' as u32, 0));
assert_eq!(s2.deadline, 0);
for &seq in ["\u{1b}[118;5\u{1b}]11;A", "\u{1b}[118;5\u{1b}]11; "].iter() {
let raw = seq.as_bytes();
let mut s3 = input_stream();
assert!(matches!(decode_no_alloc(&mut s3, &raw[..7], 0), Event::None));
assert!(matches!(decode_no_alloc(&mut s3, &raw[..12], 200 * ms), Event::None));
assert!(decode_no_alloc(&mut s3, raw, 450 * ms) == cut_ev);
assert!(decode_no_alloc(&mut s3, raw, 450 * ms) == ti_typed(raw[12] as u32, 0));
assert_eq!(s3.deadline, 0);
}
// Delayed drain anchors when the CSI is first scanned (25 ms); an interrupt keeps the cap.
let delayed: &[u8] = b"a\x1b[118;5\x1b[?1uA";
let mut s4 = input_stream();
assert!(decode_no_alloc(&mut s4, &delayed[..8], 0) == ti_typed(b'a' as u32, 0));
assert!(matches!(decode_no_alloc(&mut s4, &delayed[..8], ESC_TIMEOUT_NS), Event::None));
assert_eq!(s4.deadline, ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut s4, &delayed[..13], 30 * ms) == Event::KittyFlags(1));
assert_eq!(s4.deadline, ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS);
assert!(decode_no_alloc(&mut s4, delayed, 50 * ms) == Event::Unknown(ti_span(13, 13)));
assert!(decode_no_alloc(&mut s4, delayed, 50 * ms) == ti_typed(b'A' as u32, 0));
assert_eq!(s4.deadline, 0);
Ok(())
});
}

#[test]
fn dripped_csi_cuts_disallowed_bytes_past_tier_1_and_bounds_direct_deadlines() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let hold: u64 = REPLY_TIMEOUT_NS;
let raw: &[u8] = b"\x1b[<0000000000000:";
let mut s = input_stream();
for k in 0u64..14 {
assert!(matches!(decode_no_alloc(&mut s, &raw[..(3 + k) as usize], k * 19 * ms), Event::None));
}
assert!(decode_no_alloc(&mut s, raw, 249 * ms) == Event::Unknown(ti_span(0, 16)));
assert!(decode_no_alloc(&mut s, raw, 249 * ms) == ti_typed(b':' as u32, 0));
assert_eq!(s.deadline, 0);
let mut d = decoder();
assert!(matches!(next_event_at(b"\x1b[1", &mut d, false, 0), Event::None));
assert_eq!(decoder_deadline(d, 3, false, 0), hold);
assert!(matches!(next_event_at(b"\x1b[1;", &mut d, false, 10 * ms), Event::None));
assert_eq!(decoder_deadline(d, 4, false, 10 * ms), hold);
assert!(matches!(next_event_at(b"\x1b[1;5", &mut d, false, 240 * ms), Event::None));
assert_eq!(decoder_deadline(d, 5, false, 240 * ms), hold);
let mut d200 = Decoder::with_options(Options { esc_timeout_ns: 200 * ms, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(next_event_at(b"\x1b[1", &mut d200, false, 0), Event::None));
assert_eq!(decoder_deadline(d200, 3, false, 0), hold);
assert!(matches!(next_event_at(b"\x1b[12", &mut d200, false, 199 * ms), Event::None));
assert_eq!(decoder_deadline(d200, 4, false, 199 * ms), hold);
let mut d400 = Decoder::with_options(Options { esc_timeout_ns: 400 * ms, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(next_event_at(b"\x1b[1", &mut d400, false, 0), Event::None));
assert_eq!(decoder_deadline(d400, 3, false, 0), 400 * ms);
assert!(matches!(next_event_at(b"\x1b[12", &mut d400, false, 399 * ms), Event::None));
assert_eq!(decoder_deadline(d400, 4, false, 399 * ms), 400 * ms);
let mut s0 = InputStream::with_options(Options { esc_timeout_ns: 0, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(decode_no_alloc(&mut s0, b"\x1b[1;5", 0), Event::None));
assert_eq!(s0.deadline, hold);
assert!(decode_no_alloc(&mut s0, b"\x1b[1;5a", 1) == Event::Unknown(ti_span(0, 5)));
assert!(decode_no_alloc(&mut s0, b"\x1b[1;5a", 1) == ti_typed(b'a' as u32, 0));
assert_eq!(s0.deadline, 0);
let mut hi = InputStream::with_options(Options { esc_timeout_ns: 400 * ms, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(decode_no_alloc(&mut hi, b"\x1b[1", 0), Event::None));
assert!(matches!(decode_no_alloc(&mut hi, b"\x1b[12", ms), Event::None));
assert_eq!(hi.deadline, 400 * ms);
assert!(matches!(decode_no_alloc(&mut hi, b"\x1b[12a", 2 * ms), Event::Key { .. }));
assert_eq!(hi.deadline, 0);
let mut sat = input_stream();
assert!(matches!(decode_no_alloc(&mut sat, b"\x1b[1;5", u64::MAX - 5), Event::None));
assert_eq!(sat.deadline, u64::MAX);
assert!(decode_no_alloc(&mut sat, b"\x1b[1;5", u64::MAX) == Event::Unknown(ti_span(0, 5)));
assert_eq!(sat.deadline, 0);
Ok(())
});
}

#[test]
fn split_xtsmgraphics_and_decrpm_replies_complete_across_the_reply_timeout() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let sixel: &[u8] = b"\x1b[?2;0;800;600S";
for &tick in [false, true].iter() {
let mut s = input_stream();
assert!(matches!(decode_no_alloc(&mut s, &sixel[..10], 0), Event::None));
if tick {
assert!(matches!(decode_no_alloc(&mut s, &sixel[..10], ESC_TIMEOUT_NS), Event::None));
assert_eq!(s.deadline, REPLY_TIMEOUT_NS);
}
assert!(decode_no_alloc(&mut s, sixel, 30 * ms) == Event::Unknown(ti_span(0, 15)));
assert!(s.cursor.last_raw_protocol == Some(RawProtocol::Csi));
assert_eq!(s.deadline, 0);
}
let decrpm: &[u8] = b"\x1b[?2026;2\x24y";
let mut sd = input_stream();
assert!(matches!(decode_no_alloc(&mut sd, &decrpm[..9], 0), Event::None));
assert!(decode_no_alloc(&mut sd, decrpm, 30 * ms) == (Event::Mode { mode: 2026, value: 2 }));
assert_eq!(sd.deadline, 0);
Ok(())
});
}

#[test]
fn split_rxvt_tilde_finals_complete_when_deferred_while_lowercase_and_multi_field_cut() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let cases: [(Str, Event); 3] = [(Str::lit("\u{1b}[7^"), dt_key(KEY_HOME, MOD_CTRL)), (Str::lit("\u{1b}[7$"), dt_key(KEY_HOME, MOD_SHIFT)), (Str::lit("\u{1b}[3@"), dt_key(KEY_DELETE, MOD_SHIFT | MOD_CTRL))];
for (seq, want) in cases.iter() {
let raw = seq.as_bytes();
for &tick in [false, true].iter() {
let mut s = input_stream();
assert!(matches!(decode_no_alloc(&mut s, &raw[..3], 0), Event::None));
if tick {
assert!(matches!(decode_no_alloc(&mut s, &raw[..3], ESC_TIMEOUT_NS), Event::None));
assert_eq!(s.deadline, REPLY_TIMEOUT_NS);
}
assert!(decode_no_alloc(&mut s, raw, 30 * ms) == *want);
assert_eq!(s.deadline, 0);
}
}
for &seq in ["\u{1b}[118;5^", "\u{1b}[118;5$", "\u{1b}[118;5@"].iter() {
let raw = seq.as_bytes();
let mut sc = input_stream();
assert!(matches!(decode_no_alloc(&mut sc, &raw[..7], 0), Event::None));
assert!(decode_no_alloc(&mut sc, raw, 30 * ms) == Event::Unknown(ti_span(0, 7)));
assert!(decode_no_alloc(&mut sc, raw, 30 * ms) == ti_typed(raw[7] as u32, 0));
assert_eq!(sc.deadline, 0);
}
let mut sl = input_stream();
assert!(matches!(decode_no_alloc(&mut sl, b"\x1b[1", 0), Event::None));
assert!(decode_no_alloc(&mut sl, b"\x1b[1a", 30 * ms) == Event::Unknown(ti_span(0, 3)));
assert!(decode_no_alloc(&mut sl, b"\x1b[1a", 30 * ms) == ti_typed(b'a' as u32, 0));
assert_eq!(sl.deadline, 0);
Ok(())
});
}

#[test]
fn overdue_string_promotion_does_not_drop_a_deferred_csi_cut() {
rt::testing::check(|| {
let raw: &[u8] = b"\x1b[1;5\x1b[?1u9 \x1b]1";
for &(timeout_ns, at_ns) in [(ESC_TIMEOUT_NS, ESC_TIMEOUT_NS), (0, 1)].iter() {
let mut s = InputStream::with_options(Options { esc_timeout_ns: timeout_ns, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(decode_no_alloc(&mut s, raw, 0) == Event::KittyFlags(1));
assert!(decode_no_alloc(&mut s, raw, at_ns) == Event::Unknown(ti_span(10, 11)));
assert!(decode_no_alloc(&mut s, raw, at_ns) == ti_typed(b' ' as u32, 0));
assert!(matches!(decode_no_alloc(&mut s, raw, at_ns), Event::None));
assert!(matches!(s.cursor.mode, InputMode::Key));
}
Ok(())
});
}

#[test]
fn queued_text_string_commit_does_not_swallow_bytes_past_a_deferred_csi_cut() {
rt::testing::check(|| {
let raw: &[u8] = b"\x1b[97;1;97:98u\x1b[1;5\x1b]0;x \x1b]0;y\x07q";
let mut s = input_stream();
let queued_b = Event::Key { code: b'b' as u32, mods: 0, kind: KEY_PRESS, key: 0, us_key: None };
assert!(decode_no_alloc(&mut s, &raw[..23], 0) == ti_typed(b'a' as u32, 0));
assert!(decode_no_alloc(&mut s, raw, REPLY_TIMEOUT_NS) == queued_b);
assert!(decode_no_alloc(&mut s, raw, REPLY_TIMEOUT_NS) == Event::Unknown(ti_span(23, 23)));
assert!(decode_no_alloc(&mut s, raw, REPLY_TIMEOUT_NS) == ti_typed(b' ' as u32, 0));
assert!(decode_no_alloc(&mut s, raw, REPLY_TIMEOUT_NS) == Event::Unknown(ti_span(24, 30)));
assert!(s.cursor.last_raw_protocol == Some(RawProtocol::Osc));
assert!(decode_no_alloc(&mut s, raw, REPLY_TIMEOUT_NS) == ti_typed(b'q' as u32, 0));
assert_eq!(s.deadline, 0);
Ok(())
});
}

pub(crate) fn report_ev(s: &mut InputStream, b: &[u8], t: u64) -> Event {
let _budget = AllocBudget::new(0);
decode_host_report(s, b, t)
}

pub(crate) fn armed_stream(start_ns: u64, wait_ns: u64) -> InputStream {
let mut s = InputStream::with_options(Options { esc_timeout_ns: wait_ns, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let due = ti_deadline_add(start_ns, wait_ns);
assert!(matches!(decode_no_alloc(&mut s, b"\x1b", start_ns), Event::None));
assert!(decode_no_alloc(&mut s, b"\x1b", due) == dt_key(KEY_ESCAPE, 0));
assert_eq!(s.deadline, 0);
assert_eq!(decoder_deadline(s.cursor, 1, false, due), 0);
s
}

pub(crate) fn assert_literal_range(s: &mut InputStream, raw: &[u8], from: u64, to: u64, now: u64) {
for i in from..to {
assert!(decode_no_alloc(s, raw, now) == ti_typed(raw[i as usize] as u32, 0));
}
if to == raw.len() as u64 {
assert_eq!(s.deadline, 0);
}
}

#[test]
fn timed_out_escape_recovers_split_sgr_mouse_x10_mouse_and_focus_reports() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let mv = ti_mouse(35, 12, 4, false, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, Event::None);
let x10 = ti_mouse(0, 1, 3, false, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, Event::None);
let u10 = Event::Unknown(ti_span(1, 10));
for (seq, want) in [(Str::lit("\u{1b}[<35;12;4M"), mv), (Str::lit("\u{1b}[<35;12;4m"), mv), (Str::lit("\u{1b}[M !#"), x10), (Str::lit("\u{1b}[<32;-5;-2M"), ti_mouse(32, 0, 0, false, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 }, Event::None)), (Str::lit("\u{1b}[<64;10;5m"), Event::Unknown(ti_span(1, 11))), (Str::lit("\u{1b}[<3;10;5m"), u10), (Str::lit("\u{1b}[<3;10;5M"), u10), (Str::lit("\u{1b}[I"), Event::Focus(true)), (Str::lit("\u{1b}[O"), Event::Focus(false))].iter() {
for &gap in [30 * ms, ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS - 1].iter() {
let mut s = armed_stream(0, ESC_TIMEOUT_NS);
assert!(decode_no_alloc(&mut s, seq.as_bytes(), gap) == *want);
assert!(s.cursor.last_span == ti_span(1, seq.len() as u64));
assert!(s.cursor.last_raw_protocol == Some(RawProtocol::Csi));
assert_eq!(s.deadline, 0);
}
}
let mut s_once = armed_stream(0, ESC_TIMEOUT_NS);
assert!(decode_no_alloc(&mut s_once, b"\x1b[<35;12;4M[I", 30 * ms) == mv);
assert_literal_range(&mut s_once, b"\x1b[<35;12;4M[I", 11, 13, 30 * ms);
let mut sb = input_stream();
let mut buf = Bytes::with_capacity(16);
for (t0, tail, held) in [(0u64, Str::lit("[<0;10;5M"), 1u8), (100 * ms, Str::lit("[<0;10;5m"), 0)].iter() {
rt::push_byte(&mut buf, 27);
assert!(matches!(decode_no_alloc(&mut sb, &buf, *t0), Event::None));
assert!(decode_no_alloc(&mut sb, &buf, *t0 + ESC_TIMEOUT_NS) == dt_key(KEY_ESCAPE, 0));
compact_input(&mut sb, &mut buf);
assert!(matches!(decode_no_alloc(&mut sb, &buf, *t0 + 50 * ms), Event::None));
assert_eq!(sb.deadline, 0);
rt::push_bytes(&mut buf, tail.as_bytes());
assert!(matches!(decode_no_alloc(&mut sb, &buf, *t0 + 60 * ms), Event::Mouse { .. }));
assert_eq!(sb.cursor.form.held_buttons, *held);
compact_input(&mut sb, &mut buf);
}
for (part, full, hold, done_at, want, held) in [(Str::lit("\u{1b}[<35;"), Str::lit("\u{1b}[<35;12;4M"), REPLY_TIMEOUT_NS, 80 * ms, mv, 0u8), (Str::lit("\u{1b}["), Str::lit("\u{1b}[<35;12;4M"), ESC_TIMEOUT_NS, 40 * ms, mv, 0), (Str::lit("\u{1b}[M"), Str::lit("\u{1b}[M !#"), ESC_TIMEOUT_NS, 40 * ms, x10, 1)].iter() {
let mut s = armed_stream(0, ESC_TIMEOUT_NS);
if *held == 1 {
s.cursor.form = InputForm { pixels: true, w: 10, h: 20, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 };
}
assert!(matches!(decode_no_alloc(&mut s, part.as_bytes(), 30 * ms), Event::None));
assert_eq!(s.deadline, 30 * ms + *hold);
assert!(decode_no_alloc(&mut s, full.as_bytes(), *done_at) == *want);
assert_eq!(s.cursor.form.held_buttons, *held);
}
let mut si = input_stream();
assert!(decode_no_alloc(&mut si, b"\x1b\x1b[?1u", 0) == Event::KittyFlags(1));
assert!(decode_no_alloc(&mut si, b"\x1b\x1b[?1u", ESC_TIMEOUT_NS) == dt_key(KEY_ESCAPE, 0));
assert!(decode_no_alloc(&mut si, b"\x1b\x1b[?1u[<35;12;4M", 30 * ms) == mv);
for &(at, want) in [(700 * ms, mv), (800 * ms, ti_typed(b'[' as u32, 0))].iter() {
let mut sh = armed_stream(0, 400 * ms);
assert!(decode_no_alloc(&mut sh, b"\x1b[<35;12;4M", at) == want);
}
Ok(())
});
}

#[test]
fn post_escape_recovery_expires_and_preserves_paced_malformed_or_aborted_input() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
let t = 30 * ms;
let exp = ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS;
let paced = [(&b"\x1b[I"[..], 2u64), (&b"\x1b[O"[..], 2), (&b"\x1b[<"[..], 2), (&b"\x1b[M"[..], 2), (&b"\x1b[M"[..], 3)];
for &(seq, cut) in paced.iter() {
let mut sh = armed_stream(0, ESC_TIMEOUT_NS);
assert!(matches!(decode_no_alloc(&mut sh, &seq[..cut as usize], t), Event::None));
assert_literal_range(&mut sh, &seq[..cut as usize], 1, cut, 55 * ms);
if cut < seq.len() as u64 {
assert_literal_range(&mut sh, seq, cut, seq.len() as u64, 60 * ms);
}
}
for &seq in [*b"\x1b[M\x03", *b"\x1b[M\r"].iter() {
let mut sc = armed_stream(0, ESC_TIMEOUT_NS);
assert_literal_range(&mut sc, &seq, 1, 3, t);
assert!(decode_no_alloc(&mut sc, &seq, t) == ti_control(seq[3]));
}
for &seq in ["\u{1b}[5I", "\u{1b}[1;2O", "\u{1b}[0O", "\u{1b}[;O", "\u{1b}[?I"].iter() {
let mut sp = input_stream();
assert!(decode_no_alloc(&mut sp, seq.as_bytes(), 0) == Event::Unknown(ti_span(0, seq.len() as u64)));
}
for (seq, at) in [(Str::lit("\u{1b}[Maaa"), exp), (Str::lit("\u{1b}[I"), exp), (Str::lit("\u{1b}[O"), exp), (Str::lit("\u{1b}[<0;1;1M"), exp), (Str::lit("\u{1b}[<x"), t), (Str::lit("\u{1b}[<0;1M"), t), (Str::lit("\u{1b}[<;1;1M"), t), (Str::lit("\u{1b}[<0:1;1;1M"), t), (Str::lit("\u{1b}[<0;1;1x"), t), (Str::lit("\u{1b}[< "), t), (Str::lit("\u{1b}[A"), t), (Str::lit("\u{1b}a[I"), t)].iter() {
let mut s = armed_stream(0, ESC_TIMEOUT_NS);
assert_literal_range(&mut s, seq.as_bytes(), 1, seq.len() as u64, *at);
}
let mut drip = armed_stream(0, ESC_TIMEOUT_NS);
let draw: &[u8] = b"\x1b[<00000000000000";
for k in 0u64..13 {
assert!(matches!(decode_no_alloc(&mut drip, &draw[..(3 + k) as usize], (30 + k * 19) * ms), Event::None));
assert_eq!(drip.deadline, t + REPLY_TIMEOUT_NS);
}
assert_literal_range(&mut drip, draw, 1, draw.len() as u64, t + REPLY_TIMEOUT_NS);
let mut long_raw: [u8; 257] = [b'0'; 257];
for i in 0u64..3 {
long_raw[i as usize] = b"\x1b[<"[i as usize];
}
let mut sl = armed_stream(0, ESC_TIMEOUT_NS);
assert!(decode_no_alloc(&mut sl, &long_raw[..257], t) == ti_typed(b'[' as u32, 0));
Ok(())
});
}

#[test]
fn post_escape_recovery_arms_only_on_lone_timeout_and_clears_on_reply_reset_or_max() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
for (pre, full, ev, wait) in [(Str::lit("\u{1b}\u{1b}"), Str::lit("\u{1b}\u{1b}[<0;1;1M"), dt_key(KEY_ESCAPE, MOD_ALT), ESC_TIMEOUT_NS), (Str::lit("\u{1b}["), Str::lit("\u{1b}[[I"), dt_key(b'[' as u32, MOD_ALT), ESC_TIMEOUT_NS), (Str::lit("\u{1b}[27u"), Str::lit("\u{1b}[27u[I"), dt_key(KEY_ESCAPE, 0), 0), (Str::lit("a"), Str::lit("a[I"), ti_typed(b'a' as u32, 0), 0)].iter() {
let mut s = input_stream();
if *wait > 0 {
assert!(matches!(decode_no_alloc(&mut s, pre.as_bytes(), 0), Event::None));
}
assert!(decode_no_alloc(&mut s, pre.as_bytes(), *wait) == *ev);
assert!(decode_no_alloc(&mut s, full.as_bytes(), *wait + ms) == ti_typed(b'[' as u32, 0));
}
let mut d_eof = decoder();
assert!(next_event_at(b"\x1b", &mut d_eof, true, 0) == dt_key(KEY_ESCAPE, 0));
assert!(next_event_at(b"\x1b[I", &mut d_eof, false, ms) == ti_typed(b'[' as u32, 0));
for (seq, cut) in [(Str::lit("\u{1b}[\u{1b}[?1u"), 2u64), (Str::lit("\u{1b}[<35;\u{1b}[?1u"), 6)].iter() {
let mut sr = armed_stream(0, ESC_TIMEOUT_NS);
assert!(matches!(decode_no_alloc(&mut sr, (&seq[..*cut as usize]).as_bytes(), 30 * ms), Event::None));
assert_literal_range(&mut sr, seq.as_bytes(), 1, *cut, 35 * ms);
assert!(decode_no_alloc(&mut sr, seq.as_bytes(), 35 * ms) == Event::KittyFlags(1));
assert_eq!(sr.deadline, 0);
}
let mut s_osc = armed_stream(0, ESC_TIMEOUT_NS);
assert!(matches!(decode_no_alloc(&mut s_osc, b"\x1b[", 30 * ms), Event::None));
assert!(decode_no_alloc(&mut s_osc, b"\x1b[\x1b]1", 35 * ms) == ti_typed(b'[' as u32, 0));
assert!(matches!(decode_no_alloc(&mut s_osc, b"\x1b[\x1b]1", 35 * ms), Event::None));
assert!(matches!(decode_no_alloc(&mut s_osc, b"\x1b[\x1b]1", 35 * ms + ESC_TIMEOUT_NS), Event::None));
assert!(matches!(s_osc.cursor.mode, InputMode::String { .. }));
for &mode in [ResetMode::ClearAll, ResetMode::KeepPendingReply].iter() {
for &active in [false, true].iter() {
let mut sr = armed_stream(0, ESC_TIMEOUT_NS);
if active {
assert!(matches!(decode_no_alloc(&mut sr, b"\x1b[<35;", 30 * ms), Event::None));
}
sr.reset(mode);
assert!(decode_no_alloc(&mut sr, b"[<35;12;4M", 35 * ms) == ti_typed(b'[' as u32, 0));
}
}
let mut s_exp = armed_stream(0, ESC_TIMEOUT_NS);
s_exp.cursor.mode = InputMode::Paste { body: 1, deadline: 50 * ms, seen: 1 };
decoder_expire(&mut s_exp.cursor, 60 * ms);
assert!(decode_no_alloc(&mut s_exp, b"\x1b[I", 60 * ms) == ti_typed(b'[' as u32, 0));
let mut s_txt = armed_stream(0, ESC_TIMEOUT_NS);
assert!(matches!(decode_no_alloc(&mut s_txt, b"\x1b[<35;", 30 * ms), Event::None));
s_txt.cursor.text_n = 1;
assert!(matches!(decode_no_alloc(&mut s_txt, b"\x1b", 35 * ms), Event::Key { .. }));
assert_eq!(s_txt.cursor.key_hold_due, 0);
assert!(decode_no_alloc(&mut s_txt, b"\x1b[I", 10_000 * ms) == ti_typed(b'[' as u32, 0));
if now_ns() >= ESC_TIMEOUT_NS + REPLY_TIMEOUT_NS {
let mut s_clk = armed_stream(0, ESC_TIMEOUT_NS);
assert!(next_event(b"\x1b[I", &mut s_clk.cursor, false) == ti_typed(b'[' as u32, 0));
}
let mut sat1 = armed_stream(u64::MAX - 5, ESC_TIMEOUT_NS);
assert!(decode_no_alloc(&mut sat1, b"\x1b[<0;1;1M", u64::MAX) == ti_typed(b'[' as u32, 0));
let mut sat2 = armed_stream(u64::MAX - ESC_TIMEOUT_NS - 10, ESC_TIMEOUT_NS);
assert!(matches!(decode_no_alloc(&mut sat2, b"\x1b[<35;", u64::MAX - 5), Event::None));
assert_eq!(sat2.deadline, u64::MAX);
assert!(decode_no_alloc(&mut sat2, b"\x1b[<35;", u64::MAX) == ti_typed(b'[' as u32, 0));
Ok(())
});
}

#[test]
fn host_framing_and_decode_host_report_stay_safe_across_post_escape_recovery() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
{
let mut h = host_from_fds(-1, -1);
h.pending_resize = true;
for (t0, part, hold) in [(0u64, Str::lit("[<35;"), REPLY_TIMEOUT_NS), (100 * ms, Str::lit("["), ESC_TIMEOUT_NS), (200 * ms, Str::lit("a"), 0), (300 * ms, Str::new(), 0)].iter() {
host_note_input_bytes_at(&mut h, b"\x1b", *t0, false);
host_expire_framing_at(&mut h, *t0 + ESC_TIMEOUT_NS);
assert_eq!(host_effective_deadline(&h, 0), 0);
if part.is_empty() {
host_note_read_bytes(&mut h, b"\x1b[=48;24;80;0;0t", true);
} else {
host_note_input_bytes_at(&mut h, part.as_bytes(), *t0 + 30 * ms, false);
}
if *hold == 0 {
host_note_input_bytes_at(&mut h, b"[<35;", *t0 + 35 * ms, false);
} else {
assert_eq!(host_effective_deadline(&h, 0), *t0 + 30 * ms + *hold);
}
if *hold == ESC_TIMEOUT_NS {
host_expire_framing_at(&mut h, *t0 + 30 * ms + *hold);
} else if *hold > 0 {
host_note_input_bytes_at(&mut h, b"12;4M", *t0 + 80 * ms, false);
}
assert!(!host_defer_report(&h));
}
host_note_input_bytes_at(&mut h, b"\x1b", 400 * ms, false);
host_expire_framing_at(&mut h, 400 * ms + ESC_TIMEOUT_NS);
host_note_input_bytes_at(&mut h, b"[<35;", 680 * ms, false);
assert!(!host_defer_report(&h));
{
host_note_input_bytes_at(&mut h, b"\x1b", 700 * ms, false);
host_expire_framing_at(&mut h, 700 * ms + ESC_TIMEOUT_NS);
assert!(h.frame_stream.cursor.esc_recover_until != 0);
h.pending_resize = true;
let mut rz_buf: [u8; 64] = [0u8; 64];
assert!(host_emit_pending_resize(&mut h, &mut rz_buf) > 0);
assert_eq!(h.frame_stream.cursor.esc_recover_until, 0);
host_note_input_bytes_at(&mut h, b"[<35;", 730 * ms, false);
assert!(!host_defer_report(&h));
}
host_disarm(&mut h);
let _ = Host::close(h);
}
let reps = [(Str::lit("\u{1b}[\u{1b}[=48;24;80;0;0t"), 2u64), (Str::lit("\u{1b}[<35;\u{1b}[=48;24;80;0;0t"), 6)];
for (q, cut) in reps.iter() {
let mut s = armed_stream(0, ESC_TIMEOUT_NS);
assert!(matches!(decode_no_alloc(&mut s, (&q[..*cut as usize]).as_bytes(), 30 * ms), Event::None));
assert_eq!(s.observed, *cut);
for i in 1..*cut {
assert!(report_ev(&mut s, q.as_bytes(), 40 * ms) == ti_typed(q.as_bytes()[i as usize] as u32, 0));
if i == 1 {
assert_eq!(s.observed, if *cut == 2 {
q.len() as u64
} else {
*cut
});
}
}
assert!(report_ev(&mut s, q.as_bytes(), 40 * ms) == ti_resize_event(80, 24, 0, 0, false));
assert_eq!(s.deadline, 0);
}
let mut s3 = armed_stream(0, ESC_TIMEOUT_NS);
let r3: &[u8] = b"\x1b[\x1b[=49;24;80;0;0t\x1b[=48;30;100;0;0t";
assert!(decode_no_alloc(&mut s3, &r3[..18], 30 * ms) == ti_typed(b'[' as u32, 0));
assert_eq!(s3.observed, 18);
assert!(report_ev(&mut s3, r3, 35 * ms) == Event::Unknown(ti_span(2, 18)));
assert!(!s3.cursor.resumed);
assert!(report_ev(&mut s3, r3, 35 * ms) == ti_resize_event(100, 30, 0, 0, false));
Ok(())
});
}

#[test]
fn delayed_escape_flush_anchors_recovery_at_the_expired_deadline() {
rt::testing::check(|| {
let ms: u64 = 1_000_000;
for (flush_at, tail_at, seq, ok) in [(40 * ms, 274 * ms, Str::lit("\u{1b}[I"), true), (40 * ms, 275 * ms, Str::lit("\u{1b}[I"), false), (40 * ms, 280 * ms, Str::lit("\u{1b}[<35;"), false), (300 * ms, 301 * ms, Str::lit("\u{1b}[I"), false)].iter() {
let mut s = input_stream();
assert!(matches!(decode_no_alloc(&mut s, b"\x1b", 0), Event::None));
assert!(decode_no_alloc(&mut s, b"\x1b", *flush_at) == dt_key(KEY_ESCAPE, 0));
if *flush_at == 300 * ms {
assert_eq!(s.cursor.esc_recover_until, 0);
}
if *ok {
assert!(decode_no_alloc(&mut s, seq.as_bytes(), *tail_at) == Event::Focus(true));
} else {
assert_literal_range(&mut s, seq.as_bytes(), 1, seq.len() as u64, *tail_at);
}
}
let mut sv = input_stream();
assert!(decode_no_alloc(&mut sv, b"\x1b\x1b[?1u", 0) == Event::KittyFlags(1));
assert!(decode_no_alloc(&mut sv, b"\x1b\x1b[?1u", 40 * ms) == dt_key(KEY_ESCAPE, 0));
assert_eq!(sv.cursor.esc_recover_until, 275 * ms);
assert_literal_range(&mut sv, b"\x1b\x1b[?1u[I", 6, 8, 275 * ms);
Ok(())
});
}

#[test]
fn next_event_rebases_trail_wait_due_once_flushes_on_expiry_resets_and_saturates() {
rt::testing::check(|| {
let wait: u64 = 60_000_000_000;
let mut d = Decoder::with_options(Options { esc_timeout_ns: wait, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
let t0 = now_ns();
assert!(matches!(next_event(b"\x1b\x1b[?", &mut d, false), Event::None));
let t1 = now_ns();
assert!(d.key_hold_due == 0 && d.esc_recover_until == 0 && d.trail_wait_due != 0);
let dl1 = decoder_deadline(d, 4, false, 0);
assert_eq!(dl1, d.trail_wait_due);
assert!(dl1 >= ti_deadline_add(t0, wait) && dl1 <= ti_deadline_add(t1, wait));
assert!(matches!(next_event(b"\x1b\x1b[?1", &mut d, false), Event::None));
assert!(d.key_hold_due == 0 && decoder_deadline(d, 5, false, 0) == dl1);
d.reset(ResetMode::ClearAll);
assert!(d.trail_wait_due == 0 && decoder_deadline(d, 0, false, 0) == 0);
// An armed trail_wait_due bypasses the now = 0 fast path so overdue prefixes flush.
let mut d_exp = Decoder::with_options(Options { esc_timeout_ns: 0, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(next_event_at(b"\x1b\x1b[?", &mut d_exp, false, 0), Event::None));
assert!(d_exp.key_hold_due == 0 && d_exp.esc_recover_until == 0 && d_exp.trail_wait_due == 1);
if now_ns() >= 1 {
assert!(next_event(b"\x1b\x1b[?1", &mut d_exp, false) == dt_key(KEY_ESCAPE, 0));
assert_eq!(d_exp.trail_wait_due, 0);
}
// Rebasing a maximal esc_timeout_ns saturates cleanly without overflowing.
let mut d_sat = Decoder::with_options(Options { esc_timeout_ns: u64::MAX, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false });
assert!(matches!(next_event(b"\x1b\x1b[?", &mut d_sat, false), Event::None));
assert!(d_sat.key_hold_due == 0 && d_sat.trail_wait_due == u64::MAX);
assert_eq!(decoder_deadline(d_sat, 4, false, 0), u64::MAX);
assert!(matches!(next_event(b"\x1b\x1b[?1", &mut d_sat, false), Event::None));
assert_eq!(decoder_deadline(d_sat, 5, false, 0), u64::MAX);
d_sat.reset(ResetMode::KeepPendingReply);
assert_eq!(d_sat.trail_wait_due, 0);
Ok(())
});
}
