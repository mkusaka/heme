//! macOS: one `sysctl(KERN_PROC_ALL)` for the table, then libproc for what each process uses.
//! The kernel refuses the latter for other users' processes unless this runs as root.
use crate::procs::*;
use std::time::Instant;

// Layouts from the macOS SDK (<sys/sysctl.h>, <sys/proc_info.h>), the same on arm64 and x86_64.
const KINFO: usize = 648;
const CDIR_SIZE: usize = 2352;
const CDIR_PATH: usize = 152;
const VNODE_FD_SIZE: usize = 1200;
const VNODE_FD_TYPE: usize = 160;
const VNODE_FD_PATH: usize = 176;
const SOCKET_FD_SIZE: usize = 792;
const SOCKET_PROTOCOL: usize = 180;
const SOCKET_FAMILY: usize = 184;
const SOCKET_KIND: usize = 256;
const SOCKET_PORT: usize = 268;
/// Which IP versions the socket uses, as bits.
const SOCKET_VERSION: usize = 288;
const SOCKET_V6: usize = 312;
const SOCKET_V4: usize = 324;
const SOCKET_TCP_STATE: usize = 344;

const PIDLISTFDS: i32 = 1;
const PIDTASKINFO: i32 = 4;
const PIDVNODEPATHINFO: i32 = 9;
const PIDFDVNODEPATHINFO: i32 = 2;
const PIDFDSOCKETINFO: i32 = 3;

/// Descriptors that fit in the first attempt.
const FD_START: usize = 256;
/// Arguments beyond this many bytes are cut.
const ARGS_CAP: usize = 16 * 1024;

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .and_then(|s| s.try_into().ok())
        .map_or(0, u32::from_ne_bytes)
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8)
        .and_then(|s| s.try_into().ok())
        .map_or(0, u64::from_ne_bytes)
}

fn text(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// Fills `buf` and returns how many bytes the kernel wrote.
fn sysctl(mib: &[i32], buf: &mut [u8]) -> Result<usize, i32> {
    let mut mib = mib.to_vec();
    let mut len = buf.len();
    // SAFETY: `mib` and `buf` are live and passed with their exact lengths; nothing is set.
    let r = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as u32,
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if r == 0 {
        Ok(len.min(buf.len()))
    } else {
        Err(crate::sys::errno())
    }
}

fn table() -> Result<Vec<u8>, i32> {
    let mib = [libc::CTL_KERN, libc::KERN_PROC, libc::KERN_PROC_ALL, 0];
    let mut buf = vec![0; 1024 * KINFO];
    loop {
        match sysctl(&mib, &mut buf) {
            Ok(n) => {
                buf.truncate(n);
                return Ok(buf);
            }
            // The table did not fit.
            Err(libc::ENOMEM) if buf.len() < 256 << 20 => buf.resize(buf.len() * 2, 0),
            Err(e) => return Err(e),
        }
    }
}

/// Decodes one record of the process table; `None` when it is cut short.
fn from_kinfo(k: &[u8]) -> Option<Proc> {
    let k = k.get(..KINFO)?;
    let pid = u32_at(k, 40);
    Some(Proc {
        pid,
        ppid: u32_at(k, 560),
        uid: u32_at(k, 420),
        ruid: u32_at(k, 392),
        kernel: pid == 0,
        state: match k[36] {
            1 => State::Idle,
            2 => State::Running,
            3 => State::Sleeping,
            4 => State::Stopped,
            5 => State::Zombie,
            _ => State::Unknown,
        },
        threads: 0,
        cpu_ns: 0,
        rss: 0,
        start: (
            u64_at(k, 0) as i64,
            Some(u32_at(k, 8)).filter(|u| *u < 1_000_000).unwrap_or(0),
        ),
        name: text(&k[243..260]),
        args: vec![],
    })
}

/// Calls proc_pidinfo and returns how many bytes it wrote.
fn pidinfo(pid: i32, flavor: i32, buf: &mut [u8]) -> usize {
    // SAFETY: `buf` is live and passed with its length.
    let n =
        unsafe { libc::proc_pidinfo(pid, flavor, 0, buf.as_mut_ptr().cast(), buf.len() as i32) };
    n.max(0) as usize
}

const TASK_SIZE: usize = 96;

/// Adds what proc_pidinfo says about a process that it may describe.
fn apply_usage(p: &mut Proc, t: &[u8; TASK_SIZE], tick: (u32, u32)) {
    p.rss = u64_at(t, 8);
    p.threads = u32_at(t, 84);
    // The table says "running" for nearly every process, so ask for running threads instead.
    if p.state == State::Running && u32_at(t, 88) == 0 {
        p.state = State::Sleeping;
    }
    let ticks = u64_at(t, 16).saturating_add(u64_at(t, 24)) as u128;
    let ns = ticks * tick.0 as u128 / tick.1.max(1) as u128;
    p.cpu_ns = ns.min(u64::MAX as u128) as u64;
}

fn add_usage(p: &mut Proc, tick: (u32, u32)) {
    let mut t = [0u8; TASK_SIZE];
    if pidinfo(p.pid as i32, PIDTASKINFO, &mut t) == t.len() {
        apply_usage(p, &t, tick);
    } else if p.state == State::Running {
        p.state = State::Unknown;
    }
}

/// KERN_PROCARGS2: the argument count, the executable path, padding, then the arguments.
fn split_args(b: &[u8]) -> Vec<String> {
    let count = u32_at(b, 0) as usize;
    let Some(rest) = b.get(4..) else {
        return vec![];
    };
    let path = rest.iter().position(|c| *c == 0).unwrap_or(rest.len());
    let rest = &rest[path..];
    let pad = rest.iter().position(|c| *c != 0).unwrap_or(rest.len());
    let rest = &rest[pad..];
    let rest = rest.strip_suffix(&[0]).unwrap_or(rest);
    if rest.is_empty() {
        return vec![];
    }
    rest.split(|c| *c == 0).take(count).map(text).collect()
}

fn small(a: i32, b: i32) -> Vec<u8> {
    let mut buf = vec![0; 64];
    let n = sysctl(&[a, b], &mut buf).unwrap_or(0);
    buf.truncate(n);
    buf
}

fn parse_load(b: &[u8]) -> Option<[u64; 3]> {
    let scale = u64_at(b, 16);
    let one = |i| u32_at(b, i) as u64 * 100 / scale;
    (scale > 0).then(|| [one(0), one(4), one(8)])
}

/// Nanoseconds per mach tick, as a fraction.
fn timebase() -> (u32, u32) {
    #[repr(C)]
    struct Timebase {
        numer: u32,
        denom: u32,
    }
    unsafe extern "C" {
        fn mach_timebase_info(info: *mut Timebase) -> i32;
    }
    let mut t = Timebase { numer: 1, denom: 1 };
    // SAFETY: `t` has the C layout of mach_timebase_info_data_t and is only filled.
    unsafe { mach_timebase_info(&mut t) };
    (t.numer, t.denom)
}

/// Reads every process. Arguments cost one call each, so they are optional.
pub fn read(with_args: bool) -> Result<Reading, ReadError> {
    let taken = Instant::now();
    let now = crate::sys::unix_time();
    let tick = timebase();
    let table = table().map_err(|e| (e, "sysctl(KERN_PROC_ALL)"))?;
    let mut args = vec![0; ARGS_CAP];
    let procs = table.as_chunks::<KINFO>().0.iter().filter_map(|k| {
        let mut p = from_kinfo(k)?;
        add_usage(&mut p, tick);
        if with_args {
            let mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, p.pid as i32];
            if let Ok(n) = sysctl(&mib, &mut args) {
                p.args = split_args(&args[..n]);
            }
        }
        Some(p)
    });
    Ok(Reading {
        procs: procs.collect(),
        taken,
        now,
        ncpu: u32_at(&small(libc::CTL_HW, libc::HW_NCPU), 0),
        mem_total: u64_at(&small(libc::CTL_HW, libc::HW_MEMSIZE), 0),
        mem_available: None,
        load: parse_load(&small(libc::CTL_VM, libc::VM_LOADAVG)),
    })
}

pub fn start_time(pid: u32) -> Option<Start> {
    let mib = [
        libc::CTL_KERN,
        libc::KERN_PROC,
        libc::KERN_PROC_PID,
        i32::try_from(pid).ok()?,
    ];
    let mut k = [0; KINFO];
    let n = sysctl(&mib, &mut k).ok()?;
    Some(from_kinfo(&k[..n])?.start)
}

fn path_at(b: &[u8], at: usize) -> Option<String> {
    Some(text(b.get(at..at + 1024)?)).filter(|s| !s.is_empty())
}

/// The path of a descriptor when it is a regular file.
fn file_path(b: &[u8]) -> Option<String> {
    let whole = b.get(..VNODE_FD_SIZE)?;
    if u32_at(whole, VNODE_FD_TYPE) != 1 {
        return None;
    }
    path_at(whole, VNODE_FD_PATH).filter(|p| p.starts_with('/'))
}

/// The calls that describe one process. Each fills a buffer and returns how many bytes it wrote.
struct Ops {
    pidinfo: fn(i32, i32, &mut [u8]) -> usize,
    pidpath: fn(i32, &mut [u8]) -> usize,
    fdinfo: fn(i32, i32, i32, &mut [u8]) -> usize,
}

const LIVE: Ops = Ops {
    pidinfo,
    pidpath: |pid, buf| {
        // SAFETY: `buf` is live and passed with its length.
        let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
        n.max(0) as usize
    },
    fdinfo: |pid, fd, flavor, buf| {
        let (ptr, len) = (buf.as_mut_ptr().cast(), buf.len() as i32);
        // SAFETY: `buf` is live and passed with its length.
        let n = unsafe { libc::proc_pidfdinfo(pid, fd, flavor, ptr, len) };
        n.max(0) as usize
    },
};

pub fn detail(pid: u32) -> Detail {
    detail_with(&LIVE, i32::try_from(pid).unwrap_or(-1))
}

fn detail_with(ops: &Ops, pid: i32) -> Detail {
    let mut d = Detail::default();
    if pid < 0 {
        return d;
    }
    let mut cdir = vec![0; CDIR_SIZE];
    if (ops.pidinfo)(pid, PIDVNODEPATHINFO, &mut cdir) == CDIR_SIZE {
        d.cwd = path_at(&cdir, CDIR_PATH);
    }
    let mut exe = vec![0u8; 4096];
    let n = (ops.pidpath)(pid, &mut exe).min(exe.len());
    d.exe = Some(text(&exe[..n])).filter(|s| !s.is_empty());
    // The list grows until it fits.
    let mut fds = vec![0; FD_START * 8];
    let n = loop {
        let n = (ops.pidinfo)(pid, PIDLISTFDS, &mut fds);
        if n < fds.len() || fds.len() >= DETAIL_FDS * 8 {
            break n;
        }
        fds.resize(fds.len() * 2, 0);
    };
    if n == 0 {
        return d;
    }
    d.fds = Some(n / 8);
    let mut buf = vec![0; VNODE_FD_SIZE];
    for f in fds[..n].as_chunks::<8>().0 {
        let fd = u32_at(f, 0) as i32;
        match u32_at(f, 4) {
            1 if d.files.len() < DETAIL_FILES => {
                let b = &mut buf[..VNODE_FD_SIZE];
                if (ops.fdinfo)(pid, fd, PIDFDVNODEPATHINFO, b) == b.len()
                    && let Some(p) = file_path(b)
                    && !d.files.contains(&p)
                {
                    d.files.push(p);
                }
            }
            2 => {
                let b = &mut buf[..SOCKET_FD_SIZE];
                if (ops.fdinfo)(pid, fd, PIDFDSOCKETINFO, b) == b.len() {
                    d.listening.extend(socket(b));
                }
            }
            _ => {}
        }
    }
    d
}

/// A listening TCP socket or a bound UDP socket.
fn socket(b: &[u8]) -> Option<Socket> {
    let b = b.get(..SOCKET_FD_SIZE)?;
    let tcp = u32_at(b, SOCKET_KIND) == 2 && u32_at(b, SOCKET_TCP_STATE) == 1;
    let udp = u32_at(b, SOCKET_KIND) == 1 && u32_at(b, SOCKET_PROTOCOL) == libc::IPPROTO_UDP as u32;
    let port = u16::from_be_bytes([b[SOCKET_PORT], b[SOCKET_PORT + 1]]);
    if !(tcp || udp) || port == 0 {
        return None;
    }
    let version = b[SOCKET_VERSION];
    let (v4, ip) = match u32_at(b, SOCKET_FAMILY) as i32 {
        libc::AF_INET if version & 1 != 0 => (true, &b[SOCKET_V4..SOCKET_V4 + 4]),
        libc::AF_INET6 if version & 2 != 0 => (false, &b[SOCKET_V6..SOCKET_V6 + 16]),
        _ => return None,
    };
    let proto = match (tcp, v4) {
        (true, true) => "tcp",
        (true, false) => "tcp6",
        (false, true) => "udp",
        (false, false) => "udp6",
    };
    let addr = address(ip, port)?;
    Some(Socket { proto, addr })
}

#[cfg(test)]
#[path = "darwin_tests.rs"]
mod blood;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_follow_the_padded_path() {
        let mut b = 2u32.to_ne_bytes().to_vec();
        b.extend_from_slice(b"/bin/x\0\0\0\0x\0a b\0PATH=/\0");
        assert_eq!(split_args(&b), ["x", "a b"]);
        assert!(split_args(&b[..4]).is_empty() && split_args(b"").is_empty());
    }
}
