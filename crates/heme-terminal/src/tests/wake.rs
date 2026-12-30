//! `pkg/terminal/wake_tests.blood`.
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
use crate::tests_win_console::*;

#[test]
fn twk_lifecycle_generation_and_negative_timeout() {
rt::testing::check(|| {
if target_os() == Os::Wasm {
return Ok(());
}
{
let ch: WakeChannel = WakeChannel::open();
assert!(ch.is_open() && ch.status() == 0);
// Second concurrent open fails cleanly and yields an inert waker.
let dup: WakeChannel = WakeChannel::open();
assert!(!dup.is_open() && dup.status() < 0);
let dup_w: Waker = dup.waker();
assert_eq!(dup_w.wake(), 0);
assert_eq!(ch.wait(-1, -1, 0), 0);
WakeChannel::close(dup);
// Negative control: with no wake sent, wait blocks for the 40 ms timeout.
let t0: u64 = now_ns();
let got: i32 = ch.wait(-1, -1, 40_000_000);
let elapsed: u64 = now_ns() - t0;
assert!(got == 0 && elapsed >= 30_000_000);
// Same-thread wake before wait sets WAIT_WAKE immediately and clears pending.
let w: Waker = ch.waker();
assert!(w.wake() == 0 && w.wake() == 0);
let r1: i32 = ch.wait(-1, -1, 0);
assert!((r1 & WAIT_WAKE) != 0);
assert_eq!(ch.wait(-1, -1, 0), 0);
WakeChannel::close(ch);
// Late wake after close is a harmless no-op and must NOT wake a newly opened channel.
assert_eq!(w.wake(), 0);
let ch2: WakeChannel = WakeChannel::open();
assert!(ch2.is_open());
assert_eq!(w.wake(), 0);
assert_eq!(ch2.wait(-1, -1, 0), 0);
let w2: Waker = ch2.waker();
assert_eq!(w2.wake(), 0);
assert!((ch2.wait(-1, -1, 0) & WAIT_WAKE) != 0);
WakeChannel::close(ch2);
Ok(())
}
});
}

#[test]
fn twk_cross_thread_wake_required_and_rearmed() {
rt::testing::check(|| {
if target_os() == Os::Wasm {
return Ok(());
}
{
let wch: WakeChannel = WakeChannel::open();
assert!(wch.is_open());
let waker: Waker = wch.waker();
let q = rt::Channel::<u64>::new(512);
let sink = q.sink();
let gate = rt::Channel::<u64>::new(4);
let gate_sink = gate.sink();
rt::tasks::scope(|scope_1__| {
let producer = {
let gate = &gate;
let sink = &sink;
scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
// Wave 1: publish 100 items + burst wakes, then wait for consumer ack.
for i in 0..100u64 {
let _ = sink.send(i);
let _ = waker.wake();
}
for _k in 0..1000u64 {
let _ = waker.wake();
}
let _ = match gate.recv() { Ok(v) => v, Err(ChannelClosed {  }) => 0, };
// Wave 2: publish 100 more after pending was cleared and drained.
for i in 100..200u64 {
let _ = sink.send(i);
let _ = waker.wake();
}
sink.close();
let _ = waker.wake();
Ok(200u64)
})
};
let mut batch: Vec<u64> = Vec::new();
// Wait until WAIT_WAKE arrives before draining Wave 1 (catches broken wake delivery).
let w1: i32 = wch.wait(-1, -1, 2_000_000_000);
assert!(w1 > 0 && (w1 & WAIT_WAKE) != 0);
let mut seen: u64 = 0;
while seen < 100 {
batch.clear();
let n: u64 = q.drain(&mut batch);
for j in 0..n {
assert_eq!(batch[j as usize], seen);
seen += 1;
}
if seen < 100 {
let r: i32 = wch.wait(-1, -1, 2_000_000_000);
assert!(r > 0 && (r & WAIT_WAKE) != 0);
}
}
// Confirm pending is clear, then release Wave 2 and require a fresh WAIT_WAKE.
let _ = wch.wait(-1, -1, 0);
assert!(gate_sink.send(1).is_ok());
let w2: i32 = wch.wait(-1, -1, 2_000_000_000);
assert!(w2 > 0 && (w2 & WAIT_WAKE) != 0);
while seen < 200 {
batch.clear();
let n: u64 = q.drain(&mut batch);
for j in 0..n {
assert_eq!(batch[j as usize], seen);
seen += 1;
}
if seen < 200 {
let r: i32 = wch.wait(-1, -1, 2_000_000_000);
assert!(r > 0 && (r & WAIT_WAKE) != 0);
}
}
let _ = producer.join();
assert_eq!(seen, 200);
});
let c0: u64 = now_ns();
WakeChannel::close(wch);
assert!(now_ns() - c0 < 50_000_000);
rt::Sink::<u64>::release(sink);
rt::Sink::<u64>::release(gate_sink);
q.close();
gate.close();
let _ = rt::Channel::<u64>::into_vec(q);
let _ = rt::Channel::<u64>::into_vec(gate);
Ok(())
}
});
}

pub(crate) fn twk_close_fd(fd: i32) {
if fd >= 0 {
let _ = rt::os::close(rt::os::from_raw(fd)).ok();
}
}

#[test]
fn twk_ev_delete_closed_fd_does_not_leak_extra_fd_and_wait_host_clears_pending_resize() {
rt::testing::check(|| {
{
let wch: WakeChannel = WakeChannel::open();
assert!(wch.is_open());
let mut pa: PipePair = PipePair { read: -1, write: -1 };
let mut pb: PipePair = PipePair { read: -1, write: -1 };
let mut pc: PipePair = PipePair { read: -1, write: -1 };
assert!(rt::host::sys::proc_sys::pipe(&mut pa).is_ok());
assert!(rt::host::sys::proc_sys::pipe(&mut pb).is_ok());
assert!(rt::host::sys::proc_sys::pipe(&mut pc).is_ok());
// Register a and b, close a (so its EV_DELETE gets ENOENT), make b readable,
// then wait on c alone: b must still have been deleted so we do not spin at 0 ms.
assert_eq!(wch.wait(pa.read, pb.read, 0), 0);
twk_close_fd(pa.read);
pa.read = -1;
let one: [u8; 1] = [65u8; 1];
let _ = rt::host::os::libc::write(pb.write, &one).ok();
let t0: u64 = now_ns();
let got: i32 = wch.wait(pc.read, -1, 40_000_000);
let elapsed: u64 = now_ns() - t0;
assert!(got == 0 && elapsed >= 25_000_000);
// wait_host delivers a deferred pending_resize exactly once when active, then sees a wake.
let mut h_act: Host = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: true, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
assert_eq!(wch.wait_host(&mut h_act, -1, 0), WAIT_RESIZE);
assert!(!h_act.pending_resize);
let waker: Waker = wch.waker();
assert_eq!(waker.wake(), 0);
assert!((wch.wait_host(&mut h_act, -1, 0) & WAIT_WAKE) != 0);
host_stop(&mut h_act, 0);
let _ = Host::close(h_act);
// Inactive host with pending_resize does not return WAIT_RESIZE.
let mut h_off: Host = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: false, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: true, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
assert_eq!(wch.wait_host(&mut h_off, -1, 0), 0);
let _ = Host::close(h_off);
twk_close_fd(pa.write);
twk_close_fd(pb.read);
twk_close_fd(pb.write);
twk_close_fd(pc.read);
twk_close_fd(pc.write);
WakeChannel::close(wch);
Ok(())
}
});
}

#[test]
fn r10_wait_host_preserves_wait_resumed_combines_ready_bits_and_respects_host_defer_report() {
rt::testing::check(|| {
if target_os() == Os::Wasm {
{
let ch: WakeChannel = WakeChannel::open();
assert!(!ch.is_open() && ch.status() == -libc::ENOSYS);
assert_eq!(ch.wait(-1, -1, 0), -libc::ENOSYS);
let mut h: Host = Host::from_fds(-1, -1);
assert_eq!(ch.wait_host(&mut h, -1, 0), -libc::ENOSYS);
let _ = Host::close(h);
WakeChannel::close(ch);
}
return Ok(());
}
{
let wch: WakeChannel = WakeChannel::open();
assert!(wch.is_open());
let waker: Waker = wch.waker();
let mut h: Host = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resume: true, pending_resize: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
assert_eq!(wch.wait_host(&mut h, -1, 0), (WAIT_RESIZE | WAIT_RESUMED));
assert!(!h.pending_resume && !h.pending_resize);
// Pending resume must not mask an already-ready wake bit.
h.pending_resume = true;
assert_eq!(waker.wake(), 0);
assert_eq!(wch.wait_host(&mut h, -1, 0), (WAIT_RESIZE | WAIT_RESUMED | WAIT_WAKE));
assert!(!h.pending_resume && !h.pending_resize);
// Buffered resume must stay unconsumed while a control string is open (host_defer_report).
let now: u64 = now_ns() + 10_000_000_000;
host_note_input_bytes_at(&mut h, b"\x1b]0;title", now, false);
assert!(host_defer_report(&h));
h.pending_resume = true;
assert_eq!(wch.wait_host(&mut h, -1, 0), 0);
assert!(h.pending_resume);
// Closing the OSC releases WAIT_RESIZE | WAIT_RESUMED on the next wait_host.
host_note_input_bytes_at(&mut h, b"\x07", now + 1, false);
assert!(!host_defer_report(&h));
assert_eq!(wch.wait_host(&mut h, -1, 0), (WAIT_RESIZE | WAIT_RESUMED));
assert!(!h.pending_resume && !h.pending_resize);
// Infinite wait_host must cap at the framing deadline and release pending resume when
// an incomplete ESC expires (never stranding pending_resume forever without new input).
let t_esc: u64 = now_ns();
host_note_input_bytes_at(&mut h, b"\x1b", t_esc, false);
assert!(host_defer_report(&h));
h.pending_resume = true;
let got_inf: i32 = wch.wait_host(&mut h, -1, -1);
let dt_inf: u64 = now_ns() - t_esc;
assert!(got_inf == (WAIT_RESIZE | WAIT_RESUMED) && !h.pending_resume && dt_inf < 2_000_000_000);
// Fresh WAIT_RESIZE|WAIT_RESUMED during an open OSC is buffered on h instead of returned early,
// while preserving any concurrent WAIT_WAKE bit, and releases once the OSC closes.
let t_osc: u64 = now_ns() + 10_000_000_000;
host_note_input_bytes_at(&mut h, b"\x1b]0;mid", t_osc, false);
assert_eq!(host_filter_wait_ready(&mut h, WAIT_RESIZE | WAIT_RESUMED), 0);
assert!(h.pending_resize && h.pending_resume);
assert_eq!(host_filter_wait_ready(&mut h, WAIT_RESIZE | WAIT_WAKE), WAIT_WAKE);
assert!(h.pending_resize && h.pending_resume);
host_note_input_bytes_at(&mut h, b"\x07", t_osc + 1, false);
assert_eq!(wch.wait_host(&mut h, -1, 0), (WAIT_RESIZE | WAIT_RESUMED));
assert!(!h.pending_resize && !h.pending_resume);
// Overdue uncommitted ESC with readable continuation bytes must return WAIT_INPUT without
// expiring the prefix or releasing pending_resume (matching Host.read_from).
{
{
let mut pp = PipePair { read: -1, write: -1 };
assert!(rt::host::sys::proc_sys::pipe(&mut pp).is_ok());
assert!(rt::host::os::libc::write(pp.write, b"a").is_ok());
let mut hi: Host = Host { guard: HostGuard {  }, in_fd: pp.read, out_fd: -1, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let old_t: u64 = 1;
host_note_input_bytes_at(&mut hi, b"\x1b", old_t, false);
assert!(host_defer_report(&hi));
hi.pending_resume = true;
let got_in: i32 = wch.wait_host(&mut hi, -1, 0);
assert!(got_in == WAIT_INPUT && hi.pending_resume && host_defer_report(&hi));
host_stop(&mut hi, 0);
let _ = Host::close(hi);
ht_close_fd(pp.read);
ht_close_fd(pp.write);
}
}
host_stop(&mut h, 0);
let _ = Host::close(h);
WakeChannel::close(wch);
Ok(())
}
});
}

#[test]
fn twk_concurrent_post_close_safety_and_win_console_wait_host() {
rt::testing::check(|| {
if target_os() == Os::Wasm {
return Ok(());
}
{
// 1. Concurrent post-close safety & generation isolation across rapid close/reopen cycles.
for _round in 0u64..16 {
let ch1: WakeChannel = WakeChannel::open();
assert!(ch1.is_open() && ch1.status() == 0);
let stale_w: Waker = ch1.waker();
let stop_flag = rt::Atomic::<u32>::new(0);
let mut ch2_clean: bool = false;
let mut ch2_woke: bool = false;
rt::tasks::scope(|scope_10__| {
let r1 = {
let stop_flag = &stop_flag;
scope_10__.fork(move || -> Result<_, std::convert::Infallible> {
while stop_flag.load(rt::sync::Ordering::Relaxed) == 0 {
let _ = stale_w.wake();
}
Ok(0u32)
})
};
let r2 = {
let stop_flag = &stop_flag;
scope_10__.fork(move || -> Result<_, std::convert::Infallible> {
while stop_flag.load(rt::sync::Ordering::Relaxed) == 0 {
let _ = stale_w.wake();
}
Ok(0u32)
})
};
let _ = stale_w.wake();
WakeChannel::close(ch1);
let ch2: WakeChannel = WakeChannel::open();
let fresh_w: Waker = ch2.waker();
let poll_stale: i32 = ch2.wait(-1, -1, 0);
let _ = fresh_w.wake();
let poll_fresh: i32 = ch2.wait(-1, -1, 0);
ch2_clean = ch2.is_open() && ch2.status() == 0 && fresh_w != stale_w && poll_stale == 0;
ch2_woke = (poll_fresh & WAIT_WAKE) != 0 && ch2.wait(-1, -1, 0) == 0;
stop_flag.store(1, rt::sync::Ordering::Relaxed);
let _ = r1.join();
let _ = r2.join();
WakeChannel::close(ch2);
});
assert!(ch2_clean && ch2_woke && stale_w.wake() == 0);
}
// 2. On Windows, exercise live console WaitForMultipleObjects (timeout, key-up filtering,
//    resize record, cross-thread wake, cross-thread key input, and combined input + wake).
if target_os() == Os::Windows {
let in_before = term_win_handle_raw(host_sys::win_get_std_handle(WIN_STD_INPUT_HANDLE));
let out_before = term_win_handle_raw(host_sys::win_get_std_handle(WIN_STD_OUTPUT_HANDLE));
let err_before = term_win_handle_raw(host_sys::win_get_std_handle(WIN_STD_ERROR_HANDLE));
let mut non_con_ok = true;
if !win_wake_is_console(in_before) {
let nch = WakeChannel::open();
non_con_ok = nch.is_open() && nch.wait(0, -1, 0) == -libc::ENOSYS;
WakeChannel::close(nch);
}
let tc: WinTestConsole = WinTestConsole::open();
let tc_ok: bool = tc.is_open();
let tc_in: WinTestInput = tc.input();
let mut h: Host = {
let _layer_13 = rt::sys::env::Empty::provide();

Host::open_options(HostOptions { mouse: false, kitty: false, probes: false, inline: 0 })
};
let wch: WakeChannel = WakeChannel::open();
let waker: Waker = wch.waker();
let ok_win: bool = if tc_ok && h.is_tty() && wch.is_open() {
// Drain any initial WINDOW_BUFFER_SIZE_EVENT queued by conhost on alt-screen entry.
let r_init: i32 = wch.wait_host(&mut h, -1, 0);
let init_ok: bool = r_init == 0 || r_init == WAIT_RESIZE;
// Bounded timeout when idle.
let t0: u64 = now_ns();
let r_to: i32 = wch.wait_host(&mut h, -1, 25_000_000);
let dt_to: u64 = now_ns() - t0;
// Ignored key-up event drains cleanly without spurious WAIT_INPUT.
let ku_ok: bool = tc_in.write_key_up();
let r_ku: i32 = wch.wait_host(&mut h, -1, 15_000_000);
// WINDOW_BUFFER_SIZE_EVENT delivers WAIT_RESIZE.
let rz_ok: bool = tc_in.write_resize(100, 30);
let r_rz: i32 = wch.wait_host(&mut h, -1, 500_000_000);
// Cross-thread wake interrupts WaitForMultipleObjects.
let mut r_wk: i32 = 0;
rt::tasks::scope(|scope_14__| {
let wk_task = scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
let _ = waker.wake();
Ok(0u32)
});
r_wk = wch.wait_host(&mut h, -1, 2_000_000_000);
let _ = wk_task.join();
});
// Cross-thread console key input interrupts WaitForMultipleObjects and feeds Host.read.
let mut r_in: i32 = 0;
let mut wrote_k: bool = false;
rt::tasks::scope(|scope_15__| {
let in_task = scope_15__.fork(move || -> Result<_, std::convert::Infallible> { if tc_in.write_ascii(b"k") {
Ok(1u32)
} else {
Ok(0u32)
} });
r_in = wch.wait_host(&mut h, -1, 2_000_000_000);
wrote_k = match in_task.join() {
Ok(v) => v == 1u32,
Err(_) => false,
};
});
let mut rx_buf: [u8; 64] = [0u8; 64];
let n_read: i64 = { let deadline = h.now() + 1; h.read(deadline, &mut rx_buf) };
let b0: u8 = rx_buf[0];
// Simultaneous wake + console input combines WAIT_INPUT | WAIT_WAKE.
let _ = waker.wake();
let wrote_z: bool = tc_in.write_ascii(b"z");
let r_both: i32 = wch.wait_host(&mut h, -1, 500_000_000);
let n_read2: i64 = { let deadline = h.now() + 1; h.read(deadline, &mut rx_buf) };
let b1: u8 = rx_buf[0];
init_ok && r_to == 0 && dt_to >= 20_000_000 && ku_ok && r_ku == 0 && rz_ok && r_rz == WAIT_RESIZE && r_wk == WAIT_WAKE && wrote_k && r_in == WAIT_INPUT && n_read == 1 && b0 == b'k' && wrote_z && r_both == (WAIT_INPUT | WAIT_WAKE) && n_read2 == 1 && b1 == b'z'
} else {
false
};
WakeChannel::close(wch);
let hc: i32 = Host::close(h);
WinTestConsole::close(tc);
let in_after = term_win_handle_raw(host_sys::win_get_std_handle(WIN_STD_INPUT_HANDLE));
let out_after = term_win_handle_raw(host_sys::win_get_std_handle(WIN_STD_OUTPUT_HANDLE));
let err_after = term_win_handle_raw(host_sys::win_get_std_handle(WIN_STD_ERROR_HANDLE));
assert!(non_con_ok && tc_ok && ok_win && hc == 0);
assert!(in_after == in_before && out_after == out_before && err_after == err_before);
};
Ok(())
}
});
}
