//! `pkg/terminal/host.blood`.
use crate::*;

pub(crate) const ENOTTY: i32 = 25;

/// Terminal dimensions in cells and pixels (zero where unknown).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub struct Winsize {
pub ws_row: u16,
pub ws_col: u16,
pub ws_xpixel: u16,
pub ws_ypixel: u16,
}
rt::shown_piece!(Winsize);
impl std::fmt::Display for Winsize {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Winsize {{ ws_row: {}, ws_col: {}, ws_xpixel: {}, ws_ypixel: {} }}", self.ws_row, self.ws_col, self.ws_xpixel, self.ws_ypixel)
}
}

pub fn winsize_cells(cols: u16, rows: u16) -> Winsize {
Winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 }
}

/// Proof a `Host` is live; only `Host.close` consumes it, so the enclosing host stays
/// structurally linear while `active` and `status` update in place (a nominal `linear struct`
/// forbids direct field writes).
#[derive(Debug)]
pub(crate) struct HostGuard {
}

impl HostGuard {
pub(crate) fn open() -> HostGuard {
HostGuard {  }
}
}

impl HostGuard {
pub(crate) fn close(self) {
let HostGuard {  } = self;
}
}

/// Linear via `guard`: entered hosts own raw entry and teardown; borrowed hosts only
/// interact with a non-raw `std.os.ExitCleanup` registration matching `out_fd`.
#[derive(Debug)]
pub struct Host {
pub(crate) guard: HostGuard,
pub(crate) in_fd: i32,
pub(crate) out_fd: i32,
pub(crate) active: bool,
pub(crate) status: i32,
pub(crate) opts: HostOptions,
pub(crate) pending_resize: bool,
pub(crate) pending_resume: bool,
pub(crate) last_read_synthetic: bool,
pub(crate) frame_stream: InputStream,
pub(crate) frame_buf: Bytes,
pub(crate) cursor_shape_set: bool,
pub(crate) cursor_color_set: bool,
pub(crate) progress_set: bool,
pub(crate) inline_rows: u16,
pub(crate) entered: bool,
pub(crate) owns_cleanup: bool,
pub(crate) last_size: Winsize,
pub(crate) size_probed: bool,
pub(crate) win: WinConsoleState,
}

/// What the host asks the terminal for at entry, each defaulting to today's behaviour:
/// `mouse` reporting (off: no mouse mode is ever written, hover included; inline never writes
/// one), Kitty keyboard negotiation (off: the legacy key form stays; inline keeps its own
/// limits), and the capability probes (off: nothing is asked, so no stray reply can enable
/// what was not asked for). `inline` rows draw the page under the prompt instead of the
/// alternate screen (`HostOptions.inline`). Root ground policy lives solely on `Look.ground`.
#[derive(Clone, Copy, Debug)]
pub struct HostOptions {
pub mouse: bool,
pub kitty: bool,
pub probes: bool,
pub inline: u16,
}

pub mod host_sys {
use super::*;
/// Windows console ops (`kernel32.dll`), infallible (`GetLastError` translates on failure).
pub fn win_get_std_handle(std_handle: i32) -> Option<TermWinHandle> {
rt::service::undefined("GetStdHandle")
}
pub fn win_get_file_type(handle: u64) -> u32 {
rt::service::undefined("GetFileType")
}
pub fn win_get_console_mode(handle: u64, mode: &mut u32) -> i32 {
rt::service::undefined("GetConsoleMode")
}
pub fn win_set_console_mode(handle: u64, mode: u32) -> i32 {
rt::service::undefined("SetConsoleMode")
}
pub fn win_get_console_cp() -> u32 {
rt::service::undefined("GetConsoleCP")
}
pub fn win_set_console_cp(cp: u32) -> i32 {
rt::service::undefined("SetConsoleCP")
}
pub fn win_get_console_output_cp() -> u32 {
rt::service::undefined("GetConsoleOutputCP")
}
pub fn win_set_console_output_cp(cp: u32) -> i32 {
rt::service::undefined("SetConsoleOutputCP")
}
pub fn win_get_console_screen_buffer_info(handle: u64, info: &mut WinConsoleScreenBufferInfo) -> i32 {
rt::service::undefined("GetConsoleScreenBufferInfo")
}
pub fn win_wait_for_single_object(handle: u64, timeout_ms: u32) -> u32 {
rt::service::undefined("WaitForSingleObject")
}
pub fn win_get_number_of_console_input_events(handle: u64, count: &mut u32) -> i32 {
rt::service::undefined("GetNumberOfConsoleInputEvents")
}
pub fn win_read_console_input_w(handle: u64, buf: &mut WinInputBatch, len: u32, read: &mut u32) -> i32 {
rt::service::undefined("ReadConsoleInputW")
}
pub fn win_flush_console_input_buffer(handle: u64) -> i32 {
rt::service::undefined("FlushConsoleInputBuffer")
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
pub fn win_set_std_handle(std_handle: i32, handle: Option<TermWinHandle>) -> i32 {
rt::service::undefined("SetStdHandle")
}
pub fn win_alloc_console() -> i32 {
rt::service::undefined("AllocConsole")
}
pub fn win_free_console() -> i32 {
rt::service::undefined("FreeConsole")
}
pub fn win_create_file_w(path: &mut WinWideName8, desired_access: u32, share_mode: u32, sec_attrs: Option<TermWinHandle>, creation_disp: u32, flags_and_attrs: u32, template_file: u64) -> u64 {
rt::service::undefined("CreateFileW")
}
pub fn win_create_console_screen_buffer(desired_access: u32, share_mode: u32, sec_attrs: Option<TermWinHandle>, flags: u32, reserved: Option<TermWinHandle>) -> u64 {
rt::service::undefined("CreateConsoleScreenBuffer")
}
pub fn win_close_handle(handle: u64) -> i32 {
rt::service::undefined("CloseHandle")
}
}

/// Package-private bridge layer exposing `std.os.term_exit_*` (`std/rt/term_exit/`) to `std.os.term_*`.
pub struct TermExitBridgeLive;
impl TermExitBridgeLive {
pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
let guard_0 = rt::os::TERM_EXIT_BRIDGE.provide_fixed(&(&Self as &dyn rt::os::TermExitBridge));
let guard_1 = rt::os::TERM_WAIT_BRIDGE.provide_fixed(&(&Self as &dyn rt::os::TermWaitBridge));
(guard_1, guard_0)
}
}
impl rt::os::TermExitBridge for TermExitBridgeLive {
fn enter_raw(&self, input: i32, output: i32) -> i32 {
rt::os::term_exit_enter_raw(input, output)
}
fn abort_enter(&self) -> i32 {
rt::os::term_exit_abort_enter()
}
fn write_owned_once(&self, fd: i32, buf: &[u8]) -> (i64, i32) {
rt::os::term_exit_write_owned_once(fd, buf)
}
fn read_owned_once(&self, fd: i32, buf: &mut [u8]) -> (i64, i32) {
rt::os::term_exit_read_owned_once(fd, buf)
}
}
impl rt::os::TermWaitBridge for TermExitBridgeLive {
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

/// The most bytes the host's size report takes; pass at least `HOST_MIN_READ_BUF` to `Host.read`.
pub(crate) const HOST_SIZE_REPORT: u64 = 32;

/// Minimum destination length guaranteed to hold a synthetic host resize report.
pub const HOST_MIN_READ_BUF: u64 = HOST_SIZE_REPORT;

/// Returned by `Host.read` / `Host.read_from` when a resize is ready to report (no paste open,
/// no immediate input bytes) and `dest.len < HOST_MIN_READ_BUF`, keeping the host active and
/// preserving `pending_resize` for the next sufficiently sized read.
pub const HOST_READ_SHORT_BUF: i64 = -2;

/// Small slack added only when capping a caller's long/infinite wait for a pending resize during
/// an unclosed paste, so the decoder's `PASTE_TIMEOUT_NS` deadline (stamped just after read) elapses
/// before the synthetic resize report is emitted.
pub(crate) const HOST_PASTE_CAP_SLACK_NS: u64 = 5_000_000;

/// Maximum slice fed per `host_drain_frame` call so `Host.frame_buf` stays bounded even on large reads.
pub(crate) const HOST_FRAME_CHUNK: u64 = 512;

/// Pre-allocated capacity of `Host.frame_buf` so steady-state reads (at most `HOST_FRAME_CHUNK`
/// appended to a `<= 256`-byte pending sequence) never allocate on the heap.
pub(crate) const HOST_FRAME_CAP: u64 = 1024;

/// Whether `h`'s framing stream is currently inside an unclosed bracketed paste.
pub(crate) fn host_in_paste(h: &Host) -> bool {
matches!(h.frame_stream.cursor.mode, InputMode::Paste { .. })
}

/// Whether injecting a synthetic resize or resume report must wait until the active paste,
/// control string, `CsiDrain`, interrupted saved key prefix, or incomplete escape/UTF-8 sequence
/// closes or expires.
pub(crate) fn host_defer_report(h: &Host) -> bool {
!matches!(h.frame_stream.cursor.mode, InputMode::Key) || h.frame_stream.cursor.at < h.frame_buf.len() as u64 || h.frame_stream.cursor.saved_len > 0
}

/// Active framing deadline for `h` (`0` when idle and not deferring).
pub(crate) fn host_frame_deadline(h: &Host) -> u64 {
if host_defer_report(h) {
h.frame_stream.deadline
} else {
0
}
}

/// Whether `h` enforces its absolute deadline before scanning newly arrived bytes: committed
/// modes (`Paste`, `String`, `CsiDrain`) plus promotable pending string introducers (matching
/// `decoder_expire` and `ti_has_promotable_str` in `input/stream.blood`).
pub(crate) fn host_has_committed_frame(h: &Host) -> bool {
let obs: u64 = h.frame_stream.observed.min(h.frame_buf.len() as u64);
!matches!(h.frame_stream.cursor.mode, InputMode::Key) || (obs > 0 && ti_has_promotable_str(h.frame_stream.cursor, &(&h.frame_buf)[..obs as usize], h.frame_stream.deadline))
}

/// Drains all ready events (including queued Kitty associated text) from `h.frame_stream` at
/// `now`, trims unclosed paste bodies down to the longest trailing prefix of `CSI 201 ~` (at most
/// 5 bytes) so `h.frame_buf` stays bounded, and compacts consumed bytes.
pub(crate) fn host_drain_frame(h: &mut Host, now: u64) {
loop {
let ev: Event = decode(&mut h.frame_stream, &h.frame_buf, now);
if matches!(ev, Event::None) {
break;
}
}
if let InputMode::Paste { body, deadline, seen } = h.frame_stream.cursor.mode {
let keep_n: u64 = ti_paste_tail_prefix(&h.frame_buf, body);
let len: u64 = h.frame_buf.len() as u64;
let drop_to: u64 = if len > body + keep_n {
len - keep_n
} else {
body
};
let mut d: Decoder = h.frame_stream.cursor;
if drop_to > d.at {
d.at = drop_to;
d.scan = drop_to;
d.overflow = true;
d.mode = InputMode::Paste { body: drop_to, deadline, seen };
h.frame_stream.cursor = d;
}
}
compact_input(&mut h.frame_stream, &mut h.frame_buf);
}

/// Advances expiry on `h.frame_stream` at `now` when framing is active or a deadline is armed.
pub(crate) fn host_expire_framing_at(h: &mut Host, now: u64) {
if host_defer_report(h) || h.frame_stream.deadline != 0 {
host_drain_frame(h, now);
}
}

/// Clamps an absolute monotonic deadline (`0` = wait forever) to `cap` when `cap != 0` and
/// `deadline` is unset or later than `cap`. Never extends a shorter caller deadline.
pub(crate) fn host_clamp_deadline(deadline: u64, cap: u64) -> u64 {
if cap == 0 || (deadline != 0 && deadline <= cap) {
deadline
} else {
cap
}
}

/// Returns the saturating wait cap for a deferred resize during an unclosed paste (`0` = none).
pub(crate) fn host_paste_cap_ns(h: &Host) -> u64 {
match h.frame_stream.cursor.mode {
InputMode::Paste { body: _, deadline, seen: _ } => if deadline != 0 {
ti_deadline_add(deadline, HOST_PASTE_CAP_SLACK_NS)
} else {
0
},
_ => 0,
}
}

/// Returns the saturating wait cap for a deferred resize or resume across paste and non-paste
/// framing states (`0` = none). Non-paste frames return `host_frame_deadline(h)` directly with no
/// extra slack so short incomplete escape prefixes resolve at `ESC_TIMEOUT_NS` (25 ms), incomplete
/// valid UTF-8, 3+ byte parameterized CSI, and recovered `[<` prefixes resolve by
/// `REPLY_TIMEOUT_NS` (250 ms), and pending or open strings/drains match the decoder's deadline.
pub(crate) fn host_defer_cap_ns(h: &Host) -> u64 {
if host_in_paste(h) {
host_paste_cap_ns(h)
} else {
host_frame_deadline(h)
}
}

/// Returns `deadline` clamped to `host_defer_cap_ns(h)` whenever a resize or resume is deferred
/// behind an active bracketed paste, control string, `CsiDrain`, or incomplete key/UTF-8 prefix.
pub(crate) fn host_effective_deadline(h: &Host, deadline: u64) -> u64 {
if !h.pending_resize && !h.pending_resume {
deadline
} else {
host_clamp_deadline(deadline, host_defer_cap_ns(h))
}
}

/// Updates `h.frame_stream` from terminal bytes returned by a read so synthetic resize and resume
/// reports are deferred across any active bracketed paste, control string, `CsiDrain`, or
/// incomplete key/UTF-8 prefix using the same decoder state machine as `InputStream`.
pub(crate) fn host_note_input_bytes_at(h: &mut Host, bytes: &[u8], now: u64, use_clock: bool) {
if bytes.is_empty() {
if host_defer_report(h) || h.frame_stream.deadline != 0 {
let t: u64 = if use_clock {
now_ns()
} else {
now
};
host_drain_frame(h, t);
}
return;
}
if h.frame_buf.is_empty() && h.frame_stream.cursor.saved_len == 0 && h.frame_stream.cursor.text_i >= h.frame_stream.cursor.text_n && matches!(h.frame_stream.cursor.mode, InputMode::Key) && h.frame_stream.deadline == 0 && h.frame_stream.cursor.esc_recover_until == 0 && rt::bytes::find_byte(bytes, 0, bytes.len() as u64, 27) == bytes.len() as u64 && bytes[bytes.len() - 1] < 0x80 {
return;
}
let t: u64 = if use_clock {
now_ns()
} else {
now
};
{
let mut off: u64 = 0;
loop {
if off >= bytes.len() as u64 {
break;
}
if h.frame_buf.is_empty() && h.frame_stream.cursor.saved_len == 0 && h.frame_stream.cursor.text_i >= h.frame_stream.cursor.text_n {
match h.frame_stream.cursor.mode {
InputMode::Paste { body: _, deadline, seen: _ } => if t < deadline {
let hit: u64 = rt::bytes::find_byte2(bytes, off, bytes.len() as u64, 3, 27);
if hit >= bytes.len() as u64 {
break;
}
if hit > off {
{
off = hit;
continue;
};
}
},
_ => {},
}
}
let end: u64 = off + HOST_FRAME_CHUNK.min(bytes.len() as u64 - off);
rt::push_bytes(&mut h.frame_buf, &bytes[off as usize..end as usize]);
host_drain_frame(h, t);
{
off = end;
continue;
};
}
}
}

pub(crate) fn host_note_input_bytes(h: &mut Host, bytes: &[u8]) {
host_note_input_bytes_at(h, bytes, 0, true);
}

/// Scans `bytes` for input framing only when they came from terminal input, never from a
/// host-synthesized resize or resume report. A synthetic report clears any armed post-timeout
/// `ESC` recovery window to stay in sync with [[decode_host_report]].
pub(crate) fn host_note_read_bytes(h: &mut Host, bytes: &[u8], is_report: bool) {
if !is_report {
host_note_input_bytes(h, bytes);
} else {
clear_escape_recovery(&mut h.frame_stream.cursor);
}
}

impl Host {
/// Synchronizes the host's bracketed-paste framing flag when a caller enters or expires paste.
pub fn set_in_paste(&mut self, active: bool) {
if host_in_paste(self) == active {
return;
}
if active {
let due: u64 = ti_deadline_add(now_ns(), PASTE_TIMEOUT_NS);
let form: InputForm = self.frame_stream.cursor.form;
self.frame_buf.clear();
let mut d: Decoder = decoder();
d.form = form;
d.mode = InputMode::Paste { body: 0, deadline: due, seen: 0 };
d.overflow = true;
self.frame_stream = InputStream { cursor: d, observed: 0, deadline: due };
} else {
let len: u64 = self.frame_buf.len() as u64;
ti_end_string(&mut self.frame_stream.cursor, len);
compact_input(&mut self.frame_stream, &mut self.frame_buf);
self.frame_stream.deadline = if self.frame_stream.cursor.saved_len > 0 {
ti_deadline_add(now_ns(), ESC_TIMEOUT_NS)
} else {
0
};
}
}
}

impl Host {
/// Extends the active paste or framing deferral deadline to at least `due` (monotonic
/// nanoseconds). Callers performing delayed decoding pass the decoder's current wait deadline
/// (`Screen.wait_deadline(0)` / `InputStream.deadline`) before calling `read_from`. Leaves `h`
/// untouched when `due == 0` or `h` is not actively deferring.
pub fn sync_input_deadline(&mut self, due: u64) {
if due == 0 || !host_defer_report(self) {
return;
}
if self.frame_stream.deadline != 0 {
self.frame_stream.deadline = self.frame_stream.deadline.max(due);
}
let mut d: Decoder = self.frame_stream.cursor;
if matches!(d.mode, InputMode::Key) && d.key_deferred && d.key_hold_due != 0 {
d.key_hold_due = d.key_hold_due.max(due);
}
d.mode = match d.mode {
InputMode::Key => InputMode::Key,
InputMode::Paste { body, deadline, seen } => InputMode::Paste { body, deadline: if deadline == 0 {
0
} else {
deadline.max(due)
}, seen },
InputMode::String { kind, deadline } => InputMode::String { kind, deadline: if deadline == 0 {
0
} else {
deadline.max(due)
} },
InputMode::CsiDrain(deadline) => InputMode::CsiDrain(if deadline == 0 {
0
} else {
deadline.max(due)
}),
};
self.frame_stream.cursor = d;
}
}

impl Host {
/// Pipe-backed host borrowing caller-owned `in_fd`/`out_fd` (no raw-mode enter; unsupported on
/// Windows and WASM, where it returns an inactive host with status `std.os.ENOSYS`). Reversible
/// mode and property transactions (`apply`, `set_cursor_shape`, `set_cursor_color`, `set_palette`)
/// only succeed against an existing non-raw `std.os.ExitCleanup` registration targeting `out_fd`,
/// and `Host.close` only flushes that matching slot without touching other descriptors or a live
/// `SIGWINCH` watcher.
pub fn from_fds(in_fd: i32, out_fd: i32) -> Host {
{
Host { guard: HostGuard::open(), in_fd, out_fd, active: true, status: 0, opts: HostOptions { mouse: true, kitty: true, probes: true, inline: 0 }, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, entered: false, owns_cleanup: false, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false, win: win_console_empty() }
}
}
}

/// Package-internal disarm for pipe-backed test hosts before Host.close.
pub(crate) fn host_disarm(h: &mut Host) {
h.active = false;
}

impl Host {
pub fn open() -> Host {
Host::open_options(HostOptions { mouse: true, kitty: true, probes: true, inline: 0 })
}
}

impl Host {
/// `Host.open` with the entry options said aloud.
pub fn open_options(opts: HostOptions) -> Host {
host_open_fds(0, 1, opts)
}
}

/// POSIX borrows the two descriptors; Windows opens the standard console handles.
pub fn host_open_fds(input: i32, output: i32, opts: HostOptions) -> Host {
let st = win_console_empty();
let status = {
{
let _layer_3 = TermExitBridgeLive::provide();

rt::os::term_enter(input, output)
}
};
let mut h = Host { guard: HostGuard::open(), in_fd: input, out_fd: output, active: status == 0, status: host_norm_errno(status), opts, entered: status == 0, owns_cleanup: status == 0, win: st, pending_resize: false, pending_resume: false, last_read_synthetic: false, frame_stream: input_stream(), frame_buf: Bytes::with_capacity(HOST_FRAME_CAP as usize), cursor_shape_set: false, cursor_color_set: false, progress_set: false, inline_rows: 0, last_size: Winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 }, size_probed: false };
if h.active {
let err: i32 = match 'try_4: {
match host_enter_modes(&mut h) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if err != 0 {
host_abort(&mut h, err);
} else {
host_ask(&mut h);
if h.active {
refresh_posix_size(&mut h);
if opts.inline > 0 {
{ let ws_row = h.size().ws_row; host_inline_reserve(&mut h, ws_row) };
}
}
}
}
h
}

/// One reversible VT write. POSIX publishes the inverse in the `std/rt/term_exit/` crash snapshot before
/// writing, and keeps the forward bytes for SIGCONT. Windows undoes steps in the same order.
pub(crate) fn host_step(h: &mut Host, on: &[u8], off: &[u8]) -> Result<(), Errno> {
{
let allow_raw: i32 = if h.entered {
1
} else {
0
};
let code = rt::os::term_exit_step_for(h.out_fd, allow_raw, on, off);
if code != 0 {
return Err(Errno { code });
}
h.owns_cleanup = true;
Ok(())
}
}

/// Enter in wire order, one inverse per step. Inline frames stay under the prompt, so they
/// skip the alternate screen and mouse reports (whose coordinates are screen-relative).
/// Mode 2048 requests in-band resizes; SIGWINCH covers terminals that ignore it. Kitty,
/// pixel mouse and theme reports wait for the terminal's answers in `Host.apply`.
pub(crate) fn host_enter_modes(h: &mut Host) -> Result<(), Errno> {
if h.opts.inline == 0 {
host_step(h, b"\x1b[?1049h", b"\x1b[r\x1b[?1049l")?;
}
host_step(h, b"\x1b[?25l", b"\x1b[?2026l\x1b]8;;\x1b\\\x1b[0m\x1b[?25h")?;
host_step(h, b"\x1b[?1004h", b"\x1b[?1004l")?;
host_step(h, b"\x1b[?2004h", b"\x1b[?2004l")?;
if h.opts.inline == 0 && h.opts.mouse {
host_step(h, b"\x1b[?1003h", b"\x1b[?1003l")?;
host_step(h, b"\x1b[?1006h", b"\x1b[?1006l")?;
}
host_step(h, b"\x1b[?2048h", b"\x1b[?2048l")
}

/// Entry-write timeouts matching `std/rt/term_exit/` `te_protected_io` (25 ms for `<= 256` bytes, else 150 ms).
pub(crate) const HOST_ENTRY_WRITE_SHORT_MS: u64 = 25;

pub(crate) const HOST_ENTRY_WRITE_LONG_MS: u64 = 150;

/// Bounded rollback for a failed entry step (`host_enter_modes`, `host_ask`, `host_inline_reserve`):
/// uses `std.os.term_abort()` (25 ms bounded restore) so a blocked output never hangs inside
/// unbounded `finish_for`. Records `err` (strictly positive errno) on `h.status`.
pub(crate) fn host_abort(h: &mut Host, err: i32) {
if !h.active {
return;
}
if h.entered || h.owns_cleanup {
{
if h.entered {
let _ = {
let _layer_5 = TermExitBridgeLive::provide();

rt::os::term_abort()
};
} else {
let _ = rt::os::term_exit_finish_for(h.out_fd, 0);
}
}
}
h.active = false;
h.entered = false;
h.owns_cleanup = false;
h.status = host_fail_errno(err);
}

/// Bounded, non-blocking POSIX write helper for entry-time probes: delegates to `std/rt/term_exit/`
/// `te_write_until` under `te_begin()/te_end()` (`WRITE_TRANSACTION`, `O_NONBLOCK` around `write()` and
/// restored afterward) so neither a concurrent writer nor `SIGTSTP` can clear `O_NONBLOCK` and
/// hang entry, returning `0` or a positive errno (`ETIMEDOUT` on blocked output).
pub(crate) fn host_write_bounded(fd: i32, frame: &[u8], budget_ms: u64) -> i32 {
if frame.is_empty() {
return 0;
}
if fd < 0 {
return libc::EBADF;
}
rt::os::term_exit_write_bounded(fd, frame, budget_ms)
}

/// Asks an entered terminal what it can do (`write_caps_probe`, DA1 last), omitting the raw DCS
/// `XTGETTCAP RGB` and `Tc` queries when `caps_from_env().in_screen` is true; the replies arrive
/// as input. Uses a bounded entry write and aborts entry on failure so a blocked output cannot
/// hang.
pub(crate) fn host_ask(h: &mut Host) {
if h.active && (h.opts.kitty || h.opts.probes) {
let mut probe = Bytes::with_capacity(128);
let xtgettcap: XtgettcapProbe = if h.opts.probes && caps_from_env().in_screen {
XtgettcapProbe::Skip
} else {
XtgettcapProbe::Emit
};
write_caps_probe_for(&mut probe, h.opts, xtgettcap);
let err: i32 = {
let budget_ms: u64 = if probe.len() > 256 {
HOST_ENTRY_WRITE_LONG_MS
} else {
HOST_ENTRY_WRITE_SHORT_MS
};
host_write_bounded(h.out_fd, &probe, budget_ms)
};
if err != 0 {
host_abort(h, err);
}
}
}

pub(crate) const CLEANUP_PROP_PROGRESS: i32 = 2;

pub(crate) const CLEANUP_PROP_INLINE: i32 = 4;

/// Builds the inline teardown sequence that restores the saved top-left cursor (DECRC), resets SGR,
/// moves down `n - 1` rows (when `n > 1`), and emits LF to leave the prompt below the `n`-row region.
pub(crate) fn host_inline_off(n: u64) -> Bytes {
let mut off = Bytes::with_capacity(32);
rt::push_bytes(&mut off, "\u{1b}8\u{1b}[0m\r".as_bytes());
if n > 1 {
host_csi(&mut off, n - 1, b'B');
}
rt::push_byte(&mut off, 10);
off
}

/// Reserve the inline rows now, saving the cursor at their top left (DECSC) so every
/// exit can return there (DECRC) and leave the prompt below them.
/// Builds the inline reservation (`on`) and teardown (`off`) sequences clamped to `min(rows, ws_row)`.
pub(crate) fn host_inline_seqs(rows: u16, ws_row: u16) -> (Bytes, Bytes) {
let n: u64 = (rows as u64).min(ws_row as u64);
let mut on = Bytes::with_capacity((32 + n) as usize);
rt::push_bytes(&mut on, "\r\u{1b}[J".as_bytes());
for _k in 1..n {
rt::push_byte(&mut on, 10);
}
if n > 1 {
host_csi(&mut on, n - 1, b'A');
}
rt::push_bytes(&mut on, "\u{1b}7".as_bytes());
(on, host_inline_off(n))
}

pub(crate) fn host_inline_apply(h: &mut Host, on: &[u8], off: &[u8]) -> i32 {
if !h.entered && !h.owns_cleanup {
return libc::EINVAL;
}
{
let allow_raw: i32 = if h.entered {
1
} else {
0
};
let rc: i32 = rt::os::term_exit_set_prop_for(h.out_fd, CLEANUP_PROP_INLINE, allow_raw, on, off);
if rc == 0 {
h.owns_cleanup = true;
0
} else {
host_fail_errno(rc)
}
}
}

pub(crate) fn host_inline_reserve(h: &mut Host, ws_row: u16) {
let (on, off) = host_inline_seqs(h.opts.inline, ws_row);
let err: i32 = host_inline_apply(h, &on, &off);
if err == 0 {
h.inline_rows = h.opts.inline.min(ws_row).max(1);
} else {
host_abort(h, err);
}
}

impl Host {
/// Active inline region height (rows) recorded in this host's teardown snapshot (`0` for alt-screen).
pub fn inline_rows(&self) -> u16 {
self.inline_rows
}
}

impl Host {
/// Updates the registered inline teardown height (and on POSIX, the `SIGCONT` resume reservation in
/// `std/rt/term_exit/` `on_bytes`) clamped to `[1, h.opts.inline]` in place without writing bytes to the
/// terminal, so exits and resumes after a resize match the new height. Returns `true` for
/// alternate-screen hosts and unchanged heights; `false` when inactive, borrowed, or when updating
/// the crash-safe cleanup snapshot fails.
pub fn set_inline_rows(&mut self, rows: u16) -> bool {
if !self.active {
return false;
}
if self.opts.inline == 0 {
return true;
}
let target: u16 = rows.min(self.opts.inline).max(1);
if target == self.inline_rows {
return true;
}
let err: i32 = if self.inline_rows == 0 {
let off = host_inline_off(target as u64);
host_inline_apply(self, b"", &off)
} else {
let (on, off) = host_inline_seqs(target, target);
host_inline_apply(self, &on, &off)
};
if err == 0 {
self.inline_rows = target;
true
} else {
host_note_step_err(self, err);
false
}
}
}

/// `CSI n <fin>`.
pub(crate) fn host_csi(out: &mut Bytes, n: u64, fin: u8) {
rt::push_bytes(out, "\u{1b}[".as_bytes());
rt::bytes::bytes_::push_u64(out, n);
rt::push_byte(out, fin);
}

impl Host {
pub fn is_tty(&self) -> bool {
self.active
}
}

impl Host {
/// Entry options this host was opened with.
pub fn options(&self) -> HostOptions {
self.opts
}
}

/// Normalizes a status/errno value to a non-negative errno (`0` = ok, `> 0` = errno).
pub(crate) fn host_norm_errno(code: i32) -> i32 {
if code < 0 {
if code == -2147483647 - 1 {
libc::EIO
} else {
-code
}
} else {
code
}
}

/// Normalizes a failure errno to a strictly positive code, falling back to `1` only when `0`
/// so `host_stop` never records a failure as success (`0`).
pub(crate) fn host_fail_errno(code: i32) -> i32 {
let norm: i32 = host_norm_errno(code);
if norm != 0 {
norm
} else {
1
}
}

/// Normalizes a signed 64-bit failure errno/return to a strictly positive `i32` errno, clamping
/// out-of-range values to `EIO` and falling back to `1` only when `0`.
pub(crate) fn host_fail_errno_i64(code: i64) -> i32 {
if code < -2147483647 || code > 2147483647 {
libc::EIO
} else {
host_fail_errno(code as i32)
}
}

impl Host {
/// Non-negative host status (`0` = ok, `> 0` = POSIX errno) from entry, inline setup, I/O, or teardown.
pub fn status(&self) -> i32 {
host_norm_errno(self.status)
}
}

impl Host {
pub fn now(&self) -> u64 {
now_ns()
}
}

/// Replaces any zero cell dimension with the default 80x24 fallback so `Host.size`, Windows
/// console sizing, and synthetic `CSI = 48/49` resize reports agree when only one axis is known.
pub(crate) fn host_normalize_cells(cols: u16, rows: u16) -> Winsize {
winsize_cells(if cols == 0 {
80
} else {
cols
}, if rows == 0 {
24
} else {
rows
})
}

pub(crate) fn query_winsize(fd: i32) -> Option<rt::sys::Winsize> {
if fd < 0 {
return None;
}
rt::os::term_winsize(fd).ok()
}

/// Resolves a live size from `out_ws` then `in_ws`, filling any zero cell axis from `in_ws` and
/// then `cached` (whose axes are always non-zero) while keeping the winning descriptor's pixels.
/// Returns `.None` when neither descriptor reports a non-zero cell axis.
pub(crate) fn resolve_winsize(out_ws: Option<rt::sys::Winsize>, in_ws: Option<rt::sys::Winsize>, cached: Winsize) -> Option<Winsize> {
let in_col: u16 = if let Some(r) = in_ws {
r.cols
} else {
0
};
let in_row: u16 = if let Some(r) = in_ws {
r.rows
} else {
0
};
if let Some(raw) = out_ws && (raw.cols > 0 || raw.rows > 0) {
let ws_col: u16 = if raw.cols > 0 {
raw.cols
} else if in_col > 0 {
in_col
} else {
cached.ws_col
};
let ws_row: u16 = if raw.rows > 0 {
raw.rows
} else if in_row > 0 {
in_row
} else {
cached.ws_row
};
return Some(Winsize { ws_row, ws_col, ws_xpixel: raw.x_pixels, ws_ypixel: raw.y_pixels });
}
if let Some(raw) = in_ws && (raw.cols > 0 || raw.rows > 0) {
return Some(Winsize { ws_row: if raw.rows > 0 {
raw.rows
} else {
cached.ws_row
}, ws_col: if raw.cols > 0 {
raw.cols
} else {
cached.ws_col
}, ws_xpixel: raw.x_pixels, ws_ypixel: raw.y_pixels });
}
None
}

pub(crate) fn query_posix_size(h: &Host) -> Option<Winsize> {
let out_ws: Option<rt::sys::Winsize> = query_winsize(h.out_fd);
let complete: bool = matches!(out_ws, Some(r) if r.cols > 0 && r.rows > 0);
let in_ws: Option<rt::sys::Winsize> = if !complete && h.in_fd != h.out_fd {
query_winsize(h.in_fd)
} else {
None
};
resolve_winsize(out_ws, in_ws, h.last_size)
}

/// Refreshes `h.last_size` on an active POSIX host when either `out_fd` or `in_fd` reports a
/// non-zero cell axis. Marks `h.size_probed` even on failure so pipe-backed hosts do not repeat
/// failing ioctls on every `read_from` or `wait_host`; otherwise `h.last_size` is preserved.
pub(crate) fn refresh_posix_size(h: &mut Host) {
if !h.active {
return;
}
h.size_probed = true;
if let Some(ws) = query_posix_size(h) {
h.last_size = ws;
}
}

impl Host {
/// Current terminal size in cells (defaulting zero axes to the cached size, initially 80x24) and
/// pixels (zero where unknown). On POSIX, queries `out_fd`, falls back to `in_fd` when `out_fd`
/// fails or has a zero axis, and falls back to the last cached size (refreshed at entry, on resize
/// or resume delivery, and on the first `read_from` or `WakeChannel.wait_host` for borrowed hosts).
pub fn size(&self) -> Winsize {
{
query_posix_size(self).unwrap_or(self.last_size)
}
}
}

pub(crate) fn host_stop(h: &mut Host, status: i32) {
if h.active {
let restored: i32 = if !h.entered && !h.owns_cleanup {
0
} else {
let allow_raw: i32 = if h.entered {
1
} else {
0
};
if h.entered {
let _ = rt::os::term_leave(h.in_fd);
}
rt::os::term_exit_finish_for(h.out_fd, allow_raw)
};
h.active = false;
h.entered = false;
h.owns_cleanup = false;
let norm_status: i32 = host_norm_errno(status);
let norm_restored: i32 = host_norm_errno(restored);
h.status = if norm_status != 0 {
norm_status
} else {
norm_restored
};
}
}

/// Stops `h` after an I/O, resume, or mode-step failure `err`, using bounded `host_abort` when
/// `err` is `ETIMEDOUT` so teardown cannot hang on a still-blocked output descriptor.
pub(crate) fn host_stop_err(h: &mut Host, err: i32) {
let code: i32 = host_fail_errno(err);
if code == libc::ETIMEDOUT {
host_abort(h, code);
} else {
host_stop(h, code);
}
}

/// Stops `h` with `code` when a `step_for` / `set_prop_for` call fails on an entered host (or a
/// slot-owning host with a non-`EINVAL` error), leaving unowned/mismatched borrowed `Host.from_fds`
/// probes active so callers without an `ExitCleanup` slot still observe `false` cleanly.
pub(crate) fn host_note_step_err(h: &mut Host, code: i32) {
let norm: i32 = host_fail_errno(code);
if h.entered || (h.owns_cleanup && norm != libc::EINVAL) {
host_stop_err(h, norm);
}
}

impl Host {
pub fn close(mut self) -> i32 {
host_stop(&mut self, 0);
match self {
Host { guard, status, .. } => {
HostGuard::close(guard);
host_norm_errno(status)
},
}
}
}

/// Converts an absolute monotonic deadline (`0` = wait forever) and `now` (ns) into the signed
/// nanosecond timeout passed to `HostSys.wait` (`-1` = forever, `0` = poll now, never rounded up).
pub(crate) fn host_wait_timeout_ns(now: u64, deadline: u64) -> i64 {
if deadline == 0 {
-1
} else if now >= deadline {
0
} else {
(deadline - now).min(0x7fff_ffff_ffff_ffff) as i64
}
}

/// Bit 1 for input, bit 2 for a new size, 0 at the deadline, negative for an error. The time
/// left goes to the wait in nanoseconds, not rounded up to a millisecond.
pub(crate) fn host_wait(h: &Host, fd: i32, deadline: u64) -> i32 {
let check_resume: bool = h.entered || h.owns_cleanup;
loop {
if check_resume {
let rerr: i32 = rt::os::term_exit_resume_err_for(h.out_fd);
if rerr != 0 {
break -rerr;
}
}
let now = h.now();
let left: i64 = host_wait_timeout_ns(now, deadline);
let owner_in: i32 = if check_resume {
h.in_fd
} else {
-1
};
let owner_out: i32 = if check_resume {
h.out_fd
} else {
-1
};
let ready = {
let _layer_8 = TermExitBridgeLive::provide();

rt::os::term_wait_for(fd, owner_in, owner_out, left)
};
if check_resume {
let rerr: i32 = rt::os::term_exit_resume_err_for(h.out_fd);
if rerr != 0 {
break -rerr;
}
}
if ready == -libc::EINTR {
continue;
}
if ready == 0 && left != 0 && (deadline == 0 || h.now() < deadline) {
continue;
}
break ready;
}
}

pub(crate) fn host_number(dest: &mut [u8], at: u64, v: u32) -> u64 {
let digits: u64 = rt::text::decimal_len(v as u64);
{
let (mut i, mut rest): (u64, u32) = (digits, v);
loop {
if i == 0 {
break at + digits;
}
dest[(at + i - 1) as usize] = (48 + rest % 10) as u8;
{
(i, rest) = (i - 1, rest / 10);
continue;
};
}
}
}

/// Formats `ws` and packed `pixels` (`(width << 16) | height`) as
/// `CSI = 48 ; rows ; cols ; height ; width t` (`code = '8'`) or `CSI = 49 ; ... t` (`code = '9'`).
pub(crate) fn host_format_size_report(code: u8, ws: Winsize, pixels: u32, dest: &mut [u8]) -> i64 {
let fields: [u32; 4] = [ws.ws_row as u32, ws.ws_col as u32, pixels & 65535, pixels >> 16];
let need: u64 = 10 + rt::text::decimal_len(fields[0] as u64) + rt::text::decimal_len(fields[1] as u64) + rt::text::decimal_len(fields[2] as u64) + rt::text::decimal_len(fields[3] as u64);
if (dest.len() as u64) < need {
return HOST_READ_SHORT_BUF;
}
dest[0] = 27;
dest[1] = 91;
dest[2] = 61;
dest[3] = 52;
dest[4] = code;
let end = {
let (mut i, mut at): (u64, u64) = (0, 5);
loop {
if i == 4 {
break at;
}
dest[at as usize] = 59;
{
(i, at) = (i + 1, host_number(dest, at + 1, fields[i as usize]));
continue;
};
}
};
dest[end as usize] = 116;
(end + 1) as i64
}

/// Formats the terminal size as `CSI = 48 ; rows ; cols ; height ; width t` (`code = '8'`) or the
/// resume-forcing variant `CSI = 49 ; ... t` (`code = '9'`). On POSIX, reuses `h.last_size` once
/// probed so `host_emit_pending_resize` (which refreshes first) matches the cached size.
pub(crate) fn host_size_report_code(h: &Host, code: u8, dest: &mut [u8]) -> i64 {
let ws: Winsize = if h.size_probed {
h.last_size
} else {
h.size()
};
let pixels: u32 = ((ws.ws_xpixel as u32) << 16) | ws.ws_ypixel as u32;
host_format_size_report(code, ws, pixels, dest)
}

pub(crate) fn host_emit_pending_resize(h: &mut Host, dest: &mut [u8]) -> i64 {
refresh_posix_size(h);
let code: u8 = if h.pending_resume {
57
} else {
56
};
h.pending_resize = false;
h.pending_resume = false;
let n: i64 = host_size_report_code(h, code, dest);
if n > 0 {
h.last_read_synthetic = true;
clear_escape_recovery(&mut h.frame_stream.cursor);
}
n
}

pub(crate) fn host_poll_input_now(fd: i32) -> i32 {
if fd < 0 {
return 0;
}
loop {
let r: i32 = rt::os::term_poll(fd, rt::os::POLLIN, 0);
if r == -libc::EINTR {
continue;
}
break r;
}
}

/// What one `read` of the host's input means: bytes, a wait a signal interrupted before any byte
/// arrived (`EINTR`, retried rather than read as a closed terminal), the end of input, or an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostRead {
Bytes(u64),
Retry,
End,
Failed(i32),
}

/// `host_read_meaning`: the read's answer as the loop step `Host.read` takes. A terminal resize
/// arrives as `SIGWINCH`, and a handler without `SA_RESTART` leaves the interrupted read to be
/// run again, so `Retry` keeps the loop alive instead of tearing the mode down.
pub(crate) fn host_read_meaning(got: Result<i64, i32>) -> HostRead {
match got {
Err(error) => if error == libc::EINTR {
HostRead::Retry
} else {
HostRead::Failed(host_fail_errno(error))
},
Ok(n) => if n < 0 {
HostRead::Failed(1)
} else if n == 0 {
HostRead::End
} else {
HostRead::Bytes(n as u64)
},
}
}

impl Host {
/// Wait until an absolute monotonic deadline; zero means wait for input forever.
/// A positive return is a byte count; zero a timer; -1 EOF or error (already restored).
/// A new window size is a positive return too: the host's size report alone, with any input
/// left for the next read. Call [[Screen.keys_from_host]] (or check [[Host.last_read_was_report]]
/// and call [[decode_host_report]]) when feeding bytes from `Host.read` so synthesized reports
/// stay distinct from raw terminal payload.
pub fn read(&mut self, deadline: u64, dest: &mut [u8]) -> i64 {
{ let fd = self.in_fd; self.read_from(fd, deadline, dest) }
}
}

impl Host {
/// Whether the most recent [[Host.read]] or [[Host.read_from]] call returned a host-synthesized
/// resize (`CSI = 48 ; ... t`) or resume (`CSI = 49 ; ... t`) report rather than raw terminal
/// bytes, a timeout (`0`), or an error/short-buffer status (`< 0`).
pub fn last_read_was_report(&self) -> bool {
self.last_read_synthetic
}
}

/// Clears and returns pending resize/resume wait bits (`WAIT_RESIZE`, plus `WAIT_RESUMED` when
/// `h.pending_resume` was set) when `h` is active and not deferring a synthetic report
/// (`!host_defer_report(h)`), or `0` otherwise (used by `WakeChannel.wait_host`).
pub(crate) fn host_take_pending_resize(h: &mut Host) -> i32 {
if host_defer_report(h) || h.frame_stream.deadline != 0 {
host_expire_framing_at(h, now_ns());
}
if h.active && !host_defer_report(h) && (h.pending_resize || h.pending_resume) {
let bits: i32 = WAIT_RESIZE | (if h.pending_resume {
WAIT_RESUMED
} else {
0
});
h.pending_resize = false;
h.pending_resume = false;
bits
} else {
0
}
}

/// Filters a non-negative readiness mask from `wait_ex` through `h`'s framing deferral (matching
/// `Host.read_from`): while `host_defer_report(h)` holds, fresh `WAIT_RESIZE`/`WAIT_RESUMED` bits
/// are buffered onto `h` and stripped so callers do not observe them mid-frame. Also avoids expiring
/// an uncommitted escape/UTF-8 prefix when `WAIT_INPUT` is ready.
pub(crate) fn host_filter_wait_ready(h: &mut Host, ready: i32) -> i32 {
if !h.active {
return ready;
}
let has_in: bool = (ready & WAIT_INPUT) != 0;
let mut_out: i32 = ready;
if (mut_out & (WAIT_RESIZE | WAIT_RESUMED)) != 0 {
if (mut_out & WAIT_RESUMED) != 0 {
h.pending_resume = true;
}
h.pending_resize = true;
if host_defer_report(h) && (host_has_committed_frame(h) || !has_in) {
host_expire_framing_at(h, now_ns());
}
if host_defer_report(h) {
return mut_out ^ (mut_out & (WAIT_RESIZE | WAIT_RESUMED));
}
}
if has_in && host_defer_report(h) && !host_has_committed_frame(h) {
return mut_out;
}
mut_out | host_take_pending_resize(h)
}

/// Advances framing expiry at `now` after a wait timeout (`ready == 0` / `rc == 0`) and returns
/// `true` when `Host.read_from` should keep looping instead of returning `0`: either a pending
/// report is now unblocked (`has_pending && !host_defer_report(h)`), a pending string introducer
/// promoted from `InputMode.Key` to `InputMode.String`, or (while a report is pending) an elapsed
/// internal framing deadline rearmed to a strictly later future deadline (e.g. `ESC ] ESC`
/// flushing `Alt+]` and rearming the trailing `ESC`, or an expired string leaving a saved prefix)
/// before the caller's `deadline` (`0` = wait forever) elapsed.
pub(crate) fn host_continue_after_timeout_at(h: &mut Host, deadline: u64, has_pending: bool, now: u64) -> bool {
let was_key: bool = matches!(h.frame_stream.cursor.mode, InputMode::Key);
let prev_dl: u64 = host_frame_deadline(h);
host_expire_framing_at(h, now);
if has_pending && !host_defer_report(h) {
return true;
}
let next_dl: u64 = host_frame_deadline(h);
let promoted: bool = was_key && matches!(h.frame_stream.cursor.mode, InputMode::String { .. });
let rearmed: bool = has_pending && prev_dl != 0 && now >= prev_dl && next_dl > now;
(promoted || rearmed) && (deadline == 0 || now < deadline)
}

/// Decides whether `Host.read_from` may retry after `EAGAIN` from `read_once` (`Option.None`) or
/// must exit (`Option.Some(0)` once the read deadline expires, `Option.Some(HOST_READ_SHORT_BUF)`
/// when a short-buffer deferred-resize poll yields no bytes). Expires overdue framing so a
/// persistently `POLLERR`/`EAGAIN` descriptor cannot spin past the deadline or pin a pending resize.
pub(crate) fn host_eagain_action(h: &mut Host, deadline: u64, eff_dl: u64, has_pending: bool, input_ready: bool, short_pending: bool, now: u64) -> Option<i64> {
if input_ready {
host_expire_framing_at(h, now);
if has_pending && !host_defer_report(h) {
return None;
}
}
if short_pending {
return Some(HOST_READ_SHORT_BUF);
}
if deadline != 0 && now >= deadline {
if host_continue_after_timeout_at(h, deadline, has_pending, now) {
return None;
}
return Some(0);
}
let _ = eff_dl != 0 && now >= eff_dl && host_continue_after_timeout_at(h, deadline, has_pending, now);
None
}

impl Host {
/// Same as [[Host.read]], reading from `fd` while keeping `h`'s original tty descriptor for teardown.
/// Returns `HOST_READ_SHORT_BUF` (-2) without stopping `h` when a resize is ready (with no paste
/// open and no immediate input bytes) and `dest.len < HOST_MIN_READ_BUF`; `dest.len == 0` stops `h`.
/// Synthetic resize reports are deferred while bracketed paste framing is open.
pub fn read_from(&mut self, fd: i32, deadline: u64, dest: &mut [u8]) -> i64 {
self.last_read_synthetic = false;
if !self.active {
-1
} else if dest.is_empty() {
host_stop(self, libc::EINVAL);
-1
} else {
if !self.size_probed {
refresh_posix_size(self);
}
loop {
if self.entered || self.owns_cleanup {
let rerr: i32 = rt::os::term_exit_resume_err_for(self.out_fd);
if rerr != 0 {
host_stop_err(self, rerr);
break -1;
}
}
let has_pending: bool = self.pending_resize || self.pending_resume;
let mut input_ready: bool = false;
let frame_due: u64 = host_frame_deadline(self);
if host_has_committed_frame(self) {
host_expire_framing_at(self, now_ns());
} else if has_pending && frame_due != 0 {
let now: u64 = now_ns();
if now >= frame_due {
let p: i32 = host_poll_input_now(fd);
if p < 0 {
host_stop(self, host_fail_errno(p));
break -1;
}
if p > 0 {
input_ready = true;
} else {
host_expire_framing_at(self, now);
}
}
}
if has_pending && !host_defer_report(self) && dest.len() as u64 >= HOST_SIZE_REPORT {
break host_emit_pending_resize(self, dest);
}
let short_pending: bool = has_pending && !host_defer_report(self) && (dest.len() as u64) < HOST_SIZE_REPORT;
let eff_dl: u64 = if input_ready || short_pending {
0
} else {
host_effective_deadline(self, deadline)
};
let ready: i32 = if input_ready {
1
} else if short_pending {
let p: i32 = host_poll_input_now(fd);
if p == 0 {
break HOST_READ_SHORT_BUF;
}
if p < 0 {
host_stop(self, host_fail_errno(p));
break -1;
}
1
} else {
host_wait(self, fd, eff_dl)
};
if ready == 0 {
if host_continue_after_timeout_at(self, deadline, has_pending, now_ns()) {
continue;
}
break 0;
}
if ready < 0 {
host_stop_err(self, ready);
break -1;
}
if (ready & 2) != 0 || (ready & WAIT_RESUMED) != 0 {
if (ready & WAIT_RESUMED) != 0 {
self.pending_resume = true;
}
if host_defer_report(self) && (host_has_committed_frame(self) || (ready & 1) == 0) {
host_expire_framing_at(self, now_ns());
}
if !host_defer_report(self) {
if dest.len() as u64 >= HOST_SIZE_REPORT {
break host_emit_pending_resize(self, dest);
}
self.pending_resize = true;
if (ready & 1) == 0 {
break HOST_READ_SHORT_BUF;
}
} else {
self.pending_resize = true;
}
}
if (ready & 1) != 0 {
let raw_rc: i64 = {
let _layer_13 = TermExitBridgeLive::provide();

rt::os::term_read_once(fd, dest)
};
let owned: bool = self.entered || self.owns_cleanup;
let is_eagain: bool = raw_rc == -(libc::EAGAIN as i64);
if is_eagain || raw_rc == -(libc::EINTR as i64) {
if owned {
let rerr: i32 = rt::os::term_exit_resume_err_for(self.out_fd);
if rerr != 0 {
host_stop_err(self, rerr);
break -1;
}
}
if is_eagain {
if let Some(rc) = { let now = self.now(); host_eagain_action(self, deadline, eff_dl, has_pending, input_ready, short_pending, now) } {
break rc;
}
}
continue;
}
let got: Result<i64, i32> = if raw_rc < 0 {
Err((-raw_rc) as i32)
} else {
Ok(raw_rc)
};
match host_read_meaning(got) {
HostRead::Retry => continue,
HostRead::End => {
host_stop(self, 0);
break -1;
},
HostRead::Failed(code) => {
if owned {
host_stop_err(self, code);
} else {
host_stop(self, code);
}
break -1;
},
HostRead::Bytes(n) => {
host_note_read_bytes(self, &dest[..n as usize], false);
break n as i64;
},
}
}
continue;
}
}
}
}

impl Host {
/// Frames keep the native Libc slice ABI on POSIX and `WriteConsoleW`/`WriteFile` on Windows. The C
/// loop on POSIX is reserved for mode transactions and signal cleanup, where a pending signal must
/// bound the wait.
pub fn write(&mut self, frame: &[u8]) -> bool {
if !self.active {
return false;
}
let out_fd: i32 = self.out_fd;
let check_resume: bool = self.entered || self.owns_cleanup || rt::os::term_exit_owns_out_fd(out_fd) != 0;
if check_resume {
let rerr: i32 = rt::os::term_exit_resume_err_for(out_fd);
if rerr != 0 {
host_stop_err(self, rerr);
return false;
}
}
let err: i32 = host_write_loop(frame, |chunk| {
let _layer_14 = TermExitBridgeLive::provide();

rt::os::term_write_once(out_fd, chunk)
}, || {
if !(check_resume || rt::os::term_exit_owns_out_fd(out_fd) != 0) {
return rt::os::term_poll(out_fd, rt::os::POLLOUT, -1);
}
loop {
let rerr: i32 = rt::os::term_exit_resume_err_for(out_fd);
if rerr != 0 {
return -rerr;
}
let pr: i32 = rt::os::term_poll(out_fd, rt::os::POLLOUT, 25);
if pr != 0 {
return pr;
}
}
});
if err != 0 {
host_stop_err(self, err);
return false;
}
true
}
}

/// Core POSIX write loop shared by `Host.write` and deterministic fault-injection tests.
/// Returns `0` on full write, or a strictly positive errno on failure (falling back to `1`
/// only when the failing write reports `0`). Retries short writes, `EINTR`, and `EAGAIN`
/// (waiting via `poll_fn` on `EAGAIN`/`EINTR`); fails immediately on `0` or any other negative
/// errno (including `EPIPE` and `EIO`).
#[inline]
pub(crate) fn host_write_loop(frame: &[u8], mut write_fn: impl FnMut(&[u8]) -> i64, mut poll_fn: impl FnMut() -> i32) -> i32 {
{
let mut at: u64 = 0;
loop {
if at == frame.len() as u64 {
break 0;
}
let n: i64 = write_fn(&frame[at as usize..frame.len()]);
if n > 0 {
let step: u64 = n as u64;
if step > frame.len() as u64 - at {
break libc::EIO;
}
{
at = at + step;
continue;
};
}
if n == -(libc::EAGAIN as i64) || n == -(libc::EINTR as i64) {
let ready: i32 = loop {
let r: i32 = poll_fn();
if r == -libc::EINTR {
continue;
} else {
break r;
}
};
if ready > 0 {
continue;
}
if ready < 0 {
break host_fail_errno(ready);
}
}
break host_fail_errno_i64(n);
}
}
}

// --- Probe-gated terminal modes ---
// The modes a terminal is put in only once it says it has them, each undone on every way out.
// `Host.open` asks; the answers arrive as input; `Modes.hear` notes what they allow and
// `Host.apply` writes it, registering each inverse with the exit cleanup, so a quit, a signal and
// a trap all undo it. Where a terminal does not answer, nothing is written and input stays in
// the legacy form the decoder also reads.
// - Kitty keyboard flags 1+2+4+8+16 (`MODE_KITTY`) once the terminal answers `CSI ? u`: every
//   key as an escape code with its press, repeat and release, the text it types and its place on
//   a US layout. Asked again right after, as the protocol advises, so the decoder learns from the
//   reply which flags took (`InputForm.us_keys`). Popped with `CSI < u` before the alternate
//   screen is left, which keeps its own stack.
// - SGR-pixel mouse (DEC mode 1016, `MODE_PIXELS`) once DECRQM says it can be set and the cell's
//   size in pixels is known; asked again right after, so the decoder switches to pixels at the
//   reply, in order with the reports around it. Undone with `CSI ? 1016 l`, back to cells (1006).
// - Theme reports (DEC mode 2031, `MODE_THEME`) once DECRQM says it can be set: each switch of
//   the terminal's light or dark arrives as `CSI ? 997 ; 1|2 n`, and the colour itself is asked
//   for again (`OSC 11 ; ?`).
pub(crate) const MODE_KITTY: u8 = 1;

pub(crate) const MODE_PIXELS: u8 = 2;

pub(crate) const MODE_THEME: u8 = 4;

/// Not a mode: ask the terminal's background again, after a theme report.
pub(crate) const ASK_GROUND: u8 = 8;

/// DEC mode 2027 (grapheme clustering): enabled only when DECRPM reports 2 (reset, settable)
/// so terminals that already had 2027 enabled (1) or permanently set (3) are left untouched on exit.
pub(crate) const MODE_UNICODE: u8 = 16;

/// `want` is what the terminal's answers allow and is not written yet; `on` is what this host
/// successfully wrote (and registered a reset for); `preexisting` is what DECRPM reported already
/// set (1 or 3, kept active without installing a reset); `tried` is what `Host.apply` already
/// attempted to write (never retried on failure).
/// `kitty` is the Kitty keyboard flags pushed (31; 7, without 8 and 16, in inline mode unless the
/// app sets it), and `mouse` whether the mouse is on, without which pixels are never asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
pub want: u8,
pub on: u8,
pub preexisting: u8,
pub tried: u8,
pub kitty: u8,
pub mouse: bool,
pub pixels_ok: bool,
}
rt::shown_piece!(Modes);
impl std::fmt::Display for Modes {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Modes {{ want: {}, on: {}, preexisting: {}, tried: {}, kitty: {}, mouse: {}, pixels_ok: {} }}", self.want, self.on, self.preexisting, self.tried, self.kitty, self.mouse, self.pixels_ok)
}
}

/// Updates `m.preexisting` and clears any queued `m.want` bit for a DECRPM reply on `bit`.
/// Returns `true` iff `enabled` and `value == 2` (reset, settable).
pub(crate) fn modes_hear_decrpm(m: &mut Modes, bit: u8, value: u8, enabled: bool) -> bool {
if enabled && value == 2 {
m.preexisting = m.preexisting & (255 ^ bit);
true
} else if enabled && (value == 1 || value == 3) {
m.want = m.want & (255 ^ bit);
if (m.on & bit) == 0 {
m.preexisting = m.preexisting | bit;
}
false
} else {
m.want = m.want & (255 ^ bit);
m.preexisting = m.preexisting & (255 ^ bit);
false
}
}

impl Modes {
/// Notes what `ev`, something the terminal said, allows. `form` is how the decoder counts the
/// mouse now: pixel-mouse support is remembered if `1016` arrives before cell dimensions and
/// requested on the first resize that supplies positive cell width and height.
pub fn hear(&mut self, ev: Event, form: InputForm) {
let ask: u8 = match ev {
Event::KittyFlags(_) => MODE_KITTY,
Event::Mode { mode, value } => if mode == 1016 {
self.pixels_ok = { let enabled = self.mouse; modes_hear_decrpm(self, MODE_PIXELS, value, enabled) };
if self.pixels_ok && form.w > 0 && form.h > 0 {
MODE_PIXELS
} else {
self.want = self.want & (255 ^ MODE_PIXELS);
0
}
} else if mode == 2031 {
if modes_hear_decrpm(self, MODE_THEME, value, true) {
MODE_THEME
} else {
0
}
} else if mode == 2027 {
if modes_hear_decrpm(self, MODE_UNICODE, value, true) {
MODE_UNICODE
} else {
0
}
} else {
0
},
Event::Resize { .. } => if self.mouse && self.pixels_ok && form.w > 0 && form.h > 0 {
MODE_PIXELS
} else {
if form.w == 0 || form.h == 0 {
self.want = self.want & (255 ^ MODE_PIXELS);
}
0
},
Event::Background { light: _, rgb } => if matches!(rgb, None) && ((self.on | self.preexisting) & MODE_THEME) != 0 {
ASK_GROUND
} else {
0
},
_ => 0,
};
if ((self.on | self.preexisting | self.tried) & ask) == 0 {
self.want = self.want | ask;
}
}
}

pub(crate) fn host_allowed_modes(opts: HostOptions, m: Modes) -> u8 {
let k: u8 = if opts.kitty && m.kitty != 0 {
MODE_KITTY
} else {
0
};
let p: u8 = if opts.probes && opts.mouse && opts.inline == 0 && m.mouse {
MODE_PIXELS
} else {
0
};
let r: u8 = if opts.probes {
MODE_THEME | MODE_UNICODE | ASK_GROUND
} else {
0
};
k | p | r
}

pub(crate) fn host_apply_step(h: &mut Host, m: &mut Modes, bit: u8, on: &[u8], off: &[u8]) -> bool {
let res: Result<bool, i32> = match 'try_18: {
match host_step(h, on, off) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(Ok(true))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match res {
Ok(_) => {
m.on = m.on | bit;
true
},
Err(code) => {
host_note_step_err(h, code);
false
},
}
}

impl Host {
/// Writes what `m` wants (filtered by `h.opts` and excluding preexisting mode bits), each mode with
/// its inverse registered first in line for every exit. Returns `true` when nothing is wanted,
/// `false` when inactive or a write fails (stopping an entered/slot-owning host with the failing
/// errno); nothing is asked twice either way.
pub fn apply(&mut self, m: &mut Modes) -> bool {
let mode_bits: u8 = MODE_KITTY | MODE_PIXELS | MODE_THEME | MODE_UNICODE;
let want = m.want & host_allowed_modes(self.opts, *m) & (255 ^ (m.preexisting & mode_bits));
m.want = 0;
if want == 0 {
return true;
}
if !self.active {
return false;
}
m.tried = m.tried | (want & mode_bits);
if (want & MODE_KITTY) != 0 && m.kitty != 0 {
let mut push = Bytes::with_capacity(12);
rt::push_bytes(&mut push, "\u{1b}[>".as_bytes());
rt::bytes::bytes_::push_u64(&mut push, m.kitty as u64);
rt::push_bytes(&mut push, "u\u{1b}[?u".as_bytes());
if !host_apply_step(self, m, MODE_KITTY, &push, b"\x1b[<u") {
return false;
}
}
if (want & MODE_PIXELS) != 0 {
if !host_apply_step(self, m, MODE_PIXELS, b"\x1b[?1016h\x1b[?1016\x24p", b"\x1b[?1016l") {
return false;
}
}
if (want & MODE_THEME) != 0 {
if !host_apply_step(self, m, MODE_THEME, b"\x1b[?2031h", b"\x1b[?2031l") {
return false;
}
}
if (want & MODE_UNICODE) != 0 {
if !host_apply_step(self, m, MODE_UNICODE, b"\x1b[?2027h", b"\x1b[?2027l") {
return false;
}
}
(want & ASK_GROUND) == 0 || self.write(b"\x1b]11;?\x1b\\")
}
}

// --- Clipboard (OSC 52) ---
// OSC 52: the clipboard belongs to the terminal looking at the program, not to the machine
// running it, so a copy still lands when a TUI runs on another Mac over ssh (the tasks board on
// remote terminals). One sequence, base64 so the text's own newlines and escapes can't end it
// early; a terminal that doesn't know OSC 52 ignores it, and the write still succeeds.
/// Maximum raw clipboard payload size accepted by `clip_seq_for` (16 MiB).
pub const CLIPBOARD_MAX_BYTES: u64 = 16_777_216;

/// `ESC ] 52 ; c ; <base64 of text> BEL` wrapped for `mux` passthrough (tmux doubled-ESC DCS or
/// GNU screen 252-byte chunked DCS). Returns `""` when `text.len() > CLIPBOARD_MAX_BYTES`.
pub fn clip_seq_for(text: &str, mux: Mux) -> Str {
if text.len() as u64 > CLIPBOARD_MAX_BYTES {
return Str::new();
}
let tbs = text.as_bytes();
let cap = clipboard_sequence_size(tbs.len() as u64, mux).unwrap_or(0);
let mut out = Bytes::with_capacity(cap as usize);
if !write_clipboard_target(&mut out, ClipboardTarget::Clipboard, tbs, mux) {
return Str::new();
}
rt::bytes::bytes_::into_str_lossy(out)
}

/// `ESC ] 52 ; c ; <base64 of text> BEL`: the sequence that puts `text` on the terminal's
/// clipboard without multiplexer passthrough.
pub fn clip_seq(text: &str) -> Str {
clip_seq_for(text, Mux::None)
}

/// Registers `off` once in the cleanup snapshot and replaces the fixed-size `SIGCONT` replay slot
/// `prop_id` in place (on POSIX via `std.os.term_exit_set_prop_for`), keeping crash/resume buffers bounded
/// while restoring the latest value after `SIGTSTP`/`SIGCONT`.
pub(crate) fn host_set_cursor_attr(h: &mut Host, prop_id: i32, on: &[u8], off: &[u8], already_set: bool) -> (bool, bool) {
if !h.active {
return (false, already_set);
}
{
let allow_raw: i32 = if h.entered {
1
} else {
0
};
let rc: i32 = rt::os::term_exit_set_prop_for(h.out_fd, prop_id, allow_raw, on, off);
if rc == 0 {
h.owns_cleanup = true;
return (true, true);
}
host_note_step_err(h, rc);
(false, already_set)
}
}

impl Host {
/// Sets DECSCUSR cursor shape on `h`, registering `CSI 0 SP q` restoration once and updating the `SIGCONT` replay slot.
pub fn set_cursor_shape(&mut self, shape: CursorShape) -> bool {
let mut on: Bytes = Bytes::with_capacity(8);
write_cursor_shape(&mut on, shape);
let (ok, registered) = { let already_set = self.cursor_shape_set; host_set_cursor_attr(self, 0, &on, b"\x1b[0 q", already_set) };
self.cursor_shape_set = registered;
ok
}
}

impl Host {
/// Sets OSC 12 cursor color on `h`, registering `OSC 112 BEL` restoration once and updating the `SIGCONT` replay slot.
pub fn set_cursor_color(&mut self, r: u8, g: u8, b: u8) -> bool {
let mut on: Bytes = Bytes::with_capacity(16);
write_cursor_color(&mut on, r, g, b);
let (ok, registered) = { let already_set = self.cursor_color_set; host_set_cursor_attr(self, 1, &on, b"\x1b]112\x07", already_set) };
self.cursor_color_set = registered;
ok
}
}

impl Host {
/// Sets OSC 9;4 progress state on `h`, registering `OSC 9;4;0;0 ST` restoration once and updating
/// the `SIGCONT` replay slot so abnormal exit, suspend, or close clears the terminal indicator.
pub fn set_progress(&mut self, p: ProgressState) -> bool {
let mut on: Bytes = Bytes::with_capacity(16);
write_progress(&mut on, p);
let mut off: Bytes = Bytes::with_capacity(16);
write_progress(&mut off, ProgressState::Hidden);
let (ok, registered) = { let already_set = self.progress_set; host_set_cursor_attr(self, CLEANUP_PROP_PROGRESS, &on, &off, already_set) };
self.progress_set = registered;
ok
}
}

// --- Step clock ---
// The step clock: app time counted in frames rather than read from the machine, so the same
// input gives byte-identical frames on every run and every machine. A runner turns it on
// for `RunOptions.step_clock` or `BLOOD_TERM_CLOCK=step` in the environment.
//
// - App time is `k · STEP_FRAME_NS`. While a `Cmd.After` is waiting or the driver asked for
//   frames, the runner runs the next frame at once: `k` moves by one, an `After` due on that frame
//   fires, the frame is drawn. A 16 ms timer is one frame, whatever the machine's load.
// - Input is read only between bursts: bytes that arrive mid-animation wait in the kernel until
//   it settles, so where a key lands never depends on when it was sent. A driver puts keys mid-
//   flight with `CSI = n ; mark w` (`Event.Frames`): run `n` frames before decoding the rest of
//   the input, e.g. `z`, `CSI = 2 w`, `z` is a second `z` two frames into the first one's glide.
//   A nonzero `mark` is the driver's name for the input so far.
// - Each read is complete input: a lone ESC at its end is Escape at once, with no 25 ms wait.
// - Settled with all input handled, after reading any, the runner writes
//   `OSC 7770 ; idle ; <mark> BEL` with the last mark it decoded. A driver that ends its input
//   with `CSI = 0 ; m w` and reads back mark `m` knows every frame that input caused is out, so it
//   needs no sleeps.
/// One frame of app time on the step clock (60 per second).
pub const STEP_FRAME_NS: u64 = 16_666_667;

/// Where the step clock stands. `k` frames have run; a driver's wait has `hold` frames left before
/// the rest of the input is decoded; the waiting `Cmd.After` fires on frame `due`; `mark` is the
/// driver's last mark; `fed` input bytes have been read, and the last idle report covered `told`.
#[derive(Clone, Copy, Debug)]
pub struct StepClock {
pub on: bool,
pub k: u64,
pub hold: u64,
pub due: u64,
pub mark: u64,
pub fed: u64,
pub told: u64,
}

pub fn step_clock(on: bool) -> StepClock {
StepClock { on, k: 0, hold: 0, due: 0, mark: 0, fed: 0, told: 0 }
}

/// A runner's time source: real time, or app time in frames (`STEP_FRAME_NS`), where input is read
/// only between bursts so the same input gives the same frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunOptions {
/// App time in frames; [[run_options]] reads `BLOOD_TERM_CLOCK=step` at the shell edge.
pub step_clock: bool,
}
rt::shown_piece!(RunOptions);
impl std::fmt::Display for RunOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "RunOptions {{ step_clock: {} }}", self.step_clock)
}
}

/// Pure parsing of the `BLOOD_TERM_CLOCK` environment value into [[RunOptions]].
pub(crate) fn run_opts_from_env(value: &Option<Str>) -> RunOptions {
RunOptions { step_clock: matches!(value, Some(v) if v == "step") }
}

/// Runner options resolved at the shell edge (`BLOOD_TERM_CLOCK=step` turns on the step clock).
pub fn run_options() -> RunOptions {
run_opts_from_env(&rt::sys::env::var("BLOOD_TERM_CLOCK"))
}

/// Whether `opts` asks for the step clock (pure; `BLOOD_TERM_CLOCK` is read at the shell edge by [[run_options]]).
pub fn step_clock_wanted(opts: RunOptions) -> bool {
opts.step_clock
}
