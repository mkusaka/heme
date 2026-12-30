//! `pkg/terminal/wake.blood`.
use crate::*;

/// Wait bitmask: terminal input descriptor is readable (or at EOF).
pub const WAIT_INPUT: i32 = 1;

/// Wait bitmask: a window-size change arrived (already drained).
pub const WAIT_RESIZE: i32 = 2;

/// Wait bitmask: one or more `Waker.wake()` calls arrived (coalesced and drained).
pub const WAIT_WAKE: i32 = 4;

/// Wait bitmask: the caller-supplied `extra_fd` is readable (or at EOF/hangup).
pub const WAIT_EXTRA: i32 = 8;

/// Wait bitmask: the process resumed from `SIGTSTP`/`SIGCONT` (paired with `WAIT_RESIZE`).
pub const WAIT_RESUMED: i32 = 16;

pub(crate) const WIN_WAKE_WAIT_FAILED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinWaitHandles {
pub(crate) items: [u64; 2],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WinWakeSlot {
pub(crate) event_h: u64,
}

pub(crate) const WIN_WAKE_KEY: BoxKey<WinWakeSlot> = rt::hot::box_key();

/// Thread-safe, lock-free, 1-bit coalesced wake operation (`blood_term_wake` in
/// `std/rt/term_exit/host.blood` on POSIX; `SetEvent` behind a generation-checked `std.hot` slot
/// on Windows). Because `TermWakeSys` is a non-`std` `extern service`, holding it grants `0`
/// ambient capabilities under Law S1 (no escalation to `std.os.Libc` or `std.sys.Poll.Live`), and
/// providing it outside a root costs `Cap.Ffi | Cap.Unsafe` (so `std.os.Libc` holders cannot
/// conjure `TermWakeSys`). Every op is `priv` so callers outside this package route through
/// [[Waker.wake]] (keeping `blood_term_wake` rooted and blocking raw-`u64` calls).
pub mod term_wake_sys {
use super::*;
pub fn wake(gen_: u64) -> i32 {
rt::host::term_exit::th_wake(gen_)
}
pub fn win_set_event(handle: u64) -> i32 {
rt::service::undefined("SetEvent")
}
pub fn win_switch_to_thread() -> i32 {
rt::service::undefined("SwitchToThread")
}
}

/// UI-thread owner capability token for the user-wake channel (POSIX wait/open/close live in
/// `std.os.term_*`; Windows binds the `kernel32` event and console-wait primitives here).
pub mod term_wake_ctl_sys {
use super::*;
pub fn _marker(gen_: u64) -> i32 {
rt::host::term_exit::th_wake(gen_)
}
pub fn win_get_std_handle(std_handle: i32) -> Option<TermWinHandle> {
rt::service::undefined("GetStdHandle")
}
pub fn win_get_file_type(handle: u64) -> u32 {
rt::service::undefined("GetFileType")
}
pub fn win_get_console_mode(handle: u64, mode: &mut u32) -> i32 {
rt::service::undefined("GetConsoleMode")
}
pub fn win_get_last_error() -> u32 {
rt::service::undefined("GetLastError")
}
pub fn win_set_last_error(code: u32) {
rt::service::undefined("SetLastError")
}
pub fn win_get_current_process_id() -> u32 {
rt::service::undefined("GetCurrentProcessId")
}
pub fn win_create_event_a(sec: Option<TermWinHandle>, manual_reset: i32, initial_state: i32, name: &mut WinLockName) -> u64 {
rt::service::undefined("CreateEventA")
}
pub fn win_create_event_w(sec: Option<TermWinHandle>, manual_reset: i32, initial_state: i32, name: Option<TermWinHandle>) -> u64 {
rt::service::undefined("CreateEventW")
}
pub fn win_wait_for_single_object(handle: u64, timeout_ms: u32) -> u32 {
rt::service::undefined("WaitForSingleObject")
}
pub fn win_wait_for_multiple_objects(count: u32, handles: &mut WinWaitHandles, wait_all: i32, timeout_ms: u32) -> u32 {
rt::service::undefined("WaitForMultipleObjects")
}
pub fn win_get_number_of_console_input_events(handle: u64, count: &mut u32) -> i32 {
rt::service::undefined("GetNumberOfConsoleInputEvents")
}
pub fn win_read_console_input_w(handle: u64, buf: &mut WinInputBatch, len: u32, read: &mut u32) -> i32 {
rt::service::undefined("ReadConsoleInputW")
}
pub fn win_switch_to_thread() -> i32 {
rt::service::undefined("SwitchToThread")
}
pub fn win_close_handle(handle: u64) -> i32 {
rt::service::undefined("CloseHandle")
}
}

/// Package-private [[std.os.TermWaitBridge]] layer backed by `std.os.term_exit_*` (`std/rt/term_exit/`).
pub struct TermWaitBridgeLive;
impl TermWaitBridgeLive {
pub fn provide() -> rt::service::Provided {
rt::os::TERM_WAIT_BRIDGE.provide_fixed(&(&Self as &dyn rt::os::TermWaitBridge))
}
}
impl rt::os::TermWaitBridge for TermWaitBridgeLive {
fn take_resumed(&self) -> i32 {
rt::os::term_exit_take_resumed()
}
fn resume_err_for(&self, fd: i32) -> i32 {
rt::os::term_exit_resume_err_for(fd)
}
fn resume_err_for_wait(&self, fd: i32, extra_fd: i32) -> i32 {
rt::os::term_exit_resume_err_for_wait(fd, extra_fd)
}
fn wait_watch_tty(&self, fd: i32, extra_fd: i32, owner_in: i32, owner_out: i32) -> i32 {
rt::os::term_exit_wait_watch_tty(fd, extra_fd, owner_in, owner_out)
}
}

/// Linear token proving a `WakeChannel` is paired 1:1 with `WakeChannel.close`.
#[derive(Debug)]
pub(crate) struct WakeGuard {
}

impl WakeGuard {
pub(crate) fn open() -> WakeGuard {
WakeGuard {  }
}
}

impl WakeGuard {
pub(crate) fn close(self) {
let WakeGuard {  } = self;
}
}

/// Copyable handle given to background workers to interrupt `WakeChannel.wait` or `WakeChannel.wait_host`.
/// Bound to a single channel generation; stale or inert handles are no-ops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waker {
pub(crate) handle: TermWakeHandle,
pub(crate) win_box: u64,
}
rt::shown_piece!(Waker);
impl std::fmt::Display for Waker {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Waker {{ handle: {}, win_box: {} }}", rt::Shown(&self.handle), self.win_box)
}
}

impl Waker {
pub(crate) fn make(handle: TermWakeHandle, win_box: u64) -> Waker {
Waker { handle, win_box }
}
}

impl Waker {
/// Wakes the matching `WakeChannel.wait` or `WakeChannel.wait_host` (or records one pending wake
/// for the next wait). Returns 0 on POSIX, Windows, and inert/stale handles; coalesces redundant wakes.
pub fn wake(self) -> i32 {
if target_os() == Os::Windows {
if self.win_box == 0 {
return 0;
}
loop {
match rt::hot::try_box_ticket::<WinWakeSlot>(self.win_box, WIN_WAKE_KEY) {
BoxClaim::Invalid => {
return 0;
},
BoxClaim::Claimed(ticket) => {
let (lease, slot) = rt::hot::box_open::<WinWakeSlot>(ticket);
let ev: u64 = slot.event_h;
let _ = if ev != 0 {
term_wake_sys::win_set_event(ev)
} else {
0
};
rt::hot::box_restore::<WinWakeSlot>(lease, slot);
return 0;
},
BoxClaim::Busy => {
let _ = term_wake_sys::win_switch_to_thread();
},
}
}
}
if target_os() == Os::Wasm {
return 0;
}
// Keep `blood_term_wake` (`th_wake`) rooted when `Waker.wake` is reached without a constructor.
if false {
let _ = rt::TermWakeHandle::inert();
}
if !rt::TermWakeHandle::is_valid(self.handle) {
return 0;
}
term_wake_sys::wake(rt::TermWakeHandle::to_u64(self.handle))
}
}

/// Single-owner wake channel isolated from `SIGWINCH`. Always consume via
/// `WakeChannel.close(move ch)`.
#[derive(Debug)]
pub struct WakeChannel {
pub(crate) guard: WakeGuard,
pub(crate) handle: TermWakeHandle,
pub(crate) win_box: u64,
pub(crate) win_event: u64,
pub(crate) win_lock: u64,
pub(crate) status: i32,
}

pub(crate) fn win_wake_open() -> WakeChannel {
if target_os() != Os::Windows {
return WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), status: -libc::ENOSYS, win_box: 0, win_event: 0, win_lock: 0 };
}
let mut name: WinLockName = win_wake_lock_name(term_wake_ctl_sys::win_get_current_process_id());
term_wake_ctl_sys::win_set_last_error(0);
let lock_h = term_wake_ctl_sys::win_create_event_a(None, 1, 0, &mut name);
let lock_err: u32 = term_wake_ctl_sys::win_get_last_error();
if lock_h == 0 {
let code: i32 = if lock_err == 0 {
libc::EIO
} else {
rt::sys::win32_error_to_errno(lock_err)
};
return WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), status: -host_fail_errno(code), win_box: 0, win_event: 0, win_lock: 0 };
}
if lock_err == WIN_ERROR_ALREADY_EXISTS {
let _ = term_wake_ctl_sys::win_close_handle(lock_h);
return WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), status: -libc::EBUSY, win_box: 0, win_event: 0, win_lock: 0 };
}
let ev_h = term_wake_ctl_sys::win_create_event_w(None, 0, 0, None);
if ev_h == 0 {
let ev_err: u32 = term_wake_ctl_sys::win_get_last_error();
let _ = term_wake_ctl_sys::win_close_handle(lock_h);
let code: i32 = if ev_err == 0 {
libc::EIO
} else {
rt::sys::win32_error_to_errno(ev_err)
};
return WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), status: -host_fail_errno(code), win_box: 0, win_event: 0, win_lock: 0 };
}
match rt::hot::try_box_new_shared_with_key::<WinWakeSlot>(WinWakeSlot { event_h: ev_h }, WIN_WAKE_KEY) {
Ok(box_id) => WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), win_box: box_id, win_event: ev_h, win_lock: lock_h, status: 0 },
Err(_) => {
let _ = term_wake_ctl_sys::win_close_handle(ev_h);
let _ = term_wake_ctl_sys::win_close_handle(lock_h);
WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), status: -libc::ENOMEM, win_box: 0, win_event: 0, win_lock: 0 }
},
}
}

pub(crate) fn win_wake_is_console(h: u64) -> bool {
if target_os() != Os::Windows {
return false;
}
if h == 0 || h == WIN_INVALID_HANDLE {
return false;
}
if term_wake_ctl_sys::win_get_file_type(h) != WIN_FILE_TYPE_CHAR {
return false;
}
let mut mode: u32 = 0;
term_wake_ctl_sys::win_get_console_mode(h, &mut mode) != 0
}

/// Waits up to `wait_ms` on `ev_h` alone (when `in_h == 0`) or `[in_h, ev_h]` via
/// `WaitForMultipleObjects`, capturing `GetLastError` immediately on `WAIT_FAILED`.
pub(crate) fn win_wait_handles_once(in_h: u64, ev_h: u64, wait_ms: u32) -> (u32, u32) {
if target_os() != Os::Windows {
return (WIN_WAKE_WAIT_FAILED, 0);
}
if in_h == 0 {
let w: u32 = term_wake_ctl_sys::win_wait_for_single_object(ev_h, wait_ms);
let err: u32 = if w == WIN_WAKE_WAIT_FAILED {
term_wake_ctl_sys::win_get_last_error()
} else {
0
};
(w, err)
} else {
let mut hs = WinWaitHandles { items: [in_h, ev_h] };
let w: u32 = term_wake_ctl_sys::win_wait_for_multiple_objects(2, &mut hs, 0, wait_ms);
let err: u32 = if w == WIN_WAKE_WAIT_FAILED {
term_wake_ctl_sys::win_get_last_error()
} else {
0
};
(w, err)
}
}

/// Drains pending Win32 `INPUT_RECORD` batches from `in_h` into `st.rx`, returning
/// `(saw_resize, raw_read_count, neg_errno_or_0)`.
pub(crate) fn win_drain_console_events_once(st: &mut WinConsoleState, in_h: u64) -> (bool, u64, i32) {
if target_os() != Os::Windows || in_h == 0 {
return (false, 0, 0);
}
let mut batch = WinInputBatch { items: [win_input_record_zero(); 32] };
let mut any_resized: bool = false;
let mut total_read: u64 = 0;
let mut batches: u32 = 0;
loop {
let mut count: u32 = 0;
if term_wake_ctl_sys::win_get_number_of_console_input_events(in_h, &mut count) == 0 {
let err: u32 = term_wake_ctl_sys::win_get_last_error();
let code: i32 = if err == 0 {
libc::EIO
} else {
rt::sys::win32_error_to_errno(err)
};
return (any_resized, total_read, -host_fail_errno(code));
}
if count == 0 {
break;
}
let want: u32 = if count > WIN_INPUT_BATCH_CAP as u32 {
WIN_INPUT_BATCH_CAP as u32
} else {
count
};
let mut got: u32 = 0;
if term_wake_ctl_sys::win_read_console_input_w(in_h, &mut batch, want, &mut got) == 0 {
let err: u32 = term_wake_ctl_sys::win_get_last_error();
let code: i32 = if err == 0 {
libc::EIO
} else {
rt::sys::win32_error_to_errno(err)
};
return (any_resized, total_read, -host_fail_errno(code));
}
if got == 0 {
break;
}
let n_got: u64 = if got as u64 > WIN_INPUT_BATCH_CAP {
WIN_INPUT_BATCH_CAP
} else {
got as u64
};
total_read += n_got;
let mut hi: u16 = st.high_surrogate;
let resized: bool = win_decode_input_records(&batch.items[..n_got as usize], n_got, &mut hi, &mut st.rx);
st.high_surrogate = hi;
if resized {
any_resized = true;
}
batches += 1;
if (st.rx.len() as u64 > st.rx_head) || batches >= WIN_EXPIRED_DRAIN_CAP {
break;
}
}
(any_resized, total_read, 0)
}

/// Non-blocking readiness check on `(h, in_h, ev_h)` returning `(ready_mask_or_neg_errno, raw_read_count)`.
pub(crate) fn win_poll_host_ready_now(h: &mut Host, in_h: u64, ev_h: u64) -> (i32, u64) {
if target_os() != Os::Windows {
return (-libc::ENOSYS, 0);
}
let has_queued_rx: bool = h.active && h.win.rx.len() as u64 > h.win.rx_head;
let (resized, raw_read, err_rc) = if !has_queued_rx && in_h != 0 {
win_drain_console_events_once(&mut h.win, in_h)
} else {
(false, 0, 0)
};
// Check console errors before consuming the auto-reset wake event, and keep an earlier resize.
if err_rc < 0 && !resized {
return (err_rc, raw_read);
}
let wake_bit: i32 = if term_wake_ctl_sys::win_wait_for_single_object(ev_h, 0) == WIN_WAIT_OBJECT_0 {
WAIT_WAKE
} else {
0
};
let in_bit: i32 = if h.active && h.win.rx.len() as u64 > h.win.rx_head {
WAIT_INPUT
} else {
0
};
let res_bit: i32 = if resized {
WAIT_RESIZE
} else {
0
};
(in_bit | res_bit | wake_bit, raw_read)
}

pub(crate) fn win_wake_wait(ch: &WakeChannel, fd: i32, extra_fd: i32, ns: i64) -> i32 {
if target_os() != Os::Windows {
return -libc::ENOSYS;
}
if ch.win_box == 0 || ch.win_event == 0 {
return -libc::EBADF;
}
if extra_fd >= 0 || fd > 0 {
return -libc::ENOSYS;
}
let mut in_h: u64 = if fd == 0 {
let raw_in: u64 = term_win_handle_raw(term_wake_ctl_sys::win_get_std_handle(WIN_STD_INPUT_HANDLE));
if !win_wake_is_console(raw_in) {
return -libc::ENOSYS;
}
raw_in
} else {
0
};
let deadline: u64 = if ns <= 0 {
0
} else {
ti_deadline_add(now_ns(), ns as u64)
};
let mut empty_signals: u32 = 0;
loop {
let wait_ms: u32 = if ns == 0 {
0
} else {
win_wait_timeout_ms(now_ns(), deadline)
};
let (w, err) = win_wait_handles_once(in_h, ch.win_event, wait_ms);
if w == WIN_WAKE_WAIT_FAILED {
let code: i32 = if err == 0 {
libc::EIO
} else {
rt::sys::win32_error_to_errno(err)
};
return -host_fail_errno(code);
}
if w == WIN_WAIT_TIMEOUT {
if ns == 0 {
return 0;
}
let now: u64 = now_ns();
if deadline == 0 || now < deadline {
continue;
}
return 0;
}
if in_h == 0 {
if w == WIN_WAIT_OBJECT_0 {
return WAIT_WAKE;
}
return -libc::EIO;
}
if w == WIN_WAIT_OBJECT_0 + 1 {
let mut count: u32 = 0;
let has_in: bool = term_wake_ctl_sys::win_get_number_of_console_input_events(in_h, &mut count) != 0 && count > 0;
return WAIT_WAKE | (if has_in {
WAIT_INPUT
} else {
0
});
}
if w == WIN_WAIT_OBJECT_0 {
let mut count: u32 = 0;
if term_wake_ctl_sys::win_get_number_of_console_input_events(in_h, &mut count) == 0 {
let cerr: u32 = term_wake_ctl_sys::win_get_last_error();
let code: i32 = if cerr == 0 {
libc::EIO
} else {
rt::sys::win32_error_to_errno(cerr)
};
return -host_fail_errno(code);
}
let wake_bit: i32 = if term_wake_ctl_sys::win_wait_for_single_object(ch.win_event, 0) == WIN_WAIT_OBJECT_0 {
WAIT_WAKE
} else {
0
};
if count > 0 {
return WAIT_INPUT | wake_bit;
}
if wake_bit != 0 {
return wake_bit;
}
if ns == 0 || (deadline != 0 && now_ns() >= deadline) {
return 0;
}
empty_signals += 1;
if empty_signals >= 16 {
in_h = 0;
} else {
let _ = term_wake_ctl_sys::win_switch_to_thread();
}
continue;
}
return -libc::EIO;
}
}

pub(crate) fn win_wake_wait_host(ch: &WakeChannel, h: &mut Host, extra_fd: i32, ns: i64) -> i32 {
if target_os() != Os::Windows {
return -libc::ENOSYS;
}
if ch.win_box == 0 || ch.win_event == 0 {
return -libc::EBADF;
}
if extra_fd >= 0 {
return -libc::ENOSYS;
}
let raw_in: u64 = if h.active {
h.win.in_handle
} else {
0
};
let mut in_h: u64 = if win_wake_is_console(raw_in) {
raw_in
} else {
0
};
let deadline: u64 = if ns < 0 {
0
} else if ns == 0 {
1
} else {
ti_deadline_add(now_ns(), ns as u64)
};
let mut ignore_cap: bool = false;
let mut empty_signals: u32 = 0;
loop {
let pre_queued: bool = h.active && h.win.rx.len() as u64 > h.win.rx_head;
if pre_queued || (h.active && (h.pending_resize || h.pending_resume)) {
let (r0, _) = win_poll_host_ready_now(h, in_h, ch.win_event);
if r0 < 0 {
return r0;
}
let f0: i32 = host_filter_wait_ready(h, r0);
if f0 != 0 {
return f0;
}
if ns == 0 {
return 0;
}
}
let has_pending: bool = h.active && (h.pending_resize || h.pending_resume);
let eff_dl: u64 = if has_pending && !ignore_cap {
host_effective_deadline(h, deadline)
} else {
deadline
};
let wait_ms: u32 = if ns == 0 {
0
} else {
win_wait_timeout_ms(now_ns(), eff_dl)
};
let (w, err) = win_wait_handles_once(in_h, ch.win_event, wait_ms);
if w == WIN_WAKE_WAIT_FAILED {
let code: i32 = if err == 0 {
libc::EIO
} else {
rt::sys::win32_error_to_errno(err)
};
return -host_fail_errno(code);
}
let mut raw_read: u64 = 0;
let ready: i32 = if w == WIN_WAIT_TIMEOUT {
0
} else if in_h == 0 {
if w == WIN_WAIT_OBJECT_0 {
WAIT_WAKE
} else {
return -libc::EIO;
}
} else if w == WIN_WAIT_OBJECT_0 {
let (r_in, n_raw) = win_poll_host_ready_now(h, in_h, ch.win_event);
if r_in < 0 {
return r_in;
}
raw_read = n_raw;
r_in
} else if w == WIN_WAIT_OBJECT_0 + 1 {
// `ch.win_event` was already auto-reset by `WaitForMultipleObjects`; preserve
// `WAIT_WAKE` on console drain failure (matching `win_wake_wait`).
let (resized, n_raw, _) = if h.active && (h.win.rx.len() as u64) <= h.win.rx_head {
win_drain_console_events_once(&mut h.win, in_h)
} else {
(false, 0, 0)
};
raw_read = n_raw;
let in_bit: i32 = if h.active && h.win.rx.len() as u64 > h.win.rx_head {
WAIT_INPUT
} else {
0
};
let res_bit: i32 = if resized {
WAIT_RESIZE
} else {
0
};
WAIT_WAKE | in_bit | res_bit
} else {
return -libc::EIO;
};
if ready != 0 {
empty_signals = 0;
let filtered: i32 = host_filter_wait_ready(h, ready);
if filtered != 0 {
return filtered;
}
if !has_pending {
ignore_cap = false;
}
if ns == 0 || (deadline != 0 && now_ns() >= deadline) {
return 0;
}
continue;
}
if w != WIN_WAIT_TIMEOUT {
if ns == 0 {
return host_take_pending_resize(h);
}
if raw_read > 0 {
empty_signals = 0;
} else {
empty_signals += 1;
if empty_signals >= 16 {
in_h = 0;
} else {
let _ = term_wake_ctl_sys::win_switch_to_thread();
}
}
let now_ign: u64 = now_ns();
if deadline != 0 && now_ign >= deadline {
if host_continue_after_timeout_at(h, deadline, has_pending, now_ign) {
ignore_cap = false;
continue;
}
return 0;
}
continue;
}
if ns == 0 {
return host_take_pending_resize(h);
}
let now: u64 = now_ns();
if host_continue_after_timeout_at(h, deadline, has_pending, now) {
ignore_cap = false;
continue;
}
if wait_ms != 0 && (eff_dl == 0 || now < eff_dl) {
continue;
}
if deadline == 0 || now < deadline {
if has_pending && host_effective_deadline(h, deadline) == eff_dl {
ignore_cap = true;
}
continue;
}
return 0;
}
}

impl WakeChannel {
/// Opens the process's user-wake channel. Returns an inactive channel (`!is_open()`) if one is
/// already open (`-EBUSY`) or on unsupported targets (`-ENOSYS` on Wasm).
pub fn open() -> WakeChannel {
if target_os() == Os::Windows {
return win_wake_open();
}
if target_os() == Os::Wasm {
return WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), status: -libc::ENOSYS, win_box: 0, win_event: 0, win_lock: 0 };
}
let (handle, err) = rt::os::term_wake_open();
if err == 0 {
WakeChannel { guard: WakeGuard::open(), handle, status: 0, win_box: 0, win_event: 0, win_lock: 0 }
} else {
WakeChannel { guard: WakeGuard::open(), handle: rt::TermWakeHandle::inert(), status: err, win_box: 0, win_event: 0, win_lock: 0 }
}
}
}

impl WakeChannel {
/// Whether this channel opened cleanly and has not been closed.
pub fn is_open(&self) -> bool {
rt::TermWakeHandle::is_valid(self.handle) || self.win_box != 0
}
}

impl WakeChannel {
/// Zero on open, or `-errno` (for example `-EBUSY` when another channel is already open or
/// `-ENOSYS` on unsupported targets). Unlike `Host.status()`, which returns `0` or positive
/// `+errno`, `WakeChannel` consistently reports negative `-errno` across `status`, `wait`, and
/// `wait_host`.
pub fn status(&self) -> i32 {
self.status
}
}

impl WakeChannel {
/// Returns a copyable `Waker` bound to this channel's generation (inert when `!is_open()`).
pub fn waker(&self) -> Waker {
Waker::make(self.handle, self.win_box)
}
}

impl WakeChannel {
/// Waits up to `ns` nanoseconds (`< 0` forever, `0` poll once) for input on `fd` (pass `-1` to
/// omit; on Windows only `-1` or console `0` is accepted), `SIGWINCH`, a `Waker.wake()`, or
/// `extra_fd` (pass `-1` to omit; POSIX-only). When a terminal host owns the active TTY cleanup
/// slot on POSIX, `SIGWINCH`/`WAIT_RESUMED` are watched only when `fd` or `extra_fd` matches that
/// terminal, or both are `-1`; use [[WakeChannel.wait_host]] for an owned `Host`. Retries `-EINTR`
/// internally against the remaining monotonic deadline. Returns a bitmask of `WAIT_*`, `0` on
/// timeout, `-EBADF` when closed/unopened, `-ENOSYS` on unsupported targets/descriptors, or
/// another negative `-errno`.
///
/// Each `std.os.target()` check stands in its own `if` so target pruning removes foreign OS externs.
pub fn wait(&self, fd: i32, extra_fd: i32, ns: i64) -> i32 {
if target_os() == Os::Windows {
return win_wake_wait(self, fd, extra_fd, ns);
}
if target_os() == Os::Wasm {
return -libc::ENOSYS;
}
if !rt::TermWakeHandle::is_valid(self.handle) {
return -libc::EBADF;
}
let deadline: u64 = if ns <= 0 {
0
} else {
ti_deadline_add(now_ns(), ns as u64)
};
loop {
let wait_ns: i64 = if ns <= 0 {
ns
} else {
host_wait_timeout_ns(now_ns(), deadline)
};
let rc: i32 = {
let _layer_6 = TermWaitBridgeLive::provide();

rt::os::term_wait_ex(fd, extra_fd, wait_ns)
};
if rc == -libc::EINTR {
continue;
}
return rc;
}
}
}

impl WakeChannel {
/// Waits on `h`'s terminal input descriptor/handle, window resize (plus `WAIT_RESUMED` on POSIX
/// `SIGCONT`), this wake channel, and optional POSIX `extra_fd`. Buffered resize/resume flags are
/// held back while `h` is deferring a synthetic report (open paste, control string, or incomplete
/// escape); when ready, they are combined with a non-blocking poll so already-ready input, wake,
/// extra, or resume bits are never masked. Note: when `WAIT_RESIZE` is returned, the resize signal
/// or console record has already been drained, so the caller must query `h.size()` directly rather
/// than expecting `Host.read` to rediscover it. Retries `-EINTR` internally against the remaining
/// monotonic deadline. Returns a bitmask of `WAIT_*`, `0` on timeout, `-EBADF` when
/// closed/unopened, `-ENOSYS` on unsupported targets, or another negative `-errno`.
pub fn wait_host(&self, h: &mut Host, extra_fd: i32, ns: i64) -> i32 {
if target_os() == Os::Windows {
return win_wake_wait_host(self, h, extra_fd, ns);
}
if target_os() == Os::Wasm {
return -libc::ENOSYS;
}
if !rt::TermWakeHandle::is_valid(self.handle) {
return -libc::EBADF;
}
if h.active && !h.size_probed {
refresh_posix_size(h);
}
let fd: i32 = if h.active {
h.in_fd
} else {
-1
};
let owns: bool = h.entered || h.owns_cleanup;
let owner_in: i32 = if owns {
h.in_fd
} else {
-1
};
let owner_out: i32 = if owns {
h.out_fd
} else {
-1
};
let check_resume: bool = owns && owner_out >= 0;
let deadline: u64 = if ns < 0 {
0
} else if ns == 0 {
1
} else {
ti_deadline_add(now_ns(), ns as u64)
};
let mut ignore_cap: bool = false;
loop {
if check_resume {
let rerr: i32 = rt::os::term_exit_resume_err_for(h.out_fd);
if rerr != 0 {
return -rerr;
}
}
if h.active && (h.pending_resize || h.pending_resume) {
let r0: i32 = {
let _layer_8 = TermWaitBridgeLive::provide();

rt::os::term_wait_ex_for(fd, extra_fd, owner_in, owner_out, 0)
};
if check_resume {
let rerr: i32 = rt::os::term_exit_resume_err_for(h.out_fd);
if rerr != 0 {
return -rerr;
}
}
if r0 >= 0 {
let f0: i32 = host_filter_wait_ready(h, r0);
if f0 != 0 {
if (f0 & (WAIT_RESIZE | WAIT_RESUMED)) != 0 {
refresh_posix_size(h);
}
return f0;
}
if ns == 0 {
return 0;
}
} else if r0 == -libc::EINTR {
continue;
} else {
return r0;
}
}
let has_pending: bool = h.active && (h.pending_resize || h.pending_resume);
let eff_dl: u64 = if has_pending && !ignore_cap {
host_effective_deadline(h, deadline)
} else {
deadline
};
let wait_ns: i64 = if ns == 0 {
0
} else if eff_dl == 0 {
-1
} else {
host_wait_timeout_ns(now_ns(), eff_dl)
};
let ready: i32 = {
let _layer_9 = TermWaitBridgeLive::provide();

rt::os::term_wait_ex_for(fd, extra_fd, owner_in, owner_out, wait_ns)
};
if check_resume {
let rerr: i32 = rt::os::term_exit_resume_err_for(h.out_fd);
if rerr != 0 {
return -rerr;
}
}
if ready == -libc::EINTR {
continue;
}
if ready < 0 {
return ready;
}
if ready != 0 {
let filtered: i32 = host_filter_wait_ready(h, ready);
if filtered != 0 {
if (filtered & (WAIT_RESIZE | WAIT_RESUMED)) != 0 {
refresh_posix_size(h);
}
return filtered;
}
if !has_pending {
ignore_cap = false;
}
if ns == 0 || (deadline != 0 && now_ns() >= deadline) {
return 0;
}
continue;
}
if ns == 0 {
let pending: i32 = host_take_pending_resize(h);
if (pending & (WAIT_RESIZE | WAIT_RESUMED)) != 0 {
refresh_posix_size(h);
}
return pending;
}
let now: u64 = now_ns();
if host_continue_after_timeout_at(h, deadline, has_pending, now) {
ignore_cap = false;
continue;
}
if wait_ns != 0 && (eff_dl == 0 || now < eff_dl) {
continue;
}
if deadline == 0 || now < deadline {
if has_pending && host_effective_deadline(h, deadline) == eff_dl {
ignore_cap = true;
}
continue;
}
return 0;
}
}
}

impl WakeChannel {
/// Closes the wake channel after waiting for any in-flight `Waker.wake()` calls to finish.
pub fn close(self) {
let WakeChannel { guard, handle, win_box, win_event, win_lock, status: _ } = self;
if target_os() == Os::Windows {
if win_box != 0 {
loop {
match rt::hot::try_box_ticket::<WinWakeSlot>(win_box, WIN_WAKE_KEY) {
BoxClaim::Claimed(ticket) => {
let (lease, _slot) = rt::hot::box_open::<WinWakeSlot>(ticket);
rt::hot::box_retire::<WinWakeSlot>(lease);
break;
},
BoxClaim::Invalid => {
break;
},
BoxClaim::Busy => {
let _ = term_wake_ctl_sys::win_switch_to_thread();
},
}
}
}
if win_event != 0 {
let _ = term_wake_ctl_sys::win_close_handle(win_event);
}
if win_lock != 0 {
let _ = term_wake_ctl_sys::win_close_handle(win_lock);
}
} else {
if rt::TermWakeHandle::is_valid(handle) {
let _ = rt::os::term_wake_close();
}
}
WakeGuard::close(guard);
}
}
