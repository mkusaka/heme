//! `pkg/terminal/r11_tests.blood`.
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

pub(crate) fn r11_fill_pipe(wfd: i32) -> bool {
if !rt::host::os::libc::fcntl(wfd, rt::os::F_SETFL, rt::os::O_NONBLOCK).is_ok() {
return false;
}
let chunk: [u8; 4096] = [65u8; 4096];
let one: [u8; 1] = [65u8; 1];
for _i in 0u64..512 {
if matches!(rt::host::os::libc::write(wfd, &chunk), Err(..)) {
break;
}
}
for _j in 0u64..8192 {
if matches!(rt::host::os::libc::write(wfd, &one), Err(..)) {
break;
}
}
let full: bool = rt::os::term_poll(wfd, rt::os::POLLOUT, 0) == 0;
let blk: bool = rt::host::os::libc::fcntl(wfd, rt::os::F_SETFL, 0).is_ok();
full && blk
}

#[test]
fn r11_replay_resume_failure_on_full_pipe_sets_sticky_resume_err_and_stops_host_bounded() {
rt::testing::check(|| {
let ok: bool = {
let mut pf = PipePair { read: -1, write: -1 };
if !rt::host::sys::proc_sys::pipe(&mut pf).is_ok() {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"INV", -1, 0).is_ok();
let stepped: bool = reg && rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
let res: bool = if !stepped {
false
} else if !r11_fill_pipe(pf.write) {
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: pf.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let t0: u64 = now_ns();
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let dt_rep: u64 = now_ns() - t0;
let rerr1: i32 = rt::os::term_exit_resume_err();
let wrote: bool = h.write(b"x");
let st: i32 = h.status();
let inactive: bool = !h.is_tty();
let c_rc: i32 = Host::close(h);
let dt_total: u64 = now_ns() - t0;
let rerr2: i32 = rt::os::term_exit_resume_err();
rep_rc == libc::ETIMEDOUT && rerr1 == libc::ETIMEDOUT && !wrote && inactive && st == libc::ETIMEDOUT && c_rc == libc::ETIMEDOUT && rerr2 == 0 && dt_rep < 2_000_000_000 && dt_total < 2_000_000_000
};
let _ = rt::os::exit_cleanup::clear();
ht_close_fd(pf.read);
ht_close_fd(pf.write);
res
}
};
assert!(ok);
Ok(())
});
}

pub(crate) fn r11_unscoped_cleanup_busy_on_raw_host() -> Result<bool, Errno> {
let (master, peer) = tty_open_pty_master_and_path()?;
let end_3__ = 'defer_3: {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_3 Err(e) };
let end_4__ = 'defer_4: {
let before = match tty_attrs(slave) { Ok(v) => v, Err(e) => break 'defer_4 Err(e) };
let mut h = {
let _layer_5 = rt::sys::env::Empty::provide();

host_open_fds(slave, slave, HostOptions { kitty: false, probes: false, mouse: true, inline: 0 })
};
let entered: bool = h.is_tty();
let step_rc: i32 = rt::os::exit_cleanup::step(b"ROGUE_ON", b"ROGUE_OFF");
let fin_rc: i32 = rt::os::exit_cleanup::finish();
let clr_rc: i32 = rt::os::exit_cleanup::clear();
let still_raw: bool = match tty_attrs(slave) {
Ok(cur) => tty_lflag_is_raw(cur),
Err(..) => false,
};
let own_step: bool = h.set_cursor_shape(CursorShape::Bar);
let e_enter: bool = match tty_expect(master, b"\x1b[?1049h\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?1003h\x1b[?1006h\x1b[?2048h\x1b[6 q") {
Ok(v) => v,
Err(..) => false,
};
let close_rc: i32 = Host::close(h);
let e_close: bool = match tty_expect(master, b"\x1b[0 q\x1b[?2048l\x1b[?1006l\x1b[?1003l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h\x1b[r\x1b[?1049l") { Ok(v) => v, Err(e) => break 'defer_4 Err(e) };
let after = match tty_attrs(slave) { Ok(v) => v, Err(e) => break 'defer_4 Err(e) };
Ok(entered && step_rc == libc::EBUSY && fin_rc == libc::EBUSY && clr_rc == libc::EBUSY && still_raw && own_step && e_enter && close_rc == 0 && e_close && tty_attrs_eq(before, after))
};
tty_test_close(slave);
end_4__
};
tty_test_close(master);
end_3__
}

#[test]
fn r11_unscoped_exitcleanup_rejects_step_finish_and_clear_with_ebusy_on_live_raw_host() {
rt::testing::check(|| {
{
let ok: bool = match r11_unscoped_cleanup_busy_on_raw_host() { Ok(v) => v, Err(Errno { .. }) => false, };
assert!(ok);
Ok(())
}
});
}

#[test]
fn r11_host_set_progress_is_backed_by_cleanup_prop_slot_and_fails_cleanly_when_inactive() {
rt::testing::check(|| {
let hi_ok: bool = {
let mut hi = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: false, status: ENOTTY, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let ok1: bool = !hi.set_progress(ProgressState::Normal(50)) && !hi.progress_set;
let _ = Host::close(hi);
ok1
};
assert!(hi_ok);
let ok: bool = {
let mut fds = PipePair { read: -1, write: -1 };
if !rt::host::sys::proc_sys::pipe(&mut fds).is_ok() {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(fds.write, b"", -1, 0).is_ok();
let res: bool = if !reg {
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: fds.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let s1: bool = h.set_progress(ProgressState::Normal(10));
let s2: bool = h.set_progress(ProgressState::Normal(75));
let s3: bool = h.set_progress(ProgressState::Indeterminate);
let wire: Str = ot_read_avail(fds.read);
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let replayed: Str = ot_read_avail(fds.read);
let c_rc: i32 = Host::close(h);
let td: Str = ot_read_avail(fds.read);
s1 && s2 && s3 && wire == "\u{1b}]9;4;1;10\u{1b}\\\u{1b}]9;4;1;75\u{1b}\\\u{1b}]9;4;3;0\u{1b}\\" && rep_rc == 0 && replayed == "\u{1b}]9;4;3;0\u{1b}\\" && c_rc == 0 && td == "\u{1b}]9;4;0;0\u{1b}\\"
};
if !res && reg {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.read);
ht_close_fd(fds.write);
res
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_cleanup_prop_palette_deduplicates_repeated_osc_104_and_fallback_teardown_writes() {
rt::testing::check(|| {
let ok: bool = {
let mut fds = PipePair { read: -1, write: -1 };
if !rt::host::sys::proc_sys::pipe(&mut fds).is_ok() {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(fds.write, b"", -1, 0).is_ok();
let res: bool = if !reg {
false
} else {
let mut all_ok: bool = true;
for i in 0u64..32 {
if rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"\x1b]4;16;rgb:11/22/33\x1b\\", b"\x1b]104;16\x1b\\") != 0 {
all_ok = false;
break;
}
if (i % 8) == 7 {
let _ = ot_read_avail(fds.read);
}
}
all_ok = all_ok && rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"x", b"\x1b]104;16;17\x1b\\") == 0 && rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"x", b"\x1b]104;16\x1b\\") == 0 && rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"x", b"\x1b]104;17\x1b\\") == 0 && rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"x", b"\x1b]104\x1b\\") == 0 && rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"x", b"\x1b]104;18\x1b\\") == 0 && rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"x", b"RAW") == 0 && rt::os::term_exit_set_prop_for(fds.write, 3, 0, b"x", b"RAW") == 0;
let _ = ot_read_avail(fds.read);
let fin_rc: i32 = rt::os::exit_cleanup::finish();
let td: Str = ot_read_avail(fds.read);
// Bare OSC 104 sets pal_off_all, so later RAW is also skipped.
all_ok && fin_rc == 0 && td == "\u{1b}]104\u{1b}\\\u{1b}]104;16;17\u{1b}\\\u{1b}]104;16\u{1b}\\"
};
if !res && reg {
let _ = rt::os::exit_cleanup::clear();
}
ht_close_fd(fds.read);
ht_close_fd(fds.write);
res
}
};
assert!(ok);
Ok(())
});
}

pub(crate) fn r11_epipe_case(kind: u8) -> bool {
let mut pc = PipePair { read: -1, write: -1 };
if !rt::host::sys::proc_sys::pipe(&mut pc).is_ok() {
return false;
}
let reg: bool = rt::os::exit_cleanup::register(pc.write, b"INV", -1, 0).is_ok();
ht_close_fd(pc.read);
let res: bool = if !reg {
false
} else {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: pc.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let ok_call: bool = if kind == 0 {
let mut m = Modes { want: MODE_THEME | MODE_UNICODE, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
!h.apply(&mut m) && m.on == 0
} else if kind == 1 {
!h.set_cursor_shape(CursorShape::Bar)
} else if kind == 2 {
!h.set_progress(ProgressState::Indeterminate)
} else {
let mut e: Encoder = new_encoder(false);
e.depth = ColorDepth::C256;
let _ = tpt_define(&mut e, &vec![0x112233]);
!h.set_palette(&mut e)
};
let st: i32 = h.status();
let inactive: bool = !h.is_tty();
let c_rc: i32 = Host::close(h);
ok_call && inactive && st == libc::EPIPE && c_rc == libc::EPIPE
};
let _ = rt::os::exit_cleanup::clear();
ht_close_fd(pc.write);
res
}

#[test]
fn r11_host_apply_returns_false_when_inactive_with_want_and_preserves_epipe_on_step_failures() {
rt::testing::check(|| {
let inactive_ok: bool = {
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: false, status: ENOTTY, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let mut m0 = Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
let mut mw = Modes { want: MODE_THEME, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
let r0: bool = h.apply(&mut m0);
let rw: bool = h.apply(&mut mw);
let _ = Host::close(h);
r0 && !rw && mw.want == 0 && mw.tried == 0
};
assert!(inactive_ok);
let ok: bool = r11_epipe_case(0) && r11_epipe_case(1) && r11_epipe_case(2) && r11_epipe_case(3);
assert!(ok);
Ok(())
});
}

#[test]
fn r11_r2_split_fd_wait_host_reports_resume_err_for_on_out_fd_and_ignores_unrelated_fds() {
rt::testing::check(|| {
let ok: bool = {
let _layer_7 = TermExitBridgeLive::provide();

let mut out_pf = PipePair { read: -1, write: -1 };
let mut in_pf = PipePair { read: -1, write: -1 };
let mut other_pf = PipePair { read: -1, write: -1 };
let mk: bool = rt::host::sys::proc_sys::pipe(&mut out_pf).is_ok() && rt::host::sys::proc_sys::pipe(&mut in_pf).is_ok() && rt::host::sys::proc_sys::pipe(&mut other_pf).is_ok();
let res: bool = if !mk {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(out_pf.write, b"INV", -1, 0).is_ok();
let stepped: bool = reg && rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
if !stepped || !r11_fill_pipe(out_pf.write) {
false
} else {
let wch: WakeChannel = WakeChannel::open();
let mut h = Host { guard: HostGuard {  }, in_fd: in_pf.read, out_fd: out_pf.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let w_active: i32 = wch.wait_host(&mut h, -1, 200_000_000);
h.active = false;
let w_inact: i32 = wch.wait_host(&mut h, -1, 200_000_000);
let re_owned: i32 = rt::os::term_exit_resume_err_for(out_pf.write);
let re_other: i32 = rt::os::term_exit_resume_err_for(other_pf.write);
let wo_other: i64 = rt::os::term_write_once(other_pf.write, b"ok");
let wch_open: bool = wch.is_open();
let _ = Host::close(h);
WakeChannel::close(wch);
rep_rc == libc::ETIMEDOUT && wch_open && w_active == -libc::ETIMEDOUT && w_inact == -libc::ETIMEDOUT && re_owned == libc::ETIMEDOUT && re_other == 0 && wo_other == 2
}
};
let _ = rt::os::exit_cleanup::clear();
if out_pf.read >= 0 {
ht_close_fd(out_pf.read);
}
if out_pf.write >= 0 {
ht_close_fd(out_pf.write);
}
if in_pf.read >= 0 {
ht_close_fd(in_pf.read);
}
if in_pf.write >= 0 {
ht_close_fd(in_pf.write);
}
if other_pf.read >= 0 {
ht_close_fd(other_pf.read);
}
if other_pf.write >= 0 {
ht_close_fd(other_pf.write);
}
res
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_wakechannel_wait_and_wait_host_return_ebadf_when_unopened_or_closed() {
rt::testing::check(|| {
{
let ch: WakeChannel = WakeChannel::open();
let dup: WakeChannel = WakeChannel::open();
let mut h: Host = Host::from_fds(-1, -1);
assert!(ch.is_open());
assert!(!dup.is_open() && dup.status() == -libc::EBUSY);
assert_eq!(dup.wait(-1, -1, 0), -libc::EBADF);
assert_eq!(dup.wait_host(&mut h, -1, 0), -libc::EBADF);
let _ = Host::close(h);
WakeChannel::close(dup);
WakeChannel::close(ch);
Ok(())
}
});
}

#[test]
fn r11_blood_term_write_bounded_attempts_one_write_when_budget_ms_is_zero() {
rt::testing::check(|| {
let ok: bool = {
let mut fds = PipePair { read: -1, write: -1 };
if !rt::host::sys::proc_sys::pipe(&mut fds).is_ok() {
false
} else {
let rc_ok: i32 = rt::os::term_exit_write_bounded(fds.write, b"Z", 0);
let got: Str = ot_read_avail(fds.read);
let full_ok: bool = r11_fill_pipe(fds.write);
let rc_to: i32 = if full_ok {
rt::os::term_exit_write_bounded(fds.write, b"Z", 0)
} else {
-1
};
ht_close_fd(fds.read);
ht_close_fd(fds.write);
rc_ok == 0 && got == "Z" && full_ok && rc_to == libc::ETIMEDOUT
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_untrusted_csi_48_49_t_reports_decode_as_unknown_unless_routed_via_trusted_host_report() {
rt::testing::check(|| {
let r48: &[u8] = b"\x1b[=48;30;100;0;0t";
let r49: &[u8] = b"\x1b[=49;30;100;0;0t";
let mut d1: Decoder = decoder();
assert!(matches!(next_event(r48, &mut d1, true), Event::Unknown(_)) && !d1.resumed);
let mut d2: Decoder = decoder();
assert!(matches!(next_event_at(r49, &mut d2, true, 10), Event::Unknown(_)) && !d2.resumed);
let mut s: InputStream = input_stream();
assert!(matches!(decode(&mut s, r48, 10), Event::Unknown(_)));
let mut sr: InputStream = input_stream();
assert!(decode_host_report(&mut sr, r49, 10) == (Event::Resize { cols: 100, rows: 30, width: 0, height: 0, inband: false }));
assert!(sr.cursor.resumed);
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::C256, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 80, 24);
u.keys_from_start();
assert!(matches!(u.read_event_at(r48, 10), Event::Unknown(_)));
assert!(u.cols == 80 && u.rows == 24);
u.keys_from_start();
u.fresh_report = true;
assert!(u.read_event_at(r48, 20) == (Event::Resize { cols: 100, rows: 30, width: 0, height: 0, inband: false }));
assert!(u.cols == 100 && u.rows == 30);
Ok(())
});
}

#[test]
fn r11_sc_sync_caps_in_clears_toggled_overrides_look_key_tracks_glyphs_ecp_host_options_reads_opts() {
rt::testing::check(|| {
let base_caps = Caps { color: ColorDepth::Truecolor, glyphs: Glyphs::Block, glyph_override: false, in_screen: true, force_truecolor: false, force_hyperlink: None, osc8: false, osc52: false, rep: false, bce: true, grapheme_clusters: false, mux: Mux::None, kind: Kind::Unknown, ver_major: 0, ver_minor: 0, ver_patch: 0, from_xtversion: false, remote: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, kitty_keyboard: true, explicit_cursor_pos: false, mode_2027: MODE_2027_UNKNOWN, force_width: None, width_method: heme_ui_tokens::WidthMethod::Unicode, notify: NotifyProto::None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: Support::Unknown, image_protocol: ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: NotifyProto::None };
let mut u: Screen = Screen::from_caps(&base_caps, heme_ui_tokens::Theme::Dark, 80, 24);
assert!(u.look.block_truecolor && u.caps.in_screen);
u.look.block_truecolor = false;
sc_sync_caps_in(&mut u);
assert!(!u.caps.in_screen);
u.look.force_truecolor = true;
sc_sync_caps_in(&mut u);
assert!(u.caps.force_truecolor);
u.look.force_truecolor = false;
sc_sync_caps_in(&mut u);
assert!(!u.caps.force_truecolor);
u.look.force_hyperlink = Some(true);
sc_sync_caps_in(&mut u);
assert!(u.caps.force_hyperlink == Some(true));
u.look.force_hyperlink = None;
sc_sync_caps_in(&mut u);
assert!(u.caps.force_hyperlink == None);
// in_screen && force_truecolor must not clobber u.caps.in_screen on subsequent sync.
u.caps.in_screen = true;
u.caps.force_truecolor = true;
sc_apply_caps(&mut u, false);
assert!(!u.look.block_truecolor && u.look.force_truecolor);
sc_sync_caps_in(&mut u);
assert!(u.caps.in_screen && u.caps.force_truecolor);
let l0 = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, glyphs: Glyphs::Octant, explicit_cursor_pos: false, undercurl: false, links: false, bce: true, glyph_override: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let l1 = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, glyphs: Glyphs::Block, explicit_cursor_pos: false, undercurl: false, links: false, bce: true, glyph_override: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let l2 = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, glyphs: Glyphs::Ascii, explicit_cursor_pos: false, undercurl: false, links: false, bce: true, glyph_override: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let l3 = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, glyphs: Glyphs::Octant, explicit_cursor_pos: true, undercurl: false, links: false, bce: true, glyph_override: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let k0: u64 = look_key(l0, 80, 24);
let k1: u64 = look_key(l1, 80, 24);
let k2: u64 = look_key(l2, 80, 24);
let k3: u64 = look_key(l3, 80, 24);
assert!(k0 != k1 && k1 != k2 && k0 != k2 && k0 != k3);
let opts_ok: bool = {
let h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: -1, active: false, status: 0, opts: HostOptions { mouse: false, kitty: false, probes: false, inline: 3 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let got: HostOptions = h.options();
let _ = Host::close(h);
!got.mouse && !got.kitty && !got.probes && got.inline == 3
};
assert!(opts_ok);
Ok(())
});
}

#[test]
fn r11_win_host_leave_resets_inline_undo_idx_on_windows() {
rt::testing::check(|| {
{
let mut st = win_console_empty();
st.inline_undo_idx = Some(0);
let rc: i32 = win_host_leave(&mut st);
{
assert_eq!(rc, libc::ENOSYS);
Ok(())
}
}
});
}

#[test]
fn r11_caps_from_env_honors_blood_term_nozwj_blood_term_unicode_and_blood_term_wcwidth() {
rt::testing::check(|| {
{
let _layer_8 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("BLOOD_TERM_NOZWJ", "1");
let c1: Caps = caps_from_env();
assert!(c1.force_width == Some(heme_ui_tokens::WidthMethod::NoZwj));
assert!(c1.width_method == heme_ui_tokens::WidthMethod::NoZwj);
rt::sys::env::Test::unset("BLOOD_TERM_NOZWJ");
rt::sys::env::Test::set("BLOOD_TERM_UNICODE", "1");
let c2: Caps = caps_from_env();
assert!(c2.force_width == Some(heme_ui_tokens::WidthMethod::Unicode));
assert!(c2.width_method == heme_ui_tokens::WidthMethod::Unicode);
rt::sys::env::Test::unset("BLOOD_TERM_UNICODE");
rt::sys::env::Test::set("BLOOD_TERM_WCWIDTH", "1");
let c3: Caps = caps_from_env();
assert!(c3.force_width == Some(heme_ui_tokens::WidthMethod::Wcwidth));
assert!(c3.width_method == heme_ui_tokens::WidthMethod::Wcwidth);
rt::sys::env::Test::unset("BLOOD_TERM_WCWIDTH");
Ok(())
}
});
}

#[test]
fn r11_direct_host_close_after_drained_replay_failure_preserves_etimedout_and_unrelated_borrowed_writer_stays_active() {
rt::testing::check(|| {
let ok: bool = {
let _layer_10 = TermExitBridgeLive::provide();

let mut pa = PipePair { read: -1, write: -1 };
let mut pb = PipePair { read: -1, write: -1 };
let made: bool = rt::host::sys::proc_sys::pipe(&mut pa).is_ok() && rt::host::sys::proc_sys::pipe(&mut pb).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pa.write, b"INV", -1, 0).is_ok();
let stepped: bool = reg && rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
if !stepped || !r11_fill_pipe(pa.write) {
false
} else {
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let err_a: i32 = rt::os::term_exit_resume_err_for(pa.write);
let err_b: i32 = rt::os::term_exit_resume_err_for(pb.write);
// Unrelated borrowed reader/writer on pipe B must remain unaffected by pipe A's resume error.
let mut hb: Host = host_from_fds(pb.read, pb.write);
let wb_ok: bool = hb.write(b"ok");
let wait_b: i32 = rt::os::term_wait(pb.read, 0);
let mut rbuf: [u8; 8] = [0u8; 8];
let rb_n: i64 = { let deadline = hb.now() + 1_000_000_000; hb.read(deadline, &mut rbuf) };
let rb_ok: bool = wait_b == 1 && rb_n == 2 && rbuf[0] == b'o' && rbuf[1] == b'k';
let hb_active: bool = hb.is_tty();
let hb_rc: i32 = Host::close(hb);
// Drain pipe A so teardown succeeds, then call Host.close directly without read/write first.
let _ = rt::host::os::libc::fcntl(pa.read, rt::os::F_SETFL, rt::os::O_NONBLOCK);
let mut drain_buf: [u8; 4096] = [0u8; 4096];
for _k in 0u64..1024 {
match rt::host::os::libc::read(pa.read, &mut drain_buf) {
Ok(n) => if n <= 0 {
break;
},
Err(..) => break,
}
}
let ha = Host { guard: HostGuard {  }, in_fd: -1, out_fd: pa.write, active: true, status: 0, owns_cleanup: true, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let ha_rc: i32 = Host::close(ha);
let cleared: i32 = rt::os::term_exit_resume_err();
rep_rc == libc::ETIMEDOUT && err_a == libc::ETIMEDOUT && err_b == 0 && wb_ok && rb_ok && hb_active && hb_rc == 0 && ha_rc == libc::ETIMEDOUT && cleared == 0
}
};
let _ = rt::os::exit_cleanup::clear();
if pa.read >= 0 {
ht_close_fd(pa.read);
}
if pa.write >= 0 {
ht_close_fd(pa.write);
}
if pb.read >= 0 {
ht_close_fd(pb.read);
}
if pb.write >= 0 {
ht_close_fd(pb.write);
}
res
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_write_once_on_full_blocking_owned_pipe_returns_eagain_without_blocking_or_leaking_o_nonblock() {
rt::testing::check(|| {
let ok: bool = {
let _layer_11 = TermExitBridgeLive::provide();

let mut pf = PipePair { read: -1, write: -1 };
let made: bool = rt::host::sys::proc_sys::pipe(&mut pf).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"INV", -1, 0).is_ok();
if !reg || !r11_fill_pipe(pf.write) {
false
} else {
let flags0: i32 = match rt::host::os::libc::fcntl(pf.write, rt::os::F_GETFL, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let clear_ok: bool = flags0 >= 0 && rt::host::os::libc::fcntl(pf.write, rt::os::F_SETFL, flags0 & (-1 ^ rt::os::O_NONBLOCK)).is_ok();
let t0: u64 = now_ns();
let wo: i64 = rt::os::term_write_once(pf.write, b"x");
let dt: u64 = now_ns() - t0;
let flags1: i32 = match rt::host::os::libc::fcntl(pf.write, rt::os::F_GETFL, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let nb_cleared: bool = flags1 >= 0 && (flags1 & rt::os::O_NONBLOCK) == 0;
clear_ok && wo == -(libc::EAGAIN as i64) && dt < 2_000_000_000 && nb_cleared
}
};
let _ = rt::os::exit_cleanup::clear();
if pf.read >= 0 {
ht_close_fd(pf.read);
}
if pf.write >= 0 {
ht_close_fd(pf.write);
}
res
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_normal_close_on_full_pipe_times_out_bounded_without_sticky_resume_err() {
rt::testing::check(|| {
let ok: bool = {
let mut pf: PipePair = PipePair { read: -1, write: -1 };
let made: bool = rt::host::sys::proc_sys::pipe(&mut pf).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"\x1b[?25h", -1, 0).is_ok();
if !reg || !r11_fill_pipe(pf.write) {
false
} else {
let mut h: Host = host_from_fds(-1, pf.write);
h.owns_cleanup = true;
let t0: u64 = now_ns();
let c_rc: i32 = Host::close(h);
let dt: u64 = now_ns() - t0;
c_rc == libc::ETIMEDOUT && dt < 2_000_000_000
}
};
let _ = rt::os::exit_cleanup::clear();
if pf.read >= 0 {
ht_close_fd(pf.read);
}
if pf.write >= 0 {
ht_close_fd(pf.write);
}
res
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_read_once_on_empty_blocking_owned_pty_returns_eagain_without_blocking_or_leaking_o_nonblock() {
rt::testing::check(|| {
let ok: bool = {
let _layer_13 = TermExitBridgeLive::provide();

let pair: Result<(i32, Str), Errno> = match 'try_12: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => false,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let res: bool = if slave < 0 {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(slave, b"INV", slave, 0).is_ok();
if !reg {
false
} else {
let flags0: i32 = match rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let clear_ok: bool = flags0 >= 0 && rt::host::os::libc::fcntl(slave, rt::os::F_SETFL, flags0 & (-1 ^ rt::os::O_NONBLOCK)).is_ok();
let mut buf: [u8; 8] = [0u8; 8];
let t0: u64 = now_ns();
let ro: i64 = rt::os::term_read_once(slave, &mut buf[..]);
let dt: u64 = now_ns() - t0;
let flags1: i32 = match rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let nb_cleared: bool = flags1 >= 0 && (flags1 & rt::os::O_NONBLOCK) == 0;
clear_ok && ro == -(libc::EAGAIN as i64) && dt < 2_000_000_000 && nb_cleared
}
};
let _ = rt::os::exit_cleanup::clear();
if slave >= 0 {
tty_test_close(slave);
}
tty_test_close(master);
res
},
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_read_once_and_host_read_return_sticky_resume_err_immediately_on_split_fd_owned_pty() {
rt::testing::check(|| {
let ok: bool = {
let _layer_15 = TermExitBridgeLive::provide();

let pair: Result<(i32, Str), Errno> = match 'try_14: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_14 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => false,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut pf: PipePair = PipePair { read: -1, write: -1 };
let made: bool = slave >= 0 && rt::host::sys::proc_sys::pipe(&mut pf).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"INV", slave, 0).is_ok();
let stepped: bool = reg && rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
if !stepped || !r11_fill_pipe(pf.write) {
false
} else {
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let mut buf: [u8; 8] = [0u8; 8];
let t0: u64 = now_ns();
let ro: i64 = rt::os::term_read_once(slave, &mut buf[..]);
let dt: u64 = now_ns() - t0;
let _ = rt::host::os::libc::write(master, b"x\n");
let mut h: Host = host_from_fds(slave, pf.write);
h.owns_cleanup = true;
let hr: i64 = { let deadline = h.now() + 200_000_000; h.read(deadline, &mut buf[..]) };
let h_dead: bool = !h.is_tty() && h.status() == libc::ETIMEDOUT;
let c_rc: i32 = Host::close(h);
rep_rc == libc::ETIMEDOUT && ro == -(libc::ETIMEDOUT as i64) && dt < 2_000_000_000 && hr == -1 && h_dead && c_rc == libc::ETIMEDOUT
}
};
let _ = rt::os::exit_cleanup::clear();
if pf.read >= 0 {
ht_close_fd(pf.read);
}
if pf.write >= 0 {
ht_close_fd(pf.write);
}
if slave >= 0 {
tty_test_close(slave);
}
tty_test_close(master);
res
},
}
};
assert!(ok);
Ok(())
});
}

pub(crate) const R11_F_DUPFD: i32 = 0;

pub(crate) fn r11_count_sub(hay: &str, needle: &str) -> u64 {
if needle.is_empty() || hay.len() < needle.len() {
return 0;
}
let mut count: u64 = 0;
let mut i: u64 = 0;
let limit: u64 = hay.len() as u64 - needle.len() as u64;
while i <= limit {
if &hay[i as usize..(i + needle.len() as u64) as usize] == needle {
count += 1;
i += needle.len() as u64;
} else {
i += 1;
}
}
count
}

pub(crate) fn r11_wait_stop(pid: i32) -> bool {
let mut st: SpawnStatus = SpawnStatus { value: 0 };
for _i in 0u64..16 {
let r: i32 = match rt::host::sys::proc_sys::wait(pid, &mut st, 2) { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
-1
}, };
return r == pid && (st.value & 0xff) == 0x7f;
}
false
}

pub(crate) fn r11_wait_exit_status(pid: i32) -> i32 {
let mut st: SpawnStatus = SpawnStatus { value: 0 };
for _i in 0u64..16 {
let r: i32 = match rt::host::sys::proc_sys::wait(pid, &mut st, 0) { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
return -1;
}, };
if r == pid {
return st.value;
}
return -1;
}
-1
}

pub(crate) fn r11_read_one(fd: i32, timeout_ms: i32) -> bool {
if rt::os::term_poll(fd, rt::os::POLLIN, timeout_ms) <= 0 {
return false;
}
let mut b: [u8; 1] = [0u8; 1];
(match rt::host::os::libc::read(fd, &mut b[..]) { Ok(v) => v, Err(Errno { .. }) => 0, }) == 1
}

pub(crate) fn r11_write_one(fd: i32, byte: u8) {
let b: [u8; 1] = [byte];
let _ = rt::host::os::libc::write(fd, &b[..]);
}

#[test]
fn r11_read_once_and_host_read_from_guard_dup_input_and_retry_eagain_on_unowned_host() {
rt::testing::check(|| {
let ok: bool = {
let _layer_20 = TermExitBridgeLive::provide();

let pair: Result<(i32, Str), Errno> = match 'try_19: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_19 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => false,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let dup_in: i32 = if slave >= 0 {
match rt::host::os::libc::fcntl(slave, R11_F_DUPFD, 3) { Ok(v) => v, Err(Errno { .. }) => -1, }
} else {
-1
};
let mut pf: PipePair = PipePair { read: -1, write: -1 };
let made: bool = slave >= 0 && dup_in >= 0 && rt::host::sys::proc_sys::pipe(&mut pf).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"INV", slave, 0).is_ok();
let stepped: bool = reg && rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
let fl0: i32 = match rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let clr: bool = fl0 >= 0 && rt::host::os::libc::fcntl(slave, rt::os::F_SETFL, fl0 & (-1 ^ rt::os::O_NONBLOCK)).is_ok();
if !stepped || !clr {
false
} else {
let mut buf: [u8; 8] = [0u8; 8];
let t0: u64 = now_ns();
let ro: i64 = rt::os::term_read_once(dup_in, &mut buf[..]);
let dt: u64 = now_ns() - t0;
let fl1: i32 = match rt::host::os::libc::fcntl(dup_in, rt::os::F_GETFL, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let nb_ok: bool = fl1 >= 0 && (fl1 & rt::os::O_NONBLOCK) == 0;
// Empty dup(input) on an unowned Host times out cleanly while keeping Host active.
let mut hu: Host = host_from_fds(dup_in, -1);
let ur: i64 = { let deadline = hu.now() + 20_000_000; hu.read_from(dup_in, deadline, &mut buf[..]) };
let hu_ok: bool = ur == 0 && hu.is_tty();
let _ = Host::close(hu);
// After resume failure, dup(input) returns sticky ETIMEDOUT immediately through the wait path
// even on an unowned Host (owns_cleanup = false, out_fd = -1) with input ready.
let filled: bool = r11_fill_pipe(pf.write);
let rep_rc: i32 = if filled {
rt::os::term_exit_replay_resume()
} else {
0
};
let ro2: i64 = rt::os::term_read_once(dup_in, &mut buf[..]);
let _ = rt::host::os::libc::write(master, b"x\n");
let w_dup: i32 = rt::os::term_wait(dup_in, 200_000_000);
let mut ho: Host = host_from_fds(dup_in, -1);
let hr: i64 = { let deadline = ho.now() + 200_000_000; ho.read_from(dup_in, deadline, &mut buf[..]) };
let ho_ok: bool = w_dup == -libc::ETIMEDOUT && hr == -1 && !ho.is_tty() && ho.status() == libc::ETIMEDOUT;
let _ = Host::close(ho);
ro == -(libc::EAGAIN as i64) && dt < 2_000_000_000 && nb_ok && hu_ok && rep_rc == libc::ETIMEDOUT && ro2 == -(libc::ETIMEDOUT as i64) && ho_ok
}
};
let _ = rt::os::exit_cleanup::clear();
if pf.read >= 0 {
ht_close_fd(pf.read);
}
if pf.write >= 0 {
ht_close_fd(pf.write);
}
if dup_in >= 0 {
ht_close_fd(dup_in);
}
if slave >= 0 {
tty_test_close(slave);
}
tty_test_close(master);
res
},
}
};
assert!(ok);
Ok(())
});
}

pub(crate) fn r11_run_no_dup_mode(mode: i32) -> i32 {
let pair: Result<(i32, Str), Errno> = match 'try_21: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_21 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => 1,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut outp: PipePair = PipePair { read: -1, write: -1 };
let mut syncp: PipePair = PipePair { read: -1, write: -1 };
let mut gop: PipePair = PipePair { read: -1, write: -1 };
let made: bool = slave >= 0 && rt::host::sys::proc_sys::pipe(&mut outp).is_ok() && rt::host::sys::proc_sys::pipe(&mut syncp).is_ok() && rt::host::sys::proc_sys::pipe(&mut gop).is_ok();
let rc: i32 = if !made {
2
} else {
// SAFETY: a child of Blood's test, which does more than a handler may. nextest runs each test in a process of its own, whose only other
// thread waits for this one and holds no lock that the child could need.
let pid: i32 = match unsafe { rt::host::test::trap_child::fork() } { Ok(v) => v, Err(Errno { .. }) => -1, };
if pid < 0 {
3
} else if pid == 0 {
let _ = rt::host::test::trap_child::alarm(10);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGTSTP, rt::os::SIG_DFL);
tty_test_close(master);
ht_close_fd(outp.read);
ht_close_fd(syncp.read);
ht_close_fd(gop.write);
let _ = rt::os::exit_cleanup::clear();
let reg: bool = rt::os::exit_cleanup::register(outp.write, b"BASEINV", slave, 0).is_ok();
if !reg || rt::os::exit_cleanup::step(b"ON", b"KITTYPOP") != 0 {
rt::host::sys::proc_sys::_exit(91);
}
if mode == 3 {
r11_write_one(syncp.write, 83);
if !r11_read_one(gop.read, 5000) {
rt::host::sys::proc_sys::_exit(92);
}
let _ = rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, rt::os::SIGTSTP);
rt::host::sys::proc_sys::_exit(93);
}
let _ = rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, rt::os::SIGTSTP);
if rt::os::term_exit_resume_err() != libc::ETIMEDOUT {
rt::host::sys::proc_sys::_exit(94);
}
r11_write_one(syncp.write, 82);
if !r11_read_one(gop.read, 5000) {
rt::host::sys::proc_sys::_exit(95);
}
if mode == 0 {
let _ = rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, rt::os::SIGTSTP);
let _ = rt::os::term_exit_finish_for(outp.write, 0);
} else if mode == 1 {
let _ = {
let _layer_22 = TermExitBridgeLive::provide();

rt::os::term_abort()
};
} else {
let _ = rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, 11);
rt::host::sys::proc_sys::_exit(96);
}
rt::host::sys::proc_sys::_exit(0);
0
} else {
tty_test_close(slave);
ht_close_fd(syncp.write);
ht_close_fd(gop.read);
let res: i32 = if mode == 3 {
if !r11_read_one(syncp.read, 3000) {
10
} else if !r11_fill_pipe(outp.write) {
11
} else {
ht_close_fd(outp.write);
outp.write = -1;
r11_write_one(gop.write, 71);
if !r11_wait_stop(pid) {
12
} else {
let d0: Str = ot_read_avail(outp.read);
let _ = rt::host::sys::proc_sys::kill(pid, rt::os::SIGTERM);
let _ = rt::host::sys::proc_sys::kill(pid, rt::os::SIGCONT);
let st: i32 = r11_wait_exit_status(pid);
let d1: Str = ot_read_avail(outp.read);
if r11_count_sub(&d0, "KITTYPOP") != 0 {
13
} else if (st & 0x7f) != rt::os::SIGTERM {
14
} else if r11_count_sub(&d1, "KITTYPOP") != 1 {
15
} else {
0
}
}
}
} else if !r11_wait_stop(pid) {
20
} else {
let d0: Str = ot_read_avail(outp.read);
if r11_count_sub(&d0, "KITTYPOP") != 1 {
21
} else if !r11_fill_pipe(outp.write) {
22
} else {
ht_close_fd(outp.write);
outp.write = -1;
let _ = rt::host::sys::proc_sys::kill(pid, rt::os::SIGCONT);
if !r11_read_one(syncp.read, 5000) {
23
} else {
let d1: Str = ot_read_avail(outp.read);
r11_write_one(gop.write, 71);
let stop2_ok: bool = if mode == 0 {
let s2: bool = r11_wait_stop(pid);
if s2 {
let _ = rt::host::sys::proc_sys::kill(pid, rt::os::SIGCONT);
}
s2
} else {
true
};
let st: i32 = r11_wait_exit_status(pid);
let d2: Str = ot_read_avail(outp.read);
let exit_ok: bool = if mode == 2 {
(st & 0x7f) == 11
} else {
(st & 0xff) == 0 && ((st >> 8i32) & 0xff) == 0
};
if !stop2_ok {
24
} else if !exit_ok {
25
} else if r11_count_sub(&d1, "KITTYPOP") != 0 {
26
} else if r11_count_sub(&d2, "KITTYPOP") != 0 {
27
} else {
0
}
}
}
};
if res != 0 {
r7_kill_and_reap(pid);
}
res
}
};
if outp.read >= 0 {
ht_close_fd(outp.read);
}
if outp.write >= 0 {
ht_close_fd(outp.write);
}
if syncp.read >= 0 {
ht_close_fd(syncp.read);
}
if syncp.write >= 0 {
ht_close_fd(syncp.write);
}
if gop.read >= 0 {
ht_close_fd(gop.read);
}
if gop.write >= 0 {
ht_close_fd(gop.write);
}
tty_test_close(master);
rc
},
}
}

#[test]
fn r11_distinct_pty_masters_do_not_alias_owned_read_or_wait() {
rt::testing::check(|| {
let ok: bool = {
let _layer_25 = TermExitBridgeLive::provide();

let p1: Result<(i32, Str), Errno> = match 'try_23: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_23 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
let p2: Result<(i32, Str), Errno> = match 'try_24: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_24 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match (p1, p2) {
(Ok((m1, _s1p)), Ok((m2, s2p))) => {
let s2: i32 = match rt::host::os::libc::open(&s2p, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let dup_m1: i32 = match rt::host::os::libc::fcntl(m1, R11_F_DUPFD, 3) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut pf: PipePair = PipePair { read: -1, write: -1 };
let made: bool = s2 >= 0 && dup_m1 >= 0 && rt::host::sys::proc_sys::pipe(&mut pf).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"INV", m1, 0).is_ok();
if !reg {
// On non-Linux hosts where tcgetattr on a PTY master is unsupported, skip.
!cfg!(target_os = "linux")
} else {
let stepped: bool = rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
let filled: bool = stepped && r11_fill_pipe(pf.write);
let rep_rc: i32 = if filled {
rt::os::term_exit_replay_resume()
} else {
0
};
let fl2: i32 = match rt::host::os::libc::fcntl(m2, rt::os::F_GETFL, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let nb2: bool = fl2 >= 0 && rt::host::os::libc::fcntl(m2, rt::os::F_SETFL, fl2 | rt::os::O_NONBLOCK).is_ok();
let mut buf: [u8; 8] = [0u8; 8];
let ro_d1: i64 = rt::os::term_read_once(dup_m1, &mut buf[..]);
let w_d1: i32 = rt::os::term_wait(dup_m1, 0);
let w_m2_empty: i32 = rt::os::term_wait(m2, 0);
let ro_m2_empty: i64 = rt::os::term_read_once(m2, &mut buf[..]);
let _ = rt::host::os::libc::write(s2, b"z\n");
let w_m2_ready: i32 = rt::os::term_wait(m2, 500_000_000);
let ro_m2_data: i64 = rt::os::term_read_once(m2, &mut buf[..]);
rep_rc == libc::ETIMEDOUT && nb2 && ro_d1 == -(libc::ETIMEDOUT as i64) && w_d1 == -libc::ETIMEDOUT && w_m2_empty == 0 && ro_m2_empty == -(libc::EAGAIN as i64) && (w_m2_ready & 1) != 0 && ro_m2_data >= 1 && buf[0] == 122
}
};
let _ = rt::os::exit_cleanup::clear();
if pf.read >= 0 {
ht_close_fd(pf.read);
}
if pf.write >= 0 {
ht_close_fd(pf.write);
}
if dup_m1 >= 0 {
ht_close_fd(dup_m1);
}
if s2 >= 0 {
tty_test_close(s2);
}
tty_test_close(m1);
tty_test_close(m2);
res
},
(Ok((m1, _)), Err(_)) => {
tty_test_close(m1);
false
},
(Err(_), Ok((m2, _))) => {
tty_test_close(m2);
false
},
(Err(_), Err(_)) => false,
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r11_host_eagain_action_stops_on_expired_deadline_and_short_pending_and_expires_overdue_framing() {
rt::testing::check(|| {
let mut h: Host = host_from_fds(-1, -1);
assert!(matches!(host_eagain_action(&mut h, 0, 0, false, false, false, 100), None));
assert!(matches!(host_eagain_action(&mut h, 100, 100, false, false, false, 99), None));
let a_eq: Option<i64> = host_eagain_action(&mut h, 100, 100, false, false, false, 100);
assert!(matches!(a_eq, Some(value) if value == 0));
let a_past: Option<i64> = host_eagain_action(&mut h, 100, 100, false, false, false, 150);
assert!(matches!(a_past, Some(value) if value == 0));
let a_short: Option<i64> = host_eagain_action(&mut h, 0, 0, true, false, true, 100);
assert!(matches!(a_short, Some(value) if value == HOST_READ_SHORT_BUF));
// Overdue pending-resize framing with input_ready=true expires instead of spinning on EAGAIN.
h.pending_resize = true;
host_note_input_bytes_at(&mut h, b"\x1b", 10, false);
assert!(host_defer_report(&h));
let due: u64 = host_frame_deadline(&h);
assert!(due > 10);
assert!(matches!(host_eagain_action(&mut h, 0, 0, true, true, false, due), None));
assert!(!host_defer_report(&h));
// Clamped eff_dl before an active read deadline also expires overdue framing on EAGAIN.
host_note_input_bytes_at(&mut h, b"\x1b", due + 10, false);
assert!(host_defer_report(&h));
let due2: u64 = host_frame_deadline(&h);
assert!(matches!(host_eagain_action(&mut h, due2 + 1_000_000, due2, true, false, false, due2), None));
assert!(!host_defer_report(&h));
host_disarm(&mut h);
{
let _ = Host::close(h);
Ok(())
}
});
}

#[test]
fn r11_completed_rollback_emits_vt_inverse_once_across_2nd_sigtstp_close_abort_and_sigsegv_and_failed_suspend_retries_on_si() {
rt::testing::check(|| {
{
assert_eq!(r11_run_no_dup_mode(0), 0);
assert_eq!(r11_run_no_dup_mode(1), 0);
assert_eq!(r11_run_no_dup_mode(2), 0);
assert_eq!(r11_run_no_dup_mode(3), 0);
Ok(())
}
});
}
