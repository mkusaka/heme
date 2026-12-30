//! `apps/bpm/procs/windows.blood`.
use crate::*;

/// `sizeof(SYSTEM_PROCESS_INFORMATION)` on 64-bit Windows (`<winternl.h>`), and field offsets.
pub const WIN_SPI_SIZE: u64 = 256;

pub(crate) const WIN_SPI_NEXT: u64 = 0;

pub(crate) const WIN_SPI_THREADS: u64 = 4;

pub(crate) const WIN_SPI_CREATE_TIME: u64 = 32;

pub(crate) const WIN_SPI_USER_TIME: u64 = 40;

pub(crate) const WIN_SPI_KERNEL_TIME: u64 = 48;

pub(crate) const WIN_SPI_IMAGE_NAME: u64 = 56;

pub(crate) const WIN_SPI_PID: u64 = 80;

pub(crate) const WIN_SPI_PPID: u64 = 88;

pub(crate) const WIN_SPI_WORKING_SET: u64 = 144;

/// `sizeof(UNICODE_STRING)` on 64-bit Windows (`Length` at 0, `Buffer` at 8).
pub const WIN_USTR_SIZE: u64 = 16;

pub(crate) const WIN_USTR_BUF: u64 = 8;

/// `sizeof(SYSTEM_THREAD_INFORMATION)` on 64-bit Windows, and scheduling-state offsets.
pub const WIN_STI_SIZE: u64 = 80;

pub(crate) const WIN_STI_THREAD_STATE: u64 = 68;

pub(crate) const WIN_STI_WAIT_REASON: u64 = 72;

/// `KTHREAD_STATE` and `KWAIT_REASON` values used to classify a process's state.
pub(crate) const WIN_THREAD_READY: u32 = 1;

pub(crate) const WIN_THREAD_RUNNING: u32 = 2;

pub(crate) const WIN_THREAD_STANDBY: u32 = 3;

pub(crate) const WIN_THREAD_TERMINATED: u32 = 4;

pub(crate) const WIN_THREAD_WAITING: u32 = 5;

pub(crate) const WIN_THREAD_DEFERRED_READY: u32 = 7;

pub(crate) const WIN_WAIT_SUSPENDED: u32 = 5;

/// `sizeof(TOKEN_USER)` on 64-bit Windows (`User.Sid` pointer at offset 0).
pub const WIN_TOKEN_USER_HDR: u64 = 16;

pub(crate) const WIN_SID_MIN_BYTES: u64 = 8;

pub(crate) const WIN_SID_MAX_SUBS: u64 = 15;

pub(crate) const WIN_TOKEN_USER_BUF: u64 = 512;

/// NT information classes and status codes.
pub(crate) const WIN_SYSTEM_TIME_OF_DAY_INFO: u32 = 3;

pub(crate) const WIN_STODI_SIZE: u64 = 48;

pub(crate) const WIN_SYSTEM_PROCESS_INFO: u32 = 5;

pub(crate) const WIN_PROCESS_CMDLINE_INFO: u32 = 60;

pub(crate) const WIN_STATUS_INFO_LENGTH_MISMATCH: u32 = 0xC000_0004;

pub(crate) const WIN_STATUS_BUFFER_TOO_SMALL: u32 = 0xC000_0023;

/// Snapshot, command-line, path and account-name buffer bounds.
pub(crate) const WIN_SPI_INIT_CAP: u64 = 1_048_576;

pub(crate) const WIN_SPI_MAX_CAP: u64 = 134_217_728;

pub(crate) const WIN_SPI_GROW_SLACK: u64 = 65_536;

pub(crate) const WIN_SPI_MAX_TRIES: u64 = 12;

/// Fits a 16-byte `UNICODE_STRING` header plus the maximum `u16` byte length (65,535).
pub(crate) const WIN_CMD_BUF_BYTES: u64 = 65_600;

pub(crate) const WIN_PATH_INIT_U16: u64 = 1024;

pub(crate) const WIN_PATH_MAX_U16: u64 = 32_768;

pub(crate) const WIN_ACCT_INIT_U16: u64 = 256;

pub(crate) const WIN_ACCT_MAX_U16: u64 = 4096;

/// Win32 constants.
pub(crate) const WIN_PROCESS_QUERY_LIMITED_INFO: u32 = 0x1000;

pub(crate) const WIN_TOKEN_QUERY: u32 = 0x0008;

pub(crate) const WIN_TOKEN_USER_CLASS: u32 = 1;

pub(crate) const WIN_HEAP_ZERO_MEMORY: u32 = 0x0000_0008;

pub(crate) const WIN_LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

pub(crate) const WIN_ALL_PROCESSOR_GROUPS: u16 = 0xFFFF;

pub(crate) const WIN_MSX_SIZE: u32 = 64;

pub(crate) const WIN_ERROR_ACCESS_DENIED: u32 = 5;

pub(crate) const WIN_ERROR_INSUFFICIENT_BUFFER: u32 = 122;

pub(crate) const WIN_IDLE_PID: u32 = 0;

pub(crate) const WIN_SYSTEM_PID: u32 = 4;

pub(crate) const WIN_LOCAL_SERVICE_RID: u32 = 19;

pub(crate) const WIN_NETWORK_SERVICE_RID: u32 = 20;

pub(crate) const WIN_LOCAL_SYSTEM_RID: u32 = 18;

pub(crate) const WIN_NT_AUTHORITY: u64 = 5;

/// Sentinel `uid`/`ruid` for unreadable tokens, invalid/empty SIDs, and non-`S-1-5-18` SIDs ending
/// in RID 0 so they never collide with `SYSTEM` (`0`).
pub(crate) const WIN_UNKNOWN_UID: u32 = u32::MAX;

/// Non-null Win32 pointer/module handle crossing `WindowsProcSys` as LLVM `ptr`, matching
/// `C_RT_SIGS` and `std.rt.WinKernelSys`.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub(crate) struct WinPtr {
pub(crate) addr: u64,
}

pub(crate) fn win_opt_ptr(addr: u64) -> Option<WinPtr> {
if addr == 0 {
None
} else {
Some(WinPtr { addr })
}
}

pub(crate) fn win_ptr_raw(opt: Option<WinPtr>) -> u64 {
match opt {
Some(p) => p.addr,
None => 0,
}
}

/// Win32 `FILETIME` (8 bytes, 100 ns intervals since 1601-01-01 UTC).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinFileTime {
pub(crate) low: u32,
pub(crate) high: u32,
}

/// Win32 `MEMORYSTATUSEX` (64 bytes, 8-byte aligned).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinMemoryStatusEx {
pub(crate) dw_length: u32,
pub(crate) dw_memory_load: u32,
pub(crate) ull_total_phys: u64,
pub(crate) ull_avail_phys: u64,
pub(crate) ull_total_page_file: u64,
pub(crate) ull_avail_page_file: u64,
pub(crate) ull_total_virtual: u64,
pub(crate) ull_avail_virtual: u64,
pub(crate) ull_avail_extended_virtual: u64,
}

/// Resolved `ntdll.dll` entry points (permanently mapped; never freed).
#[derive(Clone, Copy, Debug)]
pub(crate) struct WinNtApi {
pub(crate) query_sys_info: u64,
pub(crate) query_proc_info: u64,
}

/// Resolved `advapi32.dll` entry points; `module` is released with `FreeLibrary`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WinSecApi {
pub(crate) module: u64,
pub(crate) open_token: u64,
pub(crate) token_info: u64,
pub(crate) lookup_sid: u64,
}

/// Foreign calls behind the Windows reading. Every op is tagged `@target(os: "windows")` and stays
/// private to this file so Linux and macOS prune all Windows imports.
pub mod windows_proc_sys {
use super::*;
}

// Pure decoders (tested on every host)
pub(crate) fn le_u16(b: &[u8], at: u64) -> u16 {
if at > b.len() as u64 || b.len() as u64 - at < 2 {
return 0;
}
b[at as usize] as u16 | ((b[(at + 1) as usize] as u16) << 8)
}

pub(crate) fn nt_ok(status: u32) -> bool {
(status & 0x8000_0000) == 0
}

/// Validates that `[ptr, ptr + byte_len)` falls inside `[base_addr, base_addr + total_len)` without
/// overflow, returning the relative offset `ptr - base_addr`.
pub(crate) fn win_rel_span(ptr: u64, byte_len: u64, base_addr: u64, total_len: u64) -> Option<u64> {
if ptr == 0 || ptr < base_addr || total_len > u64::MAX - base_addr {
return None;
}
let rel: u64 = ptr - base_addr;
if rel > total_len || byte_len > total_len - rel {
return None;
}
Some(rel)
}

/// Decodes UTF-16LE bytes (stopping at the first NUL code unit) into UTF-8, replacing any unpaired
/// surrogate with `U+FFFD`. A trailing odd byte is ignored.
pub fn windows_utf16le_lossy(b: &[u8]) -> Str {
let count: u64 = b.len() as u64 / 2;
let mut units: Vec<u16> = Vec::with_capacity(count as usize);
for i in 0..count {
let u: u16 = le_u16(b, i * 2);
if u == 0 {
break;
}
units.push(u);
}
String::from_utf16_lossy(&units).into()
}

/// Decodes a 64-bit `UNICODE_STRING` at `buf[hdr_off..hdr_off + 16]` whose `Buffer` points inside
/// the caller-owned snapshot starting at `base_addr`. Rejects odd byte lengths and out-of-bounds
/// pointers; an empty `Length` yields `Some("")`.
pub fn windows_unicode_string(buf: &[u8], hdr_off: u64, base_addr: u64) -> Option<Str> {
if hdr_off > buf.len() as u64 || buf.len() as u64 - hdr_off < WIN_USTR_SIZE {
return None;
}
let byte_len: u64 = le_u16(buf, hdr_off) as u64;
if byte_len == 0 {
return Some(Str::new());
}
if (byte_len & 1) != 0 {
return None;
}
let ptr: u64 = le_u64(buf, hdr_off + WIN_USTR_BUF);
let rel: u64 = win_rel_span(ptr, byte_len, base_addr, buf.len() as u64)?;
Some(windows_utf16le_lossy(&buf[rel as usize..(rel + byte_len) as usize]))
}

/// Converts a Win32 `FILETIME` (100 ns ticks since 1601-01-01 UTC) to a `StartTime`, falling back
/// to `boot_unix` when `ticks == 0`.
pub fn windows_start_from_filetime(ticks: u64, boot_unix: i64) -> StartTime {
if ticks == 0 {
return StartTime { secs: boot_unix, usec: 0 };
}
let lo: u32 = (ticks & 0xFFFF_FFFF) as u32;
let hi: u32 = (ticks >> 32) as u32;
// The runtime exposes std.sys.win_filetime_to_timespec only to its own tests.
let ticks = ((hi as u64) << 32) | lo as u64;
const EPOCH: u64 = 116_444_736_000_000_000;
let (secs, nsec) = if ticks == 0 {
(0i64, 0i64)
} else if ticks >= EPOCH {
let diff = ticks - EPOCH;
((diff / 10_000_000) as i64, ((diff % 10_000_000) * 100) as i64)
} else {
let diff = EPOCH - ticks;
let whole = diff / 10_000_000;
let rem = diff % 10_000_000;
if rem == 0 { (-(whole as i64), 0) }
else { (-((whole + 1) as i64), ((10_000_000 - rem) * 100) as i64) }
};
let usec: u32 = if nsec > 0 {
(nsec / 1000) as u32
} else {
0
};
StartTime { secs, usec: if usec < 1_000_000 {
usec
} else {
0
} }
}

/// Computes Unix boot time from `now_unix` and `GetTickCount64()` milliseconds without underflow.
pub fn windows_boot_unix(now_unix: i64, uptime_ms: u64) -> i64 {
let up_secs: u64 = uptime_ms / 1000;
if up_secs > i64::MAX as u64 {
return 0;
}
let up: i64 = up_secs as i64;
if now_unix <= up {
0
} else {
now_unix - up
}
}

/// Classifies a process's scheduling state from its trailing `SYSTEM_THREAD_INFORMATION` records.
/// Zero visible threads reports `Unknown` rather than `Zombie` because live Windows minimal and
/// VTL1 processes (such as `Secure System`) expose no normal-world threads.
pub fn windows_thread_state(pid: u32, threads: u32, thread_bytes: &[u8]) -> State {
if pid == WIN_IDLE_PID {
return State::Idle;
}
if threads == 0 {
return State::Unknown;
}
let avail: u64 = thread_bytes.len() as u64 / WIN_STI_SIZE;
let want: u64 = threads as u64;
let scan: u64 = if want < avail {
want
} else {
avail
};
if scan == 0 {
return State::Unknown;
}
let mut all_suspended: bool = scan == want;
let mut all_terminated: bool = scan == want;
for i in 0..scan {
let off: u64 = i * WIN_STI_SIZE;
let st: u32 = le_u32(thread_bytes, off + WIN_STI_THREAD_STATE);
let reason: u32 = le_u32(thread_bytes, off + WIN_STI_WAIT_REASON);
if st == WIN_THREAD_READY || st == WIN_THREAD_RUNNING || st == WIN_THREAD_STANDBY || st == WIN_THREAD_DEFERRED_READY {
return State::Running;
}
if !(st == WIN_THREAD_WAITING && reason == WIN_WAIT_SUSPENDED) {
all_suspended = false;
}
if st != WIN_THREAD_TERMINATED {
all_terminated = false;
}
}
if all_suspended {
State::Stopped
} else if all_terminated {
State::Dead
} else {
State::Sleeping
}
}

/// Decodes a `SystemProcessInformation` buffer originally filled at address `base_addr`.
/// Stops cleanly on a zero, short, or out-of-bounds `NextEntryOffset`. PID 0 (`System Idle
/// Process`) keeps `cpu_ns = 0` because its kernel time is idle time, not work, so `totals_of`
/// reflects real CPU usage.
pub fn windows_processes(buf: &[u8], base_addr: u64, boot_unix: i64) -> Vec<Proc> {
let mut out: Vec<Proc> = Vec::new();
let mut off: u64 = 0;
while off < buf.len() as u64 && buf.len() as u64 - off >= WIN_SPI_SIZE {
let next: u64 = le_u32(buf, off + WIN_SPI_NEXT) as u64;
let entry_end: u64 = if next == 0 {
buf.len() as u64
} else if next >= WIN_SPI_SIZE && next <= buf.len() as u64 - off {
off + next
} else {
break;
};
let raw_pid: u64 = le_u64(buf, off + WIN_SPI_PID);
if raw_pid <= u32::MAX as u64 {
let pid: u32 = raw_pid as u32;
let raw_ppid: u64 = le_u64(buf, off + WIN_SPI_PPID);
let ppid: u32 = if raw_ppid <= u32::MAX as u64 {
raw_ppid as u32
} else {
0
};
let threads: u32 = le_u32(buf, off + WIN_SPI_THREADS);
let create_ticks: u64 = le_u64(buf, off + WIN_SPI_CREATE_TIME);
let user_ticks: u64 = le_u64(buf, off + WIN_SPI_USER_TIME);
let kernel_ticks: u64 = le_u64(buf, off + WIN_SPI_KERNEL_TIME);
let ws: u64 = le_u64(buf, off + WIN_SPI_WORKING_SET);
let start: StartTime = windows_start_from_filetime(create_ticks, boot_unix);
let is_kernel: bool = pid == WIN_IDLE_PID || pid == WIN_SYSTEM_PID;
let raw_name: Str = windows_unicode_string(buf, off + WIN_SPI_IMAGE_NAME, base_addr).unwrap_or_default();
let name: &str = if !raw_name.is_empty() {
&raw_name
} else if pid == WIN_IDLE_PID {
"System Idle Process"
} else if pid == WIN_SYSTEM_PID {
"System"
} else {
""
};
let cpu_ns: u64 = if pid == WIN_IDLE_PID {
0
} else {
user_ticks.saturating_add(kernel_ticks).saturating_mul(100)
};
let state: State = windows_thread_state(pid, threads, &buf[(off + WIN_SPI_SIZE) as usize..entry_end as usize]);
let init_uid: u32 = if is_kernel {
0
} else {
WIN_UNKNOWN_UID
};
out.push(Proc { pid, ppid, uid: init_uid, ruid: init_uid, kind: if is_kernel {
Kind::Kernel
} else {
Kind::User
}, state, threads, cpu_ns, rss_bytes: if pid == WIN_IDLE_PID {
0
} else {
ws
}, start_unix: start.secs, start_usec: start.usec, name: rt::owned(&name), args: Vec::new(), user: Some(if is_kernel {
Str::lit("SYSTEM")
} else {
Str::lit("-")
}) });
}
if next == 0 {
break;
}
off = entry_end;
}
out
}

/// Splits a Windows command line into `argv` tokens following UCRT `parse_command_line` rules:
/// `argv[0]` toggles quotes on `"` without backslash escaping; later arguments treat `2n` / `2n+1`
/// backslashes before `"` as `n` backslashes plus quote toggle or literal `"`, and `""` inside
/// quotes as one literal `"`. Leading spaces and tabs are skipped; an empty line returns `[]`.
pub fn windows_cmdline(line: &str) -> Vec<Str> {
let b = line.as_bytes();
let n: u64 = b.len() as u64;
let mut pos: u64 = 0;
while pos < n && (b[pos as usize] == b' ' || b[pos as usize] == b'\t') {
pos += 1;
}
let mut out: Vec<Str> = Vec::new();
if pos >= n {
return out;
}
let mut tok: Bytes = Bytes::with_capacity(64);
let mut in_quotes: bool = false;
while pos < n {
let c: u8 = b[pos as usize];
if c == b'"' {
in_quotes = !in_quotes;
pos += 1;
continue;
}
if !in_quotes && (c == b' ' || c == b'\t') {
break;
}
rt::push_byte(&mut tok, c);
pos += 1;
}
out.push(rt::text::from_utf8_lossy(&tok));
while pos < n {
while pos < n && (b[pos as usize] == b' ' || b[pos as usize] == b'\t') {
pos += 1;
}
if pos >= n {
break;
}
tok.clear();
in_quotes = false;
while pos < n {
let mut slashes: u64 = 0;
while pos < n && b[pos as usize] == b'\\' {
slashes += 1;
pos += 1;
}
if pos < n && b[pos as usize] == b'"' {
for _ in 0..(slashes / 2) {
rt::push_byte(&mut tok, b'\\');
}
if (slashes & 1) == 1 {
rt::push_byte(&mut tok, b'"');
pos += 1;
} else if in_quotes && pos + 1 < n && b[(pos + 1) as usize] == b'"' {
rt::push_byte(&mut tok, b'"');
pos += 2;
} else {
in_quotes = !in_quotes;
pos += 1;
}
continue;
}
for _ in 0..slashes {
rt::push_byte(&mut tok, b'\\');
}
if pos >= n {
break;
}
let c: u8 = b[pos as usize];
if !in_quotes && (c == b' ' || c == b'\t') {
break;
}
rt::push_byte(&mut tok, c);
pos += 1;
}
out.push(rt::text::from_utf8_lossy(&tok));
}
out
}

/// Validates a `TOKEN_USER` buffer originally filled at `base_addr` and returns `(rel_off, len)`
/// for its embedded binary `SID`.
pub(crate) fn win_token_user_sid_span(buf: &[u8], base_addr: u64) -> Option<(u64, u64)> {
if (buf.len() as u64) < WIN_TOKEN_USER_HDR + WIN_SID_MIN_BYTES {
return None;
}
let sid_ptr: u64 = le_u64(buf, 0);
let rel: u64 = win_rel_span(sid_ptr, WIN_SID_MIN_BYTES, base_addr, buf.len() as u64)?;
if rel < WIN_TOKEN_USER_HDR {
return None;
}
let rev: u8 = buf[rel as usize];
let subs: u64 = buf[(rel + 1) as usize] as u64;
if rev != 1 || subs > WIN_SID_MAX_SUBS {
return None;
}
let sid_len: u64 = WIN_SID_MIN_BYTES + subs * 4;
if sid_len > buf.len() as u64 - rel {
return None;
}
Some((rel, sid_len))
}

pub(crate) fn win_sid_authority(sid: &[u8]) -> u64 {
let mut auth: u64 = 0;
for i in 2..8u64 {
auth = (auth << 8) | sid[i as usize] as u64;
}
auth
}

pub(crate) fn win_sid_valid(sid: &[u8]) -> bool {
if (sid.len() as u64) < WIN_SID_MIN_BYTES || sid[0] != 1 {
return false;
}
let subs: u64 = sid[1] as u64;
subs <= WIN_SID_MAX_SUBS && sid.len() as u64 >= WIN_SID_MIN_BYTES + subs * 4
}

/// Well-known NT Authority service account names (`S-1-5-18`, `S-1-5-19`, `S-1-5-20`).
pub fn windows_well_known_sid_name(sid: &[u8]) -> Option<Str> {
if !win_sid_valid(sid) || sid[1] != 1 || win_sid_authority(sid) != WIN_NT_AUTHORITY {
return None;
}
let rid: u32 = le_u32(sid, WIN_SID_MIN_BYTES);
if rid == WIN_LOCAL_SYSTEM_RID {
Some(Str::lit("SYSTEM"))
} else if rid == WIN_LOCAL_SERVICE_RID {
Some(Str::lit("LOCAL SERVICE"))
} else if rid == WIN_NETWORK_SERVICE_RID {
Some(Str::lit("NETWORK SERVICE"))
} else {
None
}
}

/// Maps a binary `SID` to a display `uid`: `0` for `S-1-5-18` (`SYSTEM`, matching `root` styling),
/// `std.u32.MAX` for invalid/empty SIDs or non-`SYSTEM` SIDs whose trailing RID is `0`, and
/// otherwise its (non-unique) trailing sub-authority (RID).
pub fn windows_sid_uid(sid: &[u8]) -> u32 {
if !win_sid_valid(sid) {
return WIN_UNKNOWN_UID;
}
let subs: u64 = sid[1] as u64;
if subs == 0 {
return WIN_UNKNOWN_UID;
}
let rid: u32 = le_u32(sid, WIN_SID_MIN_BYTES + (subs - 1) * 4);
if subs == 1 && win_sid_authority(sid) == WIN_NT_AUTHORITY && rid == WIN_LOCAL_SYSTEM_RID {
return 0;
}
if rid == 0 {
WIN_UNKNOWN_UID
} else {
rid
}
}

/// Formats a binary `SID` as canonical `S-1-<authority>-<sub...>` text (empty if invalid).
pub fn windows_sid_key(sid: &[u8]) -> Str {
if !win_sid_valid(sid) {
return Str::new();
}
let auth: u64 = win_sid_authority(sid);
let mut out: Str = Str::lit("S-1-");
if auth >= 0x1_0000_0000 {
out.push_str("0x");
rt::text::push_hex_u64(&mut out, auth, 1);
} else {
rt::text::push_u64(&mut out, auth);
}
let subs: u64 = sid[1] as u64;
for i in 0..subs {
out.push_str("-");
rt::text::push_u64(&mut out, le_u32(sid, WIN_SID_MIN_BYTES + i * 4) as u64);
}
out
}

/// Whether `sig` maps honestly to a Windows process action (`TERM` and `KILL` terminate via
/// `TerminateProcess`; `INT`, `HUP`, `STOP` and `CONT` are refused so they never kill a process).
pub fn windows_signal_supported(sig: Signal) -> bool {
matches!(sig, Signal::Term | Signal::Kill)
}

/// Sends `sig` to `pid` on Windows, refusing signals Windows cannot deliver without terminating.
pub fn windows_signal(pid: u32, sig: Signal) -> Result<(), Errno> {
if !windows_signal_supported(sig) {
return Err(Errno { code: libc::ENOTSUP });
}
rt::sys::process::kill(pid as u64, sig.number())
}

// Live Win32 / NT queries (every function calling `WindowsProcSys` guards `std.os.target()` directly)
pub(crate) fn win_nt_api() -> Option<WinNtApi> {
{
None
}
}

pub(crate) fn win_sec_api() -> Option<WinSecApi> {
{
None
}
}

pub(crate) fn win_sec_release(api: Option<WinSecApi>) {
{
return
}
}

pub(crate) fn win_copy_raw(src: u64, len: u64, dst: &mut Bytes) -> bool {
{
false
}
}

#[derive(Debug)]
pub(crate) enum WinSnapAttempt {
Done { bytes: Bytes, base: u64 },
Grow(u64),
}

pub(crate) fn win_nt_snapshot_once(heap: u64, qsi: u64, cap: u64) -> Result<WinSnapAttempt, Errno> {
{
Err(Errno { code: libc::ENOSYS })
}
}

/// Decodes `SYSTEM_TIMEOFDAY_INFORMATION.BootTime` (offset 0, signed 100 ns `FILETIME` ticks since
/// 1601-01-01 UTC) to a positive Unix second, rejecting short, zero, negative, or pre-1970 values.
pub(crate) fn win_boot_unix_from_stodi(buf: &[u8]) -> Option<i64> {
if buf.len() < 8 {
return None;
}
let ticks: u64 = le_u64(buf, 0);
if ticks == 0 || ticks > i64::MAX as u64 {
return None;
}
let secs: i64 = windows_start_from_filetime(ticks, 0).secs;
if secs > 0 {
Some(secs)
} else {
None
}
}

/// Queries the kernel's fixed `BootTime` via `SystemTimeOfDayInformation` so `boot_unix` does not
/// jitter by 1 s when `wall()` and `GetTickCount64()` cross whole-second boundaries out of phase.
pub(crate) fn win_query_boot_unix(heap: u64, qsi: u64) -> Option<i64> {
{
None
}
}

/// Reads `SystemProcessInformation` into an owned `Bytes` copy alongside its original base address
/// so `UNICODE_STRING.Buffer` pointers can be validated and decoded purely.
pub(crate) fn win_nt_snapshot(heap: u64, qsi: u64) -> Result<(Bytes, u64), Errno> {
{
Err(Errno { code: libc::ENOSYS })
}
}

pub(crate) fn ensure_u16_len(buf: &mut Vec<u16>, want: u64) {
if buf.len() as u64 >= want {
return;
}
{ let spare__ = want - buf.len() as u64; buf_reserve(buf, spare__) };
while (buf.len() as u64) < want {
buf.push(0);
}
}

pub(crate) fn win_query_image_path(handle: u64, buf: &mut Vec<u16>) -> Option<Str> {
{
None
}
}

pub(crate) fn win_query_cmdline(handle: u64, qip: u64, cmd_raw: u64, hdr_buf: &mut Bytes, text_buf: &mut Bytes) -> Vec<Str> {
{
Vec::new()
}
}

pub(crate) fn win_lookup_sid_name(lookup_fp: u64, sid_ptr: u64, name_buf: &mut Vec<u16>, dom_buf: &mut Vec<u16>) -> Option<Str> {
{
None
}
}

pub(crate) fn win_process_owner(handle: u64, sec: WinSecApi, tok_raw: u64, tok_buf: &mut Bytes, name_buf: &mut Vec<u16>, dom_buf: &mut Vec<u16>, sid_names: &mut Map<Str, Str>) -> Option<(u32, Str)> {
{
None
}
}

pub(crate) fn win_enrich_procs(procs: &mut Vec<Proc>, heap: u64, qip: u64, sec: Option<WinSecApi>) {
{
return
}
}

/// One reading of every process on a Windows host. Protected processes still report CPU, working
/// set, thread count, state and start time from `SystemProcessInformation`; only command lines and
/// account names fall back gracefully when `OpenProcess` or `OpenProcessToken` is denied.
pub fn windows_reading(taken_ns: u64, now_unix: i64) -> Result<Reading, IoError> {
{
Err(rt::sys::io_of(libc::ENOSYS, "process table"))
}
}

/// Well-known Windows service accounts, keyed by `uid`. `windows_reading` populates `Proc.user`
/// directly from each process's full SID so distinct SIDs sharing a RID never collide and startup
/// avoids an unused `advapi32.dll` lookup.
pub fn windows_users() -> Map<u64, Str> {
let mut m: Map<u64, Str> = rt::Map::new();
m.insert(0, Str::lit("SYSTEM"));
m.insert(WIN_LOCAL_SERVICE_RID as u64, Str::lit("LOCAL SERVICE"));
m.insert(WIN_NETWORK_SERVICE_RID as u64, Str::lit("NETWORK SERVICE"));
m
}

/// `pid`'s executable path on Windows; `cwd`, open files and listening sockets are left unset.
pub fn windows_detail(pid: u32) -> Detail {
{
Detail { cwd: None, exe: None, fds: None, listening: Vec::new(), files: Vec::new() }
}
}

/// `pid`'s creation time (matching `Proc.start()`), read fresh via `GetProcessTimes`, falling back
/// to `SystemProcessInformation` on `ERROR_ACCESS_DENIED` so a live protected process is not
/// misreported as exited before `signal` returns `EPERM`.
pub fn windows_start_time(pid: u32) -> Option<StartTime> {
{
None
}
}
