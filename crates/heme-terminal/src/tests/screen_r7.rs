//! `pkg/terminal/screen_r7_tests.blood`.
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
fn r7_screen_key_followed_by_split_bracketed_paste_keeps_paste_deadline_past_30_ms() {
rt::testing::check(|| {
let mut u = sc_test_screen(40, 12);
u.keys_from_start();
assert!(u.read_event_at(b"a\x1b[200~hel", 100) == (Event::Key { code: b'a' as u32, mods: 0, kind: KEY_PRESS, key: b'a' as u32, us_key: None }));
assert_eq!(u.esc_due, 100 + ESC_TIMEOUT_NS);
assert_eq!(u.wait_deadline(0), 100 + ESC_TIMEOUT_NS);
// Draining the same read transitions Key -> Paste while returning None; deadline must refresh.
assert!(matches!(u.read_event_at(b"a\x1b[200~hel", 100), Event::None));
assert!(matches!(u.keys.mode, InputMode::Paste { .. }));
assert_eq!(u.esc_due, 100 + PASTE_TIMEOUT_NS);
assert_eq!(u.wait_deadline(0), 100 + PASTE_TIMEOUT_NS);
assert_eq!(u.wait_deadline(1_000_000_000_000), 100 + PASTE_TIMEOUT_NS);
// Polling at +30 ms (empty read with and without keys_from_start) must not flush early.
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 30_000_100), Event::None));
assert!(matches!(u.read_event_at(b"", 30_000_100), Event::None));
assert!(matches!(u.keys.mode, InputMode::Paste { .. }));
assert_eq!(u.wait_deadline(0), 100 + PASTE_TIMEOUT_NS);
// Appending the tail and terminator yields one whole Paste (not a stray 'q' key).
u.keys_from_start();
let ev_paste = u.read_event_at(b"q\x1b[201~", 40_000_100);
assert!(matches!(ev_paste, Event::Paste(span) if rt::vec_::view_span(&u.rx, span) == b"helq"));
assert!(matches!(u.keys.mode, InputMode::Key));
assert_eq!(u.esc_due, 0);
assert_eq!(u.wait_deadline(0), 0);
// Same transition when the second call begins a fresh empty read (0 bytes appended).
let mut u2 = sc_test_screen(40, 12);
u2.keys_from_start();
assert!(u2.read_event_at(b"a\x1b[200~hel", 100) == (Event::Key { code: b'a' as u32, mods: 0, kind: KEY_PRESS, key: b'a' as u32, us_key: None }));
u2.keys_from_start();
assert!(matches!(u2.read_event_at(b"", 100), Event::None));
assert!(matches!(u2.keys.mode, InputMode::Paste { .. }));
assert_eq!(u2.wait_deadline(0), 100 + PASTE_TIMEOUT_NS);
u2.keys_from_start();
assert!(matches!(u2.read_event_at(b"", 30_000_100), Event::None));
u2.keys_from_start();
let ev_paste2 = u2.read_event_at(b"lo\x1b[201~", 40_000_100);
assert!(matches!(ev_paste2, Event::Paste(span) if rt::vec_::view_span(&u2.rx, span) == b"hello"));
assert!(matches!(u2.keys.mode, InputMode::Key));
assert_eq!(u2.esc_due, 0);
Ok(())
});
}

#[test]
fn r7_screen_split_esc_then_paste_opener_refreshes_deadline_without_flushing_early() {
rt::testing::check(|| {
let mut u = sc_test_screen(40, 12);
u.keys_from_start();
assert!(matches!(u.read_event_at(b"\x1b", 100), Event::None));
assert!(matches!(u.keys.mode, InputMode::Key));
assert_eq!(u.wait_deadline(0), 100 + ESC_TIMEOUT_NS);
u.keys_from_start();
assert!(matches!(u.read_event_at(b"[200~hel", 10_000_100), Event::None));
assert!(matches!(u.keys.mode, InputMode::Paste { .. }));
assert_eq!(u.esc_due, 10_000_100 + PASTE_TIMEOUT_NS);
assert_eq!(u.wait_deadline(0), 10_000_100 + PASTE_TIMEOUT_NS);
// Past the original ESC deadline and +30 ms after entering paste mode.
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 25_000_100), Event::None));
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 40_000_100), Event::None));
assert!(matches!(u.keys.mode, InputMode::Paste { .. }));
assert_eq!(u.wait_deadline(0), 10_000_100 + PASTE_TIMEOUT_NS);
u.keys_from_start();
let ev_paste = u.read_event_at(b"lo\x1b[201~", 50_000_100);
assert!(matches!(ev_paste, Event::Paste(span) if rt::vec_::view_span(&u.rx, span) == b"hello"));
assert!(matches!(u.keys.mode, InputMode::Key));
assert_eq!(u.esc_due, 0);
assert_eq!(u.wait_deadline(0), 0);
// Key + split ESC, then paste opener in the next read.
let mut u2 = sc_test_screen(40, 12);
u2.keys_from_start();
assert!(u2.read_event_at(b"a\x1b", 100) == (Event::Key { code: b'a' as u32, mods: 0, kind: KEY_PRESS, key: b'a' as u32, us_key: None }));
assert!(matches!(u2.read_event_at(b"a\x1b", 100), Event::None));
assert_eq!(u2.wait_deadline(0), 100 + ESC_TIMEOUT_NS);
u2.keys_from_start();
assert!(matches!(u2.read_event_at(b"[200~hel", 10_000_100), Event::None));
assert!(matches!(u2.keys.mode, InputMode::Paste { .. }));
assert_eq!(u2.wait_deadline(0), 10_000_100 + PASTE_TIMEOUT_NS);
u2.keys_from_start();
assert!(matches!(u2.read_event_at(b"", 40_000_100), Event::None));
u2.keys_from_start();
let ev_paste2 = u2.read_event_at(b"!\x1b[201~", 50_000_100);
assert!(matches!(ev_paste2, Event::Paste(span) if rt::vec_::view_span(&u2.rx, span) == b"hel!"));
assert_eq!(u2.esc_due, 0);
Ok(())
});
}

#[test]
fn r7_screen_bare_escape_keeps_original_25_ms_deadline_without_drift_and_flushes_at_25_ms() {
rt::testing::check(|| {
let mut u = sc_test_screen(40, 12);
u.keys_from_start();
assert!(matches!(u.read_event_at(b"\x1b", 100), Event::None));
assert!(matches!(u.keys.mode, InputMode::Key));
assert_eq!(u.esc_due, 25_000_100);
assert_eq!(u.wait_deadline(0), 25_000_100);
// Repeated empty polls at +10 ms and +20 ms (fresh and drain) never drift esc_due.
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 10_000_100), Event::None));
assert!(matches!(u.read_event_at(b"", 10_000_100), Event::None));
assert_eq!(u.esc_due, 25_000_100);
assert_eq!(u.wait_deadline(0), 25_000_100);
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 20_000_100), Event::None));
assert!(matches!(u.read_event_at(b"", 20_000_100), Event::None));
assert_eq!(u.esc_due, 25_000_100);
assert_eq!(u.wait_deadline(0), 25_000_100);
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 25_000_099), Event::None));
assert_eq!(u.esc_due, 25_000_100);
// Flushes as Escape at exactly +25 ms and clears the deadline.
u.keys_from_start();
assert!(u.read_event_at(b"", 25_000_100) == (Event::Key { code: KEY_ESCAPE, mods: 0, kind: KEY_PRESS, key: KEY_ESCAPE, us_key: None }));
assert_eq!(u.esc_due, 0);
assert_eq!(u.wait_deadline(0), 0);
Ok(())
});
}

#[test]
fn r7_screen_key_followed_by_split_control_string_refreshes_to_reply_deadline_and_expires_cleanly() {
rt::testing::check(|| {
let mut u = sc_test_screen(40, 12);
u.keys_from_start();
assert!(u.read_event_at(b"a\x1bP>|kitty ", 100) == (Event::Key { code: b'a' as u32, mods: 0, kind: KEY_PRESS, key: b'a' as u32, us_key: None }));
assert_eq!(u.wait_deadline(0), 100 + ESC_TIMEOUT_NS);
assert!(matches!(u.read_event_at(b"a\x1bP>|kitty ", 100), Event::None));
assert!(matches!(u.keys.mode, InputMode::String { .. }));
assert_eq!(u.wait_deadline(0), 100 + REPLY_TIMEOUT_NS);
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 30_000_100), Event::None));
assert!(matches!(u.keys.mode, InputMode::String { .. }));
assert_eq!(u.wait_deadline(0), 100 + REPLY_TIMEOUT_NS);
u.keys_from_start();
assert!(matches!(u.read_event_at(b"", 100 + REPLY_TIMEOUT_NS), Event::None));
assert!(matches!(u.keys.mode, InputMode::Key));
assert_eq!(u.esc_due, 0);
assert_eq!(u.wait_deadline(0), 0);
// Fresh screen is immediately stale with no dead probe hold.
let fresh = sc_test_screen(20, 8);
assert!(fresh.stale(0));
assert_eq!(fresh.wait_deadline(0), 0);
Ok(())
});
}

#[test]
fn r7_screen_delayed_first_drain_into_split_bracketed_paste_does_not_truncate() {
rt::testing::check(|| {
let mut u = sc_test_screen(40, 12);
u.keys_from_start();
assert!(u.read_event_at(b"a\x1b[200~hel", 100) == (Event::Key { code: b'a' as u32, mods: 0, kind: KEY_PRESS, key: b'a' as u32, us_key: None }));
assert_eq!(u.esc_due, 100 + ESC_TIMEOUT_NS);
// First drain happens past the provisional 25 ms Key deadline without transitioning first.
assert!(matches!(u.read_event_at(b"", 30_000_100), Event::None));
assert!(matches!(u.keys.mode, InputMode::Paste { .. }));
assert!(u.wait_deadline(0) > 30_000_100);
assert_eq!(u.wait_deadline(0), 30_000_100 + PASTE_TIMEOUT_NS);
u.keys_from_start();
let ev_paste = u.read_event_at(b"lo\x1b[201~", 40_000_100);
assert!(matches!(ev_paste, Event::Paste(span) if rt::vec_::view_span(&u.rx, span) == b"hello"));
assert!(matches!(u.keys.mode, InputMode::Key));
assert_eq!(u.esc_due, 0);
assert_eq!(u.wait_deadline(0), 0);
// Same delayed drain when starting a fresh empty read (compacts 'a', keeps provisional esc_due).
let mut u2 = sc_test_screen(40, 12);
u2.keys_from_start();
assert!(u2.read_event_at(b"a\x1b[200~hel", 100) == (Event::Key { code: b'a' as u32, mods: 0, kind: KEY_PRESS, key: b'a' as u32, us_key: None }));
u2.keys_from_start();
assert!(matches!(u2.read_event_at(b"", 30_000_100), Event::None));
assert!(matches!(u2.keys.mode, InputMode::Paste { .. }));
assert!(u2.wait_deadline(0) > 30_000_100);
assert_eq!(u2.wait_deadline(0), 30_000_100 + PASTE_TIMEOUT_NS);
u2.keys_from_start();
let ev_paste2 = u2.read_event_at(b"lo\x1b[201~", 40_000_100);
assert!(matches!(ev_paste2, Event::Paste(span) if rt::vec_::view_span(&u2.rx, span) == b"hello"));
assert!(matches!(u2.keys.mode, InputMode::Key));
assert_eq!(u2.esc_due, 0);
assert_eq!(u2.wait_deadline(0), 0);
Ok(())
});
}
