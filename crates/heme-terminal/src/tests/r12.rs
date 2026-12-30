//! `pkg/terminal/r12_tests.blood`.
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

pub fn r12_close(fd: i32) {
if fd >= 0 {
let _ = match 'try_1: {
match rt::os::close(rt::os::from_raw(fd)) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(0i32)
} { Ok(v) => v, Err(Errno { .. }) => 0, };
}
}

#[test]
fn r12_unowned_host_write_reports_owns_out_fd_and_fails_bounded_on_sticky_resume_err() {
rt::testing::check(|| {
let ok: bool = {
let mut pf = PipePair { read: -1, write: -1 };
let mut other = PipePair { read: -1, write: -1 };
let made: bool = rt::host::sys::proc_sys::pipe(&mut pf).is_ok() && rt::host::sys::proc_sys::pipe(&mut other).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"INV", -1, 0).is_ok();
let stepped: bool = reg && rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
if !stepped || !r11_fill_pipe(pf.write) {
if reg {
let _ = rt::os::term_exit_finish_for(pf.write, 0);
}
false
} else {
let owns_pf: bool = rt::os::term_exit_owns_out_fd(pf.write) == 1;
let owns_other: bool = rt::os::term_exit_owns_out_fd(other.write) == 0;
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let mut h: Host = host_from_fds(pf.read, pf.write);
let t0: u64 = now_ns();
let wrote: bool = h.write(b"hi");
let dt: u64 = now_ns() - t0;
let st: i32 = h.status();
let active: bool = h.is_tty();
let _ = Host::close(h);
let _ = rt::os::term_exit_finish_for(pf.write, 0);
owns_pf && owns_other && rep_rc == libc::ETIMEDOUT && !wrote && !active && st == libc::ETIMEDOUT && dt < 2_000_000_000
}
};
r12_close(pf.read);
r12_close(pf.write);
r12_close(other.read);
r12_close(other.write);
res
};
assert!(ok);
Ok(())
});
}

#[test]
fn r12_host_show_returns_false_when_inline_shrink_set_inline_rows_fails() {
rt::testing::check(|| {
let ok: bool = {
let mut pf = PipePair { read: -1, write: -1 };
if !rt::host::sys::proc_sys::pipe(&mut pf).is_ok() {
false
} else {
let mut u: Screen = Screen::new(Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, 20, 2);
u.inline = 4;
encoder_inline(&mut u.enc);
inline_area(&mut u.enc, 2);
put_char(&mut u.grid, 0, 0, rt::text::Char(b'x' as u32), style_fg(Color::Default));
let n: u64 = u.present(1);
let mut h = Host { guard: HostGuard {  }, in_fd: -1, out_fd: pf.write, active: true, status: 0, opts: HostOptions { inline: 4, mouse: true, kitty: true, probes: true }, inline_rows: 4, owns_cleanup: true, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, entered: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() };
let shown: bool = h.show(&mut u, n);
let still_four: bool = h.inline_rows() == 4;
let _ = Host::close(h);
r12_close(pf.read);
r12_close(pf.write);
n > 0 && !shown && still_four
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r12_wait_on_unrelated_pipe_does_not_steal_resumed_event_from_owned_pty() {
rt::testing::check(|| {
let ok: bool = {
let pair: Result<(i32, Str), Errno> = match 'try_2: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => false,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut pb = PipePair { read: -1, write: -1 };
let made: bool = slave >= 0 && rt::host::sys::proc_sys::pipe(&mut pb).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(slave, b"INV", slave, 0).is_ok();
if !reg {
false
} else {
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let mut h_pipe: Host = host_from_fds(pb.read, pb.write);
let mut buf: [u8; 64] = [0u8; 64];
let np: i64 = { let deadline = h_pipe.now() + 20_000_000; h_pipe.read(deadline, &mut buf[..]) };
let _ = Host::close(h_pipe);
let mut h_tty: Host = host_from_fds(slave, slave);
h_tty.owns_cleanup = true;
let nt: i64 = { let deadline = h_tty.now() + 1_000_000_000; h_tty.read(deadline, &mut buf[..]) };
let got_49: bool = nt >= 6 && &buf[..6] == b"\x1b[=49;";
let _ = Host::close(h_tty);
let _ = rt::os::term_exit_finish_for(slave, 0);
rep_rc == 0 && np == 0 && got_49
}
};
r12_close(pb.read);
r12_close(pb.write);
r12_close(slave);
r12_close(master);
res
},
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r12_owned_host_read_from_on_pipe_retains_resumed_wakeup() {
rt::testing::check(|| {
let ok: bool = {
let pair: Result<(i32, Str), Errno> = match 'try_3: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => false,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut pb = PipePair { read: -1, write: -1 };
let made: bool = slave >= 0 && rt::host::sys::proc_sys::pipe(&mut pb).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(slave, b"INV", slave, 0).is_ok();
if !reg {
false
} else {
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let mut h_owned: Host = host_from_fds(slave, slave);
h_owned.owns_cleanup = true;
let mut buf: [u8; 64] = [0u8; 64];
let n: i64 = { let deadline = h_owned.now() + 200_000_000; h_owned.read_from(pb.read, deadline, &mut buf[..]) };
let got_49: bool = n >= 6 && &buf[..6] == b"\x1b[=49;";
let _ = Host::close(h_owned);
let _ = rt::os::term_exit_finish_for(slave, 0);
rep_rc == 0 && got_49
}
};
r12_close(pb.read);
r12_close(pb.write);
r12_close(slave);
r12_close(master);
res
},
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r12_unowned_host_write_exits_bounded_poll_loop_when_resume_fails_concurrently() {
rt::testing::check(|| {
let ok: bool = {
// Matches tty_tests.blood:323: avoids deadlocking on a 1-thread executor.
if rt::tasks::width() < 2 {
return Ok(());
}
let mut pf = PipePair { read: -1, write: -1 };
let mut pd = PipePair { read: -1, write: -1 };
let made: bool = rt::host::sys::proc_sys::pipe(&mut pf).is_ok() && rt::host::sys::proc_sys::pipe(&mut pd).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pf.write, b"INV", -1, 0).is_ok();
let stepped: bool = reg && rt::os::exit_cleanup::step(b"ON", b"OFF") == 0;
if !stepped || !r11_fill_pipe(pf.write) {
if reg {
let _ = rt::os::term_exit_finish_for(pf.write, 0);
}
false
} else {
let mut h: Host = host_from_fds(pf.read, pf.write);
let delay_fd: i32 = pd.read;
let t0: u64 = now_ns();
let mut rep_rc: i32 = 0;
let mut wrote: bool = true;
rt::tasks::scope(|scope_4__| {
let trigger: rt::tasks::Task<'_, Result<i32, std::convert::Infallible>> = scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
let _ = rt::os::term_poll(delay_fd, rt::os::POLLIN, 20);
Ok(rt::os::term_exit_replay_resume())
});
wrote = h.write(b"hi");
rep_rc = trigger.join().ok().unwrap_or_else(|| -1);
});
let dt: u64 = now_ns() - t0;
let st: i32 = h.status();
let _ = Host::close(h);
let _ = rt::os::term_exit_finish_for(pf.write, 0);
rep_rc == libc::ETIMEDOUT && !wrote && st == libc::ETIMEDOUT && dt < 3_000_000_000
}
};
r12_close(pf.read);
r12_close(pf.write);
r12_close(pd.read);
r12_close(pd.write);
res
};
assert!(ok);
Ok(())
});
}

#[test]
fn r12_borrowed_host_sharing_only_owned_out_fd_does_not_steal_resumed_wakeup() {
rt::testing::check(|| {
let ok: bool = {
let pair: Result<(i32, Str), Errno> = match 'try_5: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_5 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => false,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut pb = PipePair { read: -1, write: -1 };
let made: bool = slave >= 0 && rt::host::sys::proc_sys::pipe(&mut pb).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(slave, b"INV", slave, 0).is_ok();
if !reg {
false
} else {
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let mut h_borrowed: Host = host_from_fds(pb.read, slave);
let mut buf: [u8; 64] = [0u8; 64];
let n_bor: i64 = { let deadline = h_borrowed.now() + 20_000_000; h_borrowed.read_from(pb.read, deadline, &mut buf[..]) };
let _ = Host::close(h_borrowed);
let mut h_owned: Host = host_from_fds(slave, slave);
h_owned.owns_cleanup = true;
let n_own: i64 = { let deadline = h_owned.now() + 200_000_000; h_owned.read_from(pb.read, deadline, &mut buf[..]) };
let got_49: bool = n_own >= 6 && &buf[..6] == b"\x1b[=49;";
let _ = Host::close(h_owned);
let _ = rt::os::term_exit_finish_for(slave, 0);
rep_rc == 0 && n_bor == 0 && got_49
}
};
r12_close(pb.read);
r12_close(pb.write);
r12_close(slave);
r12_close(master);
res
},
}
};
assert!(ok);
Ok(())
});
}

#[test]
fn r13_split_descriptor_owner_with_pipe_output_and_distinct_pipe_input_receives_wait_resumed() {
rt::testing::check(|| {
let ok: bool = {
let pair: Result<(i32, Str), Errno> = match 'try_6: {
Ok(Ok(match tty_open_pty_master_and_path() { Ok(v) => v, Err(e) => break 'try_6 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match pair {
Err(_) => false,
Ok((master, peer)) => {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
let mut pout = PipePair { read: -1, write: -1 };
let mut pin = PipePair { read: -1, write: -1 };
let made: bool = slave >= 0 && rt::host::sys::proc_sys::pipe(&mut pout).is_ok() && rt::host::sys::proc_sys::pipe(&mut pin).is_ok();
let res: bool = if !made {
false
} else {
let reg: bool = rt::os::exit_cleanup::register(pout.write, b"INV", slave, 0).is_ok();
if !reg {
false
} else {
let rep_rc: i32 = rt::os::term_exit_replay_resume();
let mut h_borrowed: Host = host_from_fds(pin.read, pout.write);
let mut buf: [u8; 64] = [0u8; 64];
let n_bor: i64 = { let deadline = h_borrowed.now() + 20_000_000; h_borrowed.read_from(pin.read, deadline, &mut buf[..]) };
let _ = Host::close(h_borrowed);
let mut h_owned: Host = host_from_fds(pin.read, pout.write);
h_owned.owns_cleanup = true;
let n_own: i64 = { let deadline = h_owned.now() + 200_000_000; h_owned.read_from(pin.read, deadline, &mut buf[..]) };
let got_49: bool = n_own >= 6 && &buf[..6] == b"\x1b[=49;";
let _ = Host::close(h_owned);
let _ = rt::os::term_exit_finish_for(pout.write, 0);
rep_rc == 0 && n_bor == 0 && got_49
}
};
r12_close(pin.read);
r12_close(pin.write);
r12_close(pout.read);
r12_close(pout.write);
r12_close(slave);
r12_close(master);
res
},
}
};
assert!(ok);
Ok(())
});
}
