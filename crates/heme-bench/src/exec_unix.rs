//! `apps/bbench/exec_unix.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum UnixRunError {
Pipe(i32),
Init(i32),
Spawn(i32),
Read(i32),
Wait(i32),
}

/// Exclusive upper bound on supported Linux CPU core indices (`--pin 0..1023`).
pub(crate) const LINUX_MAX_CPU: u64 = 1024;

/// Returns a `LinuxCpuSet` containing only `cpu`, or `None` if `cpu >= 1024`.
pub(crate) fn linux_cpu_set_single(cpu: u64) -> Option<LinuxCpuSet> {
if cpu >= LINUX_MAX_CPU {
return None;
}
let mut bits: [u64; 16] = [0u64; 16];
let word: u64 = cpu / 64;
let bit: u64 = cpu % 64;
bits[word as usize] = 1u64 << bit;
Some(LinuxCpuSet { bits })
}

/// Reads the calling Linux thread's current CPU affinity mask.
pub(crate) fn linux_current_affinity() -> Result<LinuxCpuSet, i32> {
let mut mask: LinuxCpuSet = LinuxCpuSet { bits: [0u64; 16] };
match linux_sched_getaffinity_128(0, &mut mask) {
Ok(()) => Ok(mask),
Err(code) => Err(code),
}
}

/// Linear guard holding the parent thread's saved Linux CPU affinity mask while `--pin` is active.
#[derive(Debug)]
pub(crate) struct CpuPinGuard {
pub(crate) active: bool,
pub(crate) saved: LinuxCpuSet,
}

/// Saves the current Linux thread affinity mask and pins the calling thread (and any spawned
/// `posix_spawnp` child) to `cpu`. Fails cleanly without altering the mask when `sched_setaffinity`
/// is rejected or the host is not Linux.
pub(crate) fn acquire_cpu_pin(pin_cpu: Option<u64>) -> Result<CpuPinGuard, SuiteError> {
let Some(cpu) = pin_cpu else {
return Ok(CpuPinGuard { active: false, saved: LinuxCpuSet { bits: [0u64; 16] } });
};
if !cfg!(target_os = "linux") {
return Err(SuiteError::Unsupported(Str::lit("--pin is only supported on Linux")));
}
let Some(mut target) = linux_cpu_set_single(cpu) else {
return Err(SuiteError::Unsupported(rt::text(&[&"--pin CPU index (", &cpu, &") must be less than ", &LINUX_MAX_CPU])));
};
let saved: LinuxCpuSet = match linux_current_affinity() {
Ok(m) => m,
Err(code) => return Err(SuiteError::Unsupported(rt::text(&[&"--pin ", &cpu, &": sched_getaffinity failed: ", &errno_msg(code)]))),
};
match linux_sched_setaffinity_128(0, &mut target) {
Ok(()) => Ok(CpuPinGuard { active: true, saved }),
Err(code) => Err(SuiteError::Unsupported(rt::text(&[&"--pin ", &cpu, &": sched_setaffinity failed: ", &errno_msg(code)]))),
}
}

/// Restores the saved Linux CPU affinity mask captured by [[acquire_cpu_pin]].
pub(crate) fn release_cpu_pin(guard: CpuPinGuard) {
let CpuPinGuard { active, mut saved } = guard;
if !active || !cfg!(target_os = "linux") {
return;
}
if let Err(code) = linux_sched_setaffinity_128(0, &mut saved) {
let _ = rt::host::os::libc::write(2, &rt::text(&[&"hbench: warning: failed to restore CPU affinity: ", &errno_msg(code), &"\n"]).as_bytes().to_vec());
}
}

/// Whether `path` (following symlinks) is a regular file executable by the invoking effective
/// user/group (`faccessat(AT_FDCWD, path, X_OK, AT_EACCESS)`).
pub(crate) fn is_executable_file(path: &str) -> bool {
let is_file: bool = match 'try_1: {
let st: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(path)) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(matches!(st.kind, FileKind::File))
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !is_file {
return false;
}
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_2__ = {
cwd.access_bytes(path.as_bytes(), rt::os::X_OK)
};
let _ = rt::DirFd::into_raw(cwd);
end_2__
}

/// Resolves a bare Unix command name against `path_env` once before the timed loop so
/// `posix_spawnp` receives a path containing `/` and never walks `PATH` inside the timing
/// bracket. Empty `PATH` segments are skipped; relative `PATH` entries resolve against the parent
/// working directory (falling back to the resolved parent working directory joined with the match
/// when `Fs.resolve` fails on the match itself, and propagating the `IoError` when neither yields
/// an absolute path); paths already containing `/`, empty `path_env`, and unresolved names stay
/// unchanged.
pub(crate) fn resolve_unix_exec_path(prog: &str, path_env: &str) -> Result<Str, IoError> {
if prog.is_empty() || prog.contains("/") || path_env.is_empty() {
return Ok(rt::owned(&prog));
}
for dir in rt::text::split(path_env, ":").iter() {
if dir.is_empty() {
continue;
}
let full: Str = if dir.ends_with("/") {
rt::text(&[&dir, &prog])
} else {
rt::text(&[&dir, &"/", &prog])
};
if is_executable_file(&full) {
if full.starts_with("/") {
return Ok(full);
}
let resolve_err: Option<IoError> = match rt::sys::fs::resolve(&full) {
Ok(abs) => {
if abs.starts_with("/") {
return Ok(abs);
}
None
},
Err(err) => Some(err),
};
return match rt::sys::fs::resolve(".") {
Ok(cwd) => {
if cwd.starts_with("/") {
Ok(join_cwd_for(&Some(cwd), &full, 0))
} else {
Err(resolve_err.as_ref().unwrap_or(&rt::sys::io(IoKind::Invalid, &full)).clone())
}
},
Err(cwd_err) => Err(resolve_err.as_ref().unwrap_or(&cwd_err).clone()),
};
}
}
Ok(rt::owned(&prog))
}

pub(crate) fn errno_msg(code: i32) -> Str {
rt::Errno::message(Errno { code })
}

/// Converts a `(Exit, RusageDelta)` tuple from `std.perf.wait4_rusage` into `ReapedUsage`.
pub(crate) fn rusage_to_reaped(exit: Exit, ru: RusageDelta) -> ReapedUsage {
ReapedUsage { exit_code: exit_to_code(exit), peak_rss_bytes: ru.peak_rss_bytes.unwrap_or(0), user_ns: ru.user_ns, sys_ns: ru.sys_ns, minor_faults: Some(ru.minor_faults), major_faults: Some(ru.major_faults), voluntary_csw: Some(ru.voluntary_csw), involuntary_csw: Some(ru.involuntary_csw), page_faults: Some(ru.minor_faults.saturating_add(ru.major_faults)) }
}

pub(crate) fn reap_unix_child(pid: i32) -> Result<ReapedUsage, Errno> {
let (exit, ru) = rt::perf::wait4_rusage(pid)?;
Ok(rusage_to_reaped(exit, ru))
}

/// Linux `ptrace(2)` and `waitpid(2)` constants shared by `x86_64` and `aarch64`.
pub(crate) const PTRACE_TRACEME: i32 = 0;

pub(crate) const PTRACE_CONT: i32 = 7;

pub(crate) const PTRACE_SETOPTIONS: i32 = 0x4200;

pub(crate) const PTRACE_O_TRACEFORK: u64 = 0x0000_0002;

pub(crate) const PTRACE_O_TRACEVFORK: u64 = 0x0000_0004;

pub(crate) const PTRACE_O_TRACECLONE: u64 = 0x0000_0008;

pub(crate) const PTRACE_O_TRACEEXEC: u64 = 0x0000_0010;

pub(crate) const PTRACE_O_TRACEEXIT: u64 = 0x0000_0040;

pub(crate) const PTRACE_O_EXITKILL: u64 = 0x0010_0000;

pub(crate) const PTRACE_EVENT_FORK: i32 = 1;

pub(crate) const PTRACE_EVENT_VFORK: i32 = 2;

pub(crate) const PTRACE_EVENT_CLONE: i32 = 3;

pub(crate) const PTRACE_EVENT_EXEC: i32 = 4;

pub(crate) const PTRACE_EVENT_EXIT: i32 = 6;

pub(crate) const LINUX_WAIT_ALL: i32 = 0x4000_0000;

pub(crate) const LINUX_SIGKILL: i32 = 9;

pub(crate) const PROBE_EXIT_DENIED: i32 = 125;

pub(crate) const PROBE_EXIT_SETUP: i32 = 126;

pub(crate) const PROBE_EXIT_EXEC: i32 = 127;

/// Outcome of an untimed Linux post-`execve` peak RSS probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RssProbeResult {
Measured(u64),
Denied,
Unavailable,
}
rt::shown_piece!(RssProbeResult);
impl std::fmt::Display for RssProbeResult {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
RssProbeResult::Measured(v0) => write!(f, "RssProbeResult.Measured {{ bytes: {} }}", v0),
RssProbeResult::Denied => f.write_str("RssProbeResult.Denied"),
RssProbeResult::Unavailable => f.write_str("RssProbeResult.Unavailable"),
}
}
}

/// Whether `child_rss` from `wait4(2)` is indistinguishable from the parent's inherited `ru_maxrss`
/// floor on Linux. Linux folds the pre-`execve` `mm->hiwater_rss` (shared with the parent under
/// glibc `posix_spawnp`'s `CLONE_VM | CLONE_VFORK`) into the child's `signal->maxrss` before
/// switching to the new address space; macOS `posix_spawnp` creates a fresh task so it is immune.
pub(crate) fn rss_is_floored(is_linux: bool, child_rss: u64, parent_peak_rss: u64) -> bool {
is_linux && parent_peak_rss > 0 && child_rss > 0 && child_rss <= parent_peak_rss
}

/// Parses the `VmHWM:` line (in KiB) from Linux `/proc/<pid>/status` and returns bytes.
pub(crate) fn parse_proc_vmhwm_bytes(status_text: &str) -> Option<u64> {
for line in rt::text::split(status_text, "\n").iter() {
if !line.starts_with("VmHWM:") {
continue;
}
let rest = line[6..line.len()].trim_ascii();
let mut end: u64 = 0;
while end < rest.len() as u64 {
let b: u8 = rest.as_bytes()[end as usize];
if b < b'0' || b > b'9' {
break;
}
end += 1;
}
if end == 0 || rest[end as usize..rest.len()].trim_ascii() != "kB" {
return None;
}
let kib: u64 = match rt::text::parse_u64(&rest[..end as usize]) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => return None, Err(rt::OneOf2::B(Overflow {  })) => return None, };
if kib == 0 || kib > u64::MAX / 1024 {
return None;
}
return Some(kib * 1024);
}
None
}

pub(crate) fn pid_vec_contains(pids: &[i32], target: i32) -> bool {
for &p in pids.iter() {
if p == target {
return true;
}
}
false
}

pub(crate) fn pid_vec_remove(pids: &mut Vec<i32>, target: i32) {
for i in 0..pids.len() as u64 {
if pids[i as usize] == target {
let _ = swap_remove_at(pids, i).unwrap_or(0);
return;
}
}
}

pub(crate) fn pack_cstr_ptrs(items: &[Str]) -> Option<Vec<u64>> {
let mut out: Vec<u64> = Vec::with_capacity(items.len() + 1);
for item in items.iter() {
let cs: CStr = match rt::CStr::from_str(item) { Ok(v) => v, Err(Malformed { .. }) => return None, };
out.push(cs.as_ptr());
}
out.push(0);
Some(out)
}

pub(crate) fn linux_wait_pid_retry(pid: i32, options: i32, st: &mut SpawnStatus) -> Option<i32> {
if !cfg!(target_os = "linux") {
return None;
}
loop {
let res: Result<i32, i32> = match 'try_10: {
Ok(Ok(match rt::host::sys::proc_sys::wait(pid, st, options) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match res {
Ok(wp) => return Some(wp),
Err(code) => if code != libc::EINTR {
return None;
},
}
}
}

pub(crate) fn linux_probe_child_exec(path_c: CStr, argv_ptrs: &[u64], envp_ptrs: &[u64], stdin_c: CStr, cwd_c: Option<CStr>, sigdef_bits: u64, unblock_bits: u64) {
if !cfg!(target_os = "linux") {
return;
}
let in_fd: i32 = match rt::host::os::libc::open_cstr(stdin_c, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
if in_fd < 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
if in_fd != 0 {
if bench_wait_sys::linux_dup2(in_fd, 0) < 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
rt::sys::close_raw(in_fd);
}
let out_fd: i32 = match rt::host::os::libc::open_cstr(rt::cstr_literal(c"/dev/null"), rt::os::O_WRONLY, 0) { Ok(v) => v, Err(Errno { .. }) => -1, };
if out_fd < 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
if out_fd != 1 && bench_wait_sys::linux_dup2(out_fd, 1) < 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
if out_fd != 2 && bench_wait_sys::linux_dup2(out_fd, 2) < 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
if out_fd > 2 {
rt::sys::close_raw(out_fd);
}
if let Some(dir) = cwd_c && crate::bench_wait_sys::linux_chdir(dir) != 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
// Reset owning-guard SIG_IGN dispositions (such as SIGPIPE) before unblocking watcher-held
// signals; both signal(2) and sigprocmask(2) are async-signal-safe in this single-threaded
// post-fork child, and signal(2) avoids libc-specific struct sigaction layouts.
let mut rem: u64 = sigdef_bits;
let mut bit: u64 = 0;
while rem != 0 {
if (rem & 1) != 0 {
let sig: i32 = (bit + 1) as i32;
if sig != 9 && sig != 19 && sig != 32 && sig != 33 && rt::host::sys::proc_sys::signal(sig, rt::os::SIG_DFL) == u64::MAX {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
}
rem = rem >> 1u64;
bit += 1;
}
if unblock_bits != 0 {
let mut unblock: SigSet = SigSet { words: [0u64; 16] };
let mut prev: SigSet = SigSet { words: [0u64; 16] };
unblock.words[0] = unblock_bits;
if rt::host::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut unblock, &mut prev) != 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_SETUP);
}
}
if crate::bench_wait_sys::linux_ptrace(PTRACE_TRACEME, 0, 0, 0) < 0 {
rt::host::sys::proc_sys::_exit(PROBE_EXIT_DENIED);
}
let _ = rt::host::sys::proc_sys::kill(crate::bench_wait_sys::linux_getpid(), rt::os::SIGSTOP);
let _ = crate::bench_wait_sys::linux_execvpe(path_c, argv_ptrs, envp_ptrs);
rt::host::sys::proc_sys::_exit(PROBE_EXIT_EXEC);
}

/// Runs the command once untimed on Linux under `PTRACE_O_TRACEEXIT` (plus fork/vfork/clone/exec
/// tracing) and reads the peak `VmHWM` from `/proc/<pid>/status` right before each traced process
/// tears down its `mm_struct`. Because `execve(2)` allocates a fresh `mm_struct`, `VmHWM` reflects
/// only the child tree's own resident peak without inheriting `bbench`'s pre-`exec` `ru_maxrss`.
/// All C strings and pointer tables are materialized before `fork(2)` so the child allocates nothing.
pub(crate) fn linux_probe_peak_rss(exec_path: &str, argv: &Vec<Str>, envp: &Vec<Str>, stdin_path: &str, cwd: &Option<Str>) -> RssProbeResult {
if !cfg!(target_os = "linux") {
return RssProbeResult::Unavailable;
}
{
let root: i32 = {
let path_c: CStr = match rt::CStr::from_str(exec_path) { Ok(v) => v, Err(Malformed { .. }) => return RssProbeResult::Unavailable, };
let stdin_c: CStr = match rt::CStr::from_str(stdin_path) { Ok(v) => v, Err(Malformed { .. }) => return RssProbeResult::Unavailable, };
let cwd_c: Option<CStr> = match cwd {
Some(d) => Some(match rt::CStr::from_str(d) { Ok(v) => v, Err(Malformed { .. }) => return RssProbeResult::Unavailable, }),
None => None,
};
let Some(argv_ptrs) = pack_cstr_ptrs(argv) else {
return RssProbeResult::Unavailable;
};
let Some(envp_ptrs) = pack_cstr_ptrs(envp) else {
return RssProbeResult::Unavailable;
};
let held: WatchedSpawn = rt::WatchedSpawn::hold();
let sigdef_bits: u64 = held.sigdef;
let unblock_bits: u64 = held.unblock;
let pid: i32 = crate::bench_wait_sys::linux_fork();
if pid == 0 {
linux_probe_child_exec(path_c, &argv_ptrs, &envp_ptrs, stdin_c, cwd_c, sigdef_bits, unblock_bits);
rt::host::sys::proc_sys::_exit(PROBE_EXIT_EXEC);
}
rt::WatchedSpawn::release(held);
pid
};
if root < 0 {
return RssProbeResult::Unavailable;
}
let mut st: SpawnStatus = SpawnStatus { value: 0 };
if linux_wait_pid_retry(root, 0, &mut st).is_none() {
return RssProbeResult::Unavailable;
}
if (st.value & 0xff) != 0x7f {
let exited: bool = (st.value & 0x7f) == 0;
let code: i32 = (st.value >> 8i32) & 0xff;
return if exited && code == PROBE_EXIT_DENIED {
RssProbeResult::Denied
} else {
RssProbeResult::Unavailable
};
}
let opts: u64 = PTRACE_O_TRACEEXIT | PTRACE_O_TRACEEXEC | PTRACE_O_TRACEFORK | PTRACE_O_TRACEVFORK | PTRACE_O_TRACECLONE | PTRACE_O_EXITKILL;
if bench_wait_sys::linux_ptrace(PTRACE_SETOPTIONS, root, 0, opts) < 0 {
let _ = rt::host::sys::proc_sys::kill(root, LINUX_SIGKILL);
let _ = linux_wait_pid_retry(root, 0, &mut st);
return RssProbeResult::Denied;
}
let mut seen: Vec<i32> = vec![root];
let mut root_execed: bool = false;
let mut max_bytes: u64 = 0;
let _ = bench_wait_sys::linux_ptrace(PTRACE_CONT, root, 0, 0);
let mut root_alive: bool = true;
while root_alive {
let Some(wp) = linux_wait_pid_retry(-1, LINUX_WAIT_ALL, &mut st) else {
break;
};
if wp <= 0 {
break;
}
if (st.value & 0xff) != 0x7f {
pid_vec_remove(&mut seen, wp);
if wp == root {
root_alive = false;
}
continue;
}
let sig: i32 = (st.value >> 8i32) & 0xff;
let ev: i32 = (st.value >> 16i32) & 0xffff;
if ev == PTRACE_EVENT_EXEC {
if wp == root {
root_execed = true;
}
let _ = bench_wait_sys::linux_ptrace(PTRACE_CONT, wp, 0, 0);
} else if ev == PTRACE_EVENT_EXIT {
if wp != root || root_execed {
let status_txt: Str = rt::sys::fs::read_text(&rt::text(&[&"/proc/", &wp, &"/status"])).unwrap_or_default();
if let Some(b) = parse_proc_vmhwm_bytes(&status_txt) && b > max_bytes {
max_bytes = b;
}
}
let _ = bench_wait_sys::linux_ptrace(PTRACE_CONT, wp, 0, 0);
} else if ev == PTRACE_EVENT_FORK || ev == PTRACE_EVENT_VFORK || ev == PTRACE_EVENT_CLONE {
let _ = bench_wait_sys::linux_ptrace(PTRACE_CONT, wp, 0, 0);
} else {
let mut deliver: u64 = sig as u64;
if sig == rt::os::SIGSTOP && !pid_vec_contains(&seen, wp) {
seen.push(wp);
deliver = 0;
}
let _ = bench_wait_sys::linux_ptrace(PTRACE_CONT, wp, 0, deliver);
}
}
// Tear down and reap any surviving traced descendant (e.g. a daemonized grandchild) so the
// probe never leaves a stopped or zombie tracee behind.
for &p in seen.iter() {
let _ = rt::host::sys::proc_sys::kill(p, LINUX_SIGKILL);
}
loop {
let Some(wp) = linux_wait_pid_retry(-1, LINUX_WAIT_ALL, &mut st) else {
break;
};
if wp <= 0 {
break;
}
if (st.value & 0xff) == 0x7f {
let _ = rt::host::sys::proc_sys::kill(wp, LINUX_SIGKILL);
let _ = bench_wait_sys::linux_ptrace(PTRACE_CONT, wp, 0, 0);
}
}
if max_bytes > 0 {
RssProbeResult::Measured(max_bytes)
} else {
RssProbeResult::Unavailable
}
}
}

pub(crate) fn uts_field_str(uts: UtsName, field_index: u64) -> Str {
let stride: u64 = if cfg!(target_os = "linux") {
65
} else {
256
};
let start: u64 = field_index * stride;
let limit: u64 = start + stride;
if limit > 1536 {
return Str::new();
}
let end: u64 = rt::bytes::find_byte(&uts.bytes, start, limit, 0);
rt::text::from_utf8_lossy(&uts.bytes[start as usize..end as usize])
}

pub(crate) fn parse_linux_cpu_model(cpuinfo: &str) -> Str {
for line in rt::text::split(cpuinfo, "\n").iter() {
let t = line.trim_ascii();
if t.starts_with("model name") || t.starts_with("Model") || t.starts_with("Processor") {
let col: u64 = rt::text::find_byte_in(t, 0, t.len() as u64, b':');
if col < t.len() as u64 {
let val = t[(col + 1) as usize..t.len()].trim_ascii();
if !val.is_empty() {
return rt::owned(&val);
}
}
}
}
Str::new()
}

/// Snapshot of aggregate CPU jiffies and steal jiffies from Linux `/proc/stat` (`cpu ` line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProcStatCpu {
pub(crate) total: u64,
pub(crate) steal: u64,
}
rt::shown_piece!(ProcStatCpu);
impl std::fmt::Display for ProcStatCpu {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ProcStatCpu {{ total: {}, steal: {} }}", self.total, self.steal)
}
}

/// Parses Linux `/proc/stat` and extracts total (columns 1..=8, excluding guest counters already
/// folded into user/nice) and steal (column 8, 0-based index 7) from the aggregate `cpu` row.
pub(crate) fn parse_proc_stat_cpu(text: &str) -> Option<ProcStatCpu> {
for line in rt::text::split(text, "\n").iter() {
if !(line.starts_with("cpu ") || line.starts_with("cpu\t")) {
continue;
}
let n: u64 = line.len() as u64;
let mut i: u64 = 3;
let mut col: u64 = 0;
let mut total: u64 = 0;
let mut steal: u64 = 0;
while i < n && col < 8 {
while i < n && (line.as_bytes()[i as usize] == b' ' || line.as_bytes()[i as usize] == b'\t' || line.as_bytes()[i as usize] == b'\r') {
i += 1;
}
let start: u64 = i;
while i < n {
let b: u8 = line.as_bytes()[i as usize];
if b == b' ' || b == b'\t' || b == b'\r' {
break;
}
i += 1;
}
if i == start {
break;
}
let val: u64 = match rt::text::parse_u64(&line[start as usize..i as usize]) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. }) | rt::OneOf2::B(Overflow {  })) => return None, };
if total > u64::MAX - val {
return None;
}
total += val;
if col == 7 {
steal = val;
}
col += 1;
}
return if col == 8 {
Some(ProcStatCpu { total, steal })
} else {
None
};
}
None
}

/// Computes CPU steal percentage delta between two `/proc/stat` snapshots, or `None` when unavailable or zero delta.
pub(crate) fn compute_steal_pct(before: Option<ProcStatCpu>, after: Option<ProcStatCpu>) -> Option<f64> {
let (Some(b), Some(a)) = (before, after) else {
return None;
};
if a.total <= b.total || a.steal < b.steal {
return None;
}
let dt: u64 = a.total - b.total;
let ds: u64 = a.steal - b.steal;
if ds >= dt {
return Some(100.0);
}
Some(ds as f64 * 100.0 / dt as f64)
}

pub(crate) fn parse_sysfs_opt_str(text: &str) -> Option<Str> {
let t = text.trim_ascii();
if t.is_empty() {
None
} else {
Some(rt::owned(&t))
}
}

pub(crate) fn parse_smt_active(text: &str) -> Option<bool> {
let t = text.trim_ascii();
if t == "1" {
Some(true)
} else if t == "0" {
Some(false)
} else {
None
}
}

/// Extracts the active `[mode]` token from `/sys/kernel/mm/transparent_hugepage/enabled` (or trimmed text).
pub(crate) fn parse_thp_enabled(text: &str) -> Option<Str> {
let t = text.trim_ascii();
if t.is_empty() {
return None;
}
let open: u64 = rt::text::find_byte_in(t, 0, t.len() as u64, b'[');
if open < t.len() as u64 {
let close: u64 = rt::text::find_byte_in(t, open + 1, t.len() as u64, b']');
if close > open + 1 && close < t.len() as u64 {
return Some(Str::from(t[(open + 1) as usize..close as usize].trim_ascii()));
}
}
Some(rt::owned(&t))
}

pub(crate) fn read_proc_stat_cpu() -> Option<ProcStatCpu> {
if !cfg!(target_os = "linux") {
return None;
}
parse_proc_stat_cpu(&rt::sys::fs::read_text("/proc/stat").unwrap_or_default())
}

pub(crate) fn unix_detect_host_info() -> HostInfo {
let mut uts: UtsName = UtsName { bytes: [0u8; 1536] };
let rc: i32 = rt::host::os::uname_sys::uname(&mut uts);
let os_raw: Str = if rc == 0 {
uts_field_str(uts, 0)
} else {
Str::new()
};
let kernel_raw: Str = if rc == 0 {
uts_field_str(uts, 2)
} else {
Str::new()
};
let arch_raw: Str = if rc == 0 {
uts_field_str(uts, 4)
} else {
Str::new()
};
let os_name: &str = if !os_raw.is_empty() {
&os_raw
} else if cfg!(target_os = "linux") {
"Linux"
} else {
"Darwin"
};
let arch_name: &str = if !arch_raw.is_empty() {
&arch_raw
} else {
&(match rt::os::host_cpu() {
CpuArch::X86_64 => "x86_64",
CpuArch::Aarch64 => "aarch64",
})
};
let kernel: &str = if !kernel_raw.is_empty() {
&kernel_raw
} else {
"unknown"
};
let cpu: Str = if cfg!(target_os = "linux") {
let info: Str = rt::sys::fs::read_text("/proc/cpuinfo").unwrap_or_default();
let parsed: Str = parse_linux_cpu_model(&info);
if !parsed.is_empty() {
parsed
} else {
rt::text(&[&"Linux ", &arch_name])
}
} else {
match rt::os::host_cpu() {
CpuArch::Aarch64 => Str::lit("Apple Silicon (arm64)"),
CpuArch::X86_64 => Str::lit("Apple x86_64"),
}
};
let cores_raw: u64 = rt::os::cpu_count();
let cores: u64 = if cores_raw > 0 {
cores_raw
} else {
1
};
let cpu_governor: Option<Str> = if cfg!(target_os = "linux") {
parse_sysfs_opt_str(&rt::sys::fs::read_text("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor").unwrap_or_default())
} else {
None
};
let smt_active: Option<bool> = if cfg!(target_os = "linux") {
parse_smt_active(&rt::sys::fs::read_text("/sys/devices/system/cpu/smt/active").unwrap_or_default())
} else {
None
};
let thp: Option<Str> = if cfg!(target_os = "linux") {
parse_thp_enabled(&rt::sys::fs::read_text("/sys/kernel/mm/transparent_hugepage/enabled").unwrap_or_default())
} else {
None
};
HostInfo { os: rt::owned(&os_name), kernel: rt::owned(&kernel), arch: rt::owned(&arch_name), cpu, cores, cpu_governor, smt_active, thp, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) }
}

pub(crate) fn format_spawn_error(raw_cmd: &str, prog: &str, code: i32, shell: &ShellMode) -> Str {
let err_msg: Str = errno_msg(code);
if code == libc::ENOENT && matches!(shell, ShellMode::Direct) && has_unquoted_shell_meta(raw_cmd) {
rt::text(&[&"failed to spawn '", &prog, &"' (", &err_msg, &") — hint: pass `--shell sh` to run shell pipelines or redirections"])
} else {
rt::text(&[&"failed to spawn '", &prog, &"': ", &err_msg])
}
}

pub(crate) fn open_cloexec_pipe() -> Result<PipePair, i32> {
let mut fds: PipePair = PipePair { read: -1, write: -1 };
if cfg!(target_os = "linux") {
return match 'try_20: {
let _ = match rt::host::sys::proc_sys::pipe2(&mut fds, rt::os::O_CLOEXEC) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(Ok(fds))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
}
let created: Result<(), i32> = match 'try_21: {
let _ = match rt::host::sys::proc_sys::pipe(&mut fds) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
if let Err(c) = created {
return Err(c);
}
let flagged: Result<(), i32> = match 'try_22: {
match rt::sys::close_on_exec(fds.read) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
match rt::sys::close_on_exec(fds.write) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
if let Err(c) = flagged {
rt::sys::close_raw(fds.read);
rt::sys::close_raw(fds.write);
return Err(c);
}
Ok(fds)
}

/// Initializes `act` with stdin/stdout/stderr redirection and optional `cwd`. On failure after
/// `actions_init` succeeds, destroys `act` before returning the non-zero errno.
pub(crate) fn unix_init_actions(act: &mut SpawnActions, stdin_path: &str, pipe_write: Option<i32>, cwd: &Option<Str>) -> i32 {
let r0: i32 = rt::host::sys::proc_sys::actions_init(act);
if r0 != 0 {
return r0;
}
// SAFETY: `act` was filled by `actions_init` above and is not destroyed yet.
let mut r: i32 = unsafe { rt::host::sys::proc_sys::actions_open(act, 0, stdin_path, rt::os::O_RDONLY, 0) };
if r == 0 {
r = match pipe_write {
Some(wfd) => {
// SAFETY: `act` was filled by `actions_init` above and is not destroyed yet.
unsafe { rt::host::sys::proc_sys::actions_dup(act, wfd, 1) }
},
None => {
// SAFETY: `act` was filled by `actions_init` above and is not destroyed yet.
unsafe { rt::host::sys::proc_sys::actions_open(act, 1, "/dev/null", rt::os::O_WRONLY, 0) }
},
};
}
if r == 0 {
// SAFETY: `act` was filled by `actions_init` above and is not destroyed yet.
r = unsafe { rt::host::sys::proc_sys::actions_open(act, 2, "/dev/null", rt::os::O_WRONLY, 0) };
}
if r == 0 && let Some(dir) = cwd {
// SAFETY: `act` was filled by `actions_init` above and is not destroyed yet.
r = unsafe { rt::host::sys::proc_sys::actions_dir(act, dir) };
}
if r != 0 {
// SAFETY: `act` was filled by `actions_init` above and is not destroyed yet. The caller does not use it after this error.
let _ = unsafe { rt::host::sys::proc_sys::actions_destroy(act) };
}
r
}

/// Initializes `attrs` with `POSIX_SPAWN_SETSIGDEF` and/or `POSIX_SPAWN_SETSIGMASK` from the
/// `sigdef` and `unblock` masks returned by [[std.sys.WatchedSpawn.hold]]. Returns `.Ok(false)`
/// without initializing `attrs` when both masks are zero. On failure after `attrs_init` succeeds,
/// destroys `attrs` before returning the non-zero errno.
pub(crate) fn unix_init_signal_attrs(attrs: &mut SpawnAttrs, sigdef: u64, unblock: u64) -> Result<bool, i32> {
let sigdef_flag: i16 = if sigdef != 0 {
rt::sys::SPAWN_SETSIGDEF
} else {
0
};
let mask_flag: i16 = if unblock != 0 {
rt::sys::SPAWN_SETSIGMASK
} else {
0
};
let flags: i16 = sigdef_flag | mask_flag;
if flags == 0 {
return Ok(false);
}
let r0: i32 = rt::host::sys::proc_sys::attrs_init(attrs);
if r0 != 0 {
return Err(r0);
}
// SAFETY: attrs_init succeeded and attrs is live until attrs_destroy.
let mut r: i32 = unsafe { rt::host::sys::proc_sys::attrs_flags(attrs, flags) };
if r == 0 && unblock != 0 {
let mut empty: SigSet = SigSet { words: [0u64; 16] };
let mut mask: SigSet = SigSet { words: [0u64; 16] };
if rt::host::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut empty, &mut mask) != 0 {
r = libc::EINVAL;
} else {
mask.words[0] = mask.words[0] & (!unblock);
// SAFETY: attrs_init succeeded and mask is a live sigset_t from sigmask.
r = unsafe { libc::posix_spawnattr_setsigmask(std::ptr::from_mut(attrs).cast(), std::ptr::from_ref(&mask).cast()) };
}
}
if r == 0 && sigdef != 0 {
let mut defaults: SigSet = SigSet { words: [0u64; 16] };
defaults.words[0] = sigdef;
// SAFETY: attrs is live and defaults uses the same SigSet storage as sigmask.
r = unsafe { libc::posix_spawnattr_setsigdefault(std::ptr::from_mut(attrs).cast(), std::ptr::from_ref(&defaults).cast()) };
}
if r != 0 {
// SAFETY: attrs_init succeeded; the error path destroys attrs exactly once.
let _ = unsafe { rt::host::sys::proc_sys::attrs_destroy(attrs) };
return Err(r);
}
Ok(true)
}

pub(crate) fn unix_destroy_spawn(act: &mut SpawnActions, attrs: &mut SpawnAttrs, has_attrs: bool) {
if has_attrs {
// SAFETY: has_attrs records successful initialization; this is the last use.
let _ = unsafe { rt::host::sys::proc_sys::attrs_destroy(attrs) };
}
// SAFETY: unix_init_actions succeeded; each exit path destroys act once.
let _ = unsafe { rt::host::sys::proc_sys::actions_destroy(act) };
}

pub(crate) fn drain_unix_pipe(read_fd: i32, order: VerifyOrder, hash: ParityHash) -> (u64, [u8; 32], Option<i32>) {
let mut chunk: [u8; 65536] = [0u8; 65536];
let mut acc: ParityAccum = parity_accum_new(order, hash);
let mut read_err: Option<i32> = None;
loop {
let got: Result<u64, i32> = match 'try_24: {
Ok(Ok(match rt::sys::read_raw(read_fd, &mut chunk) { Ok(v) => v, Err(e) => break 'try_24 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
Ok(u64::MAX)
} else {
Err(code)
}, };
match got {
Err(code) => {
read_err = Some(code);
break;
},
Ok(n) => {
if n == u64::MAX {
continue;
}
if n == 0 || n > 65536 {
break;
}
parity_accum_push(&mut acc, &chunk[..n as usize]);
},
}
}
if read_err.is_some() {
return (0, [0u8; 32], read_err);
}
let (total_bytes, digest) = parity_accum_finish(&mut acc);
(total_bytes, digest, None)
}

pub(crate) fn drain_unix_pipe_discard(read_fd: i32, chunk: &mut [u8]) -> Option<i32> {
loop {
let got: Result<u64, i32> = match 'try_26: {
Ok(Ok(match rt::sys::read_raw(read_fd, chunk) { Ok(v) => v, Err(e) => break 'try_26 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
Ok(u64::MAX)
} else {
Err(code)
}, };
match got {
Err(code) => return Some(code),
Ok(n) => {
if n == u64::MAX {
continue;
}
if n == 0 {
return None;
}
},
}
}
}

pub(crate) fn hw_extended_to_sample(ext: HwExtended) -> Option<HwSample> {
let s: HwSample = HwSample { instructions: ext.instructions, cycles: ext.cycles, branch_misses: ext.branch_misses, cache_misses: ext.cache_misses, time_enabled: ext.time_enabled, time_running: ext.time_running };
if rt::HwSample::any(s) || ext.time_enabled.is_some() || ext.time_running.is_some() {
Some(s)
} else {
None
}
}

pub(crate) fn unix_run_child_no_hw(exec_path: &str, argv: &Vec<Str>, envp: &Vec<Str>, stdin_path: &str, stdout_mode: StdoutMode, cwd: &Option<Str>, timed: bool) -> Result<ChildOutcome, UnixRunError> {
let hw: HwCounters = rt::HwCounters::none();
let mut hw_scope = Scoped::new(hw, rt::HwCounters::close);
let hw = &mut *hw_scope;
unix_run_child(exec_path, argv, envp, stdin_path, stdout_mode, cwd, timed, hw, false)
}

/// Shared Unix child runner for hooks, timed invocations, and parity capture. `SpawnActions` and
/// `SpawnAttrs` setup, `WatchedSpawn` lock acquisition, pipe creation, and the `StdoutMode.Pipe`
/// scratch buffer stay before `now_ns()`, and `SpawnActions`/`SpawnAttrs` teardown stays after
/// `now_ns()`. `WatchedSpawn` is released right after `posix_spawnp` so the process-wide signal
/// table lock is never held across pipe draining or `wait4`. With `DevNull`, the timing bracket
/// wraps `posix_spawnp` + `wait4_rusage`; with `Pipe`, it also wraps draining child stdout to EOF
/// before `wait4_rusage`. Optional hardware counter snapshots bracket `now_ns()` outside the
/// wall-time interval.
pub(crate) fn unix_run_child(exec_path: &str, argv: &Vec<Str>, envp: &Vec<Str>, stdin_path: &str, stdout_mode: StdoutMode, cwd: &Option<Str>, timed: bool, hw: &HwCounters, measure_hw: bool) -> Result<ChildOutcome, UnixRunError> {
let is_capture: bool = matches!(stdout_mode, StdoutMode::Capture { .. });
let is_pipe: bool = matches!(stdout_mode, StdoutMode::Pipe);
let pipe_fds: Option<PipePair> = if is_capture || is_pipe {
match open_cloexec_pipe() {
Ok(p) => Some(p),
Err(code) => return Err(UnixRunError::Pipe(code)),
}
} else {
None
};
let pipe_w: Option<i32> = match pipe_fds {
Some(p) => Some(p.write),
None => None,
};
let mut act: SpawnActions = SpawnActions { words: [0u64; 12] };
let init_rc: i32 = unix_init_actions(&mut act, stdin_path, pipe_w, cwd);
if init_rc != 0 {
if let Some(p) = pipe_fds {
rt::sys::close_raw(p.read);
rt::sys::close_raw(p.write);
}
return Err(UnixRunError::Init(init_rc));
}
let mut drain_buf: Vec<u8> = if is_pipe {
vec![0; PARITY_READ_CHUNK as usize]
} else {
Vec::new()
};
let mut pid: SpawnPid = SpawnPid { value: 0 };
let want_hw: bool = timed && !is_capture && measure_hw;
let held: WatchedSpawn = rt::WatchedSpawn::hold();
let mut attrs: SpawnAttrs = SpawnAttrs { words: [0u64; 48] };
let has_attrs: bool = match unix_init_signal_attrs(&mut attrs, held.sigdef, held.unblock) {
Ok(initialized) => initialized,
Err(code) => {
rt::WatchedSpawn::release(held);
unix_destroy_spawn(&mut act, &mut attrs, false);
if let Some(p) = pipe_fds {
rt::sys::close_raw(p.read);
rt::sys::close_raw(p.write);
}
return Err(UnixRunError::Init(code));
},
};
let attrs_opt: Option<SpawnAttrs> = if has_attrs {
Some(attrs)
} else {
None
};
let hw_before: Option<HwExtSnap> = if want_hw {
Some(hw.snap_extended())
} else {
None
};
let t0: u64 = if timed && !is_capture {
now_ns()
} else {
0
};
// SAFETY: act and any supplied attrs were initialized and remain live until after spawn.
let spawn_rc: i32 = match unsafe { rt::host::sys::proc_sys::spawn_attrs(&mut pid, exec_path, Some(act), attrs_opt, argv, envp) } { Ok(v) => v, Err(Errno { code }) => code, };
rt::WatchedSpawn::release(held);
let mut read_err: Option<i32> = None;
let mut stdout_bytes: u64 = 0;
let mut digest: [u8; 32] = [0u8; 32];
if is_capture || is_pipe {
if is_capture {
unix_destroy_spawn(&mut act, &mut attrs, has_attrs);
}
if let Some(p) = pipe_fds {
rt::sys::close_raw(p.write);
if spawn_rc != 0 {
rt::sys::close_raw(p.read);
if !is_capture {
unix_destroy_spawn(&mut act, &mut attrs, has_attrs);
}
return Err(UnixRunError::Spawn(spawn_rc));
}
match stdout_mode {
StdoutMode::Capture { order, hash } => {
let (bytes_n, dig, rerr) = drain_unix_pipe(p.read, order, hash);
stdout_bytes = bytes_n;
digest = dig;
read_err = rerr;
},
StdoutMode::Pipe => {
read_err = drain_unix_pipe_discard(p.read, &mut drain_buf);
},
StdoutMode::DevNull => {},
}
rt::sys::close_raw(p.read);
}
}
let wait_res: Result<ReapedUsage, i32> = if spawn_rc == 0 {
match 'try_27: {
Ok(Ok(match reap_unix_child(pid.value) { Ok(v) => v, Err(e) => break 'try_27 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
} else {
Err(spawn_rc)
};
let t1: u64 = if timed && !is_capture {
now_ns()
} else {
0
};
let hw_after: Option<HwExtSnap> = if want_hw {
Some(hw.snap_extended())
} else {
None
};
if !is_capture {
unix_destroy_spawn(&mut act, &mut attrs, has_attrs);
}
if spawn_rc != 0 {
return Err(UnixRunError::Spawn(spawn_rc));
}
if let Some(code) = read_err {
return Err(UnixRunError::Read(code));
}
let usage: ReapedUsage = match wait_res {
Ok(u) => u,
Err(code) => return Err(UnixRunError::Wait(code)),
};
let (final_usage, rss_floor_bytes) = if timed && !is_capture && cfg!(target_os = "linux") {
match rt::perf::peak_rss_bytes() {
Some(self_peak) => if rss_is_floored(true, usage.peak_rss_bytes, self_peak) {
(ReapedUsage { peak_rss_bytes: 0, ..usage }, self_peak)
} else {
(usage, 0)
},
None => (ReapedUsage { peak_rss_bytes: 0, ..usage }, 0),
}
} else {
(usage, 0)
};
let wall_ns: u64 = if timed && t1 >= t0 {
t1 - t0
} else {
0
};
let hw_sample: Option<HwSample> = match (hw_before, hw_after) {
(Some(b), Some(a)) => hw_extended_to_sample(rt::HwExtended::diff(a, b)),
_ => None,
};
Ok(ChildOutcome { usage: final_usage, wall_ns, stdout_bytes, digest, hw: hw_sample, rss_floor_bytes })
}

pub(crate) fn unix_run_hook_once(argv: &Vec<Str>, raw_cmd: &str, flag_name: &str, cwd: &Option<Str>, envp: &Vec<Str>, shell: &ShellMode) -> Result<(), Str> {
let prog: Str = argv[0].clone();
let outcome: ChildOutcome = match unix_run_child_no_hw(&prog, argv, envp, "/dev/null", StdoutMode::DevNull, cwd, false) {
Ok(o) => o,
Err(err) => return match err {
UnixRunError::Init(code) | UnixRunError::Spawn(code) => Err(rt::text(&[&flag_name, &": ", &format_spawn_error(raw_cmd, &prog, code, shell)])),
UnixRunError::Wait(code) => Err(rt::text(&[&flag_name, &": wait4 failed: ", &errno_msg(code)])),
UnixRunError::Pipe(code) | UnixRunError::Read(code) => Err(rt::text(&[&flag_name, &": ", &errno_msg(code)])),
},
};
if outcome.usage.exit_code != 0 {
return Err(rt::text(&[&flag_name, &" command '", &raw_cmd, &"' failed with exit ", &fmt_exit_code(outcome.usage.exit_code)]));
}
Ok(())
}

pub(crate) fn unix_run_timed_once(spec: &CommandSpec, exec_path: &str, round: u64, seq: u64, stdin_path: &str, stdout_mode: StdoutMode, cwd: &Option<Str>, envp: &Vec<Str>, shell: &ShellMode, hw: &HwCounters, measure_hw: bool) -> Result<TimedRun, Str> {
let outcome: ChildOutcome = match unix_run_child(exec_path, &spec.argv, envp, stdin_path, stdout_mode, cwd, true, hw, measure_hw) {
Ok(o) => o,
Err(err) => return match err {
UnixRunError::Init(code) => Err(rt::text(&[&"failed to configure spawn actions for '", &spec.label, &"': ", &errno_msg(code)])),
UnixRunError::Spawn(code) => Err(format_spawn_error(&spec.raw, exec_path, code, shell)),
UnixRunError::Wait(code) => Err(rt::text(&[&"wait4 failed for '", &spec.label, &"': ", &errno_msg(code)])),
UnixRunError::Pipe(code) => Err(rt::text(&[&"pipe failed for '", &spec.label, &"': ", &errno_msg(code)])),
UnixRunError::Read(code) => Err(rt::text(&[&"failed reading stdout pipe for '", &spec.label, &"': ", &errno_msg(code)])),
},
};
let floor: u64 = outcome.rss_floor_bytes;
Ok(TimedRun { sample: sample_from_outcome(round, seq, &outcome), rss_floor_bytes: floor })
}

pub(crate) fn unix_run_parity_capture(spec: &CommandSpec, exec_path: &str, verify_order: VerifyOrder, verify_hash: ParityHash, stdin_path: &str, cwd: &Option<Str>, envp: &Vec<Str>, shell: &ShellMode) -> Result<RawParityCapture, Str> {
let outcome: ChildOutcome = match unix_run_child_no_hw(exec_path, &spec.argv, envp, stdin_path, StdoutMode::Capture { order: verify_order, hash: verify_hash }, cwd, false) {
Ok(o) => o,
Err(err) => return match err {
UnixRunError::Pipe(code) => Err(rt::text(&[&"pipe failed for parity check: ", &errno_msg(code)])),
UnixRunError::Init(code) => Err(rt::text(&[&"failed to configure spawn actions for '", &spec.label, &"': ", &errno_msg(code)])),
UnixRunError::Spawn(code) => Err(format_spawn_error(&spec.raw, exec_path, code, shell)),
UnixRunError::Read(code) => Err(rt::text(&[&"failed reading stdout during parity check for '", &spec.label, &"': ", &errno_msg(code)])),
UnixRunError::Wait(code) => Err(rt::text(&[&"wait4 failed during parity check for '", &spec.label, &"': ", &errno_msg(code)])),
},
};
Ok(RawParityCapture { exit_code: outcome.usage.exit_code, stdout_bytes: outcome.stdout_bytes, digest: outcome.digest })
}
