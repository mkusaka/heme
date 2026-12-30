//! `apps/bpm/procs/linux.blood`.
use crate::*;

/// `USER_HZ`: the unit of every tick count in `/proc`. The kernel fixes it at 100 on every
/// architecture it exports to user space (`sysconf(_SC_CLK_TCK)` answers the same constant).
pub const LINUX_HZ: u64 = 100;

/// `PF_KTHREAD` in `/proc/<pid>/stat`'s flags: the task is a kernel thread.
pub const PF_KTHREAD: u64 = 0x0020_0000;

/// The fields `/proc/<pid>/stat` gives that a row needs. Ticks are `LINUX_HZ` units.
#[derive(Debug)]
pub struct LinuxStat {
pub pid: u32,
pub comm: Str,
pub kind: Kind,
pub state: State,
pub ppid: u32,
pub utime: u64,
pub stime: u64,
pub threads: u32,
pub start_ticks: u64,
}

/// A decimal number spelled by all of `b[from..to]`, else `None` (empty, a sign, any other byte).
pub fn dec_of(b: &[u8], from: u64, to: u64) -> Option<u64> {
if from >= to || to > b.len() as u64 {
return None;
}
let mut v: u64 = 0;
for i in from..to {
let c: u8 = b[i as usize];
if c < b'0' || c > b'9' {
return None;
}
if v > 1_844_674_407_370_955_160 {
return None;
}
v = v * 10 + (c - b'0') as u64;
}
Some(v)
}

/// Splits `b[from..to]` on runs of spaces into word spans.
pub(crate) fn words_in(b: &[u8], from: u64, to: u64) -> Vec<(u64, u64)> {
let mut out: Vec<(u64, u64)> = Vec::new();
let mut i: u64 = from;
while i < to {
while i < to && (b[i as usize] == b' ' || b[i as usize] == b'\t' || b[i as usize] == b'\n') {
i += 1;
}
if i >= to {
break;
}
let s: u64 = i;
while i < to && b[i as usize] != b' ' && b[i as usize] != b'\t' && b[i as usize] != b'\n' {
i += 1;
}
out.push((s, i));
}
out
}

/// Parses `/proc/<pid>/stat`. The name sits between the FIRST `(` and the LAST `)`: a
/// process may name itself `a) R 1 (`, so a parser that stops at the first `)` reads fields the
/// attacker wrote.
pub fn parse_linux_stat(b: &[u8]) -> Option<LinuxStat> {
let open: u64 = 'find_5: { for i in 0..b.len() as u64 {
if b[i as usize] == b'(' {
break 'find_5 i;
}
}
b.len() as u64
 };
let close: u64 = {
let mut i: u64 = b.len() as u64;
loop {
if i == 0 {
break b.len() as u64;
}
if b[(i - 1) as usize] == b')' {
break i - 1;
}
{
i = i - 1;
continue;
};
}
};
if open >= b.len() as u64 || close >= b.len() as u64 || close < open {
return None;
}
let pid: u64 = match dec_of(b, 0, if open > 0 {
open - 1
} else {
0
}) { Some(v) => v, None => return None };
let w: Vec<(u64, u64)> = words_in(b, close + 1, b.len() as u64);
// Fields after the name, 0-based: state, ppid, .., flags 6, utime 11, stime 12, threads 17,
// start 19.
if w.len() < 20 {
return None;
}
let (ss, _se) = w[0];
Some(LinuxStat { pid: pid as u32, comm: rt::text::from_utf8_lossy(&b[(open + 1) as usize..close as usize]), kind: if (word_dec(b, &w, 6).unwrap_or(0) & PF_KTHREAD) != 0 {
Kind::Kernel
} else {
Kind::User
}, state: state_of_letter(b[ss as usize]), ppid: word_dec(b, &w, 1).unwrap_or(0) as u32, utime: word_dec(b, &w, 11).unwrap_or(0), stime: word_dec(b, &w, 12).unwrap_or(0), threads: word_dec(b, &w, 17).unwrap_or(1) as u32, start_ticks: word_dec(b, &w, 19).unwrap_or(0) })
}

pub(crate) fn word_dec(b: &[u8], w: &Vec<(u64, u64)>, k: u64) -> Option<u64> {
let (s, e) = w[k as usize];
dec_of(b, s, e)
}

/// The value words of the `Key:` line in `/proc` key-value text (`status`, `meminfo`).
pub(crate) fn key_words(b: &[u8], key: &str) -> Vec<(u64, u64)> {
let mut at: u64 = 0;
while at < b.len() as u64 {
let end: u64 = 'find_9: { for i in at..b.len() as u64 {
if b[i as usize] == b'\n' {
break 'find_9 i;
}
}
b.len() as u64
 };
let kl: u64 = key.len() as u64;
if end - at > kl && b[(at + kl) as usize] == b':' && rt::bytes::eq(&b[at as usize..(at + kl) as usize], key.as_bytes()) {
return words_in(b, at + kl + 1, end);
}
at = end + 1;
}
Vec::new()
}

/// The first number on the `Key:` line, scaled by 1024 when the line says `kB`
/// (saturating at `std.u64.MAX`).
pub fn key_number(b: &[u8], key: &str) -> Option<u64> {
let w: Vec<(u64, u64)> = key_words(b, key);
if w.is_empty() {
return None;
}
let (s, e) = w[0];
let v: u64 = dec_of(b, s, e)?;
if w.len() > 1 {
let (us, ue) = w[1];
if rt::bytes::eq(&b[us as usize..ue as usize], b"kB") {
return Some(v.saturating_mul(1024));
}
}
Some(v)
}

/// What `/proc/<pid>/status` adds: the effective and real uids (the `Uid:` line is real,
/// effective, saved, filesystem) and the resident set in bytes (0 for a kernel thread, which has
/// no `VmRSS` line).
#[derive(Clone, Copy, Debug)]
pub struct LinuxStatus {
pub uid: u32,
pub ruid: u32,
pub rss_bytes: u64,
}

pub fn parse_linux_status(b: &[u8]) -> LinuxStatus {
let w: Vec<(u64, u64)> = key_words(b, "Uid");
let real: u64 = if !w.is_empty() {
word_dec(b, &w, 0).unwrap_or(0)
} else {
0
};
let effective: u64 = if w.len() > 1 {
word_dec(b, &w, 1).unwrap_or(real)
} else {
real
};
LinuxStatus { uid: effective as u32, ruid: real as u32, rss_bytes: key_number(b, "VmRSS").unwrap_or(0) }
}

/// `/proc/<pid>/cmdline`: NUL-separated words, the last one NUL-terminated. A process that
/// rewrote its title with spaces and no NUL is one word.
pub fn parse_cmdline(b: &[u8]) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
let mut s: u64 = 0;
for i in 0..b.len() as u64 {
if b[i as usize] == 0 {
out.push(rt::text::from_utf8_lossy(&b[s as usize..i as usize]));
s = i + 1;
}
}
if s < b.len() as u64 {
out.push(rt::text::from_utf8_lossy(&b[s as usize..b.len()]));
}
out
}

/// `/proc/loadavg`'s three averages in hundredths (`0.52 1.20 3.00 ..` is 52, 120, 300).
pub fn parse_loadavg(b: &[u8]) -> Option<(u64, u64, u64)> {
let w: Vec<(u64, u64)> = words_in(b, 0, b.len() as u64);
if w.len() < 3 {
return None;
}
Some((hundredths(b, &w, 0)?, hundredths(b, &w, 1)?, hundredths(b, &w, 2)?))
}

/// Word `k` read as a decimal with at most two places, in hundredths (`1.2` is 120).
pub(crate) fn hundredths(b: &[u8], w: &Vec<(u64, u64)>, k: u64) -> Option<u64> {
let (s, e) = w[k as usize];
let dot: u64 = 'find_12: { for i in s..e {
if b[i as usize] == b'.' {
break 'find_12 i;
}
}
e
 };
let whole: u64 = dec_of(b, s, dot)?;
let scaled: u64 = whole.saturating_mul(100);
if dot == e {
return Some(scaled);
}
let frac: u64 = dec_of(b, dot + 1, e)?;
let places: u64 = e - dot - 1;
if places == 1 {
Some(scaled.saturating_add(frac * 10))
} else if places == 2 {
Some(scaled.saturating_add(frac))
} else {
None
}
}

/// `/proc/stat`'s boot time (the `btime` line, Unix seconds) and its count of `cpuN` lines.
pub fn parse_proc_stat(b: &[u8]) -> (Option<i64>, u32) {
let mut at: u64 = 0;
let mut ncpu: u32 = 0;
let mut boot: Option<i64> = None;
while at < b.len() as u64 {
let end: u64 = 'find_15: { for i in at..b.len() as u64 {
if b[i as usize] == b'\n' {
break 'find_15 i;
}
}
b.len() as u64
 };
if end - at > 3 && rt::bytes::eq(&b[at as usize..(at + 3) as usize], b"cpu") && b[(at + 3) as usize] >= b'0' && b[(at + 3) as usize] <= b'9' {
ncpu += 1;
}
if end - at > 6 && rt::bytes::eq(&b[at as usize..(at + 6) as usize], b"btime ") {
let w: Vec<(u64, u64)> = words_in(b, at + 6, end);
if !w.is_empty() {
if let Some(v) = word_dec(b, &w, 0) {
boot = Some(v as i64);
}
}
}
at = end + 1;
}
(boot, ncpu)
}

/// `/etc/passwd` as uid to name. Lines that are blank, comments or malformed are skipped.
pub fn parse_passwd(b: &[u8]) -> Map<u64, Str> {
let mut out: Map<u64, Str> = rt::Map::new();
let mut at: u64 = 0;
while at < b.len() as u64 {
let end: u64 = 'find_18: { for i in at..b.len() as u64 {
if b[i as usize] == b'\n' {
break 'find_18 i;
}
}
b.len() as u64
 };
if at < end && b[at as usize] == b'#' {
at = end + 1;
continue;
}
let c1: u64 = 'find_20: { for i in at..end {
if b[i as usize] == b':' {
break 'find_20 i;
}
}
end
 };
let c2: u64 = 'find_22: { for i in c1 + 1..end {
if b[i as usize] == b':' {
break 'find_22 i;
}
}
end
 };
let c3: u64 = 'find_24: { for i in c2 + 1..end {
if b[i as usize] == b':' {
break 'find_24 i;
}
}
end
 };
if c3 < end && c1 > at {
if let Some(uid) = dec_of(b, c2 + 1, c3) {
if !out.contains(&uid) {
out.insert(uid, rt::text::from_utf8_lossy(&b[at as usize..c1 as usize]));
}
}
}
at = end + 1;
}
out
}

/// `dscl . -list /Users UniqueID`: one `name uid` pair per line.
pub fn parse_dscl(text: &str) -> Map<u64, Str> {
let mut out: Map<u64, Str> = rt::Map::new();
let b = text.as_bytes();
let mut at: u64 = 0;
while at < b.len() as u64 {
let end: u64 = 'find_27: { for i in at..b.len() as u64 {
if b[i as usize] == b'\n' {
break 'find_27 i;
}
}
b.len() as u64
 };
let w: Vec<(u64, u64)> = words_in(b, at, end);
at = end + 1;
if w.len() != 2 {
continue;
}
let (ns, ne) = w[0];
if let Some(uid) = word_dec(b, &w, 1) {
if !out.contains(&uid) {
out.insert(uid, rt::text::from_utf8_lossy(&b[ns as usize..ne as usize]));
}
}
}
out
}

/// Converts `/proc/<pid>/stat`'s `start_ticks` (in `LINUX_HZ` units since `boot_unix`) into a
/// `StartTime` (10 ms resolution, `usec` in `0..1_000_000`).
pub fn linux_start_of(boot_unix: i64, start_ticks: u64) -> StartTime {
StartTime { secs: boot_unix + (start_ticks / LINUX_HZ) as i64, usec: ((start_ticks % LINUX_HZ) * (1_000_000 / LINUX_HZ)) as u32 }
}

/// One process from its three `/proc` files, given the boot time the start ticks count from.
pub fn linux_proc(stat: &LinuxStat, status: LinuxStatus, args: Vec<Str>, boot_unix: i64) -> Proc {
let start: StartTime = linux_start_of(boot_unix, stat.start_ticks);
Proc { pid: stat.pid, ppid: stat.ppid, uid: status.uid, ruid: status.ruid, kind: stat.kind, state: stat.state, threads: stat.threads, cpu_ns: stat.utime.saturating_add(stat.stime).saturating_mul(1_000_000_000 / LINUX_HZ), rss_bytes: status.rss_bytes, start_unix: start.secs, start_usec: start.usec, name: stat.comm.clone(), args, user: None }
}

/// The four `/proc/net` socket tables the detail pane reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proto {
Tcp,
Tcp6,
Udp,
Udp6,
}
rt::shown_piece!(Proto);
impl std::fmt::Display for Proto {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Proto::Tcp => f.write_str("Proto.Tcp"),
Proto::Tcp6 => f.write_str("Proto.Tcp6"),
Proto::Udp => f.write_str("Proto.Udp"),
Proto::Udp6 => f.write_str("Proto.Udp6"),
}
}
}

pub const PROTOS: [Proto; 4] = [Proto::Tcp, Proto::Tcp6, Proto::Udp, Proto::Udp6];

impl Proto {
pub fn name(self) -> Str {
match self {
Proto::Tcp => Str::lit("tcp"),
Proto::Tcp6 => Str::lit("tcp6"),
Proto::Udp => Str::lit("udp"),
Proto::Udp6 => Str::lit("udp6"),
}
}
}

/// A socket a process holds open for others to reach: TCP in `LISTEN`, UDP bound to a port.
#[derive(Clone, Debug)]
pub struct Socket {
pub proto: Proto,
pub addr: Str,
pub inode: u64,
}

/// More about one process than a row holds, for the detail pane. Every path is attacker-chosen
/// text, shown only through `bpm.visible`.
#[derive(Debug)]
pub struct Detail {
pub cwd: Option<Str>,
pub exe: Option<Str>,
/// How many descriptors it holds, where this user may look.
pub fds: Option<u64>,
pub listening: Vec<Socket>,
/// The first few regular files it holds open.
pub files: Vec<Str>,
}

pub(crate) fn hex_of(b: &[u8], from: u64, to: u64) -> Option<u64> {
if from >= to || to - from > 16 {
return None;
}
let mut v: u64 = 0;
for i in from..to {
let c: u8 = b[i as usize];
let d: u64 = if c >= b'0' && c <= b'9' {
(c - b'0') as u64
} else if c >= b'A' && c <= b'F' {
(c - b'A') as u64 + 10
} else if c >= b'a' && c <= b'f' {
(c - b'a') as u64 + 10
} else {
return None;
};
v = v * 16 + d;
}
Some(v)
}

/// A `/proc/net` address (`0100007F:1F90`, or 32 hex digits for IPv6) as `127.0.0.1:8080` or
/// `[::1]:22`. Each 32-bit word is in host (little-endian) order; the port is big-endian hex.
pub fn net_addr(b: &[u8], from: u64, to: u64) -> Option<Str> {
let colon: u64 = 'find_30: { for i in from..to {
if b[i as usize] == b':' {
break 'find_30 i;
}
}
return None;
 };
let port: u64 = hex_of(b, colon + 1, to)?;
let words: u64 = (colon - from) / 8;
if words * 8 != colon - from || (words != 1 && words != 4) {
return None;
}
let mut bytes: Vec<u8> = Vec::new();
for w in 0..words {
let v: u64 = hex_of(b, from + w * 8, from + w * 8 + 8)?;
for k in 0..4u64 {
bytes.push(((v >> (k * 8)) & 0xFF) as u8);
}
}
format_ip_port(&bytes, port)
}

/// Formats 4 (IPv4) or 16 (IPv6) address bytes in network order with `port`.
pub(crate) fn format_ip_port(bytes: &[u8], port: u64) -> Option<Str> {
if bytes.len() == 4 {
return Some(rt::text(&[&bytes[0], &".", &bytes[1], &".", &bytes[2], &".", &bytes[3], &":", &port]));
}
if bytes.len() != 16 {
return None;
}
let all_zero: bool = 'find_34: { for &x in bytes.iter() {
if x != 0 {
break 'find_34 false;
}
}
true
 };
let loop_back: bool = ('find_36: { for k in 0..15u64 {
if bytes[k as usize] != 0 {
break 'find_36 false;
}
}
true
 }) && bytes[15] == 1;
if all_zero {
return Some(rt::text(&[&"[::]:", &port]));
}
if loop_back {
return Some(rt::text(&[&"[::1]:", &port]));
}
let mut out: Str = Str::lit("[");
for g in 0..8u64 {
if g > 0 {
out.push_str(":");
}
rt::text::push_hex_u64(&mut out, ((bytes[(g * 2) as usize] as u64) << 8) | bytes[(g * 2 + 1) as usize] as u64, 1);
}
out.push_str(&rt::text(&[&"]:", &port]));
Some(out)
}

/// The listening or bound sockets in one `/proc/net/{tcp,tcp6,udp,udp6}` table. `tcp` keeps
/// state `0A` (`LISTEN`); `udp` keeps every socket bound to a port.
pub fn parse_net(b: &[u8], proto: Proto) -> Vec<Socket> {
let mut out: Vec<Socket> = Vec::new();
let tcp: bool = matches!(proto, Proto::Tcp | Proto::Tcp6);
let mut at: u64 = 'find_39: { for i in 0..b.len() as u64 {
if b[i as usize] == b'\n' {
break 'find_39 i + 1;
}
}
b.len() as u64
 };
while at < b.len() as u64 {
let end: u64 = 'find_42: { for i in at..b.len() as u64 {
if b[i as usize] == b'\n' {
break 'find_42 i;
}
}
b.len() as u64
 };
let w: Vec<(u64, u64)> = words_in(b, at, end);
at = end + 1;
if w.len() < 10 {
continue;
}
let (ss, se) = w[3];
let st: u64 = match hex_of(b, ss, se) { Some(v) => v, None => continue };
if tcp && st != 0x0A {
continue;
}
let (ls, le) = w[1];
let Some(addr) = net_addr(b, ls, le) else {
continue;
};
if !tcp && addr.ends_with(":0") {
continue;
}
let Some(inode) = word_dec(b, &w, 9) else {
continue;
};
out.push(Socket { proto, addr, inode });
}
out
}

/// The socket inode a `/proc/<pid>/fd` link names (`socket:[12345]`).
pub fn socket_inode(link: &str) -> Option<u64> {
if !link.starts_with("socket:[") || !link.ends_with("]") {
return None;
}
let b = link.as_bytes();
dec_of(b, 8, b.len() as u64 - 1)
}
