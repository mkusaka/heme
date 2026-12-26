//! What one reading of the process table holds, and how two readings become rates.
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Running,
    Sleeping,
    // Only Linux reports these three.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    DiskSleep,
    Stopped,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Traced,
    Zombie,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Dead,
    Idle,
    Unknown,
}

impl State {
    pub fn letter(self) -> char {
        match self {
            State::Running => 'R',
            State::Sleeping => 'S',
            State::DiskSleep => 'D',
            State::Stopped => 'T',
            State::Traced => 't',
            State::Zombie => 'Z',
            State::Dead => 'X',
            State::Idle => 'I',
            State::Unknown => '?',
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Sleeping => "sleeping",
            State::DiskSleep => "disk-sleep",
            State::Stopped => "stopped",
            State::Traced => "traced",
            State::Zombie => "zombie",
            State::Dead => "dead",
            State::Idle => "idle",
            State::Unknown => "unknown",
        }
    }
}

/// Start time in seconds and microseconds. Together with the pid it names one process, because
/// a reused pid starts later.
pub type Start = (i64, u32);

/// One process at one instant. Names and arguments are chosen by the process and not escaped.
#[derive(Clone)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    /// Effective and real user.
    pub uid: u32,
    pub ruid: u32,
    pub kernel: bool,
    pub state: State,
    pub threads: u32,
    pub cpu_ns: u64,
    pub rss: u64,
    pub start: Start,
    pub name: String,
    /// Empty for kernel threads and for processes this user may not inspect.
    pub args: Vec<String>,
}

#[derive(Clone)]
pub struct Reading {
    pub procs: Vec<Proc>,
    pub taken: std::time::Instant,
    pub now: i64,
    pub ncpu: u32,
    pub mem_total: u64,
    pub mem_available: Option<u64>,
    /// Load averages in hundredths.
    pub load: Option<[u64; 3]>,
}

/// A failed reading: errno and what was being read.
pub type ReadError = (i32, &'static str);

#[derive(Clone)]
pub struct Row {
    pub p: Proc,
    pub user: String,
    /// Tenths of a percent of one core.
    pub cpu: u64,
    /// Tenths of a percent of physical memory.
    pub mem: u64,
    pub elapsed: u64,
}

impl Row {
    /// The arguments joined by spaces, or `[name]` without any. Not escaped.
    pub fn command(&self) -> String {
        if self.p.args.is_empty() {
            format!("[{}]", self.p.name)
        } else {
            self.p.args.join(" ")
        }
    }
}

/// `part / whole` in rounded tenths of a percent.
fn share(part: u64, whole: u64) -> u64 {
    if whole == 0 {
        return 0;
    }
    let v = (part as u128 * 1000 + whole as u128 / 2) / whole as u128;
    v.min(u64::MAX as u128) as u64
}

/// The rows of `cur`, with rates measured against the same processes in `prev`.
pub fn rows(prev: &Reading, cur: &Reading, users: &mut Users) -> Vec<Row> {
    let before: HashMap<(u32, Start), u64> = prev
        .procs
        .iter()
        .map(|p| ((p.pid, p.start), p.cpu_ns))
        .collect();
    let gap = cur.taken.saturating_duration_since(prev.taken).as_nanos() as u64;
    let row = |p: &Proc| Row {
        user: users.name(p.uid),
        cpu: match before.get(&(p.pid, p.start)) {
            Some(ns) => share(p.cpu_ns.saturating_sub(*ns), gap),
            None => 0,
        },
        mem: share(p.rss, cur.mem_total),
        elapsed: (cur.now - p.start.0).max(0) as u64,
        p: p.clone(),
    };
    cur.procs.iter().map(row).collect()
}

/// CPU of the whole machine in tenths of a percent, memory in use, and total memory.
#[derive(Clone, Copy, Default)]
pub struct Totals {
    pub cpu: u64,
    pub used: u64,
    pub total: u64,
}

pub fn totals(cur: &Reading, rows: &[Row]) -> Totals {
    let cpu = rows.iter().map(|r| r.cpu).fold(0, u64::saturating_add);
    let rss = rows.iter().map(|r| r.p.rss).fold(0, u64::saturating_add);
    Totals {
        cpu: (cpu / cur.ncpu.max(1) as u64).min(1000),
        used: cur
            .mem_available
            .map_or(rss, |a| cur.mem_total.saturating_sub(a)),
        total: cur.mem_total,
    }
}

/// User names, looked up once per uid.
pub struct Users(HashMap<u32, String>);

impl Users {
    pub fn load() -> Users {
        Users(crate::sys::users())
    }

    #[cfg(test)]
    pub fn of(names: &[(u32, &str)]) -> Users {
        Users(names.iter().map(|(u, n)| (*u, (*n).into())).collect())
    }

    fn name(&mut self, uid: u32) -> String {
        let find = || crate::sys::user_name(uid).unwrap_or_else(|| uid.to_string());
        self.0.entry(uid).or_insert_with(find).clone()
    }
}

/// An open socket that others can reach.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Socket {
    pub proto: &'static str,
    pub addr: String,
}

/// More about one process, as far as this user may see it.
#[derive(Default, Clone)]
pub struct Detail {
    pub cwd: Option<String>,
    pub exe: Option<String>,
    /// Number of open descriptors.
    pub fds: Option<usize>,
    pub listening: Vec<Socket>,
    pub files: Vec<String>,
}

pub const DETAIL_FILES: usize = 8;
pub const DETAIL_FDS: usize = 4096;

/// Formats a 4 or 16 byte address in network order.
pub fn address(ip: &[u8], port: u16) -> Option<String> {
    if let Ok(v4) = <[u8; 4]>::try_from(ip) {
        return Some(format!("{}:{port}", std::net::Ipv4Addr::from(v4)));
    }
    let v6 = std::net::Ipv6Addr::from(<[u8; 16]>::try_from(ip).ok()?);
    if v6.is_unspecified() || v6.is_loopback() {
        return Some(format!("[{v6}]:{port}"));
    }
    // Other addresses are written in full, without `::`.
    let groups = v6.segments().map(|g| format!("{g:x}"));
    Some(format!("[{}]:{port}", groups.join(":")))
}

pub const SIGNALS: [(&str, libc::c_int); 6] = [
    ("TERM", libc::SIGTERM),
    ("KILL", libc::SIGKILL),
    ("INT", libc::SIGINT),
    ("HUP", libc::SIGHUP),
    ("STOP", libc::SIGSTOP),
    ("CONT", libc::SIGCONT),
];

#[cfg(test)]
pub fn sample(pid: u32, ppid: u32, name: &str) -> Row {
    Row {
        p: Proc {
            pid,
            ppid,
            uid: 501,
            ruid: 501,
            kernel: false,
            state: State::Sleeping,
            threads: 1,
            cpu_ns: 0,
            rss: 0,
            start: (100, 0),
            name: name.into(),
            args: vec![],
        },
        user: "me".into(),
        cpu: 0,
        mem: 0,
        elapsed: 0,
    }
}

#[cfg(test)]
#[path = "procs_tests.rs"]
pub mod blood;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn reading(taken: Instant, start: Start, cpu_ns: u64) -> Reading {
        let mut p = sample(7, 1, "x").p;
        (p.start, p.cpu_ns, p.rss) = (start, cpu_ns, 50);
        Reading {
            procs: vec![p],
            taken,
            now: 160,
            ncpu: 2,
            mem_total: 1000,
            mem_available: None,
            load: None,
        }
    }

    #[test]
    fn rates_compare_the_same_process_only() {
        let t = Instant::now();
        let later = t + Duration::from_secs(1);
        let a = reading(t, (100, 5), 0);
        let mut users = Users::of(&[]);
        let b = reading(later, (100, 5), 1_500_000_000);
        let r = rows(&a, &b, &mut users);
        assert_eq!((r[0].cpu, r[0].mem, r[0].elapsed), (1500, 50, 60));
        assert_eq!(totals(&b, &r).cpu, 750);
        // The same pid with another start time is a new process.
        let c = reading(later, (100, 6), 1_500_000_000);
        assert_eq!(rows(&a, &c, &mut users)[0].cpu, 0);
    }

    #[test]
    fn addresses_are_bracketed() {
        assert_eq!(address(&[127, 0, 0, 1], 80).unwrap(), "127.0.0.1:80");
        let mut ip = [0; 16];
        assert_eq!(address(&ip, 1).unwrap(), "[::]:1");
        (ip[0], ip[15]) = (0xfe, 1);
        assert_eq!(address(&ip, 2).unwrap(), "[fe00:0:0:0:0:0:0:1]:2");
    }
}
