//! `pkg/terminal/host_tests.blood`.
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

pub(crate) fn host_from_fds(in_fd: i32, out_fd: i32) -> Host {
Host::from_fds(in_fd, out_fd)
}

#[test]
fn an_interrupted_host_read_is_retried_not_read_as_the_terminal_closing() {
rt::testing::check(|| {
assert!(matches!(host_read_meaning(Err(libc::EINTR)), HostRead::Retry));
assert!(matches!(host_read_meaning(Err(libc::EIO)), HostRead::Failed(code) if code == libc::EIO));
assert!(matches!(host_read_meaning(Err(libc::EAGAIN)), HostRead::Failed(code) if code == libc::EAGAIN));
assert!(matches!(host_read_meaning(Err(0)), HostRead::Failed(code) if code == 1));
assert!(matches!(host_read_meaning(Ok(0)), HostRead::End));
assert!(matches!(host_read_meaning(Ok(-1)), HostRead::Failed(code) if code == 1));
assert!(matches!(host_read_meaning(Ok(3)), HostRead::Bytes(n) if n == 3));
Ok(())
});
}

pub(crate) fn ht_bytes_eq(b: &Bytes, want: &str) -> bool {
b.len() == want.len() && 'find_1: { for i in 0..want.len() as u64 {
if b[i as usize] != want.as_bytes()[i as usize] {
break 'find_1 false;
}
}
true
 }
}

#[test]
fn inline_reservation_clamps_both_enter_and_exit_cursor_moves_to_terminal_height() {
rt::testing::check(|| {
// Requested 10 rows on a 4-row terminal -> clamped n = 4 (3 LFs, CSI 3 A, CSI 3 B).
let (on_clamp, off_clamp) = host_inline_seqs(10, 4);
assert!(ht_bytes_eq(&on_clamp, "\r\u{1b}[J\n\n\n\u{1b}[3A\u{1b}7"));
assert!(ht_bytes_eq(&off_clamp, "\u{1b}8\u{1b}[0m\r\u{1b}[3B\n"));
// Requested 5 rows on a 1-row terminal -> n = 1, no CSI ... B move at all.
let (on_one, off_one) = host_inline_seqs(5, 1);
assert!(ht_bytes_eq(&on_one, "\r\u{1b}[J\u{1b}7"));
assert!(ht_bytes_eq(&off_one, "\u{1b}8\u{1b}[0m\r\n"));
// Requested 3 rows on a 24-row terminal -> n = 3 (CSI 2 A / CSI 2 B).
let (on_fit, off_fit) = host_inline_seqs(3, 24);
assert!(ht_bytes_eq(&on_fit, "\r\u{1b}[J\n\n\u{1b}[2A\u{1b}7"));
assert!(ht_bytes_eq(&off_fit, "\u{1b}8\u{1b}[0m\r\u{1b}[2B\n"));
Ok(())
});
}

#[test]
fn host_inline_reserve_stops_host_and_reports_real_errno_when_set_prop_for_fails() {
rt::testing::check(|| {
{
// Without entry or cleanup ownership, host_inline_apply fails with EINVAL (not EIO).
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, opts: HostOptions { inline: 10, mouse: true, kitty: true, probes: true }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
host_inline_reserve(&mut h, 4);
assert!(!h.is_tty());
assert_eq!(h.status(), libc::EINVAL);
let rc = Host::close(h);
assert_eq!(rc, libc::EINVAL);
Ok(())
}
});
}

#[test]
fn run_options_resolves_blood_term_clock_at_the_shell_edge() {
rt::testing::check(|| {
{
let _layer_3 = rt::sys::env::Test::provide();

assert!(!step_clock_wanted(run_options()));
rt::sys::env::Test::set("BLOOD_TERM_CLOCK", "step");
assert!(step_clock_wanted(run_options()));
Ok(())
}
});
}

#[test]
fn host_read_from_caps_infinite_wait_to_pending_lone_esc_and_preserves_split_csi_on_a_real_pipe() {
rt::testing::check(|| {
let ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_4: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !made {
false
} else {
let mut h = host_from_fds(-1, -1);
let mut s = input_stream();
let mut rx = Bytes::with_capacity(64);
// 1. Lone Esc: writer stays open with no follow-up bytes; poll wait caps to 25 ms and flushes KEY_ESCAPE.
let w1: bool = {
let b = &mut rt::filled::<u8>(27, 1)[..];
match 'try_5: {
Ok((match rt::host::os::libc::write(fds.write, b) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }) == 1)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
let n1: i64 = {
let buf = &mut rt::filled::<u8>(0, 64)[..];
let n: i64 = h.read_from(fds.read, s.wait_deadline(0), buf);
if n > 0 {
rt::push_bytes(&mut rx, &buf[..n as u64 as usize]);
}
n
};
let e1: Event = decode(&mut s, &rx, now_ns());
let dl1: u64 = s.wait_deadline(0);
let t_wait: u64 = now_ns();
let n2: i64 = {
let buf = &mut rt::filled::<u8>(0, 64)[..];
let n: i64 = h.read_from(fds.read, dl1, buf);
if n > 0 {
rt::push_bytes(&mut rx, &buf[..n as u64 as usize]);
}
n
};
let t_done: u64 = now_ns();
let e2: Event = decode(&mut s, &rx, t_done);
compact_input(&mut s, &mut rx);
// 2. Split CSI on the same pipe: ESC arrives first, then "[A" arrives before the 25 ms deadline.
let w2: bool = {
let b = &mut rt::filled::<u8>(27, 1)[..];
match 'try_6: {
Ok((match rt::host::os::libc::write(fds.write, b) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }) == 1)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
let n3: i64 = {
let buf = &mut rt::filled::<u8>(0, 64)[..];
let n: i64 = h.read_from(fds.read, s.wait_deadline(0), buf);
if n > 0 {
rt::push_bytes(&mut rx, &buf[..n as u64 as usize]);
}
n
};
let e3: Event = decode(&mut s, &rx, now_ns());
let w3: bool = {
let b = &mut rt::filled::<u8>(0, 2)[..];
b[0] = b'[';
b[1] = b'A';
match 'try_7: {
Ok((match rt::host::os::libc::write(fds.write, b) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }) == 2)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
let n4: i64 = {
let buf = &mut rt::filled::<u8>(0, 64)[..];
let n: i64 = h.read_from(fds.read, s.wait_deadline(0), buf);
if n > 0 {
rt::push_bytes(&mut rx, &buf[..n as u64 as usize]);
}
n
};
let e4: Event = decode(&mut s, &rx, now_ns());
let esc_dl_cleared: bool = s.deadline == 0;
h.active = false;
let _ = Host::close(h);
let _ = match 'try_8: {
match rt::os::close(rt::os::from_raw(fds.read)) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let _ = match 'try_9: {
match rt::os::close(rt::os::from_raw(fds.write)) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
let waited: u64 = t_done - t_wait;
let esc_ok: bool = w1 && n1 == 1 && matches!(e1, Event::None) && dl1 != 0 && n2 == 0 && e2 == (Event::Key { code: KEY_ESCAPE, mods: 0, kind: KEY_PRESS, key: KEY_ESCAPE, us_key: None }) && waited >= 20_000_000 && waited < 500_000_000;
let csi_ok: bool = w2 && n3 == 1 && matches!(e3, Event::None) && w3 && n4 == 2 && e4 == (Event::Key { code: KEY_UP, mods: 0, kind: KEY_PRESS, key: KEY_UP, us_key: None }) && esc_dl_cleared;
esc_ok && csi_ok
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r1_paste_split_at_cap_pixel_mode_order_host_policy_filter_short_buf_and_paste_resize_deferral() {
rt::testing::check(|| {
let term_end: [u8; 6] = [27, 91, 50, 48, 49, 126];
for sp in 1u64..6 {
let mut buf: Bytes = Bytes::with_capacity((6 + PASTE_MAX_BYTES + 6) as usize);
rt::push_bytes(&mut buf, b"\x1b[200~");
buf.resize((6 + PASTE_MAX_BYTES) as usize, b'a');
rt::push_bytes(&mut buf, &term_end[..sp as usize]);
let mut d: Decoder = decoder();
assert!(matches!(next_event(&buf, &mut d, false), Event::None) && !d.overflow);
rt::push_bytes(&mut buf, &term_end[sp as usize..6]);
let ev: Event = next_event(&buf, &mut d, false);
assert!(matches!(ev, Event::Paste(span) if span.len as u64 == PASTE_MAX_BYTES));
}
let mut over: Bytes = Bytes::with_capacity((6 + PASTE_MAX_BYTES + 7) as usize);
rt::push_bytes(&mut over, b"\x1b[200~");
over.resize((6 + PASTE_MAX_BYTES + 1) as usize, b'a');
rt::push_byte(&mut over, 27);
let mut dov: Decoder = decoder();
assert!(matches!(next_event(&over, &mut dov, false), Event::None) && dov.overflow);
let mut mp: Modes = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
mp.hear(Event::Mode { mode: 1016, value: 2 }, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(mp.want, 0);
mp.hear(Event::Resize { cols: 80, rows: 24, width: 800, height: 480, inband: true }, InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(mp.want, MODE_PIXELS);
let mut mp_off: Modes = Modes { mouse: false, want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, pixels_ok: false };
mp_off.hear(Event::Mode { mode: 1016, value: 2 }, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
mp_off.hear(Event::Resize { cols: 80, rows: 24, width: 800, height: 480, inband: true }, InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert_eq!(mp_off.want, 0);
let want_all: Modes = Modes { want: MODE_KITTY | MODE_PIXELS | MODE_THEME | MODE_UNICODE | ASK_GROUND, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
assert_eq!(host_allowed_modes(HostOptions { mouse: false, kitty: false, probes: false, inline: 0 }, want_all), 0);
assert_eq!((host_allowed_modes(HostOptions { inline: 4, mouse: true, kitty: true, probes: true }, want_all) & MODE_PIXELS), 0);
assert_eq!((host_allowed_modes(HostOptions { mouse: false, kitty: true, probes: true, inline: 0 }, want_all) & MODE_PIXELS), 0);
assert_eq!(host_allowed_modes(HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, want_all), (MODE_KITTY | MODE_PIXELS | MODE_THEME | MODE_UNICODE | ASK_GROUND));
let ok: bool = {
let mut h: Host = host_from_fds(-1, -1);
h.pending_resize = true;
let mut small: [u8; 16] = [0u8; 16];
let rc_short: i64 = h.read_from(-1, 0, &mut small);
let still_active: bool = h.is_tty() && h.pending_resize;
let mut big: [u8; 64] = [0u8; 64];
let rc_full: i64 = h.read_from(-1, 0, &mut big);
let got_resize: bool = rc_full > 0 && &big[..4] == b"\x1b[=4";
let cleared: bool = !h.pending_resize;
host_note_input_bytes(&mut h, b"\x1b[200~abc\x1b[=48;1;2;0;0t");
let in_p1: bool = host_in_paste(&h);
host_note_input_bytes(&mut h, b"def\x1b[201~");
let in_p2: bool = !host_in_paste(&h);
host_note_input_bytes(&mut h, b"\x1b[200~xy");
host_note_input_bytes(&mut h, b"\x03");
let in_p3_stay: bool = host_in_paste(&h);
host_note_input_bytes(&mut h, b"tail\x1b[201~");
let in_p3: bool = in_p3_stay && !host_in_paste(&h);
host_disarm(&mut h);
let _ = Host::close(h);
rc_short == HOST_READ_SHORT_BUF && still_active && got_resize && cleared && in_p1 && in_p2 && in_p3
};
assert!(ok);
Ok(())
});
}

pub(crate) fn ht_close_fd(fd: i32) {
if fd >= 0 {
let _ = match 'try_11: {
match rt::os::close(rt::os::from_raw(fd)) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
}

#[test]
fn r4_host_from_fds_isolates_mismatched_exitcleanup_slot_and_normalizes_host_status_sign() {
rt::testing::check(|| {
assert_eq!(host_norm_errno(0), 0);
assert_eq!(host_norm_errno(libc::EBADF), libc::EBADF);
assert_eq!(host_norm_errno(-libc::EIO), libc::EIO);
assert_eq!(host_norm_errno(-2147483647 - 1), libc::EIO);
let neg_stopped: i32 = {
let mut hs = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
host_stop(&mut hs, -libc::EIO);
let st: i32 = hs.status();
let rc: i32 = Host::close(hs);
if st == libc::EIO && rc == libc::EIO {
st
} else {
-1
}
};
assert_eq!(neg_stopped, libc::EIO);
{
let ok: bool = {
let _layer_15 = rt::sys::env::Empty::provide();

let mut pa: PipePair = PipePair { read: -1, write: -1 };
let mut pb: PipePair = PipePair { read: -1, write: -1 };
let p_ok: bool = (match 'try_12: {
let _ = match rt::host::sys::proc_sys::pipe(&mut pa) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }) && (match 'try_13: {
let _ = match rt::host::sys::proc_sys::pipe(&mut pb) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let reg_ok: bool = p_ok && (match 'try_14: {
let _ = match rt::os::exit_cleanup::register(pa.write, b"INV-A", -1, 0) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
// Borrowed host on pipe B must not emit or clear pipe A's ExitCleanup registration.
let mut hb: Host = Host::from_fds(pb.read, pb.write);
let mut e: Encoder = new_encoder(false);
let _ = tpt_define(&mut e, &vec![0x112233]);
let wrote_b: bool = hb.write(b"OK-B");
let shape_refused: bool = !hb.set_cursor_shape(CursorShape::Bar);
let color_refused: bool = !hb.set_cursor_color(1, 2, 3);
let pal_refused: bool = !hb.set_palette(&mut e);
let step_refused: bool = matches!(host_step(&mut hb, b"ON-B", b"OFF-B"), Err(..));
let rc_b: i32 = Host::close(hb);
let got_b: Str = ot_read_avail(pb.read);
let a_still_empty: bool = ot_read_avail(pa.read) == "";
// Borrowed host on pipe A without any mode/prop step also leaves caller's cleanup intact.
let ha_idle: Host = Host::from_fds(-1, pa.write);
let rc_ai: i32 = Host::close(ha_idle);
let a_still_empty2: bool = ot_read_avail(pa.read) == "";
// Pipe A's registration is still intact and flushes only when finished.
let fin_rc: i32 = rt::os::exit_cleanup::finish();
let got_a: Str = ot_read_avail(pa.read);
// Failed entry on a pipe returns positive ENOTTY.
let rejected: Host = host_open_fds(pa.read, pa.write, HostOptions { mouse: true, kitty: true, probes: true, inline: 0 });
let rej_ok: bool = !rejected.is_tty() && rejected.status() == ENOTTY;
let rej_rc: i32 = Host::close(rejected);
wrote_b && shape_refused && color_refused && pal_refused && step_refused && rc_b == 0 && got_b == "OK-B" && a_still_empty && rc_ai == 0 && a_still_empty2 && fin_rc == 0 && got_a == "INV-A" && rej_ok && rej_rc == ENOTTY
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(pa.read);
ht_close_fd(pa.write);
ht_close_fd(pb.read);
ht_close_fd(pb.write);
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r5_paste_timeout_expiry_delivers_deferred_resize_and_synthetic_reports_keep_paste_match() {
rt::testing::check(|| {
let ok: bool = {
let mut hp: Host = host_from_fds(-1, -1);
host_note_input_bytes_at(&mut hp, b"\x1b[200~", 100, false);
let p1: bool = host_in_paste(&hp) && host_frame_deadline(&hp) == 100 + PASTE_TIMEOUT_NS;
host_expire_framing_at(&mut hp, 100 + PASTE_TIMEOUT_NS - 1);
let p2: bool = host_in_paste(&hp);
host_expire_framing_at(&mut hp, 100 + PASTE_TIMEOUT_NS);
let p3: bool = !host_in_paste(&hp) && host_frame_deadline(&hp) == 0;
// Synthetic resize report interleaved inside a split ESC[200~ must not reset the pending prefix.
host_note_read_bytes(&mut hp, b"\x1b[2", false);
host_note_read_bytes(&mut hp, b"\x1b[=48;24;80;0;0t", true);
let p4: bool = !host_in_paste(&hp) && host_defer_report(&hp) && hp.frame_buf.len() as u64 - hp.frame_stream.cursor.at == 3;
host_note_read_bytes(&mut hp, b"00~", false);
let p5: bool = host_in_paste(&hp);
host_disarm(&mut hp);
let _ = Host::close(hp);
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_16: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let res: bool = if !made {
false
} else {
let mut h: Host = host_from_fds(fds.read, -1);
let t0: u64 = h.now();
let w_ok: bool = match 'try_17: {
Ok((match rt::host::os::libc::write(fds.write, b"\x1b[200~") { Ok(v) => v, Err(e) => break 'try_17 Err(e) }) == 6)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let mut buf: [u8; 64] = [0u8; 64];
let n1: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
let opened: bool = w_ok && n1 == 6 && host_in_paste(&h) && host_frame_deadline(&h) >= t0 + PASTE_TIMEOUT_NS;
h.pending_resize = true;
let n_def: i64 = { let deadline = h.now() + 2_000_000; h.read(deadline, &mut buf) };
let deferred: bool = n_def == 0 && host_in_paste(&h) && h.pending_resize;
let mut hd: Decoder = h.frame_stream.cursor;
hd.mode = InputMode::Paste { body: hd.at, deadline: 1, seen: 0 };
h.frame_stream.cursor = hd;
h.frame_stream.deadline = 1;
let n2: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
let delivered: bool = n2 > 0 && &buf[..6] == b"\x1b[=48;" && !host_in_paste(&h) && !h.pending_resize;
host_disarm(&mut h);
let _ = Host::close(h);
opened && deferred && delivered
};
ht_close_fd(fds.read);
ht_close_fd(fds.write);
p1 && p2 && p3 && p4 && p5 && res
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r5_host_read_from_returns_waiting_input_for_short_buffer_while_keeping_pending_resize() {
rt::testing::check(|| {
{
let ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_18: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let res: bool = if !made {
false
} else {
let mut h: Host = host_from_fds(fds.read, -1);
h.pending_resize = true;
let mut small: [u8; 16] = [0u8; 16];
let r1: i64 = h.read_from(fds.read, 0, &mut small);
let s1: bool = r1 == HOST_READ_SHORT_BUF && h.is_tty() && h.pending_resize;
let w_ok: bool = match 'try_19: {
Ok((match rt::host::os::libc::write(fds.write, b"abc") { Ok(v) => v, Err(e) => break 'try_19 Err(e) }) == 3)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let r2: i64 = h.read_from(fds.read, 0, &mut small);
let s2: bool = w_ok && r2 == 3 && &small[..3] == b"abc" && h.pending_resize;
let r3: i64 = h.read_from(fds.read, 0, &mut small);
let s3: bool = r3 == HOST_READ_SHORT_BUF && h.pending_resize;
let mut big: [u8; 64] = [0u8; 64];
let r4: i64 = h.read_from(fds.read, 0, &mut big);
let s4: bool = r4 > 0 && &big[..6] == b"\x1b[=48;" && !h.pending_resize;
host_disarm(&mut h);
let _ = Host::close(h);
s1 && s2 && s3 && s4
};
ht_close_fd(fds.read);
ht_close_fd(fds.write);
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r5_host_apply_tracks_only_successful_mode_writes_and_modes_hear_preserves_preexisting_modes() {
rt::testing::check(|| {
{
let ok: bool = {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_20: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let res: bool = if !made {
false
} else {
let cell: InputForm = InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 };
// 1. Failed apply (no cleanup slot -> EINVAL) must not mark MODE_THEME in on.
let mut hf: Host = Host::from_fds(fds.read, fds.write);
let mut mf: Modes = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
mf.hear(Event::Mode { mode: 2031, value: 2 }, cell);
let apply_fail: bool = !hf.apply(&mut mf);
let fail_state: bool = mf.on == 0 && (mf.tried & MODE_THEME) != 0 && mf.want == 0;
mf.hear(Event::Mode { mode: 2031, value: 2 }, cell);
let no_retry: bool = mf.want == 0;
mf.hear(Event::Background { light: true, rgb: None }, cell);
let no_ground: bool = mf.want == 0;
let _ = Host::close(hf);
// 2. Pre-existing 2031;1 and 1016;1 install no resets on close, while keeping ASK_GROUND for 2031.
let reg_ok: bool = match 'try_21: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let pre_ok: bool = if !reg_ok {
false
} else {
let mut hp: Host = Host { guard: HostGuard {  }, in_fd: fds.read, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let mut mp: Modes = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
mp.hear(Event::Mode { mode: 2031, value: 1 }, cell);
mp.hear(Event::Mode { mode: 1016, value: 1 }, cell);
let pre_bits: bool = mp.want == 0 && mp.on == 0 && (mp.preexisting & MODE_THEME) != 0 && (mp.preexisting & MODE_PIXELS) != 0;
let a1: bool = hp.apply(&mut mp) && ot_read_avail(fds.read) == "";
mp.hear(Event::Background { light: false, rgb: None }, cell);
let asks_bg: bool = mp.want == ASK_GROUND;
let a2: bool = hp.apply(&mut mp) && ot_read_avail(fds.read) == "\u{1b}]11;?\u{1b}\\" && mp.on == 0 && mp.tried == 0;
let _ = Host::close(hp);
let teardown: Str = ot_read_avail(fds.read);
pre_bits && a1 && asks_bg && a2 && !teardown.contains("2031l") && !teardown.contains("1016l")
};
apply_fail && fail_state && no_retry && no_ground && pre_ok
};
ht_close_fd(fds.read);
ht_close_fd(fds.write);
res
};
assert!(ok);
Ok(())
}
});
}

#[test]
fn r5_term_exit_rejects_reused_fd_number_after_close_and_dup_onto_same_slot() {
rt::testing::check(|| {
{
let ok: bool = {
let mut pa: PipePair = PipePair { read: -1, write: -1 };
let mut pb: PipePair = PipePair { read: -1, write: -1 };
let p_ok: bool = (match 'try_22: {
let _ = match rt::host::sys::proc_sys::pipe(&mut pa) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }) && (match 'try_23: {
let _ = match rt::host::sys::proc_sys::pipe(&mut pb) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let reg_ok: bool = p_ok && (match 'try_24: {
let _ = match rt::os::exit_cleanup::register(pa.write, b"INV-A", -1, 0) { Ok(v) => v, Err(e) => break 'try_24 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let mut dup_fd: i32 = -1;
let res: bool = if !reg_ok {
false
} else {
let n_fd: i32 = pa.write;
ht_close_fd(pa.write);
pa.write = -1;
let f_dupfd_cloexec: i32 = if cfg!(target_os = "linux") {
1030
} else {
67
};
dup_fd = match rt::host::os::libc::fcntl(pb.write, f_dupfd_cloexec, n_fd) { Ok(v) => v, Err(Errno { .. }) => -1, };
if dup_fd != n_fd {
false
} else {
let mut e: Encoder = new_encoder(false);
let _ = tpt_define(&mut e, &vec![0x112233]);
let mut hb: Host = Host::from_fds(-1, n_fd);
let b_refused: bool = !hb.set_cursor_shape(CursorShape::Bar) && !hb.set_cursor_color(1, 2, 3) && !hb.set_palette(&mut e) && matches!(host_step(&mut hb, b"ON-B", b"OFF-B"), Err(..));
let rc_b: i32 = Host::close(hb);
let a_empty1: bool = ot_read_avail(pa.read) == "";
let mut ho: Host = Host { guard: HostGuard {  }, in_fd: -1, out_fd: n_fd, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let o_refused: bool = !ho.set_cursor_shape(CursorShape::Bar);
let rc_o: i32 = Host::close(ho);
let a_empty2: bool = ot_read_avail(pa.read) == "";
let fin_rc: i32 = rt::os::exit_cleanup::finish();
let got_a: Str = ot_read_avail(pa.read);
let b_empty: bool = ot_read_avail(pb.read) == "";
b_refused && rc_b == 0 && a_empty1 && o_refused && rc_o == 0 && a_empty2 && fin_rc == 0 && got_a == "INV-A" && b_empty
}
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(dup_fd);
ht_close_fd(pa.read);
ht_close_fd(pa.write);
ht_close_fd(pb.read);
ht_close_fd(pb.write);
res
};
assert!(ok);
Ok(())
}
});
}

pub(crate) fn ht_fmt_str(code: u8, cols: u16, rows: u16, packed_pixels: u32) -> Str {
let mut buf: [u8; 64] = [0u8; 64];
let n: i64 = host_format_size_report(code, host_normalize_cells(cols, rows), packed_pixels, &mut buf);
if n < 0 {
Str::new()
} else {
rt::text::from_utf8_lossy(&buf[..n as u64 as usize])
}
}

pub(crate) fn ht_pty_partial_resize() -> Result<bool, Errno> {
let (master, peer) = tty_open_pty_master_and_path()?;
let end_25__ = 'defer_25: {
let fd: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_25 Err(e) };
let end_26__ = 'defer_26: {
let mut ws: SockValue = SockValue { bytes: [0u8; 128] };
// ws_row = 0, ws_col = 120, ws_xpixel = 960, ws_ypixel = 480.
rt::SockValue::put_u32_le(&mut ws, 0, (120u32 << 16) | 0);
rt::SockValue::put_u32_le(&mut ws, 4, (480u32 << 16) | 960);
let _ = match rt::host::os::libc::ioctl(master, tty_tiocswinsz(), &mut ws) { Ok(v) => v, Err(e) => break 'defer_26 Err(e) };
let mut h: Host = Host::from_fds(fd, fd);
let sz: Winsize = h.size();
h.pending_resize = true;
let mut buf: [u8; 64] = [0u8; 64];
let n: i64 = h.read(0, &mut buf);
host_disarm(&mut h);
let _ = Host::close(h);
Ok(sz == (Winsize { ws_row: 24, ws_col: 120, ws_xpixel: 960, ws_ypixel: 480 }) && n > 0 && &buf[..n as u64 as usize] == b"\x1b[=48;24;120;480;960t")
};
ht_close_fd(fd);
end_26__
};
ht_close_fd(master);
end_25__
}

#[test]
fn r6_host_size_and_host_size_report_code_normalize_partial_cell_dimensions_identically_while_keeping_pixels() {
rt::testing::check(|| {
let px: u32 = (960u32 << 16) | 480;
assert!(host_normalize_cells(120, 0) == winsize_cells(120, 24));
assert!(host_normalize_cells(0, 40) == winsize_cells(80, 40));
assert!(host_normalize_cells(0, 0) == winsize_cells(80, 24));
assert!(host_normalize_cells(132, 43) == winsize_cells(132, 43));
assert_eq!(&*ht_fmt_str(56, 120, 0, px), "\u{1b}[=48;24;120;480;960t");
assert_eq!(&*ht_fmt_str(56, 0, 40, 0), "\u{1b}[=48;40;80;0;0t");
assert_eq!(&*ht_fmt_str(56, 0, 0, 0), "\u{1b}[=48;24;80;0;0t");
assert_eq!(&*ht_fmt_str(57, 120, 0, 0), "\u{1b}[=49;24;120;0;0t");
assert_eq!(&*ht_fmt_str(57, 0, 0, 0), "\u{1b}[=49;24;80;0;0t");
let mut short: [u8; 8] = [0u8; 8];
assert_eq!(host_format_size_report(56, winsize_cells(120, 24), px, &mut short), HOST_READ_SHORT_BUF);
// Screen starting at 80x24 applies the normalized 120x24 report, and a direct zero-size
// resume report (`CSI =49;0;0;0;0t`) still forces a redraw without resizing away.
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 24);
let _ = put_str(&mut u.grid, 0, 0, "hi", default_style());
assert!(u.present(1) > 0 && u.present(1) == 0);
u.keys_from_start();
u.fresh_report = true;
let ev1: Event = u.read_event_at(b"\x1b[=48;24;120;0;0t", 10);
assert!(ev1 == (Event::Resize { cols: 120, rows: 24, width: 0, height: 0, inband: false }));
assert!(u.cols == 120 && u.rows == 24);
assert!(u.present(1) > 0 && u.present(1) == 0);
u.keys_from_start();
u.fresh_report = true;
let ev2: Event = u.read_event_at(b"\x1b[=49;0;0;0;0t", 20);
assert!(ev2 == (Event::Resize { cols: 0, rows: 0, width: 0, height: 0, inband: false }));
assert!(u.cols == 120 && u.rows == 24 && u.stale(1) && u.present(1) > 0);
let host_ok: bool = {
let fallback_ok: bool = {
let mut h: Host = Host::from_fds(-1, -1);
let mut buf48: [u8; 64] = [0u8; 64];
let n48: i64 = host_size_report_code(&h, 56, &mut buf48);
let mut buf49: [u8; 64] = [0u8; 64];
let n49: i64 = host_size_report_code(&h, 57, &mut buf49);
let sz: Winsize = h.size();
host_disarm(&mut h);
let _ = Host::close(h);
sz == winsize_cells(80, 24) && n48 > 0 && &buf48[..n48 as u64 as usize] == b"\x1b[=48;24;80;0;0t" && n49 > 0 && &buf49[..n49 as u64 as usize] == b"\x1b[=49;24;80;0;0t"
};
let pty_ok: bool = {
match ht_pty_partial_resize() { Ok(v) => v, Err(Errno { .. }) => false, }
};
fallback_ok && pty_ok
};
assert!(host_ok);
Ok(())
});
}

#[test]
fn r6_modes_hear_cancels_queued_enable_on_later_preexisting_or_unavailable_decrpm_and_host_apply_excludes_preexisting() {
rt::testing::check(|| {
let cell: InputForm = InputForm { w: 10, h: 20, pixels: false, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 };
// 1. Preexisting (1) cancels queued enable (2) for 2031, 2027, and 1016; permanent set (3) too.
let mut m: Modes = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
m.hear(Event::Mode { mode: 2031, value: 2 }, cell);
m.hear(Event::Mode { mode: 2027, value: 2 }, cell);
m.hear(Event::Mode { mode: 1016, value: 2 }, cell);
assert_eq!(m.want, (MODE_THEME | MODE_UNICODE | MODE_PIXELS));
m.hear(Event::Mode { mode: 2031, value: 1 }, cell);
m.hear(Event::Mode { mode: 2027, value: 1 }, cell);
m.hear(Event::Mode { mode: 1016, value: 1 }, cell);
assert!(m.want == 0 && !m.pixels_ok && m.preexisting == (MODE_THEME | MODE_UNICODE | MODE_PIXELS));
// A subsequent resize must not re-queue 1016 after it became preexisting.
m.hear(Event::Resize { cols: 80, rows: 24, width: 800, height: 480, inband: true }, cell);
assert_eq!(m.want, 0);
let mut m3: Modes = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
m3.hear(Event::Mode { mode: 2031, value: 2 }, cell);
m3.hear(Event::Mode { mode: 2027, value: 2 }, cell);
m3.hear(Event::Mode { mode: 1016, value: 2 }, cell);
m3.hear(Event::Mode { mode: 2031, value: 3 }, cell);
m3.hear(Event::Mode { mode: 2027, value: 3 }, cell);
m3.hear(Event::Mode { mode: 1016, value: 3 }, cell);
assert!(m3.want == 0 && !m3.pixels_ok && m3.preexisting == (MODE_THEME | MODE_UNICODE | MODE_PIXELS));
// 2. Unavailable (0 or 4) cancels queued enable (2) and clears preexisting.
let mut mu: Modes = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
mu.hear(Event::Mode { mode: 2031, value: 2 }, cell);
mu.hear(Event::Mode { mode: 2027, value: 2 }, cell);
mu.hear(Event::Mode { mode: 1016, value: 2 }, cell);
mu.hear(Event::Mode { mode: 2031, value: 0 }, cell);
mu.hear(Event::Mode { mode: 2027, value: 4 }, cell);
mu.hear(Event::Mode { mode: 1016, value: 4 }, cell);
assert!(mu.want == 0 && mu.preexisting == 0 && !mu.pixels_ok);
// 3. Clearing cell dimensions cancels a queued 1016 enable while keeping pixels_ok for later.
let mut mr: Modes = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
mr.hear(Event::Mode { mode: 1016, value: 2 }, cell);
assert_eq!(mr.want, MODE_PIXELS);
mr.hear(Event::Resize { cols: 80, rows: 24, width: 0, height: 0, inband: true }, InputForm { pixels: false, w: 0, h: 0, us_keys: false, kitty_active: false, expect_cpr: false, held_buttons: 0 });
assert!(mr.want == 0 && mr.pixels_ok);
mr.hear(Event::Resize { cols: 80, rows: 24, width: 800, height: 480, inband: true }, cell);
assert_eq!(mr.want, MODE_PIXELS);
// 4. Host.apply emits nothing and registers no resets after 2 -> 1 or when preexisting bits are set directly.
let apply_ok: bool = {
{
let mut fds: PipePair = PipePair { read: -1, write: -1 };
let made: bool = match 'try_27: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_27 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let reg_ok: bool = made && (match 'try_28: {
let _ = match rt::os::exit_cleanup::register(fds.write, b"", -1, 0) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let res: bool = if !reg_ok {
false
} else {
let mut h: Host = Host { guard: HostGuard {  }, in_fd: fds.read, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let a1: bool = h.apply(&mut m) && ot_read_avail(fds.read) == "" && m.on == 0 && m.tried == 0;
let mut direct: Modes = Modes { want: MODE_THEME | MODE_UNICODE | MODE_PIXELS | ASK_GROUND, preexisting: MODE_THEME | MODE_UNICODE | MODE_PIXELS, on: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
let a2: bool = h.apply(&mut direct) && ot_read_avail(fds.read) == "\u{1b}]11;?\u{1b}\\" && direct.want == 0 && direct.on == 0 && direct.tried == 0;
let _ = Host::close(h);
let teardown: Str = ot_read_avail(fds.read);
a1 && a2 && !teardown.contains("2031l") && !teardown.contains("2027l") && !teardown.contains("1016l")
};
if !res && reg_ok {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.read);
ht_close_fd(fds.write);
res
}
};
assert!(apply_ok);
Ok(())
});
}

#[test]
fn win_host_set_inline_replaces_existing_inline_teardown_slot_in_place() {
rt::testing::check(|| {
{
let mut st = win_console_empty();
let first = host_inline_off(4);
st.undo.push(first);
let mut later = Bytes::with_capacity(8);
rt::push_bytes(&mut later, "\u{1b}[<u".as_bytes());
st.undo.push(later);
st.inline_undo_idx = Some(0);
let grown = host_inline_off(10);
assert!(win_host_set_inline(&mut st, b"", &grown));
assert_eq!(st.undo.len() as u64, 2);
assert!(&st.undo[0] == b"\x1b8\x1b[0m\r\x1b[9B\n");
assert!(&st.undo[1] == b"\x1b[<u");
// Non-empty `on` on an already-registered inline slot is rejected.
assert!(!win_host_set_inline(&mut st, b"x", &grown));
// Empty `off` is rejected.
assert!(!win_host_set_inline(&mut st, b"", b""));
Ok(())
}
});
}

#[test]
fn host_read_from_and_host_write_propagate_real_errno_into_host_stop() {
rt::testing::check(|| {
assert_eq!(host_fail_errno(0), 1);
assert_eq!(host_fail_errno(libc::EIO), libc::EIO);
assert_eq!(host_fail_errno(-libc::EBADF), libc::EBADF);
assert_eq!(host_fail_errno(-2147483647 - 1), libc::EIO);
assert_eq!(host_fail_errno_i64(0), 1);
assert_eq!(host_fail_errno_i64(-(libc::EPIPE as i64)), libc::EPIPE);
assert_eq!(host_fail_errno_i64(-(libc::EIO as i64)), libc::EIO);
assert_eq!(host_fail_errno_i64(-2147483648), libc::EIO);
assert_eq!(host_fail_errno_i64(2147483648), libc::EIO);
assert_eq!(host_write_loop(b"hi", |chunk| chunk.len() as u64 as i64, || 1), 0);
assert_eq!(host_write_loop(b"hi", |_| -(libc::EPIPE as i64), || 1), libc::EPIPE);
assert_eq!(host_write_loop(b"hi", |_| -(libc::EIO as i64), || 1), libc::EIO);
assert_eq!(host_write_loop(b"hi", |_| 0, || 1), 1);
assert_eq!(host_write_loop(b"hi", |_| 99, || 1), libc::EIO);
assert_eq!(host_write_loop(b"hi", |_| -(libc::EAGAIN as i64), || -libc::EBADF), libc::EBADF);
match target_os() {
Os::Linux | Os::MacOs => {
let ok: bool = {
let empty = &mut rt::filled::<u8>(0, 0)[..];
let mut buf: [u8; 64] = [0u8; 64];
// 1. Empty destination buffer stops the host with EINVAL (not hardcoded 1).
let mut h_empty: Host = host_from_fds(-1, -1);
let r_empty: i64 = h_empty.read_from(-1, 0, empty);
let st_empty: i32 = h_empty.status();
let rc_empty: i32 = Host::close(h_empty);
// 2. read_from on invalid fd (-1) fails in wait with EBADF (relies on
// HostSys.wait(-1, ...) returning -EBADF directly).
let mut h_neg: Host = host_from_fds(-1, -1);
let r_neg: i64 = h_neg.read_from(-1, 0, &mut buf);
let st_neg: i32 = h_neg.status();
let rc_neg: i32 = Host::close(h_neg);
// 3. read_from on a just-closed pipe read end fails read with EBADF (bounded 100 ms deadline).
let mut closed_fd: i32 = -1;
let mut p_closed = PipePair { read: -1, write: -1 };
let closed_made: bool = match 'try_29: {
let _ = match rt::host::sys::proc_sys::pipe(&mut p_closed) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let badf_ok: bool = if !closed_made {
false
} else {
closed_fd = p_closed.read;
ht_close_fd(p_closed.read);
ht_close_fd(p_closed.write);
let mut h_bad: Host = host_from_fds(closed_fd, -1);
let r_bad: i64 = { let deadline = h_bad.now() + 100_000_000; h_bad.read_from(closed_fd, deadline, &mut buf) };
let st_bad: i32 = h_bad.status();
let rc_bad: i32 = Host::close(h_bad);
r_bad == -1 && st_bad == libc::EBADF && rc_bad == libc::EBADF
};
// 4. read_from on a directory fd fails read with EISDIR (distinct from EBADF).
let dir_fd: i32 = match rt::host::os::libc::open("/", rt::os::O_RDONLY, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let isdir_ok: bool = if dir_fd < 0 {
false
} else {
let mut h_dir: Host = host_from_fds(dir_fd, -1);
let r_dir: i64 = h_dir.read_from(dir_fd, 0, &mut buf);
let st_dir: i32 = h_dir.status();
let rc_dir: i32 = Host::close(h_dir);
ht_close_fd(dir_fd);
r_dir == -1 && st_dir == libc::EISDIR && rc_dir == libc::EISDIR
};
// 5. Clean EOF on a pipe still stops with status 0.
let mut p_eof = PipePair { read: -1, write: -1 };
let eof_made: bool = match 'try_30: {
let _ = match rt::host::sys::proc_sys::pipe(&mut p_eof) { Ok(v) => v, Err(e) => break 'try_30 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let eof_ok: bool = if !eof_made {
false
} else {
ht_close_fd(p_eof.write);
let mut h_eof: Host = host_from_fds(p_eof.read, -1);
let r_eof: i64 = h_eof.read_from(p_eof.read, 0, &mut buf);
let st_eof: i32 = h_eof.status();
let rc_eof: i32 = Host::close(h_eof);
ht_close_fd(p_eof.read);
r_eof == -1 && st_eof == 0 && rc_eof == 0
};
// 6. write to a pipe with a closed reader stops with EPIPE.
let mut p_pipe = PipePair { read: -1, write: -1 };
let pipe_made: bool = match 'try_31: {
let _ = match rt::host::sys::proc_sys::pipe(&mut p_pipe) { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let epipe_ok: bool = if !pipe_made {
false
} else {
ht_close_fd(p_pipe.read);
let mut h_ep: Host = host_from_fds(-1, p_pipe.write);
let w_ep: bool = h_ep.write(b"ping");
let st_ep: i32 = h_ep.status();
let rc_ep: i32 = Host::close(h_ep);
ht_close_fd(p_pipe.write);
!w_ep && st_ep == libc::EPIPE && rc_ep == libc::EPIPE
};
// 7. write to an invalid fd (-1) stops with EBADF.
let mut h_wbad: Host = host_from_fds(-1, -1);
let w_bad: bool = h_wbad.write(b"ping");
let st_wbad: i32 = h_wbad.status();
let rc_wbad: i32 = Host::close(h_wbad);
r_empty == -1 && st_empty == libc::EINVAL && rc_empty == libc::EINVAL && r_neg == -1 && st_neg == libc::EBADF && rc_neg == libc::EBADF && badf_ok && isdir_ok && eof_ok && epipe_ok && !w_bad && st_wbad == libc::EBADF && rc_wbad == libc::EBADF
};
assert!(ok);
Ok(())
},
_ => {
Ok(())
},
}
});
}

#[test]
fn r10_host_inline_reserve_records_real_errno_and_rolls_back_via_bounded_abort_enter() {
rt::testing::check(|| {
let ok: bool = {
let _layer_34 = rt::sys::env::Empty::provide();

// 1. Closed pipe read end -> set_prop_for fails with EPIPE (not EIO).
let mut pc = PipePair { read: -1, write: -1 };
let made_c: bool = rt::host::sys::proc_sys::pipe(&mut pc).is_ok();
let epipe_ok: bool = if !made_c {
false
} else {
let reg_c: bool = rt::os::exit_cleanup::register(pc.write, b"INV", -1, 0).is_ok();
ht_close_fd(pc.read);
if !reg_c {
false
} else {
let mut h_ep = Host { guard: HostGuard {  }, in_fd: -1, out_fd: pc.write, active: true, status: 0, opts: HostOptions { inline: 4, mouse: true, kitty: true, probes: true }, entered: true, owns_cleanup: true, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
host_inline_reserve(&mut h_ep, 4);
let st: i32 = h_ep.status();
let inactive: bool = !h_ep.is_tty();
let rc: i32 = Host::close(h_ep);
inactive && st == libc::EPIPE && rc == libc::EPIPE
}
};
let _ = rt::os::exit_cleanup::clear();
ht_close_fd(pc.write);
// 2. Full pipe -> failed host_inline_reserve uses bounded abort_enter (not unbounded finish_for),
//    and host_ask times out with ETIMEDOUT instead of hanging on poll(-1).
let mut pf = PipePair { read: -1, write: -1 };
let made_f: bool = rt::host::sys::proc_sys::pipe(&mut pf).is_ok();
let nb_ok: bool = made_f && rt::host::os::libc::fcntl(pf.write, rt::os::F_SETFL, rt::os::O_NONBLOCK).is_ok();
let full_ok: bool = if !nb_ok {
false
} else {
let chunk: [u8; 4096] = [65u8; 4096];
let one: [u8; 1] = [65u8; 1];
for _i in 0u64..512 {
if matches!(rt::host::os::libc::write(pf.write, &chunk), Err(..)) {
break;
}
}
for _j in 0u64..8192 {
if matches!(rt::host::os::libc::write(pf.write, &one), Err(..)) {
break;
}
}
let is_full: bool = rt::os::term_poll(pf.write, rt::os::POLLOUT, 0) == 0;
let reg_f: bool = is_full && rt::os::exit_cleanup::register(pf.write, b"INV", -1, 0).is_ok();
let abort_ok: bool = if !reg_f {
false
} else {
let mut h_full = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, opts: HostOptions { inline: 4, mouse: true, kitty: true, probes: true }, entered: true, owns_cleanup: true, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let t0: u64 = now_ns();
host_inline_reserve(&mut h_full, 4);
let dt: u64 = now_ns() - t0;
let cleared: bool = rt::os::exit_cleanup::step(b"", b"") == libc::EINVAL;
let st: i32 = h_full.status();
let inactive: bool = !h_full.is_tty();
let rc: i32 = Host::close(h_full);
inactive && st == libc::EINVAL && rc == libc::EINVAL && cleared && dt < 2_000_000_000
};
// Clear O_NONBLOCK so the pipe is strictly blocking when host_ask runs, proving
// write_until avoids any poll-then-write TOCTOU and restores blocking flags afterward.
let blk_ok: bool = rt::host::os::libc::fcntl(pf.write, rt::os::F_SETFL, 0).is_ok();
let mut h_ask = Host { guard: HostGuard {  }, in_fd: -1, out_fd: pf.write, active: true, status: 0, opts: HostOptions { probes: true, mouse: true, kitty: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let t1: u64 = now_ns();
host_ask(&mut h_ask);
let dt_ask: u64 = now_ns() - t1;
let flags_after: i32 = match rt::host::os::libc::fcntl(pf.write, rt::os::F_GETFL, 0) {
Ok(v) => v,
Err(..) => -1,
};
let still_blocking: bool = flags_after >= 0 && (flags_after & rt::os::O_NONBLOCK) == 0;
let ask_inactive: bool = !h_ask.is_tty();
let ask_st: i32 = h_ask.status();
let ask_rc: i32 = Host::close(h_ask);
let ask_ok: bool = blk_ok && still_blocking && ask_inactive && ask_st == libc::ETIMEDOUT && ask_rc == libc::ETIMEDOUT && dt_ask < 2_000_000_000;
is_full && abort_ok && ask_ok
};
let _ = rt::os::exit_cleanup::clear();
ht_close_fd(pf.read);
ht_close_fd(pf.write);
epipe_ok && full_ok
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_note_host_resize_syncs_synthetic_pixel_geometry_clamps_tall_rows_and_respects_in_band_source() {
rt::testing::check(|| {
let mut s: InputStream = input_stream();
let ws: Winsize = Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 800, ws_ypixel: 480 };
let ev: Event = note_host_resize(&mut s, ws);
assert!(ev == (Event::Resize { cols: 80, rows: 24, width: 800, height: 480, inband: false }));
assert!(s.cursor.form.w == 10 && s.cursor.form.h == 20 && s.cursor.pixels_source == 1);
// Rows above MAX_TERM_ROWS clamp the reported rows while preserving exact pixels per cell.
let tall_rows: u32 = MAX_TERM_ROWS + 100;
let ws_tall: Winsize = Winsize { ws_row: tall_rows as u16, ws_col: 10, ws_xpixel: 100, ws_ypixel: (tall_rows * 20) as u16 };
let ev_tall: Event = note_host_resize(&mut s, ws_tall);
assert!(ev_tall == (Event::Resize { cols: 10, rows: MAX_TERM_ROWS, width: 100, height: MAX_TERM_ROWS * 20, inband: false }));
assert!(s.cursor.form.w == 10 && s.cursor.form.h == 20 && s.cursor.pixels_source == 1);
// A later synthetic report with no pixels clears a synthetic host-pixel cache.
let ws_zero: Winsize = Winsize { ws_row: tall_rows as u16, ws_col: 10, ws_xpixel: 0, ws_ypixel: 0 };
let _ = note_host_resize(&mut s, ws_zero);
assert!(s.cursor.form.w == 0 && s.cursor.form.h == 0 && s.cursor.pixels_source == 0);
// In-band cell geometry is authoritative: a host report without pixels keeps it.
let mut s2: InputStream = input_stream();
let ev_in: Event = decode(&mut s2, b"\x1b[48;24;80;480;800t", 0);
assert!(ev_in == (Event::Resize { cols: 80, rows: 24, width: 800, height: 480, inband: true }));
assert!(s2.cursor.form.w == 10 && s2.cursor.form.h == 20 && s2.cursor.pixels_source == 2);
let ws_in_zero: Winsize = Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
let _ = note_host_resize(&mut s2, ws_in_zero);
assert!(s2.cursor.form.w == 10 && s2.cursor.form.h == 20 && s2.cursor.pixels_source == 2);
// Zero cell axes are not a size report and leave cached geometry untouched.
let mut s3: InputStream = input_stream();
let _ = note_host_resize(&mut s3, ws);
let ws_no_col: Winsize = Winsize { ws_row: 24, ws_col: 0, ws_xpixel: 800, ws_ypixel: 480 };
let ws_no_row: Winsize = Winsize { ws_row: 0, ws_col: 80, ws_xpixel: 800, ws_ypixel: 480 };
let ws_no_col_zero: Winsize = Winsize { ws_row: 24, ws_col: 0, ws_xpixel: 0, ws_ypixel: 0 };
let ws_no_row_zero: Winsize = Winsize { ws_row: 0, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
let _ = note_host_resize(&mut s3, ws_no_col);
let _ = note_host_resize(&mut s3, ws_no_row);
let _ = note_host_resize(&mut s3, ws_no_col_zero);
let _ = note_host_resize(&mut s3, ws_no_row_zero);
assert!(s3.cursor.form.w == 10 && s3.cursor.form.h == 20 && s3.cursor.pixels_source == 1);
Ok(())
});
}

#[derive(Clone, Debug)]
pub(crate) struct ScreenProbeCase {
pub(crate) term_name: Str,
pub(crate) sty: Option<Str>,
pub(crate) tmux: Option<Str>,
pub(crate) zellij: Option<Str>,
pub(crate) program: Option<Str>,
pub(crate) remote: bool,
pub(crate) force_truecolor: bool,
pub(crate) options: HostOptions,
pub(crate) expect_dcs: bool,
}

#[test]
fn host_ask_omits_xtgettcap_rgb_and_tc_dcs_probes_inside_gnu_screen_and_keeps_them_elsewhere() {
rt::testing::check(|| {
let cases: [ScreenProbeCase; 16] = [ScreenProbeCase { term_name: Str::lit("screen"), expect_dcs: false, sty: None, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen-256color"), expect_dcs: false, sty: None, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen.xterm-256color"), expect_dcs: false, sty: None, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen"), remote: true, expect_dcs: false, sty: None, tmux: None, zellij: None, program: None, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("xterm-256color"), sty: Some(Str::lit("1234.pts-0.host")), expect_dcs: false, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("xterm-256color"), sty: Some(Str::new()), expect_dcs: false, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen-256color"), sty: Some(Str::lit("1234.pts-0.host")), force_truecolor: true, expect_dcs: false, tmux: None, zellij: None, program: None, remote: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen-256color"), sty: Some(Str::lit("1234.pts-0.host")), tmux: Some(Str::lit("/tmp/tmux-1/default,1,0")), expect_dcs: false, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("screen")), expect_dcs: false, sty: None, tmux: None, zellij: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen"), options: HostOptions { mouse: false, kitty: false, probes: true, inline: 0 }, expect_dcs: false, sty: None, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false }, ScreenProbeCase { term_name: Str::lit("screen"), options: HostOptions { mouse: true, kitty: true, probes: false, inline: 0 }, expect_dcs: false, sty: None, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false }, ScreenProbeCase { term_name: Str::lit("xterm-256color"), expect_dcs: true, sty: None, tmux: None, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen-256color"), tmux: Some(Str::lit("/tmp/tmux-1/default,1,0")), expect_dcs: true, sty: None, zellij: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("screen-256color"), zellij: Some(Str::lit("0")), expect_dcs: true, sty: None, tmux: None, program: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("tmux-256color"), program: Some(Str::lit("screen")), expect_dcs: true, sty: None, tmux: None, zellij: None, remote: false, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }, ScreenProbeCase { term_name: Str::lit("xterm-256color"), program: Some(Str::lit("screen")), remote: true, expect_dcs: true, sty: None, tmux: None, zellij: None, force_truecolor: false, options: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 } }];
let tail_full = "\u{1b}[>q\u{1b}]11;?\u{1b}\\\u{1b}[?2031$p\u{1b}[?2027$p\u{1b}[?1016$p\u{1b}[?2026$p\u{1b}[?u\u{1b}[c";
let tail_plain = "\u{1b}[>q\u{1b}]11;?\u{1b}\\\u{1b}[?2031$p\u{1b}[?2027$p\u{1b}[?2026$p\u{1b}[c";
let with_dcs = rt::text(&[&"\u{1b}P+q524742\u{1b}\\\u{1b}P+q5463\u{1b}\\", &tail_full]);
{
let mut pipe = PipePair { read: -1, write: -1 };
assert!(rt::host::sys::proc_sys::pipe(&mut pipe).is_ok());
let end_35__ = {
for row in cases.iter() {
let (still_active, rc, got) = {
let _layer_37 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("TERM", &row.term_name);
if let Some(v) = &row.sty {
rt::sys::env::Test::set("STY", v);
}
if let Some(v) = &row.tmux {
rt::sys::env::Test::set("TMUX", v);
}
if let Some(v) = &row.zellij {
rt::sys::env::Test::set("ZELLIJ", v);
}
if let Some(v) = &row.program {
rt::sys::env::Test::set("TERM_PROGRAM", v);
}
if row.remote {
rt::sys::env::Test::set("SSH_CONNECTION", "1");
}
if row.force_truecolor {
rt::sys::env::Test::set("BLOOD_TERM_TRUECOLOR", "1");
}
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: pipe.write, active: true, status: 0, opts: row.options, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
host_ask(&mut h);
let active = h.is_tty();
let code = Host::close(h);
(active, code, ot_read_avail(pipe.read))
};
assert!(still_active);
assert_eq!(rc, 0);
assert!(got.contains("\u{1b}P+q") == row.expect_dcs);
if !row.options.probes {
assert_eq!(&*got, "\u{1b}[?u\u{1b}[c");
} else if !row.options.mouse {
assert_eq!(&*got, AsRef::<str>::as_ref(&tail_plain));
} else if row.expect_dcs {
assert_eq!(&*got, &*with_dcs);
} else {
assert_eq!(&*got, AsRef::<str>::as_ref(&tail_full));
}
}
Ok(())
};
{
ht_close_fd(pipe.read);
ht_close_fd(pipe.write);
}
end_35__
}
});
}

#[test]
fn resolve_winsize_picks_first_non_zero_axis_across_out_in_and_cached() {
rt::testing::check(|| {
let cached = Winsize { ws_row: 43, ws_col: 132, ws_xpixel: 1056, ws_ypixel: 688 };
let out_dims: [(u16, u16); 4] = [(0, 0), (100, 0), (0, 30), (100, 30)];
let in_dims: [(u16, u16); 4] = [(0, 0), (120, 0), (0, 40), (120, 40)];
for oi in 0u64..5 {
let (oc, or_) = if oi == 0 {
(0u16, 0u16)
} else {
out_dims[(oi - 1) as usize]
};
let out_ws: Option<rt::sys::Winsize> = if oi == 0 {
None
} else {
Some(rt::sys::Winsize { cols: oc, rows: or_, x_pixels: 800, y_pixels: 480 })
};
for ii in 0u64..5 {
let (ic, ir) = if ii == 0 {
(0u16, 0u16)
} else {
in_dims[(ii - 1) as usize]
};
let in_ws: Option<rt::sys::Winsize> = if ii == 0 {
None
} else {
Some(rt::sys::Winsize { cols: ic, rows: ir, x_pixels: 960, y_pixels: 640 })
};
let got = resolve_winsize(out_ws, in_ws, cached);
if oc == 0 && or_ == 0 && ic == 0 && ir == 0 {
assert!(got.is_none());
} else {
let (ws_xpixel, ws_ypixel) = if oc > 0 || or_ > 0 {
(800u16, 480u16)
} else {
(960, 640)
};
let ws_col = if oc > 0 {
oc
} else if ic > 0 {
ic
} else {
cached.ws_col
};
let ws_row = if or_ > 0 {
or_
} else if ir > 0 {
ir
} else {
cached.ws_row
};
assert!(got == (Some(Winsize { ws_row, ws_col, ws_xpixel, ws_ypixel })));
}
}
}
Ok(())
});
}

pub(crate) fn configure_pty_cells(fd: i32, cols: u16, rows: u16) -> Result<(), Errno> {
let mut ws = SockValue { bytes: [0u8; 128] };
rt::SockValue::put_u32_le(&mut ws, 0, ((cols as u32) << 16) | rows as u32);
let _ = rt::host::os::libc::ioctl(fd, tty_tiocswinsz(), &mut ws)?;
Ok(())
}

pub(crate) fn check_host_size_fallback_pty() -> Result<(), Errno> {
let (master_in, peer_in) = tty_open_pty_master_and_path()?;
let mut in_open: bool = true;
let end_40__ = 'defer_40: {
let slave_in: i32 = match rt::host::os::libc::open(&peer_in, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_40 Err(e) };
let end_41__ = 'defer_41: {
let (master, peer) = match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'defer_41 Err(e) };
let mut m_open: bool = true;
let end_42__ = 'defer_42: {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_42 Err(e) };
let end_43__ = 'defer_43: {
match configure_pty_cells(master_in, 120, 40) { Ok(v) => v, Err(e) => break 'defer_43 Err(e) };
match configure_pty_cells(master, 0, 0) { Ok(v) => v, Err(e) => break 'defer_43 Err(e) };
let mut split = Host::from_fds(slave_in, slave);
let zero_sz = split.size();
host_disarm(&mut split);
let _ = Host::close(split);
assert!(zero_sz == winsize_cells(120, 40));
let mut pipe = PipePair { read: -1, write: -1 };
let _ = match rt::host::sys::proc_sys::pipe(&mut pipe) { Ok(v) => v, Err(e) => break 'defer_43 Err(e) };
let end_44__ = {
let end_45__ = 'defer_45: {
let mut borrowed = Host::from_fds(slave_in, pipe.write);
let piped_sz = borrowed.size();
let wch = WakeChannel::open();
let bor_wait: i32 = wch.wait_host(&mut borrowed, -1, 0);
WakeChannel::close(wch);
let mut bor_read = Host::from_fds(slave_in, pipe.write);
let br_before: bool = bor_read.size_probed;
let mut probe_buf: [u8; 64] = [0u8; 64];
let br_n: i64 = bor_read.read_from(slave_in, 1, &mut probe_buf);
let br_after: bool = bor_read.size_probed;
let mut pipe_only = Host::from_fds(pipe.read, pipe.write);
let po_before: bool = pipe_only.size_probed;
let po_n: i64 = pipe_only.read_from(pipe.read, 1, &mut probe_buf);
let po_after: bool = pipe_only.size_probed;
let po_last = pipe_only.last_size;
host_disarm(&mut pipe_only);
let _ = Host::close(pipe_only);
tty_test_close(master_in);
in_open = false;
let bor_hup_sz = borrowed.size();
let br_hup_sz = bor_read.size();
host_disarm(&mut borrowed);
let _ = Host::close(borrowed);
host_disarm(&mut bor_read);
let _ = Host::close(bor_read);
assert!(piped_sz == winsize_cells(120, 40));
assert!(bor_wait >= 0);
assert!(!br_before && br_n == 0 && br_after);
assert!(!po_before && po_n == 0 && po_after && po_last == winsize_cells(80, 24));
if cfg!(target_os = "linux") {
assert!(query_winsize(slave_in).is_none());
}
assert!(bor_hup_sz == winsize_cells(120, 40));
assert!(br_hup_sz == winsize_cells(120, 40));
match configure_pty_cells(master, 100, 32) { Ok(v) => v, Err(e) => break 'defer_45 Err(e) };
let pid: i32 = rt::os::current_pid() as i32;
let mut h = {
let _layer_46 = rt::sys::env::Empty::provide();

host_open_fds(slave, slave, HostOptions { kitty: false, probes: false, mouse: true, inline: 0 })
};
let init_cached = h.last_size;
let r1_ok: bool = configure_pty_cells(master, 132, 43).is_ok();
let s1_ok: bool = rt::host::sys::proc_sys::kill(pid, rt::os::SIGWINCH) == 0;
let mut buf: [u8; 64] = [0u8; 64];
let rn: i64 = { let deadline = h.now() + 2_000_000_000; h.read(deadline, &mut buf) };
let cached_read = h.last_size;
let r2_ok: bool = configure_pty_cells(master, 140, 45).is_ok();
let s2_ok: bool = rt::host::sys::proc_sys::kill(pid, rt::os::SIGWINCH) == 0;
let wch2 = WakeChannel::open();
let wbits: i32 = wch2.wait_host(&mut h, -1, 2_000_000_000);
let mut pend = Host::from_fds(slave, slave);
pend.size_probed = true;
pend.last_size = winsize_cells(80, 24);
pend.pending_resize = true;
pend.pending_resume = true;
let pbits: i32 = wch2.wait_host(&mut pend, -1, 0);
let pend_sz = pend.last_size;
host_disarm(&mut pend);
let _ = Host::close(pend);
WakeChannel::close(wch2);
let mut stopped = Host::from_fds(slave, slave);
host_disarm(&mut stopped);
refresh_posix_size(&mut stopped);
let stopped_probed: bool = stopped.size_probed;
let _ = Host::close(stopped);
tty_test_close(master);
m_open = false;
let hup_sz = h.size();
let _ = Host::close(h);
assert!(init_cached == winsize_cells(100, 32));
assert!(r1_ok);
assert!(s1_ok);
assert!(rn > 0);
assert!(&buf[..rn as u64 as usize] == b"\x1b[=48;43;132;0;0t");
assert!(cached_read == winsize_cells(132, 43));
assert!(r2_ok);
assert!(s2_ok);
assert!(wbits >= 0);
assert!((wbits & WAIT_RESIZE) != 0);
assert_eq!((pbits & (WAIT_RESIZE | WAIT_RESUMED)), (WAIT_RESIZE | WAIT_RESUMED));
assert!(pend_sz == winsize_cells(140, 45));
assert!(!stopped_probed);
if cfg!(target_os = "linux") {
assert!(query_winsize(slave).is_none());
}
assert!(hup_sz == winsize_cells(140, 45));
Ok(())
};
ht_close_fd(pipe.write);
end_45__
};
ht_close_fd(pipe.read);
end_44__
};
tty_test_close(slave);
end_43__
};
if m_open {
tty_test_close(master);
}
end_42__
};
tty_test_close(slave_in);
end_41__
};
if in_open {
tty_test_close(master_in);
}
end_40__
}

#[test]
fn host_size_falls_back_from_out_fd_to_in_fd_and_keeps_cached_size_after_pty_hangup() {
rt::testing::check(|| {
{
assert!(check_host_size_fallback_pty().is_ok());
Ok(())
}
});
}
