//! `apps/bbench/exec_win.blood`.
use crate::*;

pub(crate) const WIN_INVALID_HANDLE: u64 = 0xffff_ffff_ffff_ffff;

pub(crate) const WIN_INFINITE: u32 = 0xffff_ffff;

pub(crate) const WIN_WAIT_FAILED: u32 = 0xffff_ffff;

pub(crate) const WIN_RESUME_FAILED: u32 = 0xffff_ffff;

pub(crate) const WIN_MAX_CMDLINE_U16: u64 = 32767;

pub(crate) const WIN_GENERIC_READ: u32 = 0x8000_0000;

pub(crate) const WIN_GENERIC_WRITE: u32 = 0x4000_0000;

pub(crate) const WIN_FILE_SHARE_ALL: u32 = 7;

pub(crate) const WIN_OPEN_EXISTING: u32 = 3;

pub(crate) const WIN_FILE_ATTRIBUTE_NORMAL: u32 = 0x80;

pub(crate) const WIN_HANDLE_FLAG_INHERIT: u32 = 1;

pub(crate) const WIN_STARTF_USESTDHANDLES: u32 = 0x0000_0100;

pub(crate) const WIN_CREATE_SUSPENDED: u32 = 0x0000_0004;

pub(crate) const WIN_CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;

pub(crate) const WIN_CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) const WIN_JOB_BASIC_ACCOUNTING_INFO_CLASS: u32 = 1;

pub(crate) const WIN_JOB_EXTENDED_LIMIT_INFO_CLASS: u32 = 9;

pub(crate) const WIN_JOB_LIMIT_KILL_ON_CLOSE: u64 = 0x2000;

pub(crate) const WIN_ERROR_FILE_NOT_FOUND: u32 = 2;

pub(crate) const WIN_ERROR_PATH_NOT_FOUND: u32 = 3;

pub(crate) const WIN_ERROR_ACCESS_DENIED: u32 = 5;

pub(crate) const WIN_ERROR_BROKEN_PIPE: u32 = 109;

pub(crate) const WIN_ERROR_BAD_EXE_FORMAT: u32 = 193;

pub(crate) const WIN_ERROR_DIRECTORY: u32 = 267;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinFileTime {
pub(crate) low: u32,
pub(crate) high: u32,
}

/// Win64 `PROCESS_MEMORY_COUNTERS` (72 bytes, `cb = 72`).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinProcessMemoryCounters {
pub(crate) cb: u32,
pub(crate) page_fault_count: u32,
pub(crate) peak_working_set_size: u64,
pub(crate) working_set_size: u64,
pub(crate) quota_peak_paged_pool_usage: u64,
pub(crate) quota_paged_pool_usage: u64,
pub(crate) quota_peak_non_paged_pool_usage: u64,
pub(crate) quota_non_paged_pool_usage: u64,
pub(crate) pagefile_usage: u64,
pub(crate) peak_pagefile_usage: u64,
}

/// Win64 `SYSTEM_INFO` (48 bytes).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinSystemInfo {
pub(crate) processor_arch: u16,
pub(crate) reserved: u16,
pub(crate) page_size: u32,
pub(crate) min_app_addr: u64,
pub(crate) max_app_addr: u64,
pub(crate) active_processor_mask: u64,
pub(crate) number_of_processors: u32,
pub(crate) processor_type: u32,
pub(crate) allocation_granularity: u32,
pub(crate) processor_level: u16,
pub(crate) processor_revision: u16,
}

/// Win64 `SECURITY_ATTRIBUTES` (24 bytes).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinSecurityAttributes {
pub(crate) length: u32,
pub(crate) pad0: u32,
pub(crate) security_descriptor: u64,
pub(crate) inherit_handle: i32,
pub(crate) pad1: u32,
}

/// Win64 `STARTUPINFOW` (104 bytes, `cb = 104`).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinStartupInfoW {
pub(crate) cb: u32,
pub(crate) pad0: u32,
pub(crate) lp_reserved: u64,
pub(crate) lp_desktop: u64,
pub(crate) lp_title: u64,
pub(crate) dw_x: u32,
pub(crate) dw_y: u32,
pub(crate) dw_x_size: u32,
pub(crate) dw_y_size: u32,
pub(crate) dw_x_count_chars: u32,
pub(crate) dw_y_count_chars: u32,
pub(crate) dw_fill_attribute: u32,
pub(crate) dw_flags: u32,
pub(crate) w_show_window: u16,
pub(crate) cb_reserved2: u16,
pub(crate) pad1: u32,
pub(crate) lp_reserved2: u64,
pub(crate) h_std_input: u64,
pub(crate) h_std_output: u64,
pub(crate) h_std_error: u64,
}

/// Win64 `PROCESS_INFORMATION` (24 bytes).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinProcessInformation {
pub(crate) h_process: u64,
pub(crate) h_thread: u64,
pub(crate) dw_process_id: u32,
pub(crate) dw_thread_id: u32,
}

/// Win64 `JOBOBJECT_BASIC_ACCOUNTING_INFORMATION` (48 bytes): tree-wide CPU times and page faults
/// across all processes (active and exited) inside the job object.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinJobBasicAccountingInfo {
pub(crate) total_user_time: i64,
pub(crate) total_kernel_time: i64,
pub(crate) this_period_user_time: i64,
pub(crate) this_period_kernel_time: i64,
pub(crate) total_page_fault_count: u32,
pub(crate) total_processes: u32,
pub(crate) active_processes: u32,
pub(crate) total_terminated_processes: u32,
}

/// Win64 `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` (144 bytes): `LimitFlags` sits in low 32 bits of
/// `words[2]`, `PeakProcessMemoryUsed` at `words[16]`, and `PeakJobMemoryUsed` at `words[17]`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinJobExtendedLimitInfo {
pub(crate) words: [u64; 18],
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinHandleOut {
pub(crate) value: u64,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinU32Out {
pub(crate) value: u32,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct WinReadBuf {
pub(crate) bytes: [u8; 65536],
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WinOpenMode {
Read,
Write,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WinRunError {
Prepare(Str),
Pipe(u32),
OpenStdin(u32),
OpenOut(u32),
Job(u32),
Spawn(u32),
Start(Str),
Read(u32),
Wait(u32),
}
rt::shown_piece!(WinRunError);
impl std::fmt::Display for WinRunError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
WinRunError::Prepare(v0) => write!(f, "WinRunError.Prepare {{ message: {} }}", v0),
WinRunError::Pipe(v0) => write!(f, "WinRunError.Pipe {{ code: {} }}", v0),
WinRunError::OpenStdin(v0) => write!(f, "WinRunError.OpenStdin {{ code: {} }}", v0),
WinRunError::OpenOut(v0) => write!(f, "WinRunError.OpenOut {{ code: {} }}", v0),
WinRunError::Job(v0) => write!(f, "WinRunError.Job {{ code: {} }}", v0),
WinRunError::Spawn(v0) => write!(f, "WinRunError.Spawn {{ code: {} }}", v0),
WinRunError::Start(v0) => write!(f, "WinRunError.Start {{ message: {} }}", v0),
WinRunError::Read(v0) => write!(f, "WinRunError.Read {{ code: {} }}", v0),
WinRunError::Wait(v0) => write!(f, "WinRunError.Wait {{ code: {} }}", v0),
}
}
}

/// Non-null Win32 handle/pointer crossing `BenchWaitSys` as LLVM `ptr`, matching
/// `std.rt.WinKernelSys` and `C_RT_SIGS` so single-shard (`k = 1`) builds never hit
/// `conflicting shard record` on `@ReadFile` or `@TerminateProcess`.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub(crate) struct BenchWinPtr {
pub(crate) addr: u64,
}

/// Wraps a raw Win32 handle or pointer into a nullable [[BenchWinPtr]] (`0` -> `None` / `NULL`).
pub(crate) fn bench_win_opt_ptr(addr: u64) -> Option<BenchWinPtr> {
if addr == 0 {
None
} else {
Some(BenchWinPtr { addr })
}
}

/// Linux `cpu_set_t` buffer (128 bytes = 1024 CPU bits, matching glibc `CPU_SETSIZE`).
#[derive(Debug, PartialEq, Eq)]
#[repr(C)]
pub struct LinuxCpuSet {
pub bits: [u64; 16],
}

/// Linux `cpu_set_t` byte length (`CPU_SETSIZE / 8 = 128`).
pub(crate) const LINUX_CPU_SET_BYTES: u64 = 128;

#[derive(Clone, Copy, Debug)]
pub(crate) enum AffinityOp {
Get,
Set,
}

/// Queries the running Linux CPU architecture via `uname(2)`, returning `None` on unsupported
/// architectures instead of falling back to `x86_64`.
pub(crate) fn linux_affinity_arch() -> Option<CpuArch> {
if !cfg!(target_os = "linux") {
return None;
}
let mut uts: UtsName = UtsName { bytes: [0u8; 1536] };
let rc: i32 = rt::host::os::uname_sys::uname(&mut uts);
if rc != 0 {
return None;
}
rt::os::uts_arch(uts)
}

/// Linux syscall number for `sched_getaffinity` / `sched_setaffinity` on a supported CPU arch.
pub(crate) fn linux_sched_affinity_nr_for(arch: Option<CpuArch>, op: AffinityOp) -> Option<i64> {
match arch {
Some(CpuArch::X86_64) => Some(match op {
AffinityOp::Get => 204,
AffinityOp::Set => 203,
}),
Some(CpuArch::Aarch64) => Some(match op {
AffinityOp::Get => 123,
AffinityOp::Set => 122,
}),
None => None,
}
}

/// Bounded wrapper around Linux `sched_getaffinity(pid, 128, &mask)`.
/// Hardcodes `cpusetsize = 128` (matching `LinuxCpuSet`), zeroes `mask.bits` prior to the raw
/// syscall, rejects `pid` outside `0..=2_147_483_647` (`EINVAL`; `0` means calling thread), and
/// returns `Err(ENOSYS)` on non-Linux hosts or unsupported architectures.
pub(crate) fn linux_sched_getaffinity_128(pid: i64, mask: &mut LinuxCpuSet) -> Result<(), i32> {
if pid < 0 || pid > 2_147_483_647 {
return Err(libc::EINVAL);
}
*mask = LinuxCpuSet { bits: [0u64; 16] };
if cfg!(target_os = "linux") {
let Some(nr) = linux_sched_affinity_nr_for(linux_affinity_arch(), AffinityOp::Get) else {
return Err(libc::ENOSYS);
};
match 'try_1: {
let _ = match crate::bench_wait_sys::linux_sched_affinity_sys(nr, pid, LINUX_CPU_SET_BYTES, mask) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
} else {
Err(libc::ENOSYS)
}
}

/// Bounded wrapper around Linux `sched_setaffinity(pid, 128, &mask)`.
/// Hardcodes `cpusetsize = 128` (matching `LinuxCpuSet`), rejects `pid` outside `0..=2_147_483_647`
/// (`EINVAL`; `0` means calling thread), and returns `Err(ENOSYS)` on non-Linux hosts or unsupported
/// architectures.
pub(crate) fn linux_sched_setaffinity_128(pid: i64, mask: &mut LinuxCpuSet) -> Result<(), i32> {
if pid < 0 || pid > 2_147_483_647 {
return Err(libc::EINVAL);
}
if cfg!(target_os = "linux") {
let Some(nr) = linux_sched_affinity_nr_for(linux_affinity_arch(), AffinityOp::Set) else {
return Err(libc::ENOSYS);
};
match 'try_2: {
let _ = match crate::bench_wait_sys::linux_sched_affinity_sys(nr, pid, LINUX_CPU_SET_BYTES, mask) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
} else {
Err(libc::ENOSYS)
}
}

/// Converts a Windows `FILETIME` duration (100-nanosecond ticks) to nanoseconds without overflow.
pub(crate) fn win_filetime_to_ns(ft: WinFileTime) -> u64 {
let ticks: u64 = ft.low as u64 | ((ft.high as u64) << 32);
if ticks > u64::MAX / 100 {
u64::MAX
} else {
ticks * 100
}
}

/// Converts a signed Win32 `LARGE_INTEGER` 100-nanosecond tick count (from `JOBOBJECT_BASIC_ACCOUNTING_INFORMATION`) to nanoseconds.
pub(crate) fn win_ticks_i64_to_ns(ticks: i64) -> u64 {
if ticks <= 0 {
return 0;
}
let t: u64 = ticks as u64;
if t > u64::MAX / 100 {
u64::MAX
} else {
t * 100
}
}

pub(crate) fn win_is_cmd_shell(program: &str) -> bool {
let base: Str = basename_of_for(program, 2);
base.eq_ignore_ascii_case("cmd") || base.eq_ignore_ascii_case("cmd.exe")
}

/// Quotes one argument according to Windows `CommandLineToArgvW` / MSVCRT parsing rules.
pub(crate) fn win_quote_arg(arg: &str) -> Str {
rt::sys::win_quote_arg(arg)
}

/// Formats `argv` into a single Win32 `CreateProcessW` command line, translating `cmd` / `cmd.exe`
/// shell mode to `/d /s /c "<raw>"` (without MSVCRT `\"` escaping) while quoting direct args.
pub(crate) fn win_build_cmdline_for(argv: &Vec<Str>, raw_cmd: &str, shell: &ShellMode) -> Str {
if let ShellMode::Shell(program) = shell && win_is_cmd_shell(program) {
let qprog: Str = win_quote_arg(program);
return rt::text(&[&qprog, &" /d /s /c \"", &raw_cmd, &"\""]);
}
let mut out: Str = Str::new();
for i in 0..argv.len() as u64 {
if i > 0 {
out.push_str(" ");
}
out.push_str(&win_quote_arg(&argv[i as usize]));
}
out
}

/// Validates that `cmdline`'s UTF-16 representation (including trailing NUL) fits inside
/// `CreateProcessW`'s 32,767 code-unit ceiling.
pub(crate) fn win_encode_cmdline_u16(cmdline: &str) -> Result<Vec<u16>, Str> {
let units: Vec<u16> = rt::sys::utf8_to_utf16_nul(cmdline);
if units.len() as u64 > WIN_MAX_CMDLINE_U16 {
return Err(Str::lit("command line exceeds Windows CreateProcessW 32,767 UTF-16 limit"));
}
Ok(units)
}

pub(crate) fn win_u16_to_le_bytes(units: &Vec<u16>) -> Bytes {
let mut out: Bytes = Bytes::with_capacity((units.len() as u64 * 2) as usize);
for &u in units.iter() {
rt::push_byte(&mut out, (u & 0xff) as u8);
rt::push_byte(&mut out, ((u >> 8u16) & 0xff) as u8);
}
out
}

pub(crate) fn win_format_error(code: u32) -> Str {
if code == WIN_ERROR_FILE_NOT_FOUND {
Str::lit("file not found (Win32 error 2)")
} else if code == WIN_ERROR_PATH_NOT_FOUND {
Str::lit("path not found (Win32 error 3)")
} else if code == WIN_ERROR_ACCESS_DENIED {
Str::lit("access denied (Win32 error 5)")
} else if code == WIN_ERROR_BAD_EXE_FORMAT {
Str::lit("not a valid Win32 application (Win32 error 193)")
} else if code == WIN_ERROR_DIRECTORY {
Str::lit("invalid directory name (Win32 error 267)")
} else {
rt::text(&[&"Win32 error ", &code])
}
}

pub(crate) fn win_format_spawn_error(raw_cmd: &str, prog: &str, code: u32, shell: &ShellMode) -> Str {
let err_msg: Str = win_format_error(code);
if code == WIN_ERROR_FILE_NOT_FOUND && matches!(shell, ShellMode::Direct) && has_unquoted_shell_meta(raw_cmd) {
rt::text(&[&"failed to spawn '", &prog, &"' (", &err_msg, &") — hint: pass `--shell cmd.exe` to run shell pipelines or redirections"])
} else {
rt::text(&[&"failed to spawn '", &prog, &"': ", &err_msg])
}
}

pub(crate) fn win_security_attr_inherit() -> WinSecurityAttributes {
WinSecurityAttributes { length: 24, pad0: 0, security_descriptor: 0, inherit_handle: 1, pad1: 0 }
}

/// Allocates a heap copy of UTF-16 `units` on the Windows process heap for arbitrary-length Win32
/// API strings (`lpApplicationName`, `lpCommandLine`, `lpEnvironment`, `lpCurrentDirectory`).
pub(crate) fn win_alloc_u16(units: &Vec<u16>) -> Result<u64, Str> {
{
Err(Str::lit("win_alloc_u16 called on non-Windows target"))
}
}

pub(crate) fn win_free_buf(ptr: u64) {
{
return
}
}

/// Resolves `prog` explicitly for `CreateProcessW`'s `lpApplicationName` against `cwd` and
/// absolute `PATH` entries (never searching CWD for bare names and rejecting `.bat`/`.cmd` scripts).
pub(crate) fn win_resolve_application_name(prog: &str, raw_cmd: &str, cwd: &Option<Str>, path_env: &str, shell: &ShellMode) -> Result<Str, Str> {
if is_win_batch_ext(prog) {
return Err(rt::text(&[&"refusing implicit batch script execution for '", &prog, &"' — pass `--shell cmd.exe` instead"]));
}
let Some(resolved) = resolve_program_path_for(prog, cwd, path_env, 2) else {
return Err(win_format_spawn_error(raw_cmd, prog, WIN_ERROR_FILE_NOT_FOUND, shell));
};
if is_win_batch_ext(&resolved) {
return Err(rt::text(&[&"refusing implicit batch script execution for '", &resolved, &"' — pass `--shell cmd.exe` instead"]));
}
Ok(resolved)
}

pub(crate) fn win_zero_startup_info(h_in: u64, h_out: u64, h_err: u64) -> WinStartupInfoW {
WinStartupInfoW { cb: 104, pad0: 0, lp_reserved: 0, lp_desktop: 0, lp_title: 0, dw_x: 0, dw_y: 0, dw_x_size: 0, dw_y_size: 0, dw_x_count_chars: 0, dw_y_count_chars: 0, dw_fill_attribute: 0, dw_flags: WIN_STARTF_USESTDHANDLES, w_show_window: 0, cb_reserved2: 0, pad1: 0, lp_reserved2: 0, h_std_input: h_in, h_std_output: h_out, h_std_error: h_err }
}

pub(crate) fn win_zero_proc_info() -> WinProcessInformation {
WinProcessInformation { h_process: 0, h_thread: 0, dw_process_id: 0, dw_thread_id: 0 }
}

pub(crate) fn win_zero_job_accounting() -> WinJobBasicAccountingInfo {
WinJobBasicAccountingInfo { total_user_time: 0, total_kernel_time: 0, this_period_user_time: 0, this_period_kernel_time: 0, total_page_fault_count: 0, total_processes: 0, active_processes: 0, total_terminated_processes: 0 }
}

pub(crate) fn win_zero_mem_counters() -> WinProcessMemoryCounters {
WinProcessMemoryCounters { cb: 72, page_fault_count: 0, peak_working_set_size: 0, working_set_size: 0, quota_peak_paged_pool_usage: 0, quota_paged_pool_usage: 0, quota_peak_non_paged_pool_usage: 0, quota_non_paged_pool_usage: 0, pagefile_usage: 0, peak_pagefile_usage: 0 }
}

pub(crate) fn win_zero_system_info() -> WinSystemInfo {
WinSystemInfo { processor_arch: 0, reserved: 0, page_size: 0, min_app_addr: 0, max_app_addr: 0, active_processor_mask: 0, number_of_processors: 0, processor_type: 0, allocation_granularity: 0, processor_level: 0, processor_revision: 0 }
}

pub(crate) fn win_close_valid(h: u64) {
{
return
}
}

pub(crate) fn win_open_inheritable(path: &str, mode: WinOpenMode) -> Result<u64, u32> {
{
Err(0)
}
}

pub(crate) fn win_create_kill_job() -> Result<u64, u32> {
{
Err(0)
}
}

/// Assigns a `CREATE_SUSPENDED` child to `job` and resumes its primary thread. On any failure,
/// terminates the suspended process immediately and returns an error so no child can leak or hang.
pub(crate) fn win_attach_and_resume(job: u64, pi: WinProcessInformation, label: &str) -> Result<(), Str> {
{
Err(Str::lit("win_attach_and_resume called on non-Windows target"))
}
}

/// Narrow platform-neutral probe surface for Windows child/job accounting so `win_collect_usage_with`
/// can be tested with a stub layer on Unix without changing the live `BenchWaitSys` boundary.
pub trait WinUsageSys: Send + Sync {
fn get_exit_code_process(&self, h: u64, code: &mut WinU32Out) -> i32 {
rt::service::undefined("WinUsageSys.get_exit_code_process")
}
fn query_job_accounting(&self, job: u64, info_class: u32, info: &mut WinJobBasicAccountingInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
rt::service::undefined("WinUsageSys.query_job_accounting")
}
fn query_job_extended(&self, job: u64, info_class: u32, info: &mut WinJobExtendedLimitInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
rt::service::undefined("WinUsageSys.query_job_extended")
}
fn get_process_times(&self, h: u64, creation: &mut WinFileTime, exit_ft: &mut WinFileTime, kernel: &mut WinFileTime, user: &mut WinFileTime) -> i32 {
rt::service::undefined("WinUsageSys.get_process_times")
}
fn get_process_memory_info(&self, h: u64, counters: &mut WinProcessMemoryCounters, cb: u32) -> i32 {
rt::service::undefined("WinUsageSys.get_process_memory_info")
}
}
pub static WIN_USAGE_SYS: rt::service::Service<dyn WinUsageSys> = rt::service::Service::new();
pub mod win_usage_sys {
use super::*;
pub fn get_exit_code_process(h: u64, code: &mut WinU32Out) -> i32 {
match WIN_USAGE_SYS.active() {
Some(layer) => layer.get_exit_code_process(h, code),
None => WIN_USAGE_SYS.required("WinUsageSys").get_exit_code_process(h, code),
}
}
pub fn query_job_accounting(job: u64, info_class: u32, info: &mut WinJobBasicAccountingInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
match WIN_USAGE_SYS.active() {
Some(layer) => layer.query_job_accounting(job, info_class, info, info_len, ret_len),
None => WIN_USAGE_SYS.required("WinUsageSys").query_job_accounting(job, info_class, info, info_len, ret_len),
}
}
pub fn query_job_extended(job: u64, info_class: u32, info: &mut WinJobExtendedLimitInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
match WIN_USAGE_SYS.active() {
Some(layer) => layer.query_job_extended(job, info_class, info, info_len, ret_len),
None => WIN_USAGE_SYS.required("WinUsageSys").query_job_extended(job, info_class, info, info_len, ret_len),
}
}
pub fn get_process_times(h: u64, creation: &mut WinFileTime, exit_ft: &mut WinFileTime, kernel: &mut WinFileTime, user: &mut WinFileTime) -> i32 {
match WIN_USAGE_SYS.active() {
Some(layer) => layer.get_process_times(h, creation, exit_ft, kernel, user),
None => WIN_USAGE_SYS.required("WinUsageSys").get_process_times(h, creation, exit_ft, kernel, user),
}
}
pub fn get_process_memory_info(h: u64, counters: &mut WinProcessMemoryCounters, cb: u32) -> i32 {
match WIN_USAGE_SYS.active() {
Some(layer) => layer.get_process_memory_info(h, counters, cb),
None => WIN_USAGE_SYS.required("WinUsageSys").get_process_memory_info(h, counters, cb),
}
}
}

pub struct WinUsageLive;
impl WinUsageLive {
pub fn provide() -> rt::service::Provided {
WIN_USAGE_SYS.provide_fixed(&(&Self as &dyn WinUsageSys))
}
}
impl WinUsageSys for WinUsageLive {
fn get_exit_code_process(&self, h: u64, code: &mut WinU32Out) -> i32 {
{
0
}
}
fn query_job_accounting(&self, job: u64, info_class: u32, info: &mut WinJobBasicAccountingInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
{
0
}
}
fn query_job_extended(&self, job: u64, info_class: u32, info: &mut WinJobExtendedLimitInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
{
0
}
}
fn get_process_times(&self, h: u64, creation: &mut WinFileTime, exit_ft: &mut WinFileTime, kernel: &mut WinFileTime, user: &mut WinFileTime) -> i32 {
{
0
}
}
fn get_process_memory_info(&self, h: u64, counters: &mut WinProcessMemoryCounters, cb: u32) -> i32 {
{
0
}
}
}

/// Collects tree-wide CPU times, total page faults, and peak job memory from `job` via
/// `QueryInformationJobObject` (classes `1` and `9`, matching Unix `wait4` `RUSAGE_BOTH`),
/// falling back gracefully to direct-process queries, then `0` for times and RSS or `None` for
/// page faults, if a counter fails.
pub(crate) fn win_collect_usage(job: u64, h_proc: u64) -> ReapedUsage {
{
empty_reaped_usage()
}
}

pub(crate) fn win_collect_usage_with(job: u64, h_proc: u64) -> ReapedUsage {
let mut exit_out: WinU32Out = WinU32Out { value: 0 };
let exit_code: i32 = if win_usage_sys::get_exit_code_process(h_proc, &mut exit_out) != 0 {
exit_out.value as i32
} else {
-1
};
let mut acct: WinJobBasicAccountingInfo = win_zero_job_accounting();
let mut acct_ret: WinU32Out = WinU32Out { value: 0 };
let acct_ok: bool = job != 0 && win_usage_sys::query_job_accounting(job, WIN_JOB_BASIC_ACCOUNTING_INFO_CLASS, &mut acct, 48, &mut acct_ret) != 0;
let mut ext: WinJobExtendedLimitInfo = WinJobExtendedLimitInfo { words: [0u64; 18] };
let mut ext_ret: WinU32Out = WinU32Out { value: 0 };
let ext_ok: bool = job != 0 && win_usage_sys::query_job_extended(job, WIN_JOB_EXTENDED_LIMIT_INFO_CLASS, &mut ext, 144, &mut ext_ret) != 0;
let (user_ns, sys_ns): (u64, u64) = if acct_ok {
(win_ticks_i64_to_ns(acct.total_user_time), win_ticks_i64_to_ns(acct.total_kernel_time))
} else {
let mut creation_ft: WinFileTime = WinFileTime { low: 0, high: 0 };
let mut exit_ft: WinFileTime = WinFileTime { low: 0, high: 0 };
let mut kernel_ft: WinFileTime = WinFileTime { low: 0, high: 0 };
let mut user_ft: WinFileTime = WinFileTime { low: 0, high: 0 };
if win_usage_sys::get_process_times(h_proc, &mut creation_ft, &mut exit_ft, &mut kernel_ft, &mut user_ft) != 0 {
(win_filetime_to_ns(user_ft), win_filetime_to_ns(kernel_ft))
} else {
(0, 0)
}
};
let mut peak_rss_bytes: u64 = if ext_ok {
if ext.words[17] > 0 {
ext.words[17]
} else {
ext.words[16]
}
} else {
0
};
let mut page_faults: Option<u64> = if acct_ok {
Some(acct.total_page_fault_count as u64)
} else {
None
};
if peak_rss_bytes == 0 || !acct_ok {
let mut mem: WinProcessMemoryCounters = win_zero_mem_counters();
if win_usage_sys::get_process_memory_info(h_proc, &mut mem, 72) != 0 {
if peak_rss_bytes == 0 {
peak_rss_bytes = mem.peak_working_set_size;
}
if !acct_ok {
page_faults = Some(mem.page_fault_count as u64);
}
}
}
win_reaped_usage(exit_code, peak_rss_bytes, user_ns, sys_ns, page_faults)
}

/// Windows job and process accounting count every page fault (soft and hard) in one total and
/// expose no per-process context-switch counts, so the minor/major split and both switch counts
/// stay `None` rather than a misleading `0` or a total relabelled as minor faults.
pub(crate) fn win_reaped_usage(exit_code: i32, peak_rss_bytes: u64, user_ns: u64, sys_ns: u64, page_faults: Option<u64>) -> ReapedUsage {
ReapedUsage { exit_code, peak_rss_bytes, user_ns, sys_ns, minor_faults: None, major_faults: None, voluntary_csw: None, involuntary_csw: None, page_faults }
}

pub(crate) fn win_detect_host_info() -> HostInfo {
let si: WinSystemInfo = win_zero_system_info();
let arch_name: &str = if si.processor_arch == 9 {
"x86_64"
} else if si.processor_arch == 12 {
"aarch64"
} else {
&(match rt::os::host_cpu() {
CpuArch::X86_64 => "x86_64",
CpuArch::Aarch64 => "aarch64",
})
};
let cores: u64 = if si.number_of_processors > 0 {
si.number_of_processors as u64
} else {
1
};
let cpu_raw: Str = Str::from(rt::sys::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default().trim_ascii());
let cpu: Str = if !cpu_raw.is_empty() {
cpu_raw
} else {
rt::text(&[&"Windows ", &arch_name])
};
HostInfo { os: Str::lit("Windows"), kernel: Str::lit("Win64"), arch: rt::owned(&arch_name), cpu, cores, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WinLaunchBufs {
pub(crate) app_ptr: u64,
pub(crate) cmd_ptr: u64,
pub(crate) cwd_ptr: u64,
pub(crate) env_ptr: u64,
}

pub(crate) fn win_free_launch_bufs(b: WinLaunchBufs) {
win_free_buf(b.app_ptr);
win_free_buf(b.cmd_ptr);
win_free_buf(b.cwd_ptr);
win_free_buf(b.env_ptr);
}

pub(crate) fn win_prepare_launch_bufs(argv: &Vec<Str>, raw_cmd: &str, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode) -> Result<WinLaunchBufs, Str> {
{
Err(Str::lit("win_prepare_launch_bufs called on non-Windows target"))
}
}

pub(crate) fn win_drain_pipe(pipe_r: u64, order: VerifyOrder, hash: ParityHash) -> (u64, [u8; 32], Option<u32>) {
{
(0, [0u8; 32], Some(0))
}
}

pub(crate) fn win_release_setup(bufs: WinLaunchBufs, h_in: u64, h_nul: u64, pipe_r: u64, pipe_w: u64) {
win_close_valid(h_in);
win_close_valid(h_nul);
win_close_valid(pipe_r);
win_close_valid(pipe_w);
win_free_launch_bufs(bufs);
}

/// Shared Windows child runner for hooks, timed invocations, and parity capture. When `timed` is
/// true with `StdoutMode.DevNull`, the timing bracket wraps strictly `CreateProcessW` +
/// `win_attach_and_resume` + `WaitForSingleObject`, keeping setup and handle cleanup outside.
pub(crate) fn win_run_child(argv: &Vec<Str>, raw_cmd: &str, label: &str, stdin_path: &str, stdout_mode: StdoutMode, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode, timed: bool) -> Result<ChildOutcome, WinRunError> {
{
Err(WinRunError::Prepare(Str::lit("win_run_child called on non-Windows target")))
}
}

pub(crate) fn win_run_hook_once(argv: &Vec<Str>, raw_cmd: &str, flag_name: &str, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode) -> Result<(), Str> {
{
Err(Str::lit("win_run_hook_once called on non-Windows target"))
}
}

pub(crate) fn win_run_timed_once(spec: &CommandSpec, round: u64, seq: u64, stdin_path: &str, stdout_mode: StdoutMode, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode) -> Result<Sample, Str> {
{
Err(Str::lit("win_run_timed_once called on non-Windows target"))
}
}

pub(crate) fn win_run_parity_capture(spec: &CommandSpec, verify_order: VerifyOrder, verify_hash: ParityHash, stdin_path: &str, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode) -> Result<RawParityCapture, Str> {
{
Err(Str::lit("win_run_parity_capture called on non-Windows target"))
}
}
