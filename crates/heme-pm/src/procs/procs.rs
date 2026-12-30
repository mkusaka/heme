//! `apps/bpm/procs/procs.blood`.
use crate::*;

/// A process's scheduling state as the kernel names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
Running,
Sleeping,
DiskSleep,
Stopped,
Traced,
Zombie,
Dead,
Idle,
Unknown,
}
rt::shown_piece!(State);
impl std::fmt::Display for State {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
State::Running => f.write_str("State.Running"),
State::Sleeping => f.write_str("State.Sleeping"),
State::DiskSleep => f.write_str("State.DiskSleep"),
State::Stopped => f.write_str("State.Stopped"),
State::Traced => f.write_str("State.Traced"),
State::Zombie => f.write_str("State.Zombie"),
State::Dead => f.write_str("State.Dead"),
State::Idle => f.write_str("State.Idle"),
State::Unknown => f.write_str("State.Unknown"),
}
}
}

/// The one-letter form `ps` and `/proc/<pid>/stat` use, and its long name.
pub(crate) const STATE_NAMES: [(u8, &str); 9] = [(b'R', "running"), (b'S', "sleeping"), (b'D', "disk-sleep"), (b'T', "stopped"), (b't', "traced"), (b'Z', "zombie"), (b'X', "dead"), (b'I', "idle"), (b'?', "unknown")];

pub(crate) fn state_index(s: State) -> u64 {
match s {
State::Running => 0,
State::Sleeping => 1,
State::DiskSleep => 2,
State::Stopped => 3,
State::Traced => 4,
State::Zombie => 5,
State::Dead => 6,
State::Idle => 7,
State::Unknown => 8,
}
}

impl State {
pub fn letter(self) -> u8 {
STATE_NAMES[state_index(self) as usize].0
}
}

impl State {
pub fn name(self) -> Str {
Str::from(STATE_NAMES[state_index(self) as usize].1)
}
}

/// The state a `/proc/<pid>/stat` letter names (`W` paging and `K` wakekill are folded the way
/// current kernels report them).
pub fn state_of_letter(b: u8) -> State {
match b {
b'R' => State::Running,
b'S' => State::Sleeping,
b'D' => State::DiskSleep,
b'T' => State::Stopped,
b't' => State::Traced,
b'Z' => State::Zombie,
b'X' | b'x' => State::Dead,
b'I' => State::Idle,
b'W' => State::Sleeping,
b'K' => State::DiskSleep,
_ => State::Unknown,
}
}

/// Whether a process runs a program or is a thread of the kernel itself (Linux `kworker`s and
/// the rest under `kthreadd`, Darwin's `kernel_task`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
User,
Kernel,
}
rt::shown_piece!(Kind);
impl std::fmt::Display for Kind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Kind::User => f.write_str("Kind.User"),
Kind::Kernel => f.write_str("Kind.Kernel"),
}
}
}

/// When a process started, at up to microsecond resolution (`usec` in `0..1_000_000`).
/// A pid together with its start time identifies one process; a reused pid starts later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StartTime {
pub secs: i64,
pub usec: u32,
}
rt::shown_piece!(StartTime);
impl std::fmt::Display for StartTime {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "StartTime {{ secs: {}, usec: {} }}", self.secs, self.usec)
}
}

/// One process at one instant. `cpu_ns` is the user plus system time it has used since it
/// started; `name` and `args` are the kernel's bytes decoded lossily and NOT escaped: they are
/// attacker-controlled, so every renderer escapes them (`bpm.esc`).
#[derive(Clone, Debug)]
pub struct Proc {
pub pid: u32,
pub ppid: u32,
/// The effective uid: whose rights it runs with (a setuid binary runs as its owner).
pub uid: u32,
/// The real uid: who started it.
pub ruid: u32,
pub kind: Kind,
pub state: State,
pub threads: u32,
pub cpu_ns: u64,
pub rss_bytes: u64,
/// Wall-clock start, seconds since the Unix epoch.
pub start_unix: i64,
/// Sub-second fraction of `start_unix`, in microseconds (`0..1_000_000`).
pub start_usec: u32,
pub name: Str,
/// `argv` as the process left it; empty for kernel threads and processes we may not read.
pub args: Vec<Str>,
/// Account name when the backend resolves owners directly (Windows SIDs, which have no
/// collision-free 32-bit uid table); `None` looks `uid` up in `Procs.users()`.
pub user: Option<Str>,
}

impl Proc {
pub fn start(&self) -> StartTime {
StartTime { secs: self.start_unix, usec: self.start_usec }
}
}

/// One reading of the whole machine. `taken_ns` is the monotonic clock at the reading, so two
/// readings give the elapsed time a rate divides by.
#[derive(Debug)]
pub struct Reading {
pub procs: Vec<Proc>,
pub taken_ns: u64,
pub now_unix: i64,
pub ncpu: u32,
pub mem_total: u64,
/// What the kernel says could be handed out without swapping, where it says so.
pub mem_available: Option<u64>,
/// Load averages over 1, 5 and 15 minutes in hundredths, where the platform reports them.
pub load: Option<(u64, u64, u64)>,
pub boot_unix: i64,
}

/// The signals `bpm` offers. Numbers differ between Linux and Darwin only for `Stop`/`Cont`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
Term,
Kill,
Int,
Hup,
Stop,
Cont,
}
rt::shown_piece!(Signal);
impl std::fmt::Display for Signal {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Signal::Term => f.write_str("Signal.Term"),
Signal::Kill => f.write_str("Signal.Kill"),
Signal::Int => f.write_str("Signal.Int"),
Signal::Hup => f.write_str("Signal.Hup"),
Signal::Stop => f.write_str("Signal.Stop"),
Signal::Cont => f.write_str("Signal.Cont"),
}
}
}

pub const SIGNALS: [Signal; 6] = [Signal::Term, Signal::Kill, Signal::Int, Signal::Hup, Signal::Stop, Signal::Cont];

impl Signal {
pub fn name(self) -> Str {
match self {
Signal::Term => Str::lit("TERM"),
Signal::Kill => Str::lit("KILL"),
Signal::Int => Str::lit("INT"),
Signal::Hup => Str::lit("HUP"),
Signal::Stop => Str::lit("STOP"),
Signal::Cont => Str::lit("CONT"),
}
}
}

impl Signal {
/// The signal's number on this host.
pub fn number(self) -> i32 {
let darwin: bool = cfg!(target_os = "macos");
match self {
Signal::Term => 15,
Signal::Kill => 9,
Signal::Int => 2,
Signal::Hup => 1,
Signal::Stop => if darwin {
17
} else {
19
},
Signal::Cont => if darwin {
19
} else {
18
},
}
}
}

/// A process with its rates over the interval between two readings. `cpu_tenths` is tenths of a
/// percent of ONE core (1000 is one core busy, a 4-thread spinner reads 4000); `mem_tenths` is
/// tenths of a percent of physical memory.
#[derive(Debug)]
pub struct Row {
pub pid: u32,
pub ppid: u32,
/// Effective uid, which `user` names; `ruid` is the real one.
pub uid: u32,
pub ruid: u32,
pub kind: Kind,
pub user: Str,
pub state: State,
pub threads: u32,
pub cpu_tenths: u64,
pub rss_bytes: u64,
pub mem_tenths: u64,
pub start_unix: i64,
pub start_usec: u32,
pub elapsed_secs: u64,
pub name: Str,
pub args: Vec<Str>,
}

impl Row {
pub fn start(&self) -> StartTime {
StartTime { secs: self.start_unix, usec: self.start_usec }
}
}

/// Totals across one interval for a header: machine CPU in tenths of a percent of the WHOLE
/// machine, and memory in use.
#[derive(Clone, Copy, Debug)]
pub struct Totals {
pub cpu_tenths: u64,
pub mem_used: u64,
pub mem_total: u64,
}

/// `part / whole` in tenths of a percent, rounded, 0 when there is no whole, saturating at `std.u64.MAX`.
pub fn tenths_of(part: u64, whole: u64) -> u64 {
if whole == 0 {
return 0;
}
let prod: rt::u64_::Wide = rt::u64_::mul_wide(part, 1000);
let (lo, carry): (u64, u64) = rt::u64_::add_carry(prod.lo, whole / 2, 0);
match 'try_1: {
Ok((match rt::u64_::div_rem_wide(rt::u64_::Wide { hi: prod.hi + carry, lo }, whole) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }).0)
} { Ok(v) => v, Err(rt::OneOf2::A(DivByZero {  })) => 0, Err(rt::OneOf2::B(Overflow {  })) => u64::MAX, }
}

/// The CPU rate between `before` and `after` cpu times over `elapsed_ns`, in tenths of a percent
/// of one core. A counter that went backwards (a reused pid) reads 0.
pub fn cpu_rate(before: u64, after: u64, elapsed_ns: u64) -> u64 {
if after <= before || elapsed_ns == 0 {
return 0;
}
tenths_of(after - before, elapsed_ns)
}

/// The rows of `cur`, each with its CPU rate measured against the same process in `prev` (same
/// pid AND same start time, so a reused pid starts from zero). `users` names uids; a uid with no
/// name shows as its number.
pub fn rows_of(prev: &Reading, cur: &Reading, users: &Map<u64, Str>) -> Vec<Row> {
let mut before: Map<u64, (u64, StartTime)> = rt::Map::with_capacity(prev.procs.len() as u64);
for p in prev.procs.iter() {
before.insert(p.pid as u64, (p.cpu_ns, p.start()));
}
let elapsed: u64 = if cur.taken_ns > prev.taken_ns {
cur.taken_ns - prev.taken_ns
} else {
0
};
let mut out: Vec<Row> = Vec::with_capacity(cur.procs.len());
for p in cur.procs.iter() {
let rate: u64 = match before.get_cloned(&(p.pid as u64)) {
Some(seen) => {
let (ns, start) = seen;
if start == p.start() {
cpu_rate(ns, p.cpu_ns, elapsed)
} else {
0
}
},
None => 0,
};
let user: Str = match &p.user {
Some(n) => rt::owned(&n),
None => match users.get_cloned(&(p.uid as u64)) {
Some(n) => n,
None => rt::text(&[&p.uid]),
},
};
out.push(Row { pid: p.pid, ppid: p.ppid, uid: p.uid, ruid: p.ruid, kind: p.kind, user, state: p.state, threads: p.threads, cpu_tenths: rate, rss_bytes: p.rss_bytes, mem_tenths: tenths_of(p.rss_bytes, cur.mem_total), start_unix: p.start_unix, start_usec: p.start_usec, elapsed_secs: if cur.now_unix > p.start_unix {
(cur.now_unix - p.start_unix) as u64
} else {
0
}, name: p.name.clone(), args: rt::clone_vec(&p.args) });
}
out
}

/// The machine's totals over the interval `rows` were measured on: CPU is the sum of every
/// process's rate over the core count, memory what the kernel calls available, else the sum of
/// resident sets.
pub fn totals_of(cur: &Reading, rows: &[Row]) -> Totals {
let mut cpu: u64 = 0;
let mut rss: u64 = 0;
for r in rows.iter() {
cpu += r.cpu_tenths;
rss += r.rss_bytes;
}
let ncpu: u64 = if cur.ncpu == 0 {
1
} else {
cur.ncpu as u64
};
let used: u64 = match cur.mem_available {
Some(av) => if cur.mem_total > av {
cur.mem_total - av
} else {
0
},
None => rss,
};
let shown: u64 = cpu / ncpu;
Totals { cpu_tenths: if shown > 1000 {
1000
} else {
shown
}, mem_used: used, mem_total: cur.mem_total }
}
