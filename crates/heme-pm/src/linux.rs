//! Linux: `/proc`. The parsers are pure so that hostile process names can be tested.
use crate::procs::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::Instant;

/// The kernel exports every tick count in these units on all architectures.
const HZ: u64 = 100;
const PF_KTHREAD: u64 = 0x0020_0000;

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[derive(Debug, PartialEq)]
struct Stat {
    name: String,
    kernel: bool,
    state: State,
    ppid: u32,
    ticks: u64,
    threads: u32,
    start: u64,
}

/// The name lies between the first `(` and the last `)`, because it may contain either.
fn parse_stat(b: &[u8]) -> Option<Stat> {
    let open = b.iter().position(|c| *c == b'(')?;
    let close = b.iter().rposition(|c| *c == b')')?;
    let name = text(b.get(open + 1..close)?);
    let rest = std::str::from_utf8(&b[close + 1..]).ok()?;
    let f: Vec<&str> = rest.split_ascii_whitespace().collect();
    if f.len() < 20 {
        return None;
    }
    let n = |i: usize| number(f[i]).unwrap_or(0);
    number(std::str::from_utf8(&b[..open]).ok()?.trim_end())?;
    Some(Stat {
        name,
        kernel: n(6) & PF_KTHREAD != 0,
        state: match f[0].as_bytes()[0] {
            b'R' => State::Running,
            b'S' | b'W' => State::Sleeping,
            b'D' | b'K' => State::DiskSleep,
            b'T' => State::Stopped,
            b't' => State::Traced,
            b'Z' => State::Zombie,
            b'X' | b'x' => State::Dead,
            b'I' => State::Idle,
            _ => State::Unknown,
        },
        ppid: n(1) as u32,
        ticks: n(11).saturating_add(n(12)),
        threads: number(f[17]).unwrap_or(1) as u32,
        start: n(19),
    })
}

/// The words after `key:` in `/proc` key-value text.
fn field<'a>(s: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    let line = s
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'));
    line.unwrap_or("").split_ascii_whitespace()
}

/// A decimal number and nothing else.
fn number(s: &str) -> Option<u64> {
    s.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| s.parse().ok())?
}

/// The number after `key:`, in bytes when its unit is kB.
fn key_number(s: &str, key: &str) -> Option<u64> {
    let mut words = field(s, key);
    let n = number(words.next()?)?;
    Some(match words.next() {
        Some("kB") => n.saturating_mul(1024),
        _ => n,
    })
}

/// A number with up to two decimals, in hundredths.
fn hundredths(s: &str) -> Option<u64> {
    let (whole, part) = s.split_once('.').unwrap_or((s, "00"));
    let part = match part.len() {
        1 => number(part)? * 10,
        2 => number(part)?,
        _ => return None,
    };
    Some(number(whole)?.saturating_mul(100).saturating_add(part))
}

fn parse_load(s: &str) -> Option<[u64; 3]> {
    let mut w = s.split_ascii_whitespace().map(hundredths);
    Some([w.next()??, w.next()??, w.next()??])
}

/// User names by uid from `/etc/passwd`.
fn parse_passwd(s: &str) -> HashMap<u32, String> {
    let entries = s.lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
        let mut f = l.split(':');
        let name = f.next().filter(|n| !n.is_empty())?;
        Some((number(f.nth(1)?)? as u32, name.to_owned()))
    });
    entries.collect()
}

pub fn users() -> HashMap<u32, String> {
    parse_passwd(&text(&fs::read("/etc/passwd").unwrap_or_default()))
}

/// Boot time and number of processors from `/proc/stat`.
fn parse_boot(s: &str) -> (Option<i64>, u32) {
    let boot = s.lines().find_map(|l| l.strip_prefix("btime "));
    let is_cpu = |l: &&str| {
        l.strip_prefix("cpu")
            .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
    };
    (
        boot.and_then(|v| v.trim().parse().ok()),
        s.lines().filter(is_cpu).count() as u32,
    )
}

fn start_of(boot: i64, ticks: u64) -> Start {
    let usec = ticks % HZ * (1_000_000 / HZ);
    (boot.saturating_add((ticks / HZ) as i64), usec as u32)
}

fn parse_args(b: &[u8]) -> Vec<String> {
    if b.is_empty() {
        return vec![];
    }
    let b = b.strip_suffix(&[0]).unwrap_or(b);
    b.split(|c| *c == 0).map(text).collect()
}

/// Reads a file below `proc`. The error names it below `/proc`.
fn load_text(proc: &Path, path: &'static str) -> Result<String, ReadError> {
    let name = path.strip_prefix("/proc/").unwrap_or(path);
    fs::read_to_string(proc.join(name)).map_err(|e| (e.raw_os_error().unwrap_or(libc::EIO), path))
}

/// Effective and real user, and the resident set in bytes.
fn parse_status(s: &str) -> (u32, u32, u64) {
    let mut ids = field(s, "Uid").map(|w| number(w).unwrap_or(0) as u32);
    let ruid = ids.next().unwrap_or(0);
    let rss = key_number(s, "VmRSS").unwrap_or(0);
    (ids.next().unwrap_or(ruid), ruid, rss)
}

fn proc_of(pid: u32, st: Stat, status: &str, args: Vec<String>, boot: i64) -> Proc {
    let (uid, ruid, rss) = parse_status(status);
    Proc {
        pid,
        ppid: st.ppid,
        uid,
        ruid,
        kernel: st.kernel,
        state: st.state,
        threads: st.threads,
        cpu_ns: st.ticks.saturating_mul(1_000_000_000 / HZ),
        rss,
        start: start_of(boot, st.start),
        name: st.name,
        args,
    }
}

fn one(proc: &Path, pid: u32, boot: i64, with_args: bool) -> Option<Proc> {
    let dir = proc.join(pid.to_string());
    let st = parse_stat(&fs::read(dir.join("stat")).ok()?)?;
    let status = text(&fs::read(dir.join("status")).ok()?);
    let args = if with_args {
        fs::read(dir.join("cmdline")).unwrap_or_default()
    } else {
        vec![]
    };
    Some(proc_of(pid, st, &status, parse_args(&args), boot))
}

/// Reads every process. One that exits while its files are read is left out.
fn read_from(proc: &Path, with_args: bool) -> Result<Reading, ReadError> {
    let taken = Instant::now();
    let now = crate::sys::unix_time();
    let (boot, ncpu) = parse_boot(&load_text(proc, "/proc/stat")?);
    let boot = boot.ok_or((libc::EINVAL, "/proc/stat"))?;
    let mem = load_text(proc, "/proc/meminfo")?;
    let dir = fs::read_dir(proc).map_err(|e| (e.raw_os_error().unwrap_or(libc::EIO), "/proc"))?;
    let pids = dir.filter_map(|e| Some(number(e.ok()?.file_name().to_str()?)? as u32));
    Ok(Reading {
        procs: pids.filter_map(|p| one(proc, p, boot, with_args)).collect(),
        taken,
        now,
        ncpu: ncpu.max(1),
        mem_total: key_number(&mem, "MemTotal").ok_or((libc::EINVAL, "/proc/meminfo"))?,
        mem_available: key_number(&mem, "MemAvailable"),
        load: load_text(proc, "/proc/loadavg")
            .ok()
            .and_then(|s| parse_load(&s)),
    })
}

fn start_time_from(proc: &Path, pid: u32) -> Option<Start> {
    let st = parse_stat(&fs::read(proc.join(pid.to_string()).join("stat")).ok()?)?;
    let boot = parse_boot(&load_text(proc, "/proc/stat").ok()?).0?;
    Some(start_of(boot, st.start))
}

/// The inode in a descriptor's link when it is a socket.
fn socket_inode(link: &str) -> Option<u64> {
    number(link.strip_prefix("socket:[")?.strip_suffix(']')?)
}

fn detail_from(proc: &Path, pid: u32) -> Detail {
    let dir = proc.join(pid.to_string());
    let link = |p: &Path| Some(fs::read_link(p).ok()?.to_string_lossy().into_owned());
    let mut d = Detail {
        cwd: link(&dir.join("cwd")),
        exe: link(&dir.join("exe")),
        ..Detail::default()
    };
    let Ok(fds) = fs::read_dir(dir.join("fd")) else {
        return d;
    };
    let fds: Vec<_> = fds.flatten().collect();
    d.fds = Some(fds.len());
    let mut inodes = HashSet::new();
    for f in fds.iter().take(DETAIL_FDS) {
        let Some(l) = link(&f.path()) else {
            continue;
        };
        if let Some(inode) = socket_inode(&l) {
            inodes.insert(inode);
        } else if l.starts_with('/') && d.files.len() < DETAIL_FILES && !d.files.contains(&l) {
            d.files.push(l);
        }
    }
    if inodes.is_empty() {
        return d;
    }
    for proto in ["tcp", "tcp6", "udp", "udp6"] {
        let table = fs::read_to_string(proc.join("net").join(proto)).unwrap_or_default();
        let found = table.lines().skip(1).filter_map(|l| socket(l, proto));
        let ours = found.filter(|(i, _)| inodes.contains(i));
        d.listening.extend(ours.map(|(_, s)| s));
    }
    d
}

pub fn read(with_args: bool) -> Result<Reading, ReadError> {
    read_from(Path::new("/proc"), with_args)
}

pub fn start_time(pid: u32) -> Option<Start> {
    start_time_from(Path::new("/proc"), pid)
}

pub fn detail(pid: u32) -> Detail {
    detail_from(Path::new("/proc"), pid)
}

/// An address and port as `/proc/net` writes them, and the port.
fn parse_address(s: &str) -> Option<(String, u16)> {
    let (ip, port) = s.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    // Each 32-bit word is printed in the machine's own byte order.
    let mut bytes = vec![];
    for i in (0..ip.len()).step_by(8) {
        let word = u32::from_str_radix(ip.get(i..i + 8)?, 16).ok()?;
        bytes.extend_from_slice(&word.to_ne_bytes());
    }
    Some((address(&bytes, port)?, port))
}

/// One line of `/proc/net/{tcp,tcp6,udp,udp6}`: listening TCP or bound UDP, with its inode.
fn socket(line: &str, proto: &'static str) -> Option<(u64, Socket)> {
    let f: Vec<&str> = line.split_ascii_whitespace().collect();
    if f.len() < 10 || (proto.starts_with("tcp") && f[3] != "0A") {
        return None;
    }
    let (addr, port) = parse_address(f[1])?;
    if port == 0 && proto.starts_with("udp") {
        return None;
    }
    Some((f[9].parse().ok()?, Socket { proto, addr }))
}

#[cfg(test)]
#[path = "linux_tests.rs"]
pub mod blood;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_forge_fields() {
        let line = b"42 (a) R 1 () S 7 1 1 0 -1 2097152 0 0 0 0 3 4 0 0 20 0 5 0 250 0 0";
        let s = parse_stat(line).unwrap();
        assert_eq!(
            (&s.name[..], s.ppid, s.ticks, s.threads),
            ("a) R 1 (", 7, 7, 5)
        );
        assert!(s.kernel && s.state == State::Sleeping);
        assert_eq!(start_of(1000, s.start), (1002, 500_000));
        assert!(parse_stat(b"1 (x").is_none());
    }

    #[test]
    fn text_tables_parse() {
        assert_eq!(parse_load("0.52 1.2 3.00 1/2 3"), Some([52, 120, 300]));
        assert_eq!(
            parse_boot("cpu 1\ncpu0 1\ncpu1 1\nbtime 77\n"),
            (Some(77), 2)
        );
        assert_eq!(key_number("A: 1 kB\nVmRSS:\t 8 kB\n", "VmRSS"), Some(8192));
        assert_eq!(parse_args(b"a\0\0b\0"), ["a", "", "b"]);
        let l = "0: 0100007F:1F90 00000000:0000 0A 0:0 0:0 0 0 0 99 1";
        let (inode, s) = socket(l, "tcp").unwrap();
        assert_eq!((inode, &s.addr[..]), (99, "127.0.0.1:8080"));
    }
}
