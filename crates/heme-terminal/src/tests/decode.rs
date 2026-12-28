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
