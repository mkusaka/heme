//! Host facts recorded with a report, plus Linux-only CPU pinning and the exact RSS probe.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]
use crate::types::{Failure, HostInfo, POLICY_VERSION, gate};

pub fn load_1m() -> Option<f64> {
    let mut v = [0f64; 1];
    // SAFETY: `v` has room for the one element requested.
    let n = unsafe { libc::getloadavg(v.as_mut_ptr(), 1) };
    (n == 1 && v[0].is_finite() && v[0] >= 0.0).then_some(v[0])
}

fn uname() -> [String; 3] {
    // SAFETY: an all-zero utsname is a valid value of this plain C struct.
    let mut u: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: `u` is a valid out-pointer.
    unsafe { libc::uname(&mut u) };
    let text = |f: &[libc::c_char]| {
        let b: Vec<u8> = f
            .iter()
            .map(|c| c.to_ne_bytes()[0])
            .take_while(|c| *c != 0)
            .collect();
        String::from_utf8_lossy(&b).into_owned()
    };
    [text(&u.sysname), text(&u.release), text(&u.machine)]
}

fn cpu_model(cpuinfo: &str) -> Option<String> {
    cpuinfo.lines().map(str::trim).find_map(|l| {
        let known = ["model name", "Model", "Processor"];
        let v = l.split_once(':')?.1.trim();
        (known.iter().any(|k| l.starts_with(k)) && !v.is_empty()).then(|| v.into())
    })
}

/// The bracketed choice of `always [madvise] never`, or the whole text.
fn active_thp(text: &str) -> Option<String> {
    let t = text.trim();
    let inner = t
        .split_once('[')
        .and_then(|(_, r)| Some(r.split_once(']')?.0.trim()))
        .filter(|s| !s.is_empty());
    (!t.is_empty()).then(|| inner.unwrap_or(t).into())
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

pub fn detect() -> HostInfo {
    let [os, kernel, arch] = uname();
    let mut h = HostInfo {
        cpu: if cfg!(target_arch = "aarch64") {
            "Apple Silicon (arm64)".into()
        } else {
            "Apple x86_64".into()
        },
        cores: std::thread::available_parallelism().map_or(1, |n| n.get() as u64),
        runner_policy_version: POLICY_VERSION,
        ..Default::default()
    };
    if cfg!(target_os = "linux") {
        let sys = "/sys/devices/system/cpu";
        h.cpu = cpu_model(&read("/proc/cpuinfo")).unwrap_or_else(|| format!("Linux {arch}"));
        let gov = read(&format!("{sys}/cpu0/cpufreq/scaling_governor"));
        h.cpu_governor = Some(gov.trim().to_string()).filter(|s| !s.is_empty());
        h.smt_active = match read(&format!("{sys}/smt/active")).trim() {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        h.thp = active_thp(&read("/sys/kernel/mm/transparent_hugepage/enabled"));
    }
    (h.os, h.kernel, h.arch) = (os, kernel, arch);
    h
}

/// `(total, steal)` jiffies of the aggregate `cpu` row.
fn parse_stat(text: &str) -> Option<(u64, u64)> {
    let row = text
        .lines()
        .find_map(|l| l.strip_prefix("cpu").filter(|r| r.starts_with([' ', '\t'])))?;
    // Guest time (columns 9 and 10) is already part of user and nice.
    let v: Vec<u64> = row
        .split_whitespace()
        .take(8)
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let total = v.iter().try_fold(0u64, |a, b| a.checked_add(*b))?;
    Some((total, *v.get(7)?))
}

pub fn cpu_stat() -> Option<(u64, u64)> {
    parse_stat(&read("/proc/stat"))
}

pub fn steal_pct(before: Option<(u64, u64)>, after: Option<(u64, u64)>) -> Option<f64> {
    let (b, a) = (before?, after?);
    let total = a.0.checked_sub(b.0).filter(|t| *t > 0)?;
    let steal = a.1.checked_sub(b.1)?;
    Some((steal as f64 * 100.0 / total as f64).min(100.0))
}

pub fn temp_dir() -> String {
    let t = std::env::var("TMPDIR").unwrap_or_default();
    match t.trim_end_matches('/') {
        "" if t.is_empty() => "/tmp".into(),
        "" => "/".into(),
        d => d.into(),
    }
}

/// Restores the previous CPU affinity when dropped.
pub struct Pin {
    #[cfg(target_os = "linux")]
    saved: libc::cpu_set_t,
}

#[cfg(target_os = "linux")]
pub fn pin(cpu: u64) -> Result<Pin, Failure> {
    use crate::binary::os_text;
    let size = std::mem::size_of::<libc::cpu_set_t>();
    let fail = |f: &str| {
        let e = std::io::Error::last_os_error();
        gate(format!("--pin {cpu}: {f} failed: {}", os_text(&e)))
    };
    // SAFETY: an all-zero cpu_set_t is the empty set.
    let (mut saved, mut want): (libc::cpu_set_t, libc::cpu_set_t) = unsafe { std::mem::zeroed() };
    // SAFETY: `saved` is a valid out-pointer of `size` bytes.
    if unsafe { libc::sched_getaffinity(0, size, &mut saved) } != 0 {
        return Err(fail("sched_getaffinity"));
    }
    // SAFETY: the CLI limits `cpu` to 0..1024, the capacity of the set.
    unsafe { libc::CPU_SET(cpu as usize, &mut want) };
    // SAFETY: `want` is a valid set of `size` bytes.
    if unsafe { libc::sched_setaffinity(0, size, &want) } != 0 {
        return Err(fail("sched_setaffinity"));
    }
    Ok(Pin { saved })
}

#[cfg(target_os = "linux")]
impl Drop for Pin {
    fn drop(&mut self) {
        let size = std::mem::size_of::<libc::cpu_set_t>();
        // SAFETY: `saved` was filled in by sched_getaffinity.
        if unsafe { libc::sched_setaffinity(0, size, &self.saved) } != 0 {
            eprintln!(
                "hbench: warning: failed to restore CPU affinity: {}",
                crate::binary::os_text(&std::io::Error::last_os_error())
            );
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn pin(_cpu: u64) -> Result<Pin, Failure> {
    Err(gate("--pin is only supported on Linux"))
}

pub enum Probe {
    Measured(u64),
    /// ptrace is not permitted here, so there is no point in trying again.
    Denied,
    Unavailable,
}

/// Our own peak RSS. Linux folds it into a child's `ru_maxrss`, so a child reported at or below it
/// was not really measured.
pub fn rss_floor() -> u64 {
    if cfg!(target_os = "linux") {
        parse_hwm(&read("/proc/self/status")).unwrap_or(0)
    } else {
        0
    }
}

fn parse_hwm(status: &str) -> Option<u64> {
    let v = status.lines().find_map(|l| l.strip_prefix("VmHWM:"))?;
    let kib: u64 = v.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kib.checked_mul(1024).filter(|b| *b > 0)
}

#[cfg(not(target_os = "linux"))]
pub fn probe_rss(_l: &crate::exec::Launch) -> Probe {
    Probe::Unavailable
}

/// Runs the command once under ptrace and reads each process's peak RSS just before it exits.
#[cfg(target_os = "linux")]
pub fn probe_rss(l: &crate::exec::Launch) -> Probe {
    use std::os::unix::process::CommandExt;
    let none = std::ptr::null_mut::<libc::c_void>();
    let Ok(mut cmd) = l.command() else {
        return Probe::Unavailable;
    };
    // SAFETY: PTRACE_TRACEME is a single async-signal-safe system call without pointers.
    unsafe {
        cmd.pre_exec(|| match libc::ptrace(libc::PTRACE_TRACEME, 0, 0, 0) {
            -1 => Err(std::io::Error::from_raw_os_error(libc::EPERM)),
            _ => Ok(()),
        });
    }
    // The tracee stops with SIGTRAP right after a successful exec.
    let root = match cmd.spawn() {
        Ok(c) => c.id() as i32,
        Err(e) if e.raw_os_error() == Some(libc::EPERM) => return Probe::Denied,
        Err(_) => return Probe::Unavailable,
    };
    let wait = |pid: i32, st: &mut i32| loop {
        // SAFETY: `st` is a valid out-pointer.
        let r = unsafe { libc::waitpid(pid, st, libc::__WALL) };
        if r >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return r;
        }
    };
    let resume = |pid: i32, sig: i32| {
        // SAFETY: PTRACE_CONT takes no pointers; `pid` is a stopped tracee of ours.
        unsafe { libc::ptrace(libc::PTRACE_CONT, pid, none, sig as libc::c_long) };
    };
    let kill = |pid: i32| {
        // SAFETY: kill has no memory-safety preconditions; `pid` is one of our tracees.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    };
    let mut st = 0;
    if wait(root, &mut st) != root || !libc::WIFSTOPPED(st) {
        return Probe::Unavailable;
    }
    let opts = libc::PTRACE_O_TRACEEXIT
        | libc::PTRACE_O_TRACEEXEC
        | libc::PTRACE_O_TRACEFORK
        | libc::PTRACE_O_TRACEVFORK
        | libc::PTRACE_O_TRACECLONE
        | libc::PTRACE_O_EXITKILL;
    // SAFETY: PTRACE_SETOPTIONS takes a flag word, no pointers.
    if unsafe { libc::ptrace(libc::PTRACE_SETOPTIONS, root, none, opts as libc::c_long) } < 0 {
        kill(root);
        wait(root, &mut st);
        return Probe::Denied;
    }
    let mut seen = vec![root];
    let mut peak = 0;
    resume(root, 0);
    loop {
        let pid = wait(-1, &mut st);
        if pid <= 0 {
            break;
        }
        if !libc::WIFSTOPPED(st) {
            seen.retain(|p| *p != pid);
            if pid == root {
                break;
            }
            continue;
        }
        let event = st >> 16;
        if event == libc::PTRACE_EVENT_EXIT {
            let status = read(&format!("/proc/{pid}/status"));
            peak = parse_hwm(&status).unwrap_or(0).max(peak);
        }
        let mut sig = if event == 0 { libc::WSTOPSIG(st) } else { 0 };
        // A new tracee announces itself with a SIGSTOP that must not be delivered.
        if sig == libc::SIGSTOP && !seen.contains(&pid) {
            seen.push(pid);
            sig = 0;
        }
        resume(pid, sig);
    }
    // Do not leave a daemonized descendant stopped or unreaped.
    seen.iter().copied().for_each(kill);
    loop {
        let pid = wait(-1, &mut st);
        if pid <= 0 {
            break;
        }
        if libc::WIFSTOPPED(st) {
            kill(pid);
            resume(pid, 0);
        }
    }
    if peak > 0 {
        Probe::Measured(peak)
    } else {
        Probe::Unavailable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_text_formats() {
        assert_eq!(
            cpu_model("processor : 0\nmodel name\t: AMD EPYC\n").as_deref(),
            Some("AMD EPYC")
        );
        assert_eq!(cpu_model("model name :\n"), None);
        assert_eq!(
            active_thp("always [madvise] never\n").as_deref(),
            Some("madvise")
        );
        assert_eq!(active_thp(" \n"), None);
        assert_eq!(parse_hwm("VmPeak: 9 kB\nVmHWM:\t  12 kB\n"), Some(12288));
        assert_eq!(parse_hwm("VmHWM: 12 MB\n"), None);
    }

    #[test]
    fn steal_is_a_share_of_the_delta() {
        let s = parse_stat("cpu  10 0 10 70 0 0 0 10 5 5\ncpu0 1 1\n");
        assert_eq!(s, Some((100, 10)));
        assert_eq!(parse_stat("cpu0 1 2 3 4 5 6 7 8\n"), None);
        assert_eq!(parse_stat("cpu 1 2 3\n"), None);
        assert_eq!(steal_pct(s, Some((200, 35))), Some(25.0));
        assert_eq!(steal_pct(s, s), None);
        assert_eq!(steal_pct(None, s), None);
    }

    #[test]
    fn host_is_described() {
        let h = detect();
        assert!(!h.os.is_empty() && !h.arch.is_empty() && h.cores > 0);
        assert!(load_1m().is_some());
    }
}
