//! `apps/bpm/procs/darwin.blood`.
use crate::*;

/// `sizeof(struct kinfo_proc)` on 64-bit Darwin, and where each field this reads sits in it.
pub const KINFO_SIZE: u64 = 648;

pub(crate) const KI_START_SEC: u64 = 0;

/// `kp_proc.p_un.__p_starttime.tv_usec` (`suseconds_t`, 4 bytes on 64-bit Darwin).
pub(crate) const KI_START_USEC: u64 = 8;

pub(crate) const KI_STAT: u64 = 36;

pub(crate) const KI_PID: u64 = 40;

pub(crate) const KI_COMM: u64 = 243;

pub(crate) const KI_COMM_LEN: u64 = 17;

pub(crate) const KI_RUID: u64 = 392;

/// `kp_eproc.e_ucred.cr_uid`: the effective uid.
pub(crate) const KI_EUID: u64 = 420;

pub(crate) const KI_PPID: u64 = 560;

/// `sizeof(struct proc_taskinfo)` and its fields.
pub const TASKINFO_SIZE: u64 = 96;

pub(crate) const TI_RESIDENT: u64 = 8;

pub(crate) const TI_USER: u64 = 16;

pub(crate) const TI_SYSTEM: u64 = 24;

pub(crate) const TI_THREADS: u64 = 84;

pub(crate) const TI_RUNNING: u64 = 88;

pub(crate) const CTL_KERN: i32 = 1;

pub(crate) const CTL_VM: i32 = 2;

pub(crate) const CTL_HW: i32 = 6;

pub(crate) const KERN_PROC: i32 = 14;

pub(crate) const KERN_PROC_PID: i32 = 1;

/// Sizing and retry bounds for `proc_listallpids(void *buffer, int buffersize)`.
/// Each slot holds one 4-byte `pid_t`/`int`; starts at 4096 PIDs (16 KiB) and doubles while full,
/// up to 1,048,576 PIDs (4 MiB, well under `std.i32.MAX` bytes).
pub(crate) const PID_BYTES: u64 = 4;

pub(crate) const PID_INIT_CAP: u64 = 4096;

pub(crate) const PID_MAX_CAP: u64 = 1_048_576;

pub(crate) const PID_MAX_TRIES: u64 = 16;

pub(crate) const KERN_BOOTTIME: i32 = 21;

pub(crate) const KERN_PROCARGS2: i32 = 49;

pub(crate) const HW_NCPU: i32 = 3;

pub(crate) const HW_MEMSIZE: i32 = 24;

pub(crate) const VM_LOADAVG: i32 = 2;

pub(crate) const PROC_PIDLISTFDS: i32 = 1;

pub(crate) const PROC_PIDTASKINFO: i32 = 4;

pub(crate) const PROC_PIDVNODEPATHINFO: i32 = 9;

pub(crate) const PROC_PIDFDVNODEPATHINFO: i32 = 2;

pub(crate) const PROC_PIDFDSOCKETINFO: i32 = 3;

pub(crate) const DARWIN_ENOMEM: i32 = 12;

/// Verified sizes and offsets from the macOS SDK (`<sys/proc_info.h>`, `<libproc.h>`, `<sys/vnode.h>`,
/// identical on 64-bit arm64 and x86_64) for `darwin_detail`.
pub const VNODEPATH_SIZE: u64 = 2352;

pub(crate) const VP_CDIR_PATH: u64 = 152;

pub(crate) const DARWIN_MAXPATHLEN: u64 = 1024;

pub const DARWIN_PIDPATH_MAX: u64 = 4096;

pub const FDINFO_SIZE: u64 = 8;

pub(crate) const FD_INIT_CAP: u64 = 256;

pub(crate) const PROX_FDTYPE_VNODE: u32 = 1;

pub(crate) const PROX_FDTYPE_SOCKET: u32 = 2;

pub const VNODEFD_SIZE: u64 = 1200;

pub(crate) const VF_VTYPE: u64 = 160;

pub(crate) const VF_PATH: u64 = 176;

pub(crate) const DARWIN_VREG: u32 = 1;

pub const SOCKFD_SIZE: u64 = 792;

pub(crate) const SI_PROTOCOL: u64 = 180;

pub(crate) const SI_FAMILY: u64 = 184;

pub(crate) const SI_KIND: u64 = 256;

pub(crate) const SI_LPORT: u64 = 268;

pub(crate) const SI_VFLAG: u64 = 288;

pub(crate) const SI_ADDR6: u64 = 312;

pub(crate) const SI_ADDR4: u64 = 324;

pub(crate) const SI_TCP_STATE: u64 = 344;

pub(crate) const DARWIN_AF_INET: i32 = 2;

pub(crate) const DARWIN_AF_INET6: i32 = 30;

pub(crate) const SOCKINFO_IN: i32 = 1;

pub(crate) const SOCKINFO_TCP: i32 = 2;

pub(crate) const DARWIN_IPPROTO_UDP: i32 = 17;

pub(crate) const TSI_S_LISTEN: i32 = 1;

pub(crate) const INI_IPV4: u8 = 1;

pub(crate) const INI_IPV6: u8 = 2;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct DarwinTimebase {
pub numer: u32,
pub denom: u32,
}

/// The buffers `sysctl` writes into: one `kinfo_proc`, one `KERN_PROCARGS2` (arguments past
/// `ARGS_CAP` bytes are cut), and a small scalar answer.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct DarwinKinfoBuf {
pub b: [u8; 648],
}

pub const ARGS_CAP: u64 = 16384;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct DarwinArgsBuf {
pub b: [u8; 16384],
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct DarwinSmallBuf {
pub b: [u8; 64],
}

/// The calls behind the Darwin reading. A `[T]` argument lowers to the C pair `(pointer,
/// element count)`, which matches `proc_pidinfo`'s `[u8]` buffer and `sysctl`'s `[i32]` name.
/// `proc_listallpids(void *buffer, int buffersize)` takes a byte count and writes `int` PIDs, so
/// `list_pids` uses `@ptr` for the `[i32]` buffer pointer beside an explicit `i32` byte size.
/// `sysctl`'s answer goes into one of the fixed buffers above and `newp` is always `NULL`.
/// Every call is private: callers get decoded readings, never a buffer or an
/// address.
pub mod darwin_proc_sys {
use super::*;
pub fn list_pids(pids: &mut [i32], bytes: i32) -> i32 {
crate::csys::list_pids(pids, bytes)
}
pub fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buf: &mut [u8]) -> i32 {
crate::csys::proc_pidinfo(pid, flavor, arg, buf)
}
pub fn proc_pidpath(pid: i32, buf: &mut [u8], bufsize: u32) -> i32 {
crate::csys::proc_pidpath(pid, buf, bufsize)
}
pub fn proc_pidfdinfo(pid: i32, fd: i32, flavor: i32, buf: &mut [u8], bufsize: i32) -> i32 {
crate::csys::proc_pidfdinfo(pid, fd, flavor, buf, bufsize)
}
pub fn sysctl_kinfo(mib: &mut [i32], out: &mut DarwinKinfoBuf, len: &mut u64, newp: u64, newlen: u64) -> Result<i32, Errno> {
crate::csys::sysctl_kinfo(mib, out, len, newp, newlen)
}
pub fn sysctl_args(mib: &mut [i32], out: &mut DarwinArgsBuf, len: &mut u64, newp: u64, newlen: u64) -> Result<i32, Errno> {
crate::csys::sysctl_args(mib, out, len, newp, newlen)
}
pub fn sysctl_small(mib: &mut [i32], out: &mut DarwinSmallBuf, len: &mut u64, newp: u64, newlen: u64) -> Result<i32, Errno> {
crate::csys::sysctl_small(mib, out, len, newp, newlen)
}
pub fn mach_timebase_info(info: &mut DarwinTimebase) -> i32 {
crate::csys::mach_timebase_info(info)
}
}

/// The little-endian `u32` at `b[at..at + 4]` (0 past the end).
pub fn le_u32(b: &[u8], at: u64) -> u32 {
if at + 4 > b.len() as u64 {
return 0;
}
b[at as usize] as u32 | ((b[(at + 1) as usize] as u32) << 8) | ((b[(at + 2) as usize] as u32) << 16) | ((b[(at + 3) as usize] as u32) << 24)
}

/// The little-endian `u64` at `b[at..at + 8]` (0 past the end).
pub fn le_u64(b: &[u8], at: u64) -> u64 {
le_u32(b, at) as u64 | ((le_u32(b, at + 4) as u64) << 32)
}

/// `p_stat`'s `SIDL`..`SZOMB` as a state.
pub fn darwin_state(stat: u8) -> State {
match stat {
1 => State::Idle,
2 => State::Running,
3 => State::Sleeping,
4 => State::Stopped,
5 => State::Zombie,
_ => State::Unknown,
}
}

/// One `kinfo_proc` record: the process with no CPU, memory or threads yet (`darwin_task`
/// adds them where the kernel lets this user see them).
pub fn darwin_kinfo(rec: &[u8]) -> Option<Proc> {
if (rec.len() as u64) < KINFO_SIZE {
return None;
}
let comm_end: u64 = 'find_1: { for i in KI_COMM..KI_COMM + KI_COMM_LEN {
if rec[i as usize] == 0 {
break 'find_1 i;
}
}
KI_COMM + KI_COMM_LEN
 };
let raw_usec: u32 = le_u32(rec, KI_START_USEC);
Some(Proc { pid: le_u32(rec, KI_PID), kind: if le_u32(rec, KI_PID) == 0 {
Kind::Kernel
} else {
Kind::User
}, ppid: le_u32(rec, KI_PPID), uid: le_u32(rec, KI_EUID), ruid: le_u32(rec, KI_RUID), state: darwin_state(rec[KI_STAT as usize]), threads: 0, cpu_ns: 0, rss_bytes: 0, start_unix: le_u64(rec, KI_START_SEC) as i64, start_usec: if raw_usec < 1_000_000 {
raw_usec
} else {
0
}, name: rt::text::from_utf8_lossy(&rec[KI_COMM as usize..comm_end as usize]), args: Vec::new(), user: None })
}

/// Lays a `proc_taskinfo` onto `p`: resident bytes, thread count and CPU time, whose units are
/// mach ticks (`numer / denom` nanoseconds each).
pub fn darwin_task(p: &mut Proc, ti: &[u8], tb: DarwinTimebase) {
if (ti.len() as u64) < TASKINFO_SIZE {
return;
}
p.rss_bytes = le_u64(ti, TI_RESIDENT);
p.threads = le_u32(ti, TI_THREADS);
// `p_stat` says `SRUN` for nearly every live process; its running threads say more.
if matches!(p.state, State::Running) && le_u32(ti, TI_RUNNING) == 0 {
p.state = State::Sleeping;
}
let ticks: u64 = le_u64(ti, TI_USER).saturating_add(le_u64(ti, TI_SYSTEM));
let denom: u64 = if tb.denom == 0 {
1
} else {
tb.denom as u64
};
let numer: u64 = tb.numer as u64;
// `ticks % denom` and `numer` are both <= u32.MAX (with the remainder < u32.MAX), so their product fits in u64.
p.cpu_ns = (ticks / denom).saturating_mul(numer).saturating_add((ticks % denom) * numer / denom);
}

/// `KERN_PROCARGS2`: `argc` (`u32`), the executable path, NUL padding, then `argc` words.
pub fn darwin_procargs(b: &[u8]) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
if b.len() < 4 {
return out;
}
let argc: u64 = le_u32(b, 0) as u64;
let mut at: u64 = 4;
while at < b.len() as u64 && b[at as usize] != 0 {
at += 1;
}
while at < b.len() as u64 && b[at as usize] == 0 {
at += 1;
}
while (out.len() as u64) < argc && at < b.len() as u64 {
let s: u64 = at;
while at < b.len() as u64 && b[at as usize] != 0 {
at += 1;
}
out.push(rt::text::from_utf8_lossy(&b[s as usize..at as usize]));
at += 1;
}
out
}

/// `vm.loadavg`: three `u32` fixed-point averages and the `fscale` (a `long` at 16) they
/// are scaled by, as hundredths.
pub fn darwin_loadavg(b: &[u8]) -> Option<(u64, u64, u64)> {
if b.len() < 24 {
return None;
}
let scale: u64 = le_u64(b, 16);
if scale == 0 {
return None;
}
let h = le_u32(b, 0) as u64 * 100 / scale;
Some((h, le_u32(b, 4) as u64 * 100 / scale, le_u32(b, 8) as u64 * 100 / scale))
}

/// A small `sysctl` answer (`hw.ncpu`, `hw.memsize`, `kern.boottime`, `vm.loadavg`).
pub(crate) fn darwin_small(a: i32, b: i32) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(64);
if !cfg!(target_os = "macos") {
return out;
}
let mut mib: [i32; 2] = [a, b];
let mut buf: DarwinSmallBuf = DarwinSmallBuf { b: [0u8; 64] };
let mut len: u64 = 64;
let ok: bool = match 'try_7: {
let _ = match darwin_proc_sys::sysctl_small(&mut mib, &mut buf, &mut len, 0, 0) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if ok {
rt::push_bytes(&mut out, &buf.b[..(if len < 64 {
len
} else {
64
}) as usize]);
}
out
}

pub(crate) fn darwin_u64(a: i32, b: i32) -> u64 {
let v: Bytes = darwin_small(a, b);
if v.len() >= 8 {
le_u64(&v, 0)
} else {
le_u32(&v, 0) as u64
}
}

/// `pid`'s `kinfo_proc` (every process answers it, whoever owns it).
pub fn darwin_kinfo_of(pid: i32) -> Option<Proc> {
if !cfg!(target_os = "macos") {
return None;
}
let mut mib: [i32; 4] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, pid];
let mut buf: DarwinKinfoBuf = DarwinKinfoBuf { b: [0u8; 648] };
let mut len: u64 = KINFO_SIZE;
let ok: bool = match 'try_8: {
let _ = match darwin_proc_sys::sysctl_kinfo(&mut mib, &mut buf, &mut len, 0, 0) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !ok || len < KINFO_SIZE {
return None;
}
darwin_kinfo(&buf.b[..KINFO_SIZE as usize])
}

/// `pid`'s arguments, where the kernel lets this user read them.
pub(crate) fn darwin_args_of(pid: i32) -> Vec<Str> {
if !cfg!(target_os = "macos") {
return Vec::new();
}
let mut mib: [i32; 3] = [CTL_KERN, KERN_PROCARGS2, pid];
let mut buf: DarwinArgsBuf = DarwinArgsBuf { b: [0u8; 16384] };
let mut len: u64 = ARGS_CAP;
let ok: bool = match 'try_9: {
let _ = match darwin_proc_sys::sysctl_args(&mut mib, &mut buf, &mut len, 0, 0) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !ok {
return Vec::new();
}
darwin_procargs(&buf.b[..(if len < ARGS_CAP {
len
} else {
ARGS_CAP
}) as usize])
}

/// Internal seam over `DarwinProcSys.list_pids` so tests verify byte-count passing and buffer
/// growth on any host (Blood refuses test layers directly implementing an `extern service`).
pub trait DarwinPidList: Send + Sync {
fn list_pids(&self, pids: &mut [i32], bytes: i32) -> i32 {
rt::service::undefined("DarwinPidList.list_pids")
}
}
pub static DARWIN_PID_LIST: rt::service::Service<dyn DarwinPidList> = rt::service::Service::new();
pub mod darwin_pid_list {
use super::*;
pub fn list_pids(pids: &mut [i32], bytes: i32) -> i32 {
match DARWIN_PID_LIST.active() {
Some(layer) => layer.list_pids(pids, bytes),
None => DARWIN_PID_LIST.required("DarwinPidList").list_pids(pids, bytes),
}
}
}

pub struct SystemDarwinPidList;
impl SystemDarwinPidList {
pub fn provide() -> rt::service::Provided {
DARWIN_PID_LIST.provide_fixed(&(&Self as &dyn DarwinPidList))
}
}
impl DarwinPidList for SystemDarwinPidList {
fn list_pids(&self, pids: &mut [i32], bytes: i32) -> i32 {
if !cfg!(target_os = "macos") {
return -1;
}
darwin_proc_sys::list_pids(pids, bytes)
}
}

/// Enumerates Darwin PIDs via `proc_listallpids`, passing `cap * 4` bytes and doubling `cap`
/// whenever the call fills the buffer (`n >= cap`). `proc_listallpids` returns a PID count (not a
/// byte count), or `-1` on error; any return at or above `cap` at the upper bound is clamped to
/// `cap` so callers never read past initialized slots.
pub(crate) fn darwin_list_pids() -> Result<Vec<i32>, Errno> {
let max_i32_pids: u64 = i32::MAX as u64 / PID_BYTES;
let mut cap: u64 = PID_INIT_CAP;
let mut pids: Vec<i32> = Vec::with_capacity(cap as usize);
for attempt in 0..PID_MAX_TRIES {
if cap > max_i32_pids {
return Err(Errno { code: DARWIN_ENOMEM });
}
if cap > pids.len() as u64 {
{ let spare__ = cap - pids.len() as u64; buf_reserve(&mut pids, spare__) };
}
while (pids.len() as u64) < cap {
pids.push(0);
}
let n: i32 = darwin_pid_list::list_pids(&mut pids, (cap * PID_BYTES) as i32);
if n < 0 {
return Err(Errno { code: DARWIN_ENOMEM });
}
let got: u64 = n as u64;
let count: u64 = if got < cap {
got
} else {
cap
};
if got < cap || cap >= PID_MAX_CAP || attempt + 1 >= PID_MAX_TRIES {
pids.truncate(count as usize);
return Ok(pids);
}
cap = if cap > PID_MAX_CAP / 2 {
PID_MAX_CAP
} else {
cap * 2
};
}
Ok(pids)
}

/// One reading of every process on a Darwin host. Processes another user owns come back without
/// CPU, memory, threads and arguments unless this runs as root: the kernel refuses
/// `PROC_PIDTASKINFO` and `KERN_PROCARGS2` for them.
pub fn darwin_reading(taken_ns: u64, now_unix: i64) -> Result<Reading, Errno> {
if !cfg!(target_os = "macos") {
return Err(Errno { code: libc::ENOSYS });
}
let mut tb: DarwinTimebase = DarwinTimebase { numer: 1, denom: 1 };
let _ = darwin_proc_sys::mach_timebase_info(&mut tb);
let pids: Vec<i32> = {
let _layer_12 = SystemDarwinPidList::provide();

darwin_list_pids()?
};
let mut procs: Vec<Proc> = Vec::with_capacity(pids.len());
let mut ti: Bytes = vec![0; TASKINFO_SIZE as usize];
for k in 0..pids.len() as u64 {
let pid: i32 = pids[k as usize];
let Some(mut p) = darwin_kinfo_of(pid) else {
continue;
};
let slice = &mut ti[..TASKINFO_SIZE as usize];
if darwin_proc_sys::proc_pidinfo(pid, PROC_PIDTASKINFO, 0, slice) == TASKINFO_SIZE as i32 {
darwin_task(&mut p, &ti, tb);
} else if matches!(p.state, State::Running) {
p.state = State::Unknown;
}
p.args = darwin_args_of(pid);
procs.push(p);
}
let boot: Bytes = darwin_small(CTL_KERN, KERN_BOOTTIME);
let load_b: Bytes = darwin_small(CTL_VM, VM_LOADAVG);
Ok(Reading { procs, taken_ns, now_unix, ncpu: darwin_u64(CTL_HW, HW_NCPU) as u32, mem_total: darwin_u64(CTL_HW, HW_MEMSIZE), mem_available: None, load: darwin_loadavg(&load_b), boot_unix: le_u64(&boot, 0) as i64 })
}

/// Reads a non-empty NUL-terminated path at `b[off..off + max_len]`, decoded lossily.
pub(crate) fn darwin_cstr(b: &[u8], off: u64, max_len: u64) -> Option<Str> {
if off >= b.len() as u64 {
return None;
}
let avail: u64 = b.len() as u64 - off;
let lim: u64 = if max_len < avail {
max_len
} else {
avail
};
let end: u64 = 'find_14: { for i in 0..lim {
if b[(off + i) as usize] == 0 {
break 'find_14 i;
}
}
lim
 };
if end == 0 {
return None;
}
Some(rt::text::from_utf8_lossy(&b[off as usize..(off + end) as usize]))
}

/// Extracts `pvi_cdir.vip_path` from a `struct proc_vnodepathinfo` record.
pub fn darwin_cdir(rec: &[u8]) -> Option<Str> {
if (rec.len() as u64) < VNODEPATH_SIZE {
return None;
}
darwin_cstr(rec, VP_CDIR_PATH, DARWIN_MAXPATHLEN)
}

/// Extracts the path of an open regular-file vnode (`VREG`) from `struct vnode_fdinfowithpath`.
pub fn darwin_fd_vnode_path(rec: &[u8]) -> Option<Str> {
if (rec.len() as u64) < VNODEFD_SIZE {
return None;
}
if le_u32(rec, VF_VTYPE) != DARWIN_VREG {
return None;
}
let path: Str = darwin_cstr(rec, VF_PATH, DARWIN_MAXPATHLEN)?;
if !path.starts_with("/") {
return None;
}
Some(path)
}

/// Extracts a listening TCP or bound UDP socket from `struct socket_fdinfo`.
pub fn darwin_fd_socket(rec: &[u8]) -> Option<Socket> {
if (rec.len() as u64) < SOCKFD_SIZE {
return None;
}
let fam: i32 = le_u32(rec, SI_FAMILY) as i32;
let kind: i32 = le_u32(rec, SI_KIND) as i32;
let proto_num: i32 = le_u32(rec, SI_PROTOCOL) as i32;
let is_tcp: bool = kind == SOCKINFO_TCP && le_u32(rec, SI_TCP_STATE) as i32 == TSI_S_LISTEN;
let is_udp: bool = kind == SOCKINFO_IN && proto_num == DARWIN_IPPROTO_UDP;
if !is_tcp && !is_udp {
return None;
}
// `insi_lport` stores the 16-bit port in network byte order in the low two bytes.
let port: u64 = ((rec[SI_LPORT as usize] as u64) << 8) | rec[(SI_LPORT + 1) as usize] as u64;
if port == 0 {
return None;
}
let vflag: u8 = rec[SI_VFLAG as usize];
let is_v4: bool = fam == DARWIN_AF_INET && (vflag & INI_IPV4) != 0;
let is_v6: bool = fam == DARWIN_AF_INET6 && (vflag & INI_IPV6) != 0;
if !is_v4 && !is_v6 {
return None;
}
let proto: Proto = if is_tcp {
if is_v4 {
Proto::Tcp
} else {
Proto::Tcp6
}
} else {
if is_v4 {
Proto::Udp
} else {
Proto::Udp6
}
};
let addr: Str = if is_v4 {
format_ip_port(&rec[SI_ADDR4 as usize..(SI_ADDR4 + 4) as usize], port)?
} else {
format_ip_port(&rec[SI_ADDR6 as usize..(SI_ADDR6 + 16) as usize], port)?
};
Some(Socket { proto, addr, inode: 0 })
}

/// Internal seam over Darwin `libproc` detail queries so tests verify `darwin_detail` on any host.
pub trait DarwinDetailOps: Send + Sync {
fn pidinfo(&self, pid: i32, flavor: i32, buf: &mut [u8]) -> i32 {
rt::service::undefined("DarwinDetailOps.pidinfo")
}
fn pidpath(&self, pid: i32, buf: &mut [u8]) -> i32 {
rt::service::undefined("DarwinDetailOps.pidpath")
}
fn pidfdinfo(&self, pid: i32, fd: i32, flavor: i32, buf: &mut [u8]) -> i32 {
rt::service::undefined("DarwinDetailOps.pidfdinfo")
}
}
pub static DARWIN_DETAIL_OPS: rt::service::Service<dyn DarwinDetailOps> = rt::service::Service::new();
pub mod darwin_detail_ops {
use super::*;
pub fn pidinfo(pid: i32, flavor: i32, buf: &mut [u8]) -> i32 {
match DARWIN_DETAIL_OPS.active() {
Some(layer) => layer.pidinfo(pid, flavor, buf),
None => DARWIN_DETAIL_OPS.required("DarwinDetailOps").pidinfo(pid, flavor, buf),
}
}
pub fn pidpath(pid: i32, buf: &mut [u8]) -> i32 {
match DARWIN_DETAIL_OPS.active() {
Some(layer) => layer.pidpath(pid, buf),
None => DARWIN_DETAIL_OPS.required("DarwinDetailOps").pidpath(pid, buf),
}
}
pub fn pidfdinfo(pid: i32, fd: i32, flavor: i32, buf: &mut [u8]) -> i32 {
match DARWIN_DETAIL_OPS.active() {
Some(layer) => layer.pidfdinfo(pid, fd, flavor, buf),
None => DARWIN_DETAIL_OPS.required("DarwinDetailOps").pidfdinfo(pid, fd, flavor, buf),
}
}
}

pub struct SystemDarwinDetailOps;
impl SystemDarwinDetailOps {
pub fn provide() -> rt::service::Provided {
DARWIN_DETAIL_OPS.provide_fixed(&(&Self as &dyn DarwinDetailOps))
}
}
impl DarwinDetailOps for SystemDarwinDetailOps {
fn pidinfo(&self, pid: i32, flavor: i32, buf: &mut [u8]) -> i32 {
if !cfg!(target_os = "macos") {
return -1;
}
darwin_proc_sys::proc_pidinfo(pid, flavor, 0, buf)
}
fn pidpath(&self, pid: i32, buf: &mut [u8]) -> i32 {
if !cfg!(target_os = "macos") {
return -1;
}
{ let bufsize = buf.len() as u64 as u32; darwin_proc_sys::proc_pidpath(pid, buf, bufsize) }
}
fn pidfdinfo(&self, pid: i32, fd: i32, flavor: i32, buf: &mut [u8]) -> i32 {
if !cfg!(target_os = "macos") {
return -1;
}
{ let bufsize = buf.len() as u64 as i32; darwin_proc_sys::proc_pidfdinfo(pid, fd, flavor, buf, bufsize) }
}
}

pub(crate) fn darwin_detail_with(pid: i32) -> Detail {
let mut d: Detail = Detail { cwd: None, exe: None, fds: None, listening: Vec::new(), files: Vec::new() };
if pid < 0 {
return d;
}
let mut vnp: Bytes = vec![0; VNODEPATH_SIZE as usize];
let vnp_sl = &mut vnp[..VNODEPATH_SIZE as usize];
if darwin_detail_ops::pidinfo(pid, PROC_PIDVNODEPATHINFO, vnp_sl) == VNODEPATH_SIZE as i32 {
d.cwd = darwin_cdir(&vnp);
}
let mut pbuf: Bytes = vec![0; DARWIN_PIDPATH_MAX as usize];
let psl = &mut pbuf[..DARWIN_PIDPATH_MAX as usize];
let pn: i32 = darwin_detail_ops::pidpath(pid, psl);
if pn > 0 {
let len: u64 = if (pn as u64) < DARWIN_PIDPATH_MAX {
pn as u64
} else {
DARWIN_PIDPATH_MAX
};
d.exe = darwin_cstr(&pbuf, 0, len);
}
let mut cap: u64 = FD_INIT_CAP;
let mut fbuf: Bytes = vec![0; (cap * FDINFO_SIZE) as usize];
let mut got_bytes: i32 = 0;
for _attempt in 0..8u64 {
let want: u64 = cap * FDINFO_SIZE;
if (fbuf.len() as u64) < want {
{ let spare__ = want - fbuf.len() as u64; bytes_reserve(&mut fbuf, spare__) };
}
while (fbuf.len() as u64) < want {
rt::push_byte(&mut fbuf, 0);
}
let fsl = &mut fbuf[..want as usize];
got_bytes = darwin_detail_ops::pidinfo(pid, PROC_PIDLISTFDS, fsl);
if got_bytes <= 0 {
break;
}
if (got_bytes as u64) < want || cap >= DETAIL_FD_CAP {
break;
}
cap = if cap > DETAIL_FD_CAP / 2 {
DETAIL_FD_CAP
} else {
cap * 2
};
}
// `proc_pidinfo(PROC_PIDLISTFDS)` returns 0 with errno `EPERM`/`ESRCH` when inaccessible.
if got_bytes <= 0 {
return d;
}
let used: u64 = if (got_bytes as u64) < fbuf.len() as u64 {
got_bytes as u64
} else {
fbuf.len() as u64
};
let count: u64 = used / FDINFO_SIZE;
d.fds = Some(count);
let mut vfbuf: Bytes = vec![0; VNODEFD_SIZE as usize];
let mut sbuf: Bytes = vec![0; SOCKFD_SIZE as usize];
for k in 0..count {
let off: u64 = k * FDINFO_SIZE;
let fb = &fbuf[..];
let fd: i32 = le_u32(fb, off) as i32;
let fdtype: u32 = le_u32(fb, off + 4);
if fdtype == PROX_FDTYPE_VNODE && (d.files.len() as u64) < DETAIL_FILES {
let vsl = &mut vfbuf[..VNODEFD_SIZE as usize];
if darwin_detail_ops::pidfdinfo(pid, fd, PROC_PIDFDVNODEPATHINFO, vsl) == VNODEFD_SIZE as i32 {
if let Some(path) = darwin_fd_vnode_path(&vfbuf) {
let seen: bool = 'find_19: { for f in d.files.iter() {
if *f == path {
break 'find_19 true;
}
}
false
 };
if !seen {
d.files.push(path);
}
}
}
} else if fdtype == PROX_FDTYPE_SOCKET {
let ssl = &mut sbuf[..SOCKFD_SIZE as usize];
if darwin_detail_ops::pidfdinfo(pid, fd, PROC_PIDFDSOCKETINFO, ssl) == SOCKFD_SIZE as i32 {
if let Some(sock) = darwin_fd_socket(&sbuf) {
d.listening.push(sock);
}
}
}
}
d
}

/// `pid`'s cwd, executable path, open regular files and listening/bound sockets on Darwin.
pub fn darwin_detail(pid: u32) -> Detail {
if !cfg!(target_os = "macos") || pid > i32::MAX as u32 {
return Detail { cwd: None, exe: None, fds: None, listening: Vec::new(), files: Vec::new() };
}
{
let _layer_21 = SystemDarwinDetailOps::provide();

darwin_detail_with(pid as i32)
}
}
