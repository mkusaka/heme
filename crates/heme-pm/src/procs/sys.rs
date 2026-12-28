//! `apps/bpm/procs/sys.blood`.
use crate::*;

pub trait Procs: Send + Sync {
/// One reading of every process this user can see.
fn read(&self) -> Result<Reading, IoError> {
rt::service::undefined("Procs.read")
}
/// Every known uid's name.
fn users(&self) -> Map<u64, Str> {
rt::service::undefined("Procs.users")
}
/// Sends `sig` to `pid`; `EPERM` and `ESRCH` come back as they are.
fn signal(&self, pid: u32, sig: Signal) -> Result<(), Errno> {
rt::service::undefined("Procs.signal")
}
/// What the detail pane shows for `pid`: whatever of it this user may see.
fn detail(&self, pid: u32) -> Detail {
rt::service::undefined("Procs.detail")
}
/// When `pid` started (matching `Proc.start()`), read fresh; `None` once it is gone. A pid
/// and its start together name one process: a reused pid starts later, even in the same second.
fn start_time(&self, pid: u32) -> Option<StartTime> {
rt::service::undefined("Procs.start_time")
}
}
pub static PROCS: rt::service::Service<dyn Procs> = rt::service::Service::new();
pub mod procs {
use super::*;
/// One reading of every process this user can see.
pub fn read() -> Result<Reading, IoError> {
match PROCS.active() {
Some(layer) => layer.read(),
None => PROCS.required("Procs").read(),
}
}
/// Every known uid's name.
pub fn users() -> Map<u64, Str> {
match PROCS.active() {
Some(layer) => layer.users(),
None => PROCS.required("Procs").users(),
}
}
/// Sends `sig` to `pid`; `EPERM` and `ESRCH` come back as they are.
pub fn signal(pid: u32, sig: Signal) -> Result<(), Errno> {
match PROCS.active() {
Some(layer) => layer.signal(pid, sig),
None => PROCS.required("Procs").signal(pid, sig),
}
}
/// What the detail pane shows for `pid`: whatever of it this user may see.
pub fn detail(pid: u32) -> Detail {
match PROCS.active() {
Some(layer) => layer.detail(pid),
None => PROCS.required("Procs").detail(pid),
}
}
/// When `pid` started (matching `Proc.start()`), read fresh; `None` once it is gone. A pid
/// and its start together name one process: a reused pid starts later, even in the same second.
pub fn start_time(pid: u32) -> Option<StartTime> {
match PROCS.active() {
Some(layer) => layer.start_time(pid),
None => PROCS.required("Procs").start_time(pid),
}
}
}

pub struct SystemProcs;
impl SystemProcs {
pub fn provide() -> rt::service::Provided {
PROCS.provide_fixed(&(&Self as &dyn Procs))
}
}
impl Procs for SystemProcs {
fn read(&self) -> Result<Reading, IoError> {
let taken: u64 = rt::sys::clock::now();
let now: i64 = rt::sys::clock::wall().ns / 1_000_000_000;
match target_os() {
Os::Linux => linux_reading(taken, now),
Os::MacOs => Ok(match darwin_reading(taken, now) { Ok(v) => v, Err(Errno { code }) => return Err(rt::sys::io_of(code, "sysctl(KERN_PROC_ALL)")), }),
_ => Err(rt::sys::io_of(libc::ENOSYS, "process table")),
}
}
fn users(&self) -> Map<u64, Str> {
let mut b: Bytes = Bytes::with_capacity(4096);
match rt::sys::fs::read_into("/etc/passwd", &mut b) { Ok(()) => {}, Err(IoError { .. }) => b.clear(), };
let mut m: Map<u64, Str> = parse_passwd(&b);
// Darwin keeps people in Directory Services, not /etc/passwd: ask `dscl` once.
if cfg!(target_os = "macos") {
let cmd: Command = Command { program: Str::lit("/usr/bin/dscl"), args: vec![Str::lit("."), Str::lit("-list"), Str::lit("/Users"), Str::lit("UniqueID")], cwd: Str::lit("/"), stdout: Stream::Capture, stderr: Stream::Null, timeout_ns: 5_000_000_000, env: None, raw_win_args: None };
let listed: Str = match 'try_1: {
Ok((match rt::sys::process::run(&cmd) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }).stdout)
} { Ok(v) => v, // Without Directory Services a uid shows as its number; nothing else depends on it.
Err(rt::OneOf2::A(IoError { .. })) => return m, Err(rt::OneOf2::B(Nonzero { .. })) => return m, };
let ds: Map<u64, Str> = parse_dscl(&listed);
rt::sure(ds.for_each(|&uid, name: &Str| -> Result<_, std::convert::Infallible> { { if !m.contains(&uid) {
m.insert(uid, rt::owned(&name));
}; Ok(()) } }));
}
m
}
fn signal(&self, pid: u32, sig: Signal) -> Result<(), Errno> {
rt::sys::process::kill(pid as u64, sig.number())
}
fn detail(&self, pid: u32) -> Detail {
match target_os() {
Os::Linux => linux_detail(pid),
Os::MacOs => darwin_detail(pid),
_ => Detail { cwd: None, exe: None, fds: None, listening: Vec::new(), files: Vec::new() },
}
}
fn start_time(&self, pid: u32) -> Option<StartTime> {
match target_os() {
Os::Linux => linux_start_time(pid),
Os::MacOs => match darwin_kinfo_of(pid as i32) {
Some(p) => Some(p.start()),
None => None,
},
_ => None,
}
}
}

/// `pid`'s start from `/proc/<pid>/stat` and the boot time, the way `linux_reading` computes it.
pub fn linux_start_time(pid: u32) -> Option<StartTime> {
let mut buf: Bytes = Bytes::with_capacity(1024);
if !slurp(&rt::text(&[&"/proc/", &pid, &"/stat"]), &mut buf) {
return None;
}
let st: LinuxStat = parse_linux_stat(&buf)?;
if st.pid != pid || !slurp("/proc/stat", &mut buf) {
return None;
}
let (boot, _n) = parse_proc_stat(&buf);
let boot_unix: i64 = boot?;
Some(linux_start_of(boot_unix, st.start_ticks))
}

/// The most descriptors the detail pane looks at, and how many open files it names.
pub(crate) const DETAIL_FD_CAP: u64 = 4096;

pub(crate) const DETAIL_FILES: u64 = 8;

/// `/proc/<pid>/{cwd,exe,fd}` and the socket tables, joined on socket inode.
pub fn linux_detail(pid: u32) -> Detail {
let dir: Str = rt::text(&[&"/proc/", &pid]);
let mut d: Detail = Detail { cwd: None, exe: None, fds: None, listening: Vec::new(), files: Vec::new() };
d.cwd = rt::sys::fs::read_link(&rt::text(&[&dir, &"/cwd"])).ok();
d.exe = rt::sys::fs::read_link(&rt::text(&[&dir, &"/exe"])).ok();
let fds: Vec<DirEntry> = match rt::sys::fs::list(&rt::text(&[&dir, &"/fd"])) { Ok(v) => v, Err(IoError { .. }) => return d, };
d.fds = Some(fds.len() as u64);
let mut inodes: Map<u64, bool> = rt::Map::new();
for k in 0..(if (fds.len() as u64) < DETAIL_FD_CAP {
fds.len() as u64
} else {
DETAIL_FD_CAP
}) {
let link: Str = match rt::sys::fs::read_link(&rt::text(&[&dir, &"/fd/", &fds[k as usize].name])) { Ok(v) => v, Err(IoError { .. }) => continue, };
match socket_inode(&link) {
Some(ino) => {
inodes.insert(ino, true);
},
None => if link.starts_with("/") && (d.files.len() as u64) < DETAIL_FILES && !('find_3: { for f in d.files.iter() {
if *f == link {
break 'find_3 true;
}
}
false
 }) {
d.files.push(link);
},
}
}
if inodes.len() == 0 {
return d;
}
let mut buf: Bytes = Bytes::with_capacity((16 * 1024) as usize);
for &proto in PROTOS.iter() {
if !slurp(&rt::text(&[&"/proc/net/", &proto.name()]), &mut buf) {
continue;
}
for sock in parse_net(&buf, proto).iter() {
if inodes.contains(&sock.inode) {
d.listening.push(sock.clone());
}
}
}
d
}

/// Reads `path` into `buf` (cleared first); `false` when it is gone or unreadable, which for a
/// process that exited mid-reading is the ordinary case.
pub(crate) fn slurp(path: &str, buf: &mut Bytes) -> bool {
buf.clear();
match 'try_7: {
match rt::sys::fs::read_into(path, buf) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

/// One reading of Linux's `/proc`. A process that exits between the listing and its files is
/// left out; one whose `cmdline` this user may not read keeps empty arguments. Fails when
/// `/proc/stat` (`btime`) or `/proc/meminfo` (`MemTotal`) is missing or unreadable.
pub fn linux_reading(taken_ns: u64, now_unix: i64) -> Result<Reading, IoError> {
let mut buf: Bytes = Bytes::with_capacity(4096);
rt::sys::fs::read_into("/proc/stat", &mut buf)?;
let (b, n) = parse_proc_stat(&buf);
let Some(boot) = b else {
return Err(rt::sys::io(IoKind::Invalid, "/proc/stat"));
};
let ncpu: u32 = if n > 0 {
n
} else {
1
};
buf.clear();
rt::sys::fs::read_into("/proc/meminfo", &mut buf)?;
let Some(mem_total) = key_number(&buf, "MemTotal") else {
return Err(rt::sys::io(IoKind::Invalid, "/proc/meminfo"));
};
let mem_available: Option<u64> = key_number(&buf, "MemAvailable");
let load: Option<(u64, u64, u64)> = if slurp("/proc/loadavg", &mut buf) {
parse_loadavg(&buf)
} else {
None
};
let entries: Vec<DirEntry> = rt::sys::fs::list("/proc")?;
let mut procs: Vec<Proc> = Vec::with_capacity(entries.len());
let mut sbuf: Bytes = Bytes::with_capacity(1024);
for e in entries.iter() {
let name = e.name.as_bytes();
if matches!(dec_of(name, 0, name.len() as u64), None) {
continue;
}
let dir: Str = rt::text(&[&"/proc/", &e.name]);
if !slurp(&rt::text(&[&dir, &"/stat"]), &mut buf) {
continue;
}
let Some(st) = parse_linux_stat(&buf) else {
continue;
};
if !slurp(&rt::text(&[&dir, &"/status"]), &mut sbuf) {
continue;
}
let status: LinuxStatus = parse_linux_status(&sbuf);
let args: Vec<Str> = if slurp(&rt::text(&[&dir, &"/cmdline"]), &mut buf) {
parse_cmdline(&buf)
} else {
Vec::new()
};
procs.push(linux_proc(&st, status, args, boot));
}
Ok(Reading { procs, taken_ns, now_unix, ncpu, mem_total, mem_available, load, boot_unix: boot })
}
