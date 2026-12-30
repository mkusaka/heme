//! `pkg/terminal/exit_signal_r7_tests.blood`.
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

pub(crate) fn r7_exit_range_eq(s: &str, start: u64, end: u64, want: u8) -> bool {
'find_1: { for i in start..end {
if s.as_bytes()[i as usize] != want {
break 'find_1 false;
}
}
true
 }
}

pub(crate) fn r7_open_temp_fd() -> Result<i32, Errno> {
let dir: Str = rt::sys::temp_dir();
let (pid, seed): (i32, u64) = rt::sys::fs::temp_seed("blood-exit-r7");
let flags: i32 = rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_EXCL;
for n in 0u64..64 {
let path: Str = rt::os::temp_name(&dir, "blood-exit-r7", pid, seed.wrapping_add(n));
let fd: Fd = match rt::os::open(&path, flags, 384) { Ok(v) => v, Err(Errno { code }) => {
if code == libc::EEXIST {
continue;
}
return Err(Errno { code });
}, };
match rt::os::unlink(&path) { Ok(()) => {}, Err(Errno { code }) => {
rt::os::close_quiet(fd);
return Err(Errno { code });
}, };
return Ok(rt::os::into_raw(fd));
}
Err(Errno { code: libc::EEXIST })
}

pub(crate) fn r7_read_from(fd: Fd, off: &mut u64) -> Result<Str, Errno> {
let mut acc: Bytes = Bytes::with_capacity(256);
let tmp = &mut rt::filled::<u8>(0, 4096)[..];
loop {
let n: u64 = fd.pread(tmp, *off)?;
if n == 0 {
break;
}
rt::push_bytes(&mut acc, &tmp[..n as usize]);
*off = *off + n;
}
Ok(ot_bytes_str(&acc))
}

pub(crate) fn r7_exit_large_snapshot() -> Result<bool, Errno> {
let raw_fd: i32 = r7_open_temp_fd()?;
assert!(raw_fd >= 0);
let fd: Fd = rt::os::from_raw(raw_fd);
let end_5__ = {
let end_6__ = 'defer_6: {
let out_fd: i32 = fd.raw;
let mut off: u64 = 0;
let base1 = &mut rt::filled::<u8>(65, 9000)[..];
let extra = &mut rt::filled::<u8>(66, 3000)[..];
let base2 = &mut rt::filled::<u8>(65, 9000)[..];
let bigger = &mut rt::filled::<u8>(67, 20000)[..];
let reg1: bool = match 'try_7: {
let _ = match rt::os::exit_cleanup::register(out_fd, base1, -1, 0) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let step_ok: bool = reg1 && rt::os::exit_cleanup::step(b"ON", extra) == 0;
let fwd: Str = if step_ok {
match r7_read_from(fd, &mut off) { Ok(v) => v, Err(e) => break 'defer_6 Err(e) }
} else {
Str::new()
};
let fin1: bool = reg1 && rt::os::exit_cleanup::finish() == 0;
let td: Str = if fin1 {
match r7_read_from(fd, &mut off) { Ok(v) => v, Err(e) => break 'defer_6 Err(e) }
} else {
Str::new()
};
let phase1_ok: bool = step_ok && fin1 && fwd == "ON" && td.len() == 12000 && r7_exit_range_eq(&td, 0, 3000, 66) && r7_exit_range_eq(&td, 3000, 12000, 65);
// Replace an active >8 KiB registration with a >16 KiB one (grows both slots across a second doubling), then clear.
let reg2: bool = phase1_ok && (match 'try_8: {
let _ = match rt::os::exit_cleanup::register(out_fd, base2, -1, 0) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let rep2: bool = reg2 && (match 'try_9: {
let _ = match rt::os::exit_cleanup::register(out_fd, bigger, -1, 0) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let clr2: bool = reg2 && rt::os::exit_cleanup::clear() == 0;
let after_clr: Str = if clr2 {
match r7_read_from(fd, &mut off) { Ok(v) => v, Err(e) => break 'defer_6 Err(e) }
} else {
Str::lit("ERR")
};
// Subsequent small registration works cleanly after release_snaps().
let reg3: bool = phase1_ok && rep2 && clr2 && after_clr == "" && (match 'try_10: {
let _ = match rt::os::exit_cleanup::register(out_fd, b"OK", -1, 0) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, });
let fin3: bool = reg3 && rt::os::exit_cleanup::finish() == 0;
let small_td: Str = if fin3 {
match r7_read_from(fd, &mut off) { Ok(v) => v, Err(e) => break 'defer_6 Err(e) }
} else {
Str::new()
};
Ok(fin3 && small_td == "OK")
};
let _ = rt::os::exit_cleanup::clear();
end_6__
};
rt::os::close_quiet(fd);
end_5__
}

#[test]
fn r7_exitcleanup_preserves_snapshots_larger_than_8192_bytes_across_register_step_replace_and_clear() {
rt::testing::check(|| {
let ok: bool = {
{
let _layer_11 = rt::sys::SystemEnv::provide();
let _layer_12 = rt::sys::SystemFs::provide();

match r7_exit_large_snapshot() { Ok(v) => v, Err(Errno { .. }) => false, }
}
};
assert!(ok);
Ok(())
});
}

pub(crate) const R7_PTY_TIMEOUT_NS: u64 = 2_000_000_000;

pub(crate) const R7_PTY_FILL_BYTE: u8 = 88;

pub(crate) const R7_PTY_WUNTRACED: i32 = 2;

// Exceeds `restore_abnormal_tail()`'s 25 ms write window to prove the drained case does not
// depend on the parent waking or reading `master` while the child runs teardown after `SIGCONT`.
pub(crate) const R7_PTY_POST_CONT_DELAY_MS: i32 = 40;

pub(crate) fn r7_write_byte(fd: i32, byte: u8) -> bool {
let buf: [u8; 1] = [byte];
loop {
let got: Result<i64, Errno> = rt::host::os::libc::write(fd, &buf);
match got {
Ok(n) => if n == 1 {
break true;
} else {
break false;
},
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
break false;
},
}
}
}

pub(crate) fn r7_read_byte_blocking(fd: i32, want: u8) -> bool {
let mut buf: [u8; 1] = [0];
loop {
let got: Result<i64, Errno> = rt::host::os::libc::read(fd, &mut buf);
match got {
Ok(n) => if n == 1 && buf[0] == want {
break true;
} else {
break false;
},
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
break false;
},
}
}
}

pub(crate) fn r7_try_reap(pid: i32, status: &mut i32) -> bool {
let mut st = SpawnStatus { value: 0 };
let got: Result<i32, Errno> = rt::host::sys::proc_sys::wait(pid, &mut st, rt::sys::WNOHANG);
match got {
Ok(wp) => if wp == pid {
*status = st.value;
true
} else {
false
},
Err(Errno { .. }) => false,
}
}

pub(crate) fn r7_kill_and_reap(pid: i32) {
// `SIGKILL` terminates even a `SIGSTOP`ped child immediately on Linux; send `SIGCONT` only
// if `SIGKILL` succeeded, and always run a bounded `WNOHANG` reap (so `ESRCH` on an already
// exited child still reaps without hanging).
if rt::host::sys::proc_sys::kill(pid, rt::sys::SIGKILL) == 0 {
let _ = rt::host::sys::proc_sys::kill(pid, rt::os::SIGCONT);
}
let deadline: u64 = now_ns() + R7_PTY_TIMEOUT_NS;
let mut st = SpawnStatus { value: 0 };
loop {
let got: Result<i32, Errno> = rt::host::sys::proc_sys::wait(pid, &mut st, rt::sys::WNOHANG);
match got {
Ok(wp) => if wp == pid {
break;
},
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
break;
},
}
if now_ns() >= deadline {
break;
}
let _ = rt::os::term_poll(-1, 0, 2);
}
}

pub(crate) fn r7_wait_stopped_sig(pid: i32, want_sig: i32, timeout_ns: u64, reaped: &mut bool, status: &mut i32) -> i32 {
let deadline: u64 = now_ns() + timeout_ns;
let mut st = SpawnStatus { value: 0 };
loop {
let got: Result<i32, Errno> = rt::host::sys::proc_sys::wait(pid, &mut st, rt::sys::WNOHANG | R7_PTY_WUNTRACED);
match got {
Ok(wp) => if wp == pid {
*status = st.value;
if (st.value & 0xff) == 0x7f {
let stop_sig: i32 = (st.value >> 8i32) & 0xff;
break if stop_sig == want_sig {
0
} else {
2
};
} else {
*reaped = true;
break 3;
}
},
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
break 4;
},
}
if now_ns() >= deadline {
break 1;
}
let _ = rt::os::term_poll(-1, 0, 1);
}
}

pub(crate) fn r7_wait_stopped(pid: i32, reaped: &mut bool, status: &mut i32) -> i32 {
r7_wait_stopped_sig(pid, rt::os::SIGSTOP, R7_PTY_TIMEOUT_NS, reaped, status)
}

pub(crate) fn r7_expect_enter(master: i32, pid: i32, want: &[u8], reaped: &mut bool, status: &mut i32) -> bool {
let deadline: u64 = now_ns() + R7_PTY_TIMEOUT_NS;
let mut chunk: [u8; 256] = [0u8; 256];
{
let mut at: u64 = 0;
loop {
if at == want.len() as u64 {
break rt::os::term_poll(master, rt::os::POLLIN, 0) == 0;
}
let got: Result<i64, Errno> = rt::host::os::libc::read(master, &mut chunk);
match got {
Ok(n) => {
if n <= 0 || n as u64 > want.len() as u64 - at {
break false;
}
let end: u64 = at + n as u64;
if !(&chunk[..n as u64 as usize] == &want[at as usize..end as usize]) {
break false;
}
{
at = end;
continue;
};
},
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else if code != libc::EAGAIN {
break false;
} else {
if r7_try_reap(pid, status) {
*reaped = true;
break false;
}
if now_ns() >= deadline {
break false;
}
let _ = rt::os::term_poll(master, rt::os::POLLIN, 10);
continue;
},
}
}
}
}

pub(crate) fn r7_wait_byte_or_exit(fd: i32, pid: i32, want: u8, reaped: &mut bool, status: &mut i32) -> bool {
let deadline: u64 = now_ns() + R7_PTY_TIMEOUT_NS;
let mut buf: [u8; 1] = [0];
loop {
let pr: i32 = rt::os::term_poll(fd, rt::os::POLLIN, 10);
if pr > 0 {
let got: Result<i64, Errno> = rt::host::os::libc::read(fd, &mut buf);
match got {
Ok(n) => break n == 1 && buf[0] == want,
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
break false;
},
}
}
if r7_try_reap(pid, status) {
*reaped = true;
break false;
}
if now_ns() >= deadline {
break false;
}
}
}

pub(crate) fn r7_drain_master(master: i32, tail: &mut Bytes) -> bool {
let mut chunk: [u8; 4096] = [0u8; 4096];
let mut saw_any: bool = false;
loop {
let got: Result<i64, Errno> = rt::host::os::libc::read(master, &mut chunk);
match got {
Ok(n) => if n <= 0 {
break saw_any;
} else {
saw_any = true;
for i in 0u64..n as u64 {
if chunk[i as usize] != R7_PTY_FILL_BYTE {
rt::push_byte(tail, chunk[i as usize]);
}
}
},
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else {
break saw_any;
},
}
}
}

// Drains `master` until `slave` reports `POLLOUT` and `master` stays quiet for `want_quiet`
// consecutive `step_ms` polls, ensuring `flush_to_ldisc` has actually freed room in the PTY.
pub(crate) fn r7_drain_until_writable(master: i32, slave: i32, tail: &mut Bytes, want_quiet: u64, step_ms: i32) -> bool {
let deadline: u64 = now_ns() + R7_PTY_TIMEOUT_NS;
{
let mut quiet: u64 = 0;
loop {
if r7_drain_master(master, tail) {
{
quiet = 0;
continue;
};
}
let writable: bool = rt::os::term_poll(slave, rt::os::POLLOUT, 0) > 0;
if writable && quiet >= want_quiet {
break true;
}
if now_ns() >= deadline {
break false;
}
let _ = rt::os::term_poll(master, rt::os::POLLIN, step_ms);
{
quiet = if writable {
quiet + 1
} else {
0
};
continue;
};
}
}
}

pub(crate) fn r7_fill_chunk(slave: i32, buf: &[u8], filled_any: &mut bool) -> bool {
{
let mut writes: u64 = 0;
loop {
if writes >= 8192 {
break false;
}
let got: Result<i64, Errno> = rt::host::os::libc::write(slave, buf);
match got {
Ok(n) => if n > 0 {
*filled_any = true;
{
writes = writes + 1;
continue;
};
} else {
break false;
},
Err(Errno { code }) => if code == libc::EINTR {
continue;
} else if code == libc::EAGAIN {
break true;
} else {
break false;
},
}
}
}
}

pub(crate) fn r7_fill_pty(slave: i32) -> bool {
let saved_res: Result<i32, Errno> = rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0);
let Ok(saved_fl) = saved_res else {
return false;
};
if matches!(rt::host::os::libc::fcntl(slave, rt::os::F_SETFL, saved_fl | rt::os::O_NONBLOCK), Err(..)) {
return false;
}
let fill: [u8; 1024] = [R7_PTY_FILL_BYTE; 1024];
let one: [u8; 1] = [R7_PTY_FILL_BYTE];
let mut filled_any: bool = false;
let settled: bool = {
let (mut round, mut quiet): (u64, u64) = (0, 0);
loop {
if round >= 16 {
break false;
}
if !r7_fill_chunk(slave, &fill, &mut filled_any) {
break false;
}
if !r7_fill_chunk(slave, &one, &mut filled_any) {
break false;
}
// Probe with a real 1-byte write (not `POLLOUT`, which hides room below Linux's
// `WAKEUP_CHARS` threshold) after letting `flush_to_ldisc` settle.
let _ = rt::os::term_poll(-1, 0, 5);
let probe: Result<i64, Errno> = rt::host::os::libc::write(slave, &one);
match probe {
Ok(n) => if n > 0 {
filled_any = true;
{
(round, quiet) = (round + 1, 0);
continue;
};
} else {
break false;
},
Err(Errno { code }) => if code == libc::EAGAIN {
if quiet + 1 >= 2 {
break true;
}
{
(round, quiet) = (round + 1, quiet + 1);
continue;
};
} else if code == libc::EINTR {
{
(round, quiet) = (round + 1, 0);
continue;
};
} else {
break false;
},
}
}
};
let restored_ok: bool = matches!(rt::host::os::libc::fcntl(slave, rt::os::F_SETFL, saved_fl), Ok(..));
filled_any && settled && restored_ok
}

pub(crate) fn r7_pty_child(master: i32, slave: i32, ready_r: i32, ready_w: i32, go_r: i32, go_w: i32) {
let _ = rt::host::test::trap_child::alarm(5);
tty_test_close(master);
tty_test_close(ready_r);
tty_test_close(go_w);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGTERM, rt::os::SIG_DFL);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGINT, rt::os::SIG_DFL);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGCONT, rt::os::SIG_DFL);
let mut empty_mask = SigSet { words: [0u64; 16] };
let mut prev_mask = SigSet { words: [0u64; 16] };
let _ = rt::host::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut empty_mask, &mut prev_mask);
let mut h = {
let _layer_24 = rt::sys::env::Empty::provide();

host_open_fds(slave, slave, HostOptions { kitty: false, probes: false, mouse: true, inline: 0 })
};
let ready_to_close: bool = h.is_tty() && h.set_cursor_shape(CursorShape::Bar) && r7_write_byte(ready_w, 69) && r7_read_byte_blocking(go_r, 71) && r7_fill_pty(slave) && r7_write_byte(ready_w, 67);
tty_test_close(go_r);
tty_test_close(ready_w);
if ready_to_close {
let close_rc: i32 = Host::close(h);
rt::host::sys::proc_sys::_exit(30 + (close_rc & 63));
} else {
host_disarm(&mut h);
let _ = Host::close(h);
rt::host::sys::proc_sys::_exit(20);
}
}

pub(crate) fn r7_pty_is_raw(slave: i32) -> Option<bool> {
match tty_attrs(slave) {
Ok(attrs) => Some(tty_lflag_is_raw(attrs)),
Err(Errno { .. }) => None,
}
}

pub(crate) fn r7_pty_has_nonblock(fd: i32) -> bool {
if let Ok(fl) = rt::host::os::libc::fcntl(fd, rt::os::F_GETFL, 0) {
(fl & rt::os::O_NONBLOCK) != 0
} else {
false
}
}

pub(crate) fn r7_wait_exit(pid: i32, reaped: &mut bool, status: &mut i32) -> bool {
let deadline: u64 = now_ns() + R7_PTY_TIMEOUT_NS;
loop {
if r7_try_reap(pid, status) {
*reaped = true;
break true;
}
if now_ns() >= deadline {
break false;
}
let _ = rt::os::term_poll(-1, 0, 1);
}
}

pub(crate) fn r7_pty_parent(pid: i32, master: i32, slave: i32, ready_r: i32, go_w: i32, before: SockValue, before_flags: i32, sig: i32, drain_before_cont: bool, reaped: &mut bool) -> i32 {
let mut status: i32 = 0;
if !r7_wait_byte_or_exit(ready_r, pid, 69, reaped, &mut status) {
return if *reaped {
100_000 + status
} else {
1
};
}
if !matches!(r7_pty_is_raw(slave), Some(true)) {
return 2;
}
let Ok(mfl) = rt::host::os::libc::fcntl(master, rt::os::F_GETFL, 0) else {
return 3;
};
if matches!(rt::host::os::libc::fcntl(master, rt::os::F_SETFL, mfl | rt::os::O_NONBLOCK), Err(..)) {
return 4;
}
let enter_seq: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?1003h\x1b[?1006h\x1b[?2048h\x1b[6 q";
if !r7_expect_enter(master, pid, enter_seq, reaped, &mut status) {
return if *reaped {
150_000 + status
} else {
5
};
}
if !r7_write_byte(go_w, 71) {
return 6;
}
if !r7_wait_byte_or_exit(ready_r, pid, 67, reaped, &mut status) {
return if *reaped {
200_000 + status
} else {
7
};
}
// Wait until `Host.close`'s `write_until` flips `O_NONBLOCK` on the shared file description
// and remains blocked with raw mode still active.
let block_deadline: u64 = now_ns() + R7_PTY_TIMEOUT_NS;
let in_close: bool = loop {
if r7_pty_has_nonblock(slave) {
break true;
}
if r7_try_reap(pid, &mut status) {
*reaped = true;
break false;
}
if now_ns() >= block_deadline {
break false;
}
let _ = rt::os::term_poll(-1, 0, 1);
};
if !in_close {
return if *reaped {
300_000 + status
} else {
8
};
}
let _ = rt::os::term_poll(-1, 0, 5);
if r7_try_reap(pid, &mut status) {
*reaped = true;
return 400_000 + status;
}
if !matches!(r7_pty_is_raw(slave), Some(true)) {
return 9;
}
// Freeze the child with `SIGSTOP`, verify it is still stopped inside blocked `Host.close`,
// queue `sig` while stopped (Linux keeps `SIGTERM`/`SIGINT` pending until `SIGCONT` and
// delivers them before returning to userspace), and optionally drain `master` to `POLLOUT`
// before `SIGCONT` so teardown never races `restore_abnormal_tail()`'s 25 ms write window.
if rt::host::sys::proc_sys::kill(pid, rt::os::SIGSTOP) != 0 {
return 10;
}
let stop_rc: i32 = r7_wait_stopped(pid, reaped, &mut status);
if stop_rc != 0 {
return if *reaped {
500_000 + status
} else {
10 + stop_rc
};
}
if !matches!(r7_pty_is_raw(slave), Some(true)) {
return 14;
}
if !r7_pty_has_nonblock(slave) {
return 15;
}
if rt::host::sys::proc_sys::kill(pid, sig) != 0 {
return 16;
}
let mut tail = Bytes::with_capacity(256);
if drain_before_cont {
if !r7_drain_until_writable(master, slave, &mut tail, 2, 2) {
return 17;
}
if r7_try_reap(pid, &mut status) {
*reaped = true;
return 600_000 + status;
}
}
if rt::host::sys::proc_sys::kill(pid, rt::os::SIGCONT) != 0 {
return 18;
}
if drain_before_cont {
let _ = rt::os::term_poll(-1, 0, R7_PTY_POST_CONT_DELAY_MS);
}
// Do not read `master` while waiting for exit: in the drained case the child must finish into
// the already-`POLLOUT`-ready buffer without parent help, and in the permanently-full case the
// buffer stays full so the child must still exit promptly once its 25 ms window expires.
if !r7_wait_exit(pid, reaped, &mut status) {
return 19;
}
let term_sig: i32 = status & 0x7f;
if term_sig == 0 || term_sig == 0x7f || term_sig != sig {
return 700_000 + status;
}
if !matches!(r7_pty_is_raw(slave), Some(false)) {
return 20;
}
let Ok(after) = tty_attrs(slave) else {
return 21;
};
let Ok(after_flags) = rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0) else {
return 22;
};
if !tty_attrs_eq(before, after) {
return 23;
}
if !tty_flags_eq(after_flags, before_flags) {
return 24;
}
let core: &[u8] = b"\x1b[0 q\x1b[?2048l\x1b[?1006l\x1b[?1003l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h\x1b[r\x1b[?1049l";
let with_osc8: &[u8] = b"\x1b]8;;\x1b\\\x1b[0 q\x1b[?2048l\x1b[?1006l\x1b[?1003l\x1b[?2004l\x1b[?1004l\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h\x1b[r\x1b[?1049l";
if !r7_drain_until_writable(master, slave, &mut tail, 4, 5) {
return 25;
}
if drain_before_cont && !(&tail == with_osc8) && !(&tail == core) {
// Give `flush_to_ldisc` extra margin if delayed beyond 20 ms after child exit.
let settle_deadline: u64 = now_ns() + 200_000_000;
loop {
let _ = r7_drain_master(master, &mut tail);
if &tail == with_osc8 || &tail == core {
let _ = rt::os::term_poll(master, rt::os::POLLIN, 5);
let _ = r7_drain_master(master, &mut tail);
break;
}
if now_ns() >= settle_deadline {
break;
}
let _ = rt::os::term_poll(master, rt::os::POLLIN, 5);
}
}
let got_tail = &tail[..];
let seq_ok: bool = if drain_before_cont {
got_tail == with_osc8 || got_tail == core
} else {
with_osc8.starts_with(got_tail) || core.starts_with(got_tail)
};
if !seq_ok {
return 26;
}
0
}

pub(crate) fn r7_pty_signal_during_blocked_close(sig: i32, drain_before_cont: bool) -> Result<i32, Errno> {
let (master, peer) = tty_open_pty_master_and_path()?;
let end_28__ = 'defer_28: {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_28 Err(e) };
let end_29__ = 'defer_29: {
let before = match tty_attrs(slave) { Ok(v) => v, Err(e) => break 'defer_29 Err(e) };
if tty_lflag_is_raw(before) {
break 'defer_29 Ok(-2);
}
let before_flags: i32 = match rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0) { Ok(v) => v, Err(e) => break 'defer_29 Err(e) };
let mut ready = PipePair { read: -1, write: -1 };
let _ = match rt::host::sys::proc_sys::pipe(&mut ready) { Ok(v) => v, Err(e) => break 'defer_29 Err(e) };
let ready_r: i32 = ready.read;
let ready_w: i32 = ready.write;
let end_30__ = 'defer_30: {
let mut go = PipePair { read: -1, write: -1 };
let _ = match rt::host::sys::proc_sys::pipe(&mut go) { Ok(v) => v, Err(e) => break 'defer_30 Err(e) };
let go_r: i32 = go.read;
let go_w: i32 = go.write;
let end_31__ = 'defer_31: {
// SAFETY: a child of Blood's test, which does more than a handler may. nextest runs each test in a process of its own, whose only other
// thread waits for this one and holds no lock that the child could need.
let pid: i32 = match unsafe { rt::host::test::trap_child::fork() } { Ok(v) => v, Err(e) => break 'defer_31 Err(e) };
if pid == 0 {
r7_pty_child(master, slave, ready_r, ready_w, go_r, go_w);
Ok(-3)
} else {
let mut reaped: bool = false;
let rc: i32 = r7_pty_parent(pid, master, slave, ready_r, go_w, before, before_flags, sig, drain_before_cont, &mut reaped);
if !reaped {
r7_kill_and_reap(pid);
}
Ok(rc)
}
};
{
tty_test_close(go_r);
tty_test_close(go_w);
}
end_31__
};
{
tty_test_close(ready_r);
tty_test_close(ready_w);
}
end_30__
};
tty_test_close(slave);
end_29__
};
tty_test_close(master);
end_28__
}

#[test]
fn r7_sigterm_and_sigint_interrupting_host_close_during_a_blocked_pty_write_restore_modes_and_cursor() {
rt::testing::check(|| {
{
let term_rc: i32 = match r7_pty_signal_during_blocked_close(rt::os::SIGTERM, true) { Ok(v) => v, Err(Errno { code }) => -100 - code, };
let int_rc: i32 = match r7_pty_signal_during_blocked_close(rt::os::SIGINT, true) { Ok(v) => v, Err(Errno { code }) => -100 - code, };
let term_full_rc: i32 = match r7_pty_signal_during_blocked_close(rt::os::SIGTERM, false) { Ok(v) => v, Err(Errno { code }) => -100 - code, };
let int_full_rc: i32 = match r7_pty_signal_during_blocked_close(rt::os::SIGINT, false) { Ok(v) => v, Err(Errno { code }) => -100 - code, };
assert_eq!(term_rc, 0);
assert_eq!(int_rc, 0);
assert_eq!(term_full_rc, 0);
assert_eq!(int_full_rc, 0);
Ok(())
}
});
}

pub(crate) fn r9_exit_crash_snap_sigsegv() -> Result<i32, Errno> {
let raw_fd: i32 = r7_open_temp_fd()?;
if raw_fd < 0 {
return Ok(1);
}
let fd: Fd = rt::os::from_raw(raw_fd);
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
// SAFETY: a child of Blood's test, which does more than a handler may. nextest runs each test in a process of its own, whose only other
// thread waits for this one and holds no lock that the child could need.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(5);
let _ = rt::os::exit_cleanup::clear();
let base = &mut rt::filled::<u8>(65, 9000)[..];
let extra = &mut rt::filled::<u8>(66, 3000)[..];
let reg_ok: bool = match 'try_32: {
let _ = match rt::os::exit_cleanup::register(raw_fd, base, -1, 0) { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !reg_ok || rt::os::exit_cleanup::step(b"ON", extra) != 0 {
rt::host::sys::proc_sys::_exit(98);
}
// SIGSEGV (11) is not caught by std/rt/term_exit/; Blood's @__blood_crash_handler calls
// blood_restore_abnormal_exit_async() directly on crash_snaps[idx] and re-raises.
let _ = rt::host::sys::proc_sys::kill(rt::os::current_pid() as i32, 11);
rt::host::sys::proc_sys::_exit(99);
Ok(-3)
} else {
let mut st: SpawnStatus = SpawnStatus { value: 0 };
let mut reaped: bool = false;
let wp: i32 = match 'try_33: {
let r: i32 = match rt::host::sys::proc_sys::wait(pid, &mut st, 0) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
if r == pid {
reaped = true;
}
Ok(r)
} { Ok(v) => v, Err(Errno { .. }) => -1, };
if !reaped {
r7_kill_and_reap(pid);
return Ok(2);
}
if wp != pid || (st.value & 0x7f) != 11 {
return Ok(100 + (st.value & 0xff));
}
let mut off: u64 = 0;
let td: Str = r7_read_from(fd, &mut off)?;
if td.len() != 12002 {
return Ok(3);
}
if td.as_bytes()[0] != b'O' || td.as_bytes()[1] != b'N' {
return Ok(4);
}
if !r7_exit_range_eq(&td, 2, 3002, 66) {
return Ok(5);
}
if !r7_exit_range_eq(&td, 3002, 12002, 65) {
return Ok(6);
}
Ok(0)
}
}

#[test]
fn r9_exitcleanup_delivers_8192_byte_crash_snaps_on_sigsegv_via_blood_restore_abnormal_exit_async() {
rt::testing::check(|| {
{
let _layer_34 = rt::sys::SystemEnv::provide();
let _layer_35 = rt::sys::SystemFs::provide();

let rc: i32 = match r9_exit_crash_snap_sigsegv() { Ok(v) => v, Err(Errno { code }) => -100 - code, };
assert_eq!(rc, 0);
Ok(())
}
});
}

pub(crate) fn r11_pty_resume_child(master: i32, slave: i32, ready_r: i32, ready_w: i32) {
let _ = rt::host::test::trap_child::alarm(5);
tty_test_close(master);
tty_test_close(ready_r);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGTERM, rt::os::SIG_DFL);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGINT, rt::os::SIG_DFL);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGTSTP, rt::os::SIG_DFL);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGCONT, rt::os::SIG_DFL);
let mut empty_mask = SigSet { words: [0u64; 16] };
let mut prev_mask = SigSet { words: [0u64; 16] };
let _ = rt::host::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut empty_mask, &mut prev_mask);
let mut h = {
let _layer_36 = rt::sys::env::Empty::provide();

host_open_fds(slave, slave, HostOptions { kitty: false, probes: false, mouse: true, inline: 0 })
};
let wch = WakeChannel::open();
let code: i32 = if !h.is_tty() || !wch.is_open() {
1
} else if !h.set_cursor_shape(CursorShape::Bar) {
2
} else if !r7_write_byte(ready_w, 69) {
3
} else {
tty_test_close(ready_w);
// Loop past a benign WAIT_RESIZE|WAIT_RESUMED if an orphaned process group bounced SIGTSTP.
let w_rc: i32 = loop {
let r: i32 = wch.wait_host(&mut h, -1, 2_000_000_000);
if r <= 0 {
break r;
}
continue;
};
let cooked_now: bool = match tty_attrs(slave) {
Ok(a) => !tty_lflag_is_raw(a),
Err(..) => false,
};
let rerr: i32 = rt::os::term_exit_resume_err();
let step_rc: i32 = rt::os::term_exit_step_for(slave, 1, b"x", b"y");
let wb_rc: i32 = rt::os::term_exit_write_bounded(slave, b"x", 25);
let wo_rc: i64 = {
let _layer_38 = TermExitBridgeLive::provide();

rt::os::term_write_once(slave, b"x")
};
let mut buf: [u8; 64] = [0u8; 64];
let rd_rc: i64 = { let deadline = h.now() + 1_000_000_000; h.read(deadline, &mut buf) };
let st: i32 = h.status();
let inactive: bool = !h.is_tty();
let wr_after: bool = h.write(b"z");
if w_rc != -libc::ETIMEDOUT {
10
} else if rerr != libc::ETIMEDOUT {
11
} else if step_rc != libc::ETIMEDOUT {
12
} else if wb_rc != libc::ETIMEDOUT {
13
} else if wo_rc != -(libc::ETIMEDOUT as i64) {
14
} else if rd_rc != -1 {
15
} else if !inactive || st != libc::ETIMEDOUT {
16
} else if wr_after {
17
} else if !cooked_now {
20
} else {
0
}
};
let c_rc: i32 = Host::close(h);
WakeChannel::close(wch);
let rerr_after: i32 = rt::os::term_exit_resume_err();
if code != 0 {
rt::host::sys::proc_sys::_exit(code);
} else if c_rc != libc::ETIMEDOUT {
rt::host::sys::proc_sys::_exit(18);
} else if rerr_after != 0 {
rt::host::sys::proc_sys::_exit(19);
} else {
rt::host::sys::proc_sys::_exit(0);
}
}

pub(crate) fn r11_pty_resume_parent(pid: i32, master: i32, slave: i32, ready_r: i32, before: SockValue, before_flags: i32, reaped: &mut bool) -> i32 {
let mut status: i32 = 0;
if !r7_wait_byte_or_exit(ready_r, pid, 69, reaped, &mut status) {
return if *reaped {
100_000 + status
} else {
1
};
}
let Ok(raw_attrs) = tty_attrs(slave) else {
return 2;
};
if !tty_lflag_is_raw(raw_attrs) {
return 2;
}
let Ok(mfl) = rt::host::os::libc::fcntl(master, rt::os::F_GETFL, 0) else {
return 3;
};
if matches!(rt::host::os::libc::fcntl(master, rt::os::F_SETFL, mfl | rt::os::O_NONBLOCK), Err(..)) {
return 4;
}
let enter_seq: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[?1004h\x1b[?2004h\x1b[?1003h\x1b[?1006h\x1b[?2048h\x1b[6 q";
if !r7_expect_enter(master, pid, enter_seq, reaped, &mut status) {
return if *reaped {
150_000 + status
} else {
5
};
}
let mut tail = Bytes::with_capacity(256);
if rt::host::sys::proc_sys::kill(pid, rt::os::SIGTSTP) != 0 {
return 6;
}
let tstp_rc: i32 = r7_wait_stopped_sig(pid, rt::os::SIGTSTP, 300_000_000, reaped, &mut status);
if tstp_rc == 0 {
let Ok(cooked_attrs) = tty_attrs(slave) else {
return 7;
};
if tty_lflag_is_raw(cooked_attrs) {
return 7;
}
let _ = r7_drain_master(master, &mut tail);
// Linux n_tty reserves 1536 bytes of OPOST headroom in cooked mode; filling in raw mode
// and restoring cooked termios ensures switching back to raw on resume leaves 0 bytes free.
let req: u64 = if cfg!(target_os = "linux") {
0x5402
} else {
0x8048_7414
};
let mut raw_copy: SockValue = raw_attrs;
let mut cooked_copy: SockValue = cooked_attrs;
let filled_raw: bool = if matches!(rt::host::os::libc::ioctl(slave, req, &mut raw_copy), Ok(..)) {
let ok_fill: bool = r7_fill_pty(slave);
let ok_rest: bool = matches!(rt::host::os::libc::ioctl(slave, req, &mut cooked_copy), Ok(..));
ok_fill && ok_rest
} else {
false
};
if !filled_raw {
return 8;
}
if rt::host::sys::proc_sys::kill(pid, rt::os::SIGCONT) != 0 {
return 9;
}
} else if tstp_rc == 1 {
// Headless CI may run in an orphaned process group where default SIGTSTP is discarded.
// Do not queue SIGTSTP before SIGCONT: POSIX/Linux discards pending stop signals on
// SIGCONT. The child is idle in wait_host, so fill the slave directly and send SIGTSTP
// so `suspend_self` runs its bounded replay against the full PTY (and if it does stop,
// the wait loop below resumes it with SIGCONT).
let _ = r7_drain_master(master, &mut tail);
if !r7_fill_pty(slave) {
return 12;
}
if rt::host::sys::proc_sys::kill(pid, rt::os::SIGTSTP) != 0 {
return 13;
}
} else {
return 20 + tstp_rc;
}
let deadline: u64 = now_ns() + R7_PTY_TIMEOUT_NS;
let mut st = SpawnStatus { value: 0 };
let exited: bool = loop {
let got: Result<i32, Errno> = rt::host::sys::proc_sys::wait(pid, &mut st, rt::sys::WNOHANG | R7_PTY_WUNTRACED);
match got {
Ok(wp) => if wp == pid {
status = st.value;
if (st.value & 0xff) == 0x7f {
let _ = rt::host::sys::proc_sys::kill(pid, rt::os::SIGCONT);
} else {
*reaped = true;
break true;
}
},
Err(Errno { code }) => if code != libc::EINTR {
break false;
},
}
if now_ns() >= deadline {
break false;
}
let _ = rt::os::term_poll(-1, 0, 1);
};
if !exited {
return 30;
}
if (status & 0x7f) != 0 || ((status >> 8i32) & 0xff) != 0 {
return 300_000 + status;
}
if !matches!(r7_pty_is_raw(slave), Some(false)) {
return 31;
}
let Ok(after) = tty_attrs(slave) else {
return 32;
};
let Ok(after_flags) = rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0) else {
return 33;
};
if !tty_attrs_eq(before, after) {
return 34;
}
if !tty_flags_eq(after_flags, before_flags) {
return 35;
}
0
}

pub(crate) fn r11_pty_resume_backpressure() -> Result<i32, Errno> {
let (master, peer) = tty_open_pty_master_and_path()?;
let end_40__ = 'defer_40: {
let slave: i32 = match rt::host::os::libc::open(&peer, rt::os::O_RDWR | tty_o_noctty(), 0) { Ok(v) => v, Err(e) => break 'defer_40 Err(e) };
let end_41__ = 'defer_41: {
let before = match tty_attrs(slave) { Ok(v) => v, Err(e) => break 'defer_41 Err(e) };
if tty_lflag_is_raw(before) {
break 'defer_41 Ok(-2);
}
let before_flags: i32 = match rt::host::os::libc::fcntl(slave, rt::os::F_GETFL, 0) { Ok(v) => v, Err(e) => break 'defer_41 Err(e) };
let mut ready = PipePair { read: -1, write: -1 };
let _ = match rt::host::sys::proc_sys::pipe(&mut ready) { Ok(v) => v, Err(e) => break 'defer_41 Err(e) };
let ready_r: i32 = ready.read;
let ready_w: i32 = ready.write;
let end_42__ = 'defer_42: {
// SAFETY: a child of Blood's test, which does more than a handler may. nextest runs each test in a process of its own, whose only other
// thread waits for this one and holds no lock that the child could need.
let pid: i32 = match unsafe { rt::host::test::trap_child::fork() } { Ok(v) => v, Err(e) => break 'defer_42 Err(e) };
if pid == 0 {
r11_pty_resume_child(master, slave, ready_r, ready_w);
Ok(-3)
} else {
let mut reaped: bool = false;
let rc: i32 = r11_pty_resume_parent(pid, master, slave, ready_r, before, before_flags, &mut reaped);
if !reaped {
r7_kill_and_reap(pid);
}
Ok(rc)
}
};
{
tty_test_close(ready_r);
tty_test_close(ready_w);
}
end_42__
};
tty_test_close(slave);
end_41__
};
tty_test_close(master);
end_40__
}

#[test]
fn r11_sigcont_resume_replay_failure_under_pty_backpressure_surfaces_etimedout_and_closes_bounded() {
rt::testing::check(|| {
{
let rc: i32 = match r11_pty_resume_backpressure() { Ok(v) => v, Err(Errno { code }) => -100 - code, };
assert_eq!(rc, 0);
Ok(())
}
});
}
