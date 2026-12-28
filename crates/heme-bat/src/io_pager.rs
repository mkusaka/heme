//! `apps/bbat/io_pager.blood`.
use crate::*;

/// Width assumed when neither the terminal nor `COLUMNS` answers.
pub const FALLBACK_TERM_WIDTH: u64 = 80;

/// Room reserved past a file's `st_size` so one short `read` does not grow the buffer again.
pub const READ_HEADROOM: u64 = 65_536;

/// What `bbat` runs when `--pager` names nothing, matching `bat`'s default pager line.
pub const DEFAULT_PAGER: &str = "less --RAW-CONTROL-CHARS --quit-if-one-screen --no-init";

/// Why a write to the sink stopped: the reader went away (`EPIPE`), a lazy probe filled past
/// `IO_BUF_CAP` (so the caller should open the pager and stream), or an I/O error.
#[derive(Clone, Copy, Debug)]
pub enum SinkErr {
BrokenPipe,
Io,
ProbeOverflow,
}

/// Where a sink sends its bytes. The tag is `copy` and carries no handle: `PipeChild` is
/// structurally linear (its `priv guard`), and a pattern bound off a `mut` place is a detached
/// copy, so the live child is stored in `OutSink.pager` and taken out
/// around each write instead (the `v_take_parked` shape in `compiler/check/vals.blood`).
#[derive(Clone, Copy, Debug)]
pub enum OutTarget {
Stdout,
Pager,
/// Buffers up to `IO_BUF_CAP` bytes without writing, so `LazySink` starts a pager only once
/// `render_bytes` actually emits output.
Probe,
}

/// One output destination: standard output, a running pager, or a bounded first-write probe.
#[derive(Debug)]
pub struct OutSink {
pub target: OutTarget,
/// The pager child, alive while `target` is `Pager` (until a failed write or `sink_close`). It
/// is taken with `sink_take_pager` and put back after each write, so every path still owns it.
pub pager: Option<PipeChild>,
/// `SIGINT` watcher held while a pager owns the shared foreground process group so Ctrl-C
/// cancels inside the pager instead of killing `bbat`. Opened before spawn (where
/// `WatchedSpawn` restores/unblocks `SIGINT` for the child) and closed only after
/// the pager is reaped in `sink_close`.
pub sigint: Option<SignalWatcher>,
/// Accumulated output while `target` is `Probe` (capped at `IO_BUF_CAP`).
pub probe: Option<Bytes>,
/// Set on a non-`BrokenPipe` pager write error so `sink_close` calls `child.abort()` after
/// `pager_watch_stop_opt` joins `bbat_pager_watch` (avoiding a `waitid`/`waitpid` race).
pub needs_abort: bool,
}

/// The sink that writes straight to the process's standard output.
pub fn sink_stdout() -> OutSink {
OutSink { target: OutTarget::Stdout, pager: None, sigint: None, probe: None, needs_abort: false }
}

/// A probe sink that buffers up to `IO_BUF_CAP` bytes without issuing any I/O.
pub(crate) fn sink_probe() -> OutSink {
OutSink { target: OutTarget::Probe, pager: None, sigint: None, probe: Some(Bytes::new()), needs_abort: false }
}

/// Consumes a probe sink and returns the bytes buffered so far (releasing any owned handles if
/// called on another sink kind).
pub(crate) fn sink_into_probe(sink: OutSink) -> Bytes {
let OutSink { target: _, pager, sigint, probe, needs_abort: _ } = sink;
match pager {
Some(c) => c.abort(),
None => {},
}
sink_close_sigint(sigint);
match probe {
Some(b) => b,
None => Bytes::new(),
}
}

/// Releases the pager `SIGINT` watcher. `std.sys.Signals.Live.close` already discards any queued
/// signal on the `1 -> 0` unblock (`linux_unblock_quiet` / `darwin_release_locked`), so closing
/// directly avoids consuming a pending `SIGINT` belonging to an overlapping watcher or caller.
pub(crate) fn sink_close_sigint(held: Option<SignalWatcher>) {
match held {
Some(w) => rt::sys::signals::close(w).unwrap_or_else(|_| ()),
None => {},
}
}

/// Poll slice (ms) between non-reaping `waitid` probes while a pager is active and input is idle.
pub(crate) const PAGER_WAIT_SLICE_MS: i32 = 50;

/// Repeat interval (ms) for `pthread_kill(main, SIGCHLD)` after the pager exits until the caller
/// exits its blocking `open`/`read`, closing any pre-syscall lost-wakeup window.
pub(crate) const PAGER_POKE_MS: i32 = 10;

/// `SA_NOCLDWAIT`: `0x0020` on Darwin (`<sys/signal.h>`), `2` on Linux (`<asm-generic/signal-defs.h>`).
pub(crate) const DARWIN_SA_NOCLDWAIT: i32 = 0x20;

pub(crate) const LINUX_SA_NOCLDWAIT: i32 = 2;

/// `F_DUPFD_CLOEXEC`: `1030` on Linux, `67` on Darwin (matches `std/sys/process/spawn.blood`).
pub(crate) fn posix_f_dupfd_cloexec() -> i32 {
if cfg!(target_os = "linux") {
1030
} else {
67
}
}

/// Result of checking the active pager watcher before or after an interrupted syscall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WatchCheck {
Alive,
PagerExited,
WatcherFailed,
}

pub(crate) fn watch_sleep_ms(ms: i32) {
if ms <= 0 {
return;
}
let _ = rt::host::sys::sleep_sys::usleep(ms * 1000);
}

/// Non-blocking write of one failure marker byte into the watcher's error pipe (`err_wr`).
pub(crate) fn watch_signal_failed(err_wr: i32) {
if err_wr < 0 {
return;
}
let b: [u8; 1] = [1];
loop {
match rt::host::os::libc::write(err_wr, &b[..1]) {
Err(Errno { code }) if code == libc::EINTR => {},
_ => return,
}
}
}

/// Non-blocking probe of `wake_rd`: `1` if the caller wrote the stop byte or closed `wake_wr`,
/// `0` if still idle (`EAGAIN`), or `-1` on a fatal descriptor error.
pub(crate) fn wake_pipe_stopped(wake_rd: i32) -> i32 {
let mut b: [u8; 1] = [0u8; 1];
loop {
match rt::host::os::libc::read(wake_rd, &mut b[..1]) {
Ok(_) => return 1,
Err(Errno { code }) if code == libc::EINTR => {},
Err(Errno { code }) if code == libc::EAGAIN => return 0,
Err(_) => return -1,
}
}
}

/// Async-signal-safe no-op `SIGCHLD` handler (installed without `SA_RESTART`) so blocking `open`
/// and `read` calls under `PollPager` wake with `EINTR` when the pager exits.
pub fn bbat_on_sigchld(_sig: i32) {
}

/// Helper thread watching `pager_pid` while the caller runs blocking `open(2)` or `read(2)` calls
/// under `PollPager`. `arg` packs `(wake_rd << 32) | pager_pid`; a 12-byte little-endian header
/// `(main_tid: u64, err_wr: i32)` is pre-written to `wake_wr` before `pthread_create` so no stack
/// pointer or `std.Unsafe` crosses into the thread. Retries transient `poll` errors (`EAGAIN` /
/// `ENOMEM`). On pager exit or fatal `poll`/`waitid` error (after marking `err_wr`), repeatedly
/// sends `pthread_kill(main_tid, SIGCHLD)` until the caller stops and joins the thread.
pub fn bbat_pager_watch(arg: u64) -> u64 {
{
let wake_rd: i32 = (arg >> 32u64) as i32;
let pager_pid: i32 = (arg & 0xFFFF_FFFF) as i32;
if wake_rd < 0 || pager_pid <= 0 {
return 0;
}
let mut hdr: [u8; 12] = [0u8; 12];
let mut off: u64 = 0;
while off < 12 {
let mut chunk: [u8; 12] = [0u8; 12];
match rt::host::os::libc::read(wake_rd, &mut chunk[..(12 - off) as usize]) {
Ok(0) => return 0,
Ok(n) => {
let mut k: u64 = 0;
let nu: u64 = n as u64;
while k < nu && off < 12 {
hdr[off as usize] = chunk[k as usize];
off += 1;
k += 1;
}
},
Err(Errno { code }) if code == libc::EINTR => {},
Err(Errno { code }) if code == libc::EAGAIN => watch_sleep_ms(1),
Err(_) => return 0,
}
}
let main_tid: u64 = hdr[0] as u64 | ((hdr[1] as u64) << 8u64) | ((hdr[2] as u64) << 16u64) | ((hdr[3] as u64) << 24u64) | ((hdr[4] as u64) << 32u64) | ((hdr[5] as u64) << 40u64) | ((hdr[6] as u64) << 48u64) | ((hdr[7] as u64) << 56u64);
let err_wr: i32 = (hdr[8] as u32 | ((hdr[9] as u32) << 8u32) | ((hdr[10] as u32) << 16u32) | ((hdr[11] as u32) << 24u32)) as i32;
if main_tid == 0 || err_wr < 0 {
return 0;
}
let nfds: CNfds = rt::CNfds::from_u64(1);
let mut signaled_err: bool = false;
let mut exited: bool = false;
loop {
let wake_st: i32 = wake_pipe_stopped(wake_rd);
if wake_st == 1 {
return 0;
}
if wake_st < 0 {
watch_signal_failed(err_wr);
let _ = crate::raw::pager_sig_sym::kill_thread(main_tid, rt::os::SIGCHLD);
return 0;
}
if !signaled_err && !exited {
match sink_pid_status(pager_pid) {
WatchCheck::Alive => {},
WatchCheck::PagerExited => { exited = true; },
WatchCheck::WatcherFailed => {
signaled_err = true;
watch_signal_failed(err_wr);
},
}
}
if signaled_err || exited {
let _ = crate::raw::pager_sig_sym::kill_thread(main_tid, rt::os::SIGCHLD);
}
if signaled_err {
watch_sleep_ms(PAGER_POKE_MS);
continue;
}
let wait_ms: i32 = if exited {
PAGER_POKE_MS
} else {
PAGER_WAIT_SLICE_MS
};
let mut batch: PollBatch = rt::os::poll_batch(wake_rd, rt::os::POLLIN);
match rt::host::os::libc::poll(&mut batch, nfds, wait_ms) {
Ok(n) if n > 0 && (batch.items[0].revents & (rt::os::POLLIN | rt::os::POLLHUP)) != 0 => return 0,
Err(Errno { code }) if code == libc::EINTR => {},
Err(Errno { code }) if (code == libc::EAGAIN || code == libc::ENOMEM) => watch_sleep_ms(PAGER_POKE_MS),
Err(_) => {
signaled_err = true;
watch_signal_failed(err_wr);
let _ = crate::raw::pager_sig_sym::kill_thread(main_tid, rt::os::SIGCHLD);
watch_sleep_ms(PAGER_POKE_MS);
},
_ => {},
}
}
}
}


#[derive(Clone, Copy, Debug)]
pub(crate) enum SigchldGuard {
None,
Darwin { saved: DarwinSigaction, was_blocked: bool },
Linux { saved: LinuxSigaction, was_blocked: bool },
}

pub(crate) fn darwin_sigaction_retry(sig: i32, act: Option<DarwinSigaction>, old: &mut DarwinSigaction) -> bool {
if !cfg!(target_os = "macos") {
return false;
}
loop {
// SAFETY: `act` is what `sigchld_install` made with the handler of raw.rs, or what an earlier call answered.
match unsafe { rt::host::sys::proc_sys::darwin_sigaction(sig, act, old) } {
Ok(_) => return true,
Err(Errno { code }) if code == libc::EINTR => {},
Err(_) => return false,
}
}
}

pub(crate) fn linux_sigaction_retry(sig: i32, act: Option<LinuxSigaction>, old: &mut LinuxSigaction) -> bool {
if !cfg!(target_os = "linux") {
return false;
}
loop {
// SAFETY: `act` is what `sigchld_install` made with the handler of raw.rs, or what an earlier call answered.
match unsafe { rt::host::sys::proc_sys::linux_sigaction(sig, act, old) } {
Ok(_) => return true,
Err(Errno { code }) if code == libc::EINTR => {},
Err(_) => return false,
}
}
}

pub(crate) fn sigchld_unblock() -> Option<bool> {
let bit: u64 = 1u64 << (rt::os::SIGCHLD - 1) as u64;
let mut set: SigSet = SigSet { words: [0u64; 16] };
set.words[0] = bit;
let mut old: SigSet = SigSet { words: [0u64; 16] };
if crate::raw::pager_sig_sym::sigmask(rt::os::SIG_UNBLOCK, &set, &mut old) != 0 {
return None;
}
Some((old.words[0] & bit) != 0)
}

pub(crate) fn sigchld_reblock(was_blocked: bool) {
if !was_blocked {
return;
}
let mut set: SigSet = SigSet { words: [0u64; 16] };
set.words[0] = 1u64 << (rt::os::SIGCHLD - 1) as u64;
let mut ignored: SigSet = SigSet { words: [0u64; 16] };
let _ = crate::raw::pager_sig_sym::sigmask(rt::sys::SIG_BLOCK, &set, &mut ignored);
}

/// On Linux and macOS, when `SIGCHLD` is inherited as `SIG_IGN` or `SA_NOCLDWAIT`, temporarily
/// installs `SIG_DFL` (flags `0`) so the kernel retains the pager's exit status for `waitpid`
/// instead of auto-reaping it into `ECHILD`. Returns `None` if querying or updating `sigaction`
/// fails (distinct from `Some(SigchldGuard.None)` when the current disposition is already usable).
pub(crate) fn sigchld_reset_if_ignored() -> Option<SigchldGuard> {
if cfg!(target_os = "macos") {
let mut cur: DarwinSigaction = DarwinSigaction { handler: 0, mask: 0, flags: 0 };
if !darwin_sigaction_retry(rt::os::SIGCHLD, None, &mut cur) {
return None;
}
if cur.handler != rt::os::SIG_IGN && (cur.flags & DARWIN_SA_NOCLDWAIT) == 0 {
return Some(SigchldGuard::None);
}
let dfl: DarwinSigaction = DarwinSigaction { handler: rt::os::SIG_DFL, mask: 0, flags: 0 };
let mut saved: DarwinSigaction = DarwinSigaction { handler: 0, mask: 0, flags: 0 };
if darwin_sigaction_retry(rt::os::SIGCHLD, Some(dfl), &mut saved) {
return Some(SigchldGuard::Darwin { saved, was_blocked: false });
}
return None;
} else if cfg!(target_os = "linux") {
let mut cur: LinuxSigaction = LinuxSigaction { handler: 0, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
if !linux_sigaction_retry(rt::os::SIGCHLD, None, &mut cur) {
return None;
}
if cur.handler != rt::os::SIG_IGN && (cur.flags & LINUX_SA_NOCLDWAIT) == 0 {
return Some(SigchldGuard::None);
}
let dfl: LinuxSigaction = LinuxSigaction { handler: rt::os::SIG_DFL, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
let mut saved: LinuxSigaction = LinuxSigaction { handler: 0, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
if linux_sigaction_retry(rt::os::SIGCHLD, Some(dfl), &mut saved) {
return Some(SigchldGuard::Linux { saved, was_blocked: false });
}
return None;
}
Some(SigchldGuard::None)
}

pub(crate) fn sigchld_install() -> SigchldGuard {
if cfg!(target_os = "macos") {
let addr: u64 = crate::raw::pager_sig_sym::on_sigchld();
let act: DarwinSigaction = DarwinSigaction { handler: addr, mask: 0, flags: 0 };
let mut saved: DarwinSigaction = DarwinSigaction { handler: 0, mask: 0, flags: 0 };
if !darwin_sigaction_retry(rt::os::SIGCHLD, Some(act), &mut saved) {
return SigchldGuard::None;
}
let Some(was_blocked) = sigchld_unblock() else {
let mut ignored: DarwinSigaction = DarwinSigaction { handler: 0, mask: 0, flags: 0 };
let _ = darwin_sigaction_retry(rt::os::SIGCHLD, Some(saved), &mut ignored);
return SigchldGuard::None;
};
return SigchldGuard::Darwin { saved, was_blocked };
} else if cfg!(target_os = "linux") {
let addr: u64 = crate::raw::pager_sig_sym::on_sigchld();
let act: LinuxSigaction = LinuxSigaction { handler: addr, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
let mut saved: LinuxSigaction = LinuxSigaction { handler: 0, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
if !linux_sigaction_retry(rt::os::SIGCHLD, Some(act), &mut saved) {
return SigchldGuard::None;
}
let Some(was_blocked) = sigchld_unblock() else {
let mut ignored: LinuxSigaction = LinuxSigaction { handler: 0, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
let _ = linux_sigaction_retry(rt::os::SIGCHLD, Some(saved), &mut ignored);
return SigchldGuard::None;
};
return SigchldGuard::Linux { saved, was_blocked };
}
SigchldGuard::None
}

pub(crate) fn sigchld_restore(guard: SigchldGuard) {
match guard {
SigchldGuard::Darwin { saved, was_blocked } => if cfg!(target_os = "macos") {
sigchld_reblock(was_blocked);
let mut ignored: DarwinSigaction = DarwinSigaction { handler: 0, mask: 0, flags: 0 };
let _ = darwin_sigaction_retry(rt::os::SIGCHLD, Some(saved), &mut ignored);
},
SigchldGuard::Linux { saved, was_blocked } => if cfg!(target_os = "linux") {
sigchld_reblock(was_blocked);
let mut ignored: LinuxSigaction = LinuxSigaction { handler: 0, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
let _ = linux_sigaction_retry(rt::os::SIGCHLD, Some(saved), &mut ignored);
},
SigchldGuard::None => {},
}
}

#[derive(Debug)]
pub(crate) struct PagerWatchGuard {
pub sigchld: SigchldGuard,
pub pid: i32,
pub tid: u64,
pub wake_rd: i32,
pub wake_wr: i32,
pub err_rd: i32,
pub err_wr: i32,
}

/// Closes descriptor `raw`, ignoring errors; kept for sibling callers in `apps/bbat/`.
pub(crate) fn close_raw_fd(raw: i32) {
rt::sys::close_raw(raw);
}

pub(crate) fn lift_fd_above_stdio(raw: i32) -> Option<i32> {
if raw >= 3 {
return Some(raw);
}
if raw < 0 {
return None;
}
let cmd: i32 = posix_f_dupfd_cloexec();
let lifted: Option<i32> = loop {
match rt::host::os::libc::fcntl(raw, cmd, 3) {
Ok(nfd) => break Some(nfd),
Err(Errno { code }) if code == libc::EINTR => {},
Err(_) => break None,
}
};
close_raw_fd(raw);
lifted
}

pub(crate) fn open_cloexec_pipe() -> Option<PipePair> {
let mut pair: PipePair = PipePair { read: -1, write: -1 };
if cfg!(target_os = "linux") {
if !rt::host::sys::proc_sys::pipe2(&mut pair, rt::os::O_CLOEXEC).is_ok() {
return None;
}
} else {
let held: WatchedSpawn = rt::WatchedSpawn::hold();
let ok: bool = rt::host::sys::proc_sys::pipe(&mut pair).is_ok() && rt::sys::close_on_exec(pair.read).is_ok() && rt::sys::close_on_exec(pair.write).is_ok();
rt::WatchedSpawn::release(held);
if !ok {
close_raw_fd(pair.read);
close_raw_fd(pair.write);
return None;
}
}
let Some(rd) = lift_fd_above_stdio(pair.read) else {
close_raw_fd(pair.write);
return None;
};
let Some(wr) = lift_fd_above_stdio(pair.write) else {
close_raw_fd(rd);
return None;
};
Some(PipePair { read: rd, write: wr })
}

pub(crate) fn write_all_pipe(fd: i32, data: &[u8]) -> bool {
let mut off: u64 = 0;
while off < data.len() as u64 {
match rt::host::os::libc::write(fd, &data[off as usize..data.len()]) {
Ok(n) if n > 0 => { off += n as u64; },
Err(Errno { code }) if code == libc::EINTR => {},
_ => return false,
}
}
true
}

/// Non-blocking check of the watcher's error pipe: `true` if the watcher reported a fatal error or
/// the descriptor became unusable, `false` if still healthy (`EAGAIN`).
pub(crate) fn watch_err_signaled(err_rd: i32) -> bool {
if err_rd < 0 {
return false;
}
let mut b: [u8; 1] = [0u8; 1];
loop {
match rt::host::os::libc::read(err_rd, &mut b[..1]) {
Ok(_) => return true,
Err(Errno { code }) if code == libc::EINTR => {},
Err(Errno { code }) if code == libc::EAGAIN => return false,
Err(_) => return true,
}
}
}

pub(crate) fn fd_same_inode(a: i32, b: i32) -> bool {
if a < 0 || b < 0 {
return false;
}
if a == b {
return true;
}
let fa: Fd = rt::os::from_raw(a);
let sa: Option<Stat> = rt::sys::fs::stat_fd(fa).ok();
let _ = rt::os::into_raw(fa);
let Some(sta) = sa else {
return false;
};
if sta.dev == 0 && sta.inode == 0 {
return false;
}
let fb: Fd = rt::os::from_raw(b);
let sb: Option<Stat> = rt::sys::fs::stat_fd(fb).ok();
let _ = rt::os::into_raw(fb);
let Some(stb) = sb else {
return false;
};
sta.dev == stb.dev && sta.inode == stb.inode && sta.inode_hi == stb.inode_hi
}

pub(crate) fn fd_matches_watch_pipes(raw_fd: i32, watch: &Option<PagerWatchGuard>) -> bool {
match watch {
Some(w) => fd_same_inode(raw_fd, w.wake_rd) || fd_same_inode(raw_fd, w.wake_wr) || fd_same_inode(raw_fd, w.err_rd) || fd_same_inode(raw_fd, w.err_wr),
None => false,
}
}

/// Installs the non-`SA_RESTART` `SIGCHLD` handler, unblocks `SIGCHLD`, and spawns
/// `bbat_pager_watch` to poke this thread whenever `pid` exits. Returns `None` (with all acquired
/// resources rolled back) if any step fails so the caller never enters an unbounded blocking call.
pub(crate) fn pager_watch_start(pid: i32) -> Option<PagerWatchGuard> {
if pid <= 0 {
return None;
}
let main_tid: u64 = crate::raw::pager_sig_sym::self_id();
if main_tid == 0 {
return None;
}
let sigchld: SigchldGuard = sigchld_install();
if matches!(sigchld, SigchldGuard::None) {
return None;
}
let Some(wake) = open_cloexec_pipe() else {
sigchld_restore(sigchld);
return None;
};
let Some(errp) = open_cloexec_pipe() else {
close_raw_fd(wake.write);
close_raw_fd(wake.read);
sigchld_restore(sigchld);
return None;
};
let nb_ok: bool = rt::os::fcntl_nonblocking(wake.read, true).is_ok() && rt::os::fcntl_nonblocking(errp.read, true).is_ok() && rt::os::fcntl_nonblocking(errp.write, true).is_ok();
if !nb_ok {
close_raw_fd(errp.write);
close_raw_fd(errp.read);
close_raw_fd(wake.write);
close_raw_fd(wake.read);
sigchld_restore(sigchld);
return None;
}
let ew: u32 = errp.write as u32;
let hdr: [u8; 12] = [(main_tid & 0xFF) as u8, ((main_tid >> 8u64) & 0xFF) as u8, ((main_tid >> 16u64) & 0xFF) as u8, ((main_tid >> 24u64) & 0xFF) as u8, ((main_tid >> 32u64) & 0xFF) as u8, ((main_tid >> 40u64) & 0xFF) as u8, ((main_tid >> 48u64) & 0xFF) as u8, ((main_tid >> 56u64) & 0xFF) as u8, (ew & 0xFF) as u8, ((ew >> 8u32) & 0xFF) as u8, ((ew >> 16u32) & 0xFF) as u8, ((ew >> 24u32) & 0xFF) as u8];
if !write_all_pipe(wake.write, &hdr) {
close_raw_fd(errp.write);
close_raw_fd(errp.read);
close_raw_fd(wake.write);
close_raw_fd(wake.read);
sigchld_restore(sigchld);
return None;
}
let packed: u64 = ((wake.read as u64) << 32u64) | pid as u64;
let mut tid: u64 = 0;
if crate::raw::pager_sig_sym::create(&mut tid, packed) != 0 {
close_raw_fd(errp.write);
close_raw_fd(errp.read);
close_raw_fd(wake.write);
close_raw_fd(wake.read);
sigchld_restore(sigchld);
return None;
}
Some(PagerWatchGuard { sigchld, pid, tid, wake_rd: wake.read, wake_wr: wake.write, err_rd: errp.read, err_wr: errp.write })
}

/// Signals `bbat_pager_watch` to stop, joins it, closes its pipes, and restores `SIGCHLD`.
pub(crate) fn pager_watch_stop(g: PagerWatchGuard) {
let PagerWatchGuard { sigchld, pid: _, tid, wake_rd, wake_wr, err_rd, err_wr } = g;
{
let stop_byte: [u8; 1] = [1];
let _ = write_all_pipe(wake_wr, &stop_byte);
close_raw_fd(wake_wr);
let _ = crate::raw::pager_sig_sym::join(tid);
close_raw_fd(wake_rd);
close_raw_fd(err_wr);
close_raw_fd(err_rd);
sigchld_restore(sigchld);
}
}

pub(crate) fn pager_watch_stop_opt(opt: Option<PagerWatchGuard>) {
match opt {
Some(g) => pager_watch_stop(g),
None => {},
}
}

pub(crate) fn sink_pager_pid(sink: &OutSink) -> Option<i32> {
if !matches!(sink.target, OutTarget::Pager) {
return None;
}
match &sink.pager {
Some(c) => Some(c.pid() as i32),
None => None,
}
}

pub(crate) fn sink_pid_status(pid: i32) -> WatchCheck {
let peeked: Result<Option<Exit>, IoError> = rt::sys::peek_child_exit(pid);
match &peeked {
Ok(Some(_)) => WatchCheck::PagerExited,
Ok(None) => WatchCheck::Alive,
// POSIX auto-reaps children when SIGCHLD is SIG_IGN/SA_NOCLDWAIT, leaving waitid with ECHILD.
Err(IoError { kind: IoKind::Other(code), .. }) if *code == libc::ECHILD => WatchCheck::PagerExited,
Err(_) => WatchCheck::WatcherFailed,
}
}

pub(crate) fn sink_pid_exited(pid: i32) -> bool {
matches!(sink_pid_status(pid), WatchCheck::PagerExited)
}

/// Whether `sink`'s pager child has already exited (non-reaping probe).
pub(crate) fn sink_pager_exited(sink: &OutSink) -> bool {
if !matches!(sink.target, OutTarget::Pager) {
return false;
}
match sink_pager_pid(sink) {
Some(pid) => pid > 0 && sink_pid_exited(pid),
None => true,
}
}

/// `held`, moved: a take out of a place its caller then refills, concrete so the answer comes
/// back owned rather than borrowed from the `mut` argument.
pub(crate) fn sink_moved_pager(held: Option<PipeChild>) -> Option<PipeChild> {
held
}

/// Takes the pager out of `held`, leaving `None` there, so the caller owns the running child
/// while it writes and can put it back afterwards.
pub(crate) fn sink_take_pager(held: &mut Option<PipeChild>) -> Option<PipeChild> {
let out: Option<PipeChild> = sink_moved_pager(held.take());
out
}

/// Replaces `held` with `Some(child)`, consuming any previous linear value first.
pub(crate) fn sink_put_pager(held: &mut Option<PipeChild>, child: PipeChild) {
let old: Option<PipeChild> = sink_moved_pager(held.take());
match old {
Some(c) => c.abort(),
None => {},
}
*held = Some(child);
}

/// `SinkErr` for a failed write: a gone reader is `BrokenPipe`, everything else is `Io`.
pub(crate) fn sink_err(kind: IoKind) -> SinkErr {
match kind {
IoKind::BrokenPipe => SinkErr::BrokenPipe,
_ => SinkErr::Io,
}
}

/// Writes `bytes` to standard output, mapping a failed write to `SinkErr`.
pub(crate) fn sink_write_stdout(bytes: &[u8]) -> Result<(), SinkErr> {
let failed: Option<IoError> = match 'try_11: {
match rt::sys::stdio::write_out(bytes) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e.clone()), };
if let Some(e) = &failed {
return Err(sink_err(e.kind));
};
Ok(())
}

/// Writes `bytes` into the running pager's `stdin`, returning the child to the sink so the next
/// chunk reuses it. On any write error the child stays parked in `sink.pager` so `sink_close`
/// handles it after `bbat_pager_watch` is joined: `BrokenPipe` reaps gracefully, while other errors
/// mark `needs_abort` so `sink_close` aborts it without racing `waitid` against `waitpid`.
pub(crate) fn sink_write_pager(sink: &mut OutSink, bytes: &[u8]) -> Result<(), SinkErr> {
if sink.needs_abort {
return Err(SinkErr::Io);
}
let held: Option<PipeChild> = sink_take_pager(&mut sink.pager);
let mut child: PipeChild = match held {
Some(c) => c,
None => return Err(SinkErr::Io),
};
let failed: Option<IoError> = match 'try_12: {
match child.write_all(bytes) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e.clone()), };
match &failed {
Some(e) => {
if !matches!(e.kind, IoKind::BrokenPipe) {
sink.needs_abort = true;
}
sink_put_pager(&mut sink.pager, child);
Err(sink_err(e.kind))
},
None => {
sink_put_pager(&mut sink.pager, child);
Ok(())
},
}
}

/// Appends `bytes` into a probe sink's bounded buffer, failing `ProbeOverflow` past `IO_BUF_CAP`.
pub(crate) fn sink_write_probe(sink: &mut OutSink, bytes: &[u8]) -> Result<(), SinkErr> {
let mut buf: Bytes = match std::mem::replace(&mut sink.probe, None) {
Some(b) => b,
None => Bytes::new(),
};
if bytes.len() as u64 > IO_BUF_CAP || buf.len() as u64 > IO_BUF_CAP - bytes.len() as u64 {
let _ = std::mem::replace(&mut sink.probe, Some(buf));
return Err(SinkErr::ProbeOverflow);
}
rt::push_bytes(&mut buf, bytes);
let _ = std::mem::replace(&mut sink.probe, Some(buf));
Ok(())
}

/// Writes all of `bytes` to the sink. An empty write is not a write at all, so a flush of an
/// empty buffer costs nothing.
pub fn sink_write(sink: &mut OutSink, bytes: &[u8]) -> Result<(), SinkErr> {
if bytes.is_empty() {
return Ok(());
}
match sink.target {
OutTarget::Pager => sink_write_pager(sink, bytes),
OutTarget::Probe => sink_write_probe(sink, bytes),
OutTarget::Stdout => sink_write_stdout(bytes),
}
}

/// Writes whatever `buf` holds and empties it, so a caller's render buffer is flushed and reused
/// with no copy and no allocation.
pub fn sink_flush_buf(sink: &mut OutSink, buf: &mut Bytes) -> Result<(), SinkErr> {
if !buf.is_empty() {
sink_write(sink, buf)?;
buf.clear();
};
Ok(())
}

/// Gives the sink back: a live pager gets its `stdin` closed and is reaped here before the `SIGINT`
/// watcher is released. Returns `true` for exit code `0` (including an early `less` quit) or
/// `SIGPIPE` termination (downstream pipe closed), and `false` for non-zero exit codes, other
/// signals, `Exit.Unknown`, or wait errors. A sink writing straight out owns nothing to close.
pub fn sink_close(sink: OutSink) -> bool {
let OutSink { target: _, pager, sigint, probe: _, needs_abort } = sink;
let ok: bool = match pager {
Some(child) => if needs_abort {
child.abort();
false
} else {
match 'try_13: {
Ok(match match child.close_exit() { Ok(v) => v, Err(e) => break 'try_13 Err(e) } {
Exit::Code(0) => true,
Exit::Signal(number) => number as i32 == rt::sys::SIGPIPE,
_ => false,
})
} { Ok(v) => v, Err(IoError { .. }) => false, }
},
None => !needs_abort,
};
sink_close_sigint(sigint);
ok
}

/// `true` when the pager setting is present but blank: `--pager ""` or `BAT_PAGER=""`. That is
/// `bat`'s way of saying "page with nothing", so the run neither pages nor starts a process.
pub fn pager_is_blank(spec: &Option<Str>) -> bool {
match spec {
Some(s) => s.trim_ascii().is_empty(),
None => false,
}
}

/// The pager `--pager` asks for, resolved on `PATH` (so a missing pager is a clean `None`, not a
/// failed spawn), inheriting the caller's `stdout` and `stderr` so interactive pagers write to the
/// terminal (or any explicit redirection) instead of reopening `/dev/tty`.
pub(crate) fn pager_command(spec: &Option<Str>) -> Option<Command> {
if pager_is_blank(spec) {
return None;
}
let raw: &str = match spec {
Some(s) => s,
None => DEFAULT_PAGER,
};
let words: Vec<Str> = rt::text::split_whitespace(raw);
let head = &words[0];
let found: Option<Str> = rt::sys::which(head, WhichMode::BinaryOnly);
let program: Str = match found {
Some(p) => p,
None => return None,
};
let mut cmd: Command = rt::sys::command(&program);
for k in 1..words.len() as u64 {
cmd.args.push(words[k as usize].clone());
}
cmd.stdout = Stream::Inherit;
cmd.stderr = Stream::Inherit;
Some(cmd)
}

/// Converts a resolved pager `Command` into a `RawCommand` for `std.sys.spawn_stdin_raw`,
/// forwarding `program` and `args` (`pager_spawn_options` forwards `stdout` and `stderr`
/// separately; `cwd` and `env` stay inherited).
pub(crate) fn pager_raw_command(cmd: &Command) -> RawCommand {
let mut argv: Vec<Bytes> = Vec::with_capacity(cmd.args.len() + 1);
let mut prog: Bytes = Bytes::new();
rt::push_bytes(&mut prog, cmd.program.as_bytes());
argv.push(prog);
for k in 0..cmd.args.len() as u64 {
let mut arg: Bytes = Bytes::new();
rt::push_bytes(&mut arg, cmd.args[k as usize].as_bytes());
argv.push(arg);
}
rt::RawCommand::new(argv)
}

/// Spawn options for the pager child: keep `own_group: false` so an interactive pager such as
/// `less` stays in the caller's foreground process group instead of stopping with `SIGTTIN` when
/// reading keyboard input from `/dev/tty`. `main` installs `std.sys.ignore_sigpipe_scoped()`, so
/// `WatchedSpawn` restores `SIGPIPE` to `SIG_DFL` in the child whenever `bbat` installed `SIG_IGN`
/// (while preserving a caller-inherited `SIG_IGN`).
pub(crate) fn pager_spawn_options(cmd: &Command) -> SpawnOptions {
SpawnOptions { stdin: StdinMode::Pipe, stdout: cmd.stdout.clone(), stderr: cmd.stderr.clone(), own_group: false, reset_sigpipe: false, detached: false }
}

/// Opens the pager `pager_cmd` names (or `less` by default) and returns a sink feeding it. A
/// pager that cannot be found, or whose spawn fails, falls back to plain standard output, so
/// `bbat` still prints everything it was asked to.
pub fn sink_open_pager(pager_cmd: &Option<Str>) -> OutSink {
let built: Option<Command> = pager_command(pager_cmd);
let cmd: Command = match built {
Some(c) => c,
None => return sink_stdout(),
};
let sigint: Option<SignalWatcher> = {
match rt::sys::signals::open(&vec![Signal::Int]) {
Ok(w) => Some(w),
Err(_) => return sink_stdout(),
}
};
let started: Option<PipeChild> = match 'try_16: {
let raw: RawCommand = pager_raw_command(&cmd);
let opts: SpawnOptions = pager_spawn_options(&cmd);
let child: PipeChild = match rt::sys::spawn_stdin_raw(&raw, &opts) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(Some(child))
} { Ok(v) => v, Err(IoError { .. }) => None, };
match started {
Some(child) => OutSink { target: OutTarget::Pager, pager: Some(child), sigint, probe: None, needs_abort: false },
None => {
sink_close_sigint(sigint);
sink_stdout()
},
}
}

/// The terminal width descriptor `raw` reports (`TIOCGWINSZ`), or `0` when it is no terminal.
/// The descriptor is adopted as a linear `Fd` only to ask and handed straight back, so `0`, `1`
/// and `2` are never closed here.
pub(crate) fn fd_width(raw: i32) -> u64 {
let fd: Fd = rt::os::from_raw(raw);
let size: Option<Winsize> = rt::sys::tty::winsize(fd).ok();
let _ = rt::os::into_raw(fd);
match size {
Some(ws) => if ws.cols > 0 {
ws.cols as u64
} else {
0
},
None => 0,
}
}

/// The width of whichever standard descriptor is a terminal, in that order: a `bbat` piped into
/// a pager still lays its output out for the terminal behind it.
pub(crate) fn tty_width() -> u64 {
let first: u64 = fd_width(1);
if first > 0 {
return first;
}
let second: u64 = fd_width(2);
if second > 0 {
return second;
}
fd_width(0)
}

/// `COLUMNS` as a width, or the fallback when it is unset, not a number, or zero.
pub(crate) fn env_width() -> u64 {
let raw: Str = rt::sys::env::var("COLUMNS").unwrap_or_default();
let parsed: Option<u64> = rt::text::parse_u64(&raw).ok();
match parsed {
Some(w) => if w > 0 {
w
} else {
FALLBACK_TERM_WIDTH
},
None => FALLBACK_TERM_WIDTH,
}
}

/// An explicit true-color hint overrides a generic TERM such as xterm-256color.
pub fn detect_color_depth(stdout_tty: bool) -> ColorDepth {
let colorterm = rt::sys::env::var("COLORTERM").unwrap_or_default();
if colorterm.contains("truecolor") || colorterm.contains("24bit") {
return ColorDepth::TrueColor;
}
let term = rt::sys::env::var("TERM").unwrap_or_default();
if term == "dumb" {
return ColorDepth::Ansi16;
}
if term.contains("truecolor") || term.contains("24bit") {
return ColorDepth::TrueColor;
}
if term.contains("256color") {
return ColorDepth::Ansi256;
}
if term.is_empty() && !stdout_tty {
return ColorDepth::Ansi256;
}
ColorDepth::TrueColor
}

/// The terminals and color depth `bbat` started with, resolved once at startup.
pub fn detect_term_env() -> TermEnv {
let out_tty: bool = rt::sys::stdio::is_tty(1);
let tty_cols: u64 = tty_width();
let width: u64 = if tty_cols > 0 {
tty_cols
} else {
env_width()
};
let depth: ColorDepth = detect_color_depth(out_tty);
TermEnv { stdout_tty: out_tty, width, color_depth: depth }
}

/// `w`, clamped to `1..=MAX_TERMINAL_WIDTH` so nothing renders into a zero-width or runaway terminal.
pub fn clamp_width(w: u64) -> u64 {
if w < 1 {
1
} else if w > MAX_TERMINAL_WIDTH {
MAX_TERMINAL_WIDTH
} else {
w
}
}

/// `base` shifted by `delta` columns, saturating at `0` below and `MAX_TERMINAL_WIDTH` above.
pub fn adjust_width(base: u64, delta: i64) -> u64 {
if delta > 0 {
let up: u64 = delta as u64;
if up > MAX_TERMINAL_WIDTH || base > MAX_TERMINAL_WIDTH - up {
MAX_TERMINAL_WIDTH
} else {
base + up
}
} else if delta < 0 {
if delta == i64::MIN {
return 0;
}
let down: u64 = (0 - delta) as u64;
if down >= base {
0
} else {
base - down
}
} else {
base
}
}

/// The render width `cfg` asks for: an explicit `--terminal-width`, the width of the terminal
/// shifted by a `+N`/`-N` delta, or the terminal's own width.
pub fn resolve_width(env: TermEnv, cfg: &Config) -> u64 {
match cfg.terminal_width {
Some(w) => clamp_width(w),
None => clamp_width(adjust_width(env.width, cfg.terminal_width_delta)),
}
}

/// Whether this run pages: always, never, or (on `auto`) only when standard output is a terminal
/// and the user did not ask for plain output twice (`-p -p` is `bat`'s way of saying no pager).
/// A blank pager setting outranks all three: paging with an empty command is not paging.
pub fn should_page(cfg: &Config, env: TermEnv) -> bool {
if pager_is_blank(&cfg.pager) {
return false;
}
match cfg.paging {
PagingWhen::Always => true,
PagingWhen::Never => false,
PagingWhen::Auto => env.stdout_tty && cfg.plain_count < 2,
}
}
