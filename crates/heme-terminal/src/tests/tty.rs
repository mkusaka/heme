//! `pkg/terminal/tty_tests.blood`.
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
use crate::tests_wake::*;
#[allow(unused_imports)]
use crate::tests_win_console::*;

#[test]
fn std_os_signal_and_timer_constants_match_darwin() {
rt::testing::check(|| {
let filt_ok: bool = (rt::os::EVFILT_READ == -1 && rt::os::EVFILT_WRITE == -2) && (rt::os::EVFILT_SIGNAL == -6 && rt::os::EVFILT_TIMER == -7);
let note_a: bool = (rt::os::NOTE_SECONDS == 1 && rt::os::NOTE_USECONDS == 2) && (rt::os::NOTE_NSECONDS == 4 && rt::os::NOTE_ABSOLUTE == 8);
let note_b: bool = (rt::os::NOTE_LEEWAY == 16 && rt::os::NOTE_CRITICAL == 32) && (rt::os::NOTE_BACKGROUND == 64 && rt::os::NOTE_MACH_CONTINUOUS_TIME == 128);
let misc_ok: bool = rt::os::NOTE_MACHTIME == 256 && rt::os::SIGWINCH == 28 && rt::os::TIOCGWINSZ == (if cfg!(target_os = "linux") {
0x5413
} else {
0x4008_7468
});
assert!(filt_ok);
assert!(note_a);
assert!(note_b);
assert!(misc_ok);
Ok(())
});
}

pub fn tty_test_close(fd: i32) {
let _ = rt::os::close(rt::os::from_raw(fd)).ok();
}

/// Read through short writes, with a bounded wait if a mode was skipped.
pub fn tty_expect(fd: i32, want: &[u8]) -> Result<bool, Errno> {
let mut chunk: [u8; 256] = [0u8; 256];
Ok({
let mut at: u64 = 0;
loop {
if at == want.len() as u64 {
break rt::os::term_poll(fd, rt::os::POLLIN, 0) == 0;
}
if rt::os::term_poll(fd, rt::os::POLLIN, 1000) != 1 {
break false;
}
let n = rt::host::os::libc::read(fd, &mut chunk)?;
if n <= 0 || n as u64 > want.len() as u64 - at {
break false;
}
let end = at + n as u64;
if !(&chunk[..n as u64 as usize] == &want[at as usize..end as usize]) {
break false;
}
{
at = end;
continue;
};
}
})
}

pub fn tty_o_noctty() -> i32 {
if cfg!(target_os = "linux") {
0x100
} else {
0x20000
}
}

pub fn tty_tiocswinsz() -> u64 {
if cfg!(target_os = "linux") {
0x5414
} else {
0x8008_7467
}
}

/// Open a POSIX PTY master/slave peer path via `/dev/ptmx` (Linux devpts or macOS TIOCPTY*).
pub fn tty_open_pty_master_and_path() -> Result<(i32, Str), Errno> {
let master_flags: i32 = if cfg!(target_os = "linux") {
rt::os::O_RDWR
} else {
rt::os::O_RDWR | tty_o_noctty()
};
let master: i32 = rt::host::os::libc::open("/dev/ptmx", master_flags, 0)?;
let peer: Str = match 'try_2: {
let mut value = SockValue { bytes: [0u8; 128] };
Ok(if cfg!(target_os = "linux") {
let _ = match rt::host::os::libc::ioctl(master, 0x4004_5431, &mut value) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
let _ = match rt::host::os::libc::ioctl(master, 0x8004_5430, &mut value) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
rt::text(&[&"/dev/pts/", &rt::SockValue::load_u32_le(value, 0)])
} else {
let _ = match rt::host::os::libc::ioctl(master, 0x2000_7454, &mut value) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }; // TIOCPTYGRANT
let _ = match rt::host::os::libc::ioctl(master, 0x2000_7452, &mut value) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }; // TIOCPTYUNLK
let _ = match rt::host::os::libc::ioctl(master, 0x4080_7453, &mut value) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }; // TIOCPTYGNAME
let nul: u64 = rt::bytes::find_byte(&value.bytes, 0, 128, 0);
rt::text::from_utf8_lossy(&value.bytes[..nul as usize])
})
} { Ok(v) => v, Err(Errno { code }) => {
tty_test_close(master);
return Err(Errno { code });
}, };
Ok((master, peer))
}

/// Whether `attrs` has raw-mode `c_lflag` (ISIG|ICANON|ECHO|IEXTEN) cleared.
pub fn tty_lflag_is_raw(attrs: SockValue) -> bool {
if cfg!(target_os = "linux") {
(rt::SockValue::load_u32_le(attrs, 12) & 0x800b) == 0
} else {
(rt::SockValue::load_u32_le(attrs, 24) & 0x588) == 0
}
}

/// Whether `attrs` has `OPOST` cleared in `c_oflag`.
pub(crate) fn tty_opost_is_off(attrs: SockValue) -> bool {
let off: u64 = if cfg!(target_os = "linux") {
4
} else {
8
};
(rt::SockValue::load_u32_le(attrs, off) & 1) == 0
}

/// TCGETS / TIOCGETA: compare the kernel's opaque snapshot before entry and after restoration.
pub fn tty_attrs(fd: i32) -> Result<SockValue, Errno> {
let mut attrs = SockValue { bytes: [0u8; 128] };
let req: u64 = if cfg!(target_os = "linux") {
0x5401
} else {
0x4048_7413
};
let _ = rt::host::os::libc::ioctl(fd, req, &mut attrs)?;
Ok(attrs)
}

/// Compare two `tty_attrs` snapshots, ignoring macOS's transient kernel-managed `PENDIN` bit
/// (`0x2000_0000` in `c_lflag`, byte 27), which Darwin sets when returning from raw to canonical mode.
pub fn tty_attrs_eq(a: SockValue, b: SockValue) -> bool {
if cfg!(target_os = "linux") {
return &a.bytes == &b.bytes;
}
let mut x: SockValue = a;
let mut y: SockValue = b;
x.bytes[27] = x.bytes[27] & 0xDF;
y.bytes[27] = y.bytes[27] & 0xDF;
&x.bytes == &y.bytes
}

/// Compare two `F_GETFL` snapshots, ignoring XNU's sticky internal `FWASWRITTEN` bit (`0x10000`),
/// which macOS exposes after the first `write()` to a PTY and `F_SETFL` cannot clear.
pub fn tty_flags_eq(a: i32, b: i32) -> bool {
if cfg!(target_os = "linux") {
return a == b;
}
let mask: i32 = 0x7FFF_FFFF ^ 0x10000;
(a & mask) == (b & mask)
}

pub(crate) fn tty_live(h: &mut Host, master: i32) -> Result<bool, Errno> {
let raw = tty_attrs(h.in_fd)?;
assert!(tty_lflag_is_raw(raw) && tty_opost_is_off(raw));
assert!(tty_expect(master, b"\x1b[?1049h\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?1003h\x1b[?1006h\x1b[?2048h")?);
// TIOCSWINSZ: size queries and the wake pipe must see the same dimensions.
let mut ws = SockValue { bytes: [0u8; 128] };
rt::SockValue::put_u32_le(&mut ws, 0, (132u32 << 16) | 43);
let _ = rt::host::os::libc::ioctl(master, tty_tiocswinsz(), &mut ws)?;
assert!(h.size() == winsize_cells(132, 43));
let mut buf: [u8; 64] = [0u8; 64];
assert_eq!(rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, rt::os::SIGWINCH), 0);
let n = { let deadline = h.now() + 2_000_000_000; h.read(deadline, &mut buf) };
assert!(n > 0 && &buf[..n as u64 as usize] == b"\x1b[=48;43;132;0;0t");
// The wake was drained. An idle wait expires instead of repeating the resize.
assert_eq!({ let deadline = h.now() + 1_000_000; h.read(deadline, &mut buf) }, 0);
let mut blocked = Modes { want: MODE_KITTY | MODE_PIXELS | MODE_THEME, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
assert!(h.apply(&mut blocked) && blocked.on == 0 && blocked.want == 0);
h.opts.kitty = true;
h.opts.probes = true;
let mut modes = Modes { want: MODE_KITTY | MODE_PIXELS | MODE_THEME, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false };
assert!(h.apply(&mut modes));
tty_expect(master, b"\x1b[>31u\x1b[?u\x1b[?1016h\x1b[?1016\x24p\x1b[?2031h")
}

pub(crate) fn tty_roundtrip() -> Result<(), Errno> {
let (master, peer) = tty_open_pty_master_and_path()?;
let end_3__ = 'defer_3: {
let no_ctty: i32 = tty_o_noctty();
let fd = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | no_ctty, 0) { Ok(v) => v, Err(e) => break 'defer_3 Err(e) };
let end_4__ = 'defer_4: {
let before = match tty_attrs(fd) { Ok(v) => v, Err(e) => break 'defer_4 Err(e) };
let flags = match rt::host::os::libc::fcntl(fd, rt::os::F_GETFL, 0) { Ok(v) => v, Err(e) => break 'defer_4 Err(e) };
let opts = HostOptions { kitty: false, probes: false, mouse: true, inline: 0 };
let mut h = {
let _layer_5 = rt::sys::env::Empty::provide();

host_open_fds(fd, fd, opts)
};
let live = h.is_tty() && (match tty_live(&mut h, master) { Ok(v) => v, Err(Errno { .. }) => false, });
let rc = Host::close(h);
assert!(live && rc == 0);
assert!((match tty_expect(master, b"\x1b[?2031l\x1b[?1016l\x1b[<u\x1b[?2048l\x1b[?1006l\x1b[?1003l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h\x1b[r\x1b[?1049l") { Ok(v) => v, Err(e) => break 'defer_4 Err(e) }));
let restored = match tty_attrs(fd) { Ok(v) => v, Err(e) => break 'defer_4 Err(e) };
assert!(tty_attrs_eq(before, restored));
assert!(tty_flags_eq(match rt::host::os::libc::fcntl(fd, rt::os::F_GETFL, 0) { Ok(v) => v, Err(e) => break 'defer_4 Err(e) }, flags));
// A read-only tty passes isatty but rejects the first mode. Roll back raw mode,
// release the exclusive slot and remove the watch before another open.
let ro = match rt::host::os::libc::open(&peer, rt::os::O_RDONLY | no_ctty, 0) { Ok(v) => v, Err(e) => break 'defer_4 Err(e) };
let end_6__ = 'defer_6: {
let broken = {
let _layer_7 = rt::sys::env::Empty::provide();

host_open_fds(fd, ro, opts)
};
let failed = !broken.is_tty();
let status = Host::close(broken);
assert!(failed && status == libc::EBADF);
let rolled_back = match tty_attrs(fd) { Ok(v) => v, Err(e) => break 'defer_6 Err(e) };
assert!(tty_attrs_eq(before, rolled_back));
assert!(tty_flags_eq(match rt::host::os::libc::fcntl(fd, rt::os::F_GETFL, 0) { Ok(v) => v, Err(e) => break 'defer_6 Err(e) }, flags));
let plain = {
let _layer_8 = rt::sys::env::Empty::provide();

host_open_fds(fd, fd, HostOptions { mouse: false, kitty: false, probes: false, inline: 0 })
};
let plain_status = Host::close(plain);
assert_eq!(plain_status, 0);
assert!((match tty_expect(master, b"\x1b[?1049h\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?2048h\x1b[?2048l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h\x1b[r\x1b[?1049l") { Ok(v) => v, Err(e) => break 'defer_6 Err(e) }));
let inline_host = {
let _layer_9 = rt::sys::env::Empty::provide();

host_open_fds(fd, fd, HostOptions { inline: 1, kitty: false, probes: false, mouse: true })
};
let inline_status = Host::close(inline_host);
assert_eq!(inline_status, 0);
assert!((match tty_expect(master, b"\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?2048h\r\x1b[J\x1b7\x1b8\x1b[0m\r\n\x1b[?2048l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h") { Ok(v) => v, Err(e) => break 'defer_6 Err(e) }));
Ok(())
};
tty_test_close(ro);
end_6__
};
tty_test_close(fd);
end_4__
};
tty_test_close(master);
end_3__
}

#[test]
fn a_real_pty_restores_modes_flags_and_raw_settings_wakes_on_sigwinch_and_rolls_back_failed_entry() {
rt::testing::check(|| {
{
assert!(matches!(tty_roundtrip(), Ok(..)));
Ok(())
}
});
}

pub(crate) fn tty_r4_sigwinch_wait_ex() -> Result<bool, Errno> {
let (master, peer) = tty_open_pty_master_and_path()?;
let end_10__ = 'defer_10: {
let fd = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_10 Err(e) };
let end_11__ = {
let h = {
let _layer_12 = rt::sys::env::Empty::provide();

host_open_fds(fd, fd, HostOptions { kitty: false, probes: false, mouse: true, inline: 0 })
};
let entered: bool = h.is_tty();
// Without a user WakeChannel open, SIGWINCH-only wait_ex(-1, -1, 0) must return 0 (not -EBADF).
let idle0: i32 = rt::os::term_wait_ex(-1, -1, 0);
let killed: bool = rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, rt::os::SIGWINCH) == 0;
let got_winch: i32 = rt::os::term_wait_ex(-1, -1, 2_000_000_000);
let idle1: i32 = rt::os::term_wait_ex(-1, -1, 0);
// A borrowed host on the same fd must not target the raw host's slot or tear down SIGWINCH.
let mut hb = Host::from_fds(-1, fd);
let borrowed_refused: bool = !hb.set_cursor_shape(CursorShape::Bar);
let hb_rc: i32 = Host::close(hb);
let still_alive: i32 = rt::os::term_wait_ex(-1, -1, 0);
let rc: i32 = Host::close(h);
let after_close: i32 = rt::os::term_wait_ex(-1, -1, 0);
Ok(entered && idle0 == 0 && killed && (got_winch & WAIT_RESIZE) != 0 && idle1 == 0 && borrowed_refused && hb_rc == 0 && still_alive == 0 && rc == 0 && after_close == -libc::EBADF)
};
tty_test_close(fd);
end_11__
};
tty_test_close(master);
end_10__
}

#[test]
fn r4_blood_term_wait_ex_supports_sigwinch_only_wait_and_borrowed_host_keeps_watcher_alive() {
rt::testing::check(|| {
{
let ok: bool = {
let _layer_13 = TermExitBridgeLive::provide();

match tty_r4_sigwinch_wait_ex() { Ok(v) => v, Err(Errno { .. }) => false, }
};
assert!(ok);
Ok(())
}
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TttTurn {
pub decoded: u64,
pub bytes: u64,
}

pub(crate) fn ttt_zero_heap_batch_turn(h: &mut Host, g: &mut Grid, enc: &mut Encoder, dec: &mut Decoder, rx: &mut Bytes, tx: &mut Bytes) -> TttTurn {
let _budget = AllocBudget::new(0);
let cap = rx.capacity() as u64;
rx.resize(cap as usize, 0);
let n = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut rx[..cap as usize]) };
if n <= 0 {
TttTurn { decoded: 0, bytes: 0 }
} else {
rx.truncate(n as u64 as usize);
let decoded: u64 = {
let (mut count, mut col): (u64, u64) = (0, 0);
loop {
let item: Event = next_event(rx, dec, false);
match item {
Event::None => break count,
Event::Key { code, mods: _, kind: _, key: _, us_key: _ } => {
put_char(g, col, 0, rt::text::Char(code), default_style());
{
(count, col) = (count + 1, col + 1);
continue;
};
},
Event::Mouse { col: mc, row: mr, button: _, mods: _, kind: _, sub_x: _, sub_y: _ } => {
put_char(g, mc as u64, mr as u64, rt::text::Char(88), default_style());
{
count = count + 1;
continue;
};
},
_ => {
count = count + 1;
continue;
},
}
}
};
decoder_compact(dec, rx);
tx.clear();
let frame_bytes = diff(g, enc, tx);
if h.write(tx) {
TttTurn { decoded, bytes: frame_bytes }
} else {
TttTurn { decoded: 0, bytes: 0 }
}
}
}

#[test]
fn steady_state_input_diff_flush_batch_allocates_zero_heap() {
rt::testing::check(|| {
{
let mut g: Grid = new_grid(120, 40);
let mut enc: Encoder = new_encoder(true);
encoder_on_mode(&mut enc, MODE_SYNC, 1);
let mut dec: Decoder = decoder();
let mut rx: Bytes = Bytes::with_capacity(TTY_RX_CAP as usize);
rt::push_byte(&mut rx, 0);
rx.clear();
let mut tx: Bytes = Bytes::with_capacity(frame_capacity(120, 40) as usize);
diff(&mut g, &mut enc, &mut tx);
tx.clear();
let mut fds = PipePair { read: -1, write: -1 };
assert!(matches!(rt::host::sys::proc_sys::pipe(&mut fds), Ok(..)));
let end_15__ = {
assert!(rt::host::os::libc::write(fds.write, b"abc\x1b[<0;12;5M").unwrap_or(0) > 0);
// Loop one frame through a real pipe. No raw-mode registration belongs to this host.
let mut h = host_from_fds(fds.read, fds.write);
let before = heap_allocs();
let res = ttt_zero_heap_batch_turn(&mut h, &mut g, &mut enc, &mut dec, &mut rx, &mut tx);
let after = heap_allocs();
host_disarm(&mut h);
let rc = Host::close(h);
assert!(rc == 0 && res.decoded == 4 && res.bytes > 16);
assert!(after == before && rx.is_empty());
assert!(tty_expect(fds.read, &tx).unwrap_or(false));
assert!((front_cell(&g, 0, 0).a & 0xffff_ffff) == 97 && (front_cell(&g, 1, 0).a & 0xffff_ffff) == 98);
assert!((front_cell(&g, 2, 0).a & 0xffff_ffff) == 99 && (front_cell(&g, 11, 4).a & 0xffff_ffff) == 88);
Ok(())
};
{
tty_test_close(fds.read);
tty_test_close(fds.write);
}
end_15__
}
});
}

/// Keep draining to EOF even on a mismatch so the writer can always finish.
pub(crate) fn tty_check_frames(fd: i32, total: u64) -> Result<bool, Errno> {
let mut part: [u8; 1024] = [0u8; 1024];
let mut ok = true;
Ok({
let mut at: u64 = 0;
loop {
let n: i64 = match rt::host::os::libc::read(fd, &mut part) { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
return Err(Errno { code });
}, };
if n <= 0 {
break ok && n == 0 && at == total;
}
for i in 0..n as u64 {
if part[i as usize] != ((at + i) % 251) as u8 {
ok = false;
}
}
{
at = at + n as u64;
continue;
};
}
})
}

#[test]
fn host_write_resumes_short_nonblocking_writes_without_losing_or_repeating_a_byte() {
rt::testing::check(|| {
{
// A cooperative single-threaded interpreter cannot run a blocking pipe reader.
if rt::tasks::width() < 2 {
return Ok(());
}
let mut fds = PipePair { read: -1, write: -1 };
let _ = rt::host::sys::proc_sys::pipe(&mut fds)?;
let reader = fds.read;
let end_18__ = 'defer_18: {
// Linux F_SETPIPE_SZ rounds up to a page; on macOS exceed the 64 KiB pipe buffer.
let total: u64 = if cfg!(target_os = "linux") {
let cap = match rt::host::os::libc::fcntl(fds.write, 1031, 4096) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
3 * cap as u64 + 1
} else {
4 * 65536 + 1
};
let _ = match rt::host::os::libc::fcntl(fds.write, rt::os::F_SETFL, rt::os::O_NONBLOCK) { Ok(v) => v, Err(e) => break 'defer_18 Err(e.into()) };
let mut bytes = Bytes::with_capacity(total as usize);
for i in 0..total {
rt::push_byte(&mut bytes, (i % 251) as u8);
}
let ok: bool = rt::tasks::scope(|scope_20__| {
let drain: rt::tasks::Task<'_, Result<bool, Errno>> = scope_20__.fork(move || -> Result<_, Errno> { tty_check_frames(reader, total) });
let mut h = host_from_fds(-1, fds.write);
let sent = h.write(&bytes);
host_disarm(&mut h);
let status = Host::close(h);
tty_test_close(fds.write);
let received = drain.join().ok().unwrap_or(false);
sent && status == 0 && received
});
assert!(ok);
Ok(())
};
tty_test_close(reader);
end_18__
}
});
}

pub(crate) fn tty_r8_inline_resize_teardown() -> Result<bool, Errno> {
let (master, peer) = tty_open_pty_master_and_path()?;
let end_21__ = 'defer_21: {
let fd = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_21 Err(e) };
let end_22__ = 'defer_22: {
// Start at 4 rows with requested inline height 8 -> initial reservation clamps to 4 (CSI 3 B).
let mut ws = SockValue { bytes: [0u8; 128] };
ws.bytes[0] = 4;
ws.bytes[2] = 80; // struct winsize { u16 ws_row=4, ws_col=80, ... } little-endian
let _ = match rt::host::os::libc::ioctl(fd, tty_tiocswinsz(), &mut ws) { Ok(v) => v, Err(e) => break 'defer_22 Err(e) };
// Prepare the resized 8-row inline Screen before opening linear `h` (no fallible calls while `h` is live).
let look: Look = Look { theme: heme_ui_tokens::Theme::Dark, depth: ColorDepth::Truecolor, undercurl: false, links: false, bce: true, glyphs: Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } };
let mut u = Screen::new(look, 80, 4);
u.inline = 8;
u.trows = 4;
encoder_inline(&mut u.enc);
let _ = sc_apply_term_size(&mut u, 80, 24);
let ch_a = rt::text::Char(b'A' as u32);
let ch_b = rt::text::Char(b'B' as u32);
let ch_c = rt::text::Char(b'C' as u32);
let st_0 = style_fg(rgb(0, 0, 0));
put_char(&mut u.grid, 0, 0, ch_a, st_0);
let n_bytes: u64 = u.present(1);
// A second resize after present() must not prevent show() from raising teardown to the encoded 8 rows.
let _ = sc_apply_term_size(&mut u, 80, 6);
let mut h = {
let _layer_23 = rt::sys::env::Empty::provide();

host_open_fds(fd, fd, HostOptions { inline: 8, kitty: false, probes: false, mouse: true })
};
let init_ok: bool = h.is_tty() && h.inline_rows() == 4;
let e_init: bool = match tty_expect(master, b"\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?2048h\r\x1b[J\n\n\n\x1b[3A\x1b7") {
Ok(v) => v,
Err(..) => false,
};
// Push a later step (cursor shape) so the inline slot sits strictly between it and ?2048l.
let shape_ok: bool = h.set_cursor_shape(CursorShape::Bar);
let e_shape: bool = match tty_expect(master, b"\x1b[6 q") {
Ok(v) => v,
Err(..) => false,
};
// Grow PTY to 24 rows and update via Screen.show -> inline teardown updates in place to 8 (CSI 7 B).
ws.bytes[0] = 24;
let io_ok: bool = matches!(rt::host::os::libc::ioctl(fd, tty_tiocswinsz(), &mut ws), Ok(..));
let show_ok: bool = h.show(&mut u, n_bytes);
let e_frame: bool = match tty_expect(master, &(&u.out)[..n_bytes as usize]) {
Ok(v) => v,
Err(..) => false,
};
let grew_ok: bool = h.inline_rows() == 8;
// Now present the 6-row shrink frame: partial write of 1 byte must NOT shrink teardown yet.
let n_sh: u64 = u.present(2);
let part_ok: bool = n_sh > 1 && h.show(&mut u, 1) && h.inline_rows() == 8;
let e_part: bool = match tty_expect(master, &(&u.out)[..1]) {
Ok(v) => v,
Err(..) => false,
};
// A subsequent cell-only diff (no td_area) must NOT lower teardown to 6 either.
put_char(&mut u.grid, 0, 0, ch_b, st_0);
let n_cell: u64 = u.present(3);
let cell_ok: bool = n_cell > 0 && h.show(&mut u, n_cell) && h.inline_rows() == 8;
let e_cell: bool = match tty_expect(master, &(&u.out)[..n_cell as usize]) {
Ok(v) => v,
Err(..) => false,
};
// Re-encoding and fully writing the 6-row reservation DOES lower teardown to 6.
inline_area(&mut u.enc, 6);
let n_sh2: u64 = u.present(4);
let full_sh_ok: bool = n_sh2 > 0 && h.show(&mut u, n_sh2) && h.inline_rows() == 6;
let e_sh: bool = match tty_expect(master, &(&u.out)[..n_sh2 as usize]) {
Ok(v) => v,
Err(..) => false,
};
// A 5-row shrink frame superseded by a cell-only present() before show() must NOT lower teardown to 5.
let _ = sc_apply_term_size(&mut u, 80, 5);
let _ = u.present(5);
put_char(&mut u.grid, 0, 0, ch_c, st_0);
let n_sup: u64 = u.present(6);
let sup_ok: bool = n_sup > 0 && h.show(&mut u, n_sup) && h.inline_rows() == 6;
let e_sup: bool = match tty_expect(master, &(&u.out)[..n_sup as usize]) {
Ok(v) => v,
Err(..) => false,
};
// Shrink to 5 rows via set_inline_rows, then clamp above inline limit back to 8, then check close.
let shrink_ok: bool = part_ok && e_part && cell_ok && e_cell && full_sh_ok && e_sh && sup_ok && e_sup && h.set_inline_rows(5) && h.inline_rows() == 5;
let clamp_ok: bool = h.set_inline_rows(99) && h.inline_rows() == 8;
// Shrink once more to 6 so final teardown differs from both 4 and 8.
let final_set: bool = h.set_inline_rows(6) && h.inline_rows() == 6;
let rc: i32 = Host::close(h);
// Exact LIFO order: cursor shape reset, updated inline off (CSI 5 B), then enter inverses.
let e_close: bool = match tty_expect(master, b"\x1b[0 q\x1b8\x1b[0m\r\x1b[5B\n\x1b[?2048l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h") { Ok(v) => v, Err(e) => break 'defer_22 Err(e) };
Ok(init_ok && e_init && shape_ok && e_shape && io_ok && show_ok && e_frame && grew_ok && shrink_ok && clamp_ok && final_set && rc == 0 && e_close)
};
tty_test_close(fd);
end_22__
};
tty_test_close(master);
end_21__
}

#[test]
fn inline_teardown_updates_in_place_on_pty_resize_without_duplicating_decrc() {
rt::testing::check(|| {
{
assert!((match tty_r8_inline_resize_teardown() {
Ok(v) => v,
Err(..) => false,
}));
Ok(())
}
});
}
