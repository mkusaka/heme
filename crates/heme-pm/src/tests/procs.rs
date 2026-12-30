//! `apps/bpm/procs_tests.blood`.
use crate::*;

pub(crate) fn bytes_of(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

/// A `/proc/<pid>/stat` line for `comm` with the fields a row reads filled in.
pub(crate) fn stat_line(pid: u64, comm: &str, ppid: u64, utime: u64, stime: u64, threads: u64, start: u64) -> Str {
rt::text(&[&pid, &" (", &comm, &") S ", &ppid, &" 1 1 0 -1 4194304 100 0 0 0 ", &utime, &" ", &stime, &" 0 0 20 0 ", &threads, &" 0 ", &start, &" 1000000 250 0\n"])
}

#[test]
fn a_stat_line_reads_its_fields_after_the_last_parenthesis() {
rt::testing::check(|| {
let b: Bytes = bytes_of(&stat_line(42, "a) R 7 (x", 7, 150, 50, 3, 12345));
let Some(s) = parse_linux_stat(&b) else {
assert!(false);
return Ok(());
};
assert_eq!(s.pid, 42);
assert_eq!(&*s.comm, "a) R 7 (x");
assert_eq!(s.ppid, 7);
assert!(s.state == State::Sleeping);
assert!(s.utime == 150 && s.stime == 50);
assert_eq!(s.threads, 3);
assert_eq!(s.start_ticks, 12345);
assert!(s.kind == Kind::User);
Ok(())
});
}

#[test]
fn the_pf_kthread_flag_marks_a_kernel_thread() {
rt::testing::check(|| {
let b: Bytes = bytes_of("33 (kworker/0:1-events) I 2 0 0 0 -1 69238880 0 0 0 0 0 4 0 0 20 0 1 0 50 0 0 0\n");
let Some(s) = parse_linux_stat(&b) else {
assert!(false);
return Ok(());
};
assert!(s.kind == Kind::Kernel);
assert!(s.state == State::Idle);
Ok(())
});
}

#[test]
fn a_stat_name_keeps_spaces_control_bytes_and_escape_sequences_as_they_are() {
rt::testing::check(|| {
let b: Bytes = bytes_of(&stat_line(9, "evil \x1b[2J\n(name)", 1, 0, 0, 1, 1));
let Some(s) = parse_linux_stat(&b) else {
assert!(false);
return Ok(());
};
assert_eq!(&*s.comm, "evil \x1b[2J\n(name)");
assert_eq!(s.ppid, 1);
Ok(())
});
}

#[test]
fn a_truncated_or_unparenthesised_stat_line_is_refused() {
rt::testing::check(|| {
let short: Bytes = bytes_of("12 (x) S 1 2");
assert!(matches!(parse_linux_stat(&short), None));
let none: Bytes = bytes_of("12 x S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20");
assert!(matches!(parse_linux_stat(&none), None));
Ok(())
});
}

#[test]
fn status_gives_the_effective_uid_the_real_one_beside_it_and_the_resident_set() {
rt::testing::check(|| {
let b: Bytes = bytes_of("Name:\tbash\nState:\tS (sleeping)\nUid:\t1000\t1000\t1000\t1000\nVmRSS:\t    2048 kB\nThreads:\t1\n");
let st: LinuxStatus = parse_linux_status(&b);
assert!(st.uid == 1000 && st.ruid == 1000);
assert_eq!(st.rss_bytes, 2048 * 1024);
let kernel: Bytes = bytes_of("Name:\tkthreadd\nUid:\t0\t0\t0\t0\n");
assert_eq!(parse_linux_status(&kernel).rss_bytes, 0);
Ok(())
});
}

#[test]
fn a_setuid_process_shows_its_effective_uid_with_the_real_one_kept_as_ruid() {
rt::testing::check(|| {
let b: Bytes = bytes_of("Name:\tfusermount3\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\t1000\t1000\n");
let st: LinuxStatus = parse_linux_status(&b);
assert_eq!(st.uid, 0);
assert_eq!(st.ruid, 1000);
let mut users: Map<u64, Str> = rt::Map::new();
users.insert(0, Str::lit("root"));
users.insert(1000, Str::lit("alice"));
let p: Proc = linux_proc(&LinuxStat { pid: 9, comm: Str::lit("fusermount3"), kind: Kind::User, state: State::Sleeping, ppid: 1, utime: 0, stime: 0, threads: 1, start_ticks: 0 }, st, Vec::new(), 0);
let r: Reading = reading(vec![p], 0);
let rows: Vec<Row> = rows_of(&r, &r, &users);
assert_eq!(&*rows[0].user, "root");
assert!(rows[0].uid == 0 && rows[0].ruid == 1000);
Ok(())
});
}

#[test]
fn cmdline_splits_on_nul_and_keeps_a_title_rewritten_without_one() {
rt::testing::check(|| {
let mut b: Bytes = bytes_of("sleep");
rt::push_byte(&mut b, 0);
rt::push_bytes(&mut b, "300".as_bytes());
rt::push_byte(&mut b, 0);
let args: Vec<Str> = parse_cmdline(&b);
assert_eq!(args.len() as u64, 2);
assert!(args[0] == "sleep" && args[1] == "300");
let titled: Bytes = bytes_of("sshd: user [priv]");
assert_eq!(parse_cmdline(&titled).len() as u64, 1);
let empty: Bytes = bytes_of("");
assert_eq!(parse_cmdline(&empty).len() as u64, 0);
Ok(())
});
}

#[test]
fn loadavg_reads_hundredths() {
rt::testing::check(|| {
let b: Bytes = bytes_of("0.52 1.2 13.00 2/641 99\n");
let Some((a, c, d)) = parse_loadavg(&b) else {
assert!(false);
return Ok(());
};
assert!(a == 52 && c == 120 && d == 1300);
Ok(())
});
}

#[test]
fn proc_stat_gives_boot_time_and_the_cpu_count() {
rt::testing::check(|| {
let b: Bytes = bytes_of("cpu  1 2 3\ncpu0 1 2 3\ncpu1 1 2 3\nintr 5\nbtime 1700000000\n");
let (boot, n) = parse_proc_stat(&b);
assert!(boot == Some(1700000000));
assert_eq!(n, 2);
Ok(())
});
}

#[test]
fn passwd_maps_uids_to_names_and_skips_junk_lines() {
rt::testing::check(|| {
let b: Bytes = bytes_of("# comment\nroot:x:0:0::/root:/bin/sh\n\nbad line\nalice:x:1000:1000::/home/alice:/bin/zsh\n");
let m: Map<u64, Str> = parse_passwd(&b);
assert_eq!(m.len(), 2);
assert!(m.get_cloned(&1000) == Some(Str::lit("alice")));
assert!(m.get_cloned(&0) == Some(Str::lit("root")));
Ok(())
});
}

#[test]
fn cpu_rate_is_tenths_of_a_percent_of_one_core() {
rt::testing::check(|| {
assert_eq!(cpu_rate(0, 100_000_000, 200_000_000), 500);
assert_eq!(cpu_rate(0, 400_000_000, 200_000_000), 2000);
assert_eq!(cpu_rate(500, 100, 200_000_000), 0);
assert_eq!(cpu_rate(0, 100, 0), 0);
assert_eq!(tenths_of(1, 3), 333);
assert_eq!(tenths_of(5, 0), 0);
Ok(())
});
}

pub(crate) fn proc_at(pid: u32, cpu_ns: u64, start: i64) -> Proc {
Proc { pid, ppid: 1, uid: 1000, ruid: 1000, kind: Kind::User, state: State::Running, threads: 1, cpu_ns, rss_bytes: 1024 * 1024, start_unix: start, name: rt::text(&[&"p", &pid]), args: Vec::new(), start_usec: 0, user: None }
}

pub(crate) fn reading(procs: Vec<Proc>, taken_ns: u64) -> Reading {
Reading { procs, taken_ns, now_unix: 1000, ncpu: 4, mem_total: 1024 * 1024 * 100, mem_available: Some(1024 * 1024 * 60), load: None, boot_unix: 0 }
}

#[test]
fn rows_rate_each_process_against_the_same_pid_and_start_and_a_reused_pid_starts_at_zero() {
rt::testing::check(|| {
let before: Reading = reading(vec![proc_at(10, 1_000_000_000, 500), proc_at(11, 0, 500)], 1_000_000_000);
let after: Reading = reading(vec![proc_at(10, 1_500_000_000, 500), proc_at(11, 9_000_000_000, 900), proc_at(12, 7, 950)], 2_000_000_000);
let mut users: Map<u64, Str> = rt::Map::new();
users.insert(1000, Str::lit("alice"));
let rows: Vec<Row> = rows_of(&before, &after, &users);
assert_eq!(rows.len() as u64, 3);
assert_eq!(rows[0].cpu_tenths, 500);
assert_eq!(rows[1].cpu_tenths, 0);
assert_eq!(rows[2].cpu_tenths, 0);
assert_eq!(&*rows[0].user, "alice");
assert_eq!(rows[0].mem_tenths, 10);
assert_eq!(rows[0].elapsed_secs, 500);
let t: Totals = totals_of(&after, &rows);
assert_eq!(t.cpu_tenths, 125);
assert_eq!(t.mem_used, 1024 * 1024 * 40);
Ok(())
});
}

#[test]
fn same_second_pid_reuse_with_different_sub_second_ticks_resets_cpu_rate_and_linux_start_time() {
rt::testing::check(|| {
let mut p_a: Proc = proc_at(10, 1_000_000_000, 500);
p_a.start_usec = 50_000;
let mut p_same: Proc = proc_at(10, 1_500_000_000, 500);
p_same.start_usec = 50_000;
let mut p_reused: Proc = proc_at(10, 1_500_000_000, 500);
p_reused.start_usec = 60_000;
let r_before: Reading = reading(vec![p_a], 1_000_000_000);
let r_same: Reading = reading(vec![p_same], 2_000_000_000);
let r_reused: Reading = reading(vec![p_reused], 2_000_000_000);
assert_eq!(rows_of(&r_before, &r_same, &rt::Map::new())[0].cpu_tenths, 500);
assert_eq!(rows_of(&r_before, &r_reused, &rt::Map::new())[0].cpu_tenths, 0);
{
let _layer_1 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/proc/42")?;
seed("/proc/stat", "cpu 1 2\nbtime 1000\n")?;
seed("/proc/42/stat", &stat_line(42, "w", 1, 0, 0, 1, 505))?;
let t1: Option<StartTime> = linux_start_time(42);
assert!(t1 == (Some(StartTime { secs: 1005, usec: 50_000 })));
seed("/proc/42/stat", &stat_line(42, "w", 1, 0, 0, 1, 506))?;
let t2: Option<StartTime> = linux_start_time(42);
assert!(t2 == (Some(StartTime { secs: 1005, usec: 60_000 })));
assert!(t1 != t2);
Ok(())
}
});
}

#[test]
fn a_uid_with_no_name_shows_its_number() {
rt::testing::check(|| {
let r: Reading = reading(vec![proc_at(1, 0, 0)], 0);
let rows: Vec<Row> = rows_of(&r, &r, &rt::Map::new());
assert_eq!(&*rows[0].user, "1000");
Ok(())
});
}

pub(crate) fn push_text(b: &mut Vec<u8>, s: &str) {
let t = s.as_bytes();
for &c in t.iter() {
b.push(c);
}
}

pub(crate) fn put_le(b: &mut Vec<u8>, at: u64, v: u64, n: u64) {
for k in 0..n {
b[(at + k) as usize] = ((v >> (k * 8)) & 0xFF) as u8;
}
}

#[test]
fn a_darwin_kinfo_proc_record_decodes_pid_parent_uid_state_start_and_name() {
rt::testing::check(|| {
let mut rec: Vec<u8> = Vec::new();
for _ in 0..KINFO_SIZE {
rec.push(0);
}
put_le(&mut rec, 0, 1_700_000_000, 8);
rec[36] = 2;
put_le(&mut rec, 40, 321, 4);
put_le(&mut rec, 392, 501, 4);
put_le(&mut rec, 420, 0, 4);
put_le(&mut rec, 560, 1, 4);
let name: &[u8] = b"launchd";
for i in 0..name.len() as u64 {
rec[(243 + i) as usize] = name[i as usize];
}
let Some(p) = darwin_kinfo(&rec) else {
assert!(false);
return Ok(());
};
assert!(p.pid == 321 && p.ppid == 1 && p.uid == 0 && p.ruid == 501);
assert!(p.state == State::Running);
assert_eq!(p.start_unix, 1_700_000_000);
assert_eq!(p.start_usec, 0);
assert_eq!(&*p.name, "launchd");
put_le(&mut rec, 8, 654_321, 4);
let Some(p_us) = darwin_kinfo(&rec) else {
assert!(false);
return Ok(());
};
assert!(p_us.start() == (StartTime { secs: 1_700_000_000, usec: 654_321 }));
put_le(&mut rec, 8, 654_322, 4);
let Some(p_next) = darwin_kinfo(&rec) else {
assert!(false);
return Ok(());
};
assert!(p_us.start() != p_next.start());
put_le(&mut rec, 8, 1_500_000, 4);
let Some(p_bad) = darwin_kinfo(&rec) else {
assert!(false);
return Ok(());
};
assert_eq!(p_bad.start_usec, 0);
assert!(matches!(darwin_kinfo(&(&rec)[..100]), None));
Ok(())
});
}

#[test]
fn darwin_task_info_scales_mach_ticks_by_the_timebase() {
rt::testing::check(|| {
let mut ti: Vec<u8> = Vec::new();
for _ in 0..TASKINFO_SIZE {
ti.push(0);
}
put_le(&mut ti, 8, 4096, 8);
put_le(&mut ti, 16, 300, 8);
put_le(&mut ti, 24, 300, 8);
put_le(&mut ti, 84, 7, 4);
put_le(&mut ti, 88, 0, 4);
let mut p: Proc = proc_at(1, 0, 0);
darwin_task(&mut p, &ti, DarwinTimebase { numer: 125, denom: 3 });
assert_eq!(p.rss_bytes, 4096);
assert_eq!(p.threads, 7);
assert_eq!(p.cpu_ns, 25_000);
assert!(p.state == State::Sleeping);
Ok(())
});
}

#[test]
fn dscl_output_maps_uids_to_names() {
rt::testing::check(|| {
let m: Map<u64, Str> = parse_dscl("_www  70\nalice   501\nbroken\n");
assert_eq!(m.len(), 2);
assert!(m.get_cloned(&501) == Some(Str::lit("alice")));
Ok(())
});
}

#[test]
fn darwin_procargs_skips_the_exec_path_and_its_padding() {
rt::testing::check(|| {
let mut b: Vec<u8> = vec![2, 0, 0, 0];
push_text(&mut b, "/bin/sleep");
b.push(0);
b.push(0);
b.push(0);
push_text(&mut b, "sleep");
b.push(0);
push_text(&mut b, "5");
b.push(0);
push_text(&mut b, "PATH=/x");
b.push(0);
let args: Vec<Str> = darwin_procargs(&b);
assert_eq!(args.len() as u64, 2);
assert!(args[0] == "sleep" && args[1] == "5");
Ok(())
});
}

#[test]
fn darwin_loadavg_divides_by_fscale() {
rt::testing::check(|| {
let mut b: Vec<u8> = Vec::new();
for _ in 0u64..24 {
b.push(0);
}
put_le(&mut b, 0, 2048, 4);
put_le(&mut b, 4, 1024, 4);
put_le(&mut b, 8, 512, 4);
put_le(&mut b, 16, 2048, 8);
let Some((a, c, d)) = darwin_loadavg(&b) else {
assert!(false);
return Ok(());
};
assert!(a == 100 && c == 50 && d == 25);
Ok(())
});
}

#[test]
fn signals_have_this_host_s_numbers() {
rt::testing::check(|| {
assert_eq!(Signal::Term.number(), 15);
assert_eq!(Signal::Kill.number(), 9);
if cfg!(target_os = "linux") {
assert!(Signal::Stop.number() == 19 && Signal::Cont.number() == 18);
}
if cfg!(target_os = "macos") {
assert!(Signal::Stop.number() == 17 && Signal::Cont.number() == 19);
};
Ok(())
});
}

pub(crate) fn seed(path: &str, text: &str) -> Result<(), IoError> {
rt::sys::fs::write(path, &text.as_bytes().to_vec())
}

#[test]
fn a_linux_reading_walks_proc_skips_non_pids_and_vanished_processes() {
rt::testing::check(|| {
{
let _layer_8 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/proc/1")?;
rt::sys::fs::make_dir_all("/proc/77")?;
rt::sys::fs::make_dir_all("/proc/88")?;
rt::sys::fs::make_dir_all("/proc/self")?;
seed("/proc/stat", "cpu 1 2\ncpu0 1 2\nbtime 1000\n")?;
seed("/proc/meminfo", "MemTotal: 1000 kB\nMemAvailable: 250 kB\n")?;
seed("/proc/loadavg", "1.00 0.50 0.25 1/2 3\n")?;
seed("/proc/1/stat", &stat_line(1, "init", 0, 10, 10, 1, 500))?;
seed("/proc/1/status", "Uid:\t0\t0\t0\t0\nVmRSS:\t4 kB\n")?;
seed("/proc/1/cmdline", "/sbin/init")?;
seed("/proc/77/stat", &stat_line(77, "x\x1b]0;pwn\x07", 1, 0, 0, 2, 600))?;
seed("/proc/77/status", "Uid:\t1000\t1000\t1000\t1000\n")?;
// 88 has a stat but vanished before its status was read.
seed("/proc/88/stat", &stat_line(88, "gone", 1, 0, 0, 1, 600))?;
let r: Reading = linux_reading(5, 2000)?;
assert_eq!(r.procs.len() as u64, 2);
assert_eq!(r.ncpu, 1);
assert_eq!(r.mem_total, 1000 * 1024);
assert!(r.mem_available == Some(250 * 1024));
assert!(r.load == Some((100, 50, 25)));
assert_eq!(r.boot_unix, 1000);
assert!((r.procs[0].pid == 1 || r.procs[1].pid == 1));
let init: Proc = if r.procs[0].pid == 1 {
r.procs[0].clone()
} else {
r.procs[1].clone()
};
assert_eq!(init.start_unix, 1005);
assert_eq!(init.cpu_ns, 200_000_000);
assert_eq!(init.rss_bytes, 4096);
assert_eq!(init.args.len() as u64, 1);
Ok(())
}
});
}

#[test]
fn socket_tables_give_listening_tcp_and_bound_udp_with_their_inodes() {
rt::testing::check(|| {
let tcp: Bytes = bytes_of("  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 4242 1 0 100 0 0 10 0\n   1: 0100007F:1F91 0100007F:9C40 01 00000000:00000000 00:00000000 00000000  1000        0 4343 1 0 100 0 0 10 0\n");
let socks: Vec<Socket> = parse_net(&tcp, Proto::Tcp);
assert_eq!(socks.len() as u64, 1);
assert_eq!(&*socks[0].addr, "127.0.0.1:8080");
assert_eq!(socks[0].inode, 4242);
let udp6: Bytes = bytes_of("hdr\n  0: 00000000000000000000000000000000:0035 00000000000000000000000000000000:0000 07 00000000:00000000 00:00000000 00000000 0 0 77 2\n  1: 00000000000000000000000001000000:0000 00000000000000000000000000000000:0000 07 00000000:00000000 00:00000000 00000000 0 0 78 2\n");
let u: Vec<Socket> = parse_net(&udp6, Proto::Udp6);
assert_eq!(u.len() as u64, 1);
assert_eq!(&*u[0].addr, "[::]:53");
Ok(())
});
}

#[test]
fn an_ipv6_address_prints_its_groups_and_loopback_is_short() {
rt::testing::check(|| {
let lo: &[u8] = b"00000000000000000000000001000000:0016";
assert!(net_addr(lo, 0, lo.len() as u64) == Some(Str::lit("[::1]:22")));
let full: &[u8] = b"B80D0120000000000000000001000000:0050";
assert!(net_addr(full, 0, full.len() as u64) == Some(Str::lit("[2001:db8:0:0:0:0:0:1]:80")));
let bad: &[u8] = b"XYZ:1";
assert!(matches!(net_addr(bad, 0, bad.len() as u64), None));
Ok(())
});
}

#[test]
fn a_descriptor_link_names_a_socket_inode_only_in_socket_form() {
rt::testing::check(|| {
assert!(socket_inode("socket:[12345]") == Some(12345));
assert!(matches!(socket_inode("/tmp/socket:[1]"), None));
assert!(matches!(socket_inode("pipe:[9]"), None));
Ok(())
});
}

#[derive(Debug)]
pub(crate) struct PidMockState {
pub(crate) script: Vec<i32>,
pub(crate) calls: Vec<i32>,
pub(crate) lens_ok: bool,
pub(crate) idx: u64,
pub(crate) raw_return: bool,
}

pub trait PidMockCtrl: Send + Sync {
fn reset(&self, script: Vec<i32>, raw_return: bool) {
rt::service::undefined("PidMockCtrl.reset")
}
fn calls(&self) -> Vec<i32> {
rt::service::undefined("PidMockCtrl.calls")
}
fn lens_ok(&self) -> bool {
rt::service::undefined("PidMockCtrl.lens_ok")
}
}
pub static PID_MOCK_CTRL: rt::service::Service<dyn PidMockCtrl> = rt::service::Service::new();
pub mod pid_mock_ctrl {
use super::*;
pub fn reset(script: Vec<i32>, raw_return: bool) {
match PID_MOCK_CTRL.active() {
Some(layer) => layer.reset(script, raw_return),
None => PID_MOCK_CTRL.required("PidMockCtrl").reset(script, raw_return),
}
}
pub fn calls() -> Vec<i32> {
match PID_MOCK_CTRL.active() {
Some(layer) => layer.calls(),
None => PID_MOCK_CTRL.required("PidMockCtrl").calls(),
}
}
pub fn lens_ok() -> bool {
match PID_MOCK_CTRL.active() {
Some(layer) => layer.lens_ok(),
None => PID_MOCK_CTRL.required("PidMockCtrl").lens_ok(),
}
}
}

pub struct FakeDarwinPidList {
state: std::sync::Arc<rt::sync::Mutex<PidMockState>>,
}
impl FakeDarwinPidList {
pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
let state = std::sync::Arc::new(rt::sync::Mutex::new(PidMockState { script: Vec::new(), calls: Vec::new(), lens_ok: true, idx: 0, raw_return: false }));
let layer = std::sync::Arc::new(Self { state });
let guard_0 = DARWIN_PID_LIST.provide(layer.clone());
let guard_1 = PID_MOCK_CTRL.provide(layer);
(guard_1, guard_0)
}
}
impl DarwinPidList for FakeDarwinPidList {
fn list_pids(&self, pids: &mut [i32], bytes: i32) -> i32 {
let (target, raw): (i32, bool) = (|st: &mut PidMockState| -> (i32, bool)  {
st.calls.push(bytes);
let expected: u64 = pids.len() as u64 * PID_BYTES;
if bytes < 0 || bytes as u64 != expected {
st.lens_ok = false;
}
let val: i32 = if st.script.is_empty() {
0
} else {
let at: u64 = if st.idx < st.script.len() as u64 {
st.idx
} else {
st.script.len() as u64 - 1
};
st.idx += 1;
st.script[at as usize]
};
(val, st.raw_return)
})(&mut *self.state.lock());
if target < 0 || bytes < 0 {
return -1;
}
if raw {
if !pids.is_empty() {
pids[0] = 100;
let at_9__ = pids.len() - 1;
pids[at_9__] = 200;
}
let tu: u64 = target as u64;
if tu <= pids.len() as u64 {
for i in 0..tu {
pids[i as usize] = (i + 100) as i32;
}
}
return target;
}
let fit_bytes: u64 = bytes as u64 / PID_BYTES;
let fit: u64 = if fit_bytes < pids.len() as u64 {
fit_bytes
} else {
pids.len() as u64
};
let want: u64 = target as u64;
let write: u64 = if want < fit {
want
} else {
fit
};
for i in 0..write {
pids[i as usize] = (i + 100) as i32;
}
write as i32
}
}
impl PidMockCtrl for FakeDarwinPidList {
fn reset(&self, script: Vec<i32>, raw_return: bool) {
(|st: &mut PidMockState| -> ()  {
st.script = script;
st.calls = Vec::new();
st.lens_ok = true;
st.idx = 0;
st.raw_return = raw_return;
})(&mut *self.state.lock());
}
fn calls(&self) -> Vec<i32> {
(|st: &mut PidMockState| rt::clone_vec(&st.calls))(&mut *self.state.lock())
}
fn lens_ok(&self) -> bool {
(|st: &mut PidMockState| st.lens_ok)(&mut *self.state.lock())
}
}

pub(crate) fn check_pid_seq(got: &[i32], expected_len: u64) {
assert_eq!(got.len() as u64, expected_len);
for i in 0..expected_len {
assert_eq!(got[i as usize], (i + 100) as i32);
}
}

#[test]
fn darwin_list_pids_passes_byte_counts_and_does_not_truncate_across_8191_8192_and_8193() {
rt::testing::check(|| {
{
let _layer_13 = FakeDarwinPidList::provide();

pid_mock_ctrl::reset(vec![0], false);
assert_eq!(darwin_list_pids()?.len() as u64, 0);
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384]);
pid_mock_ctrl::reset(vec![8191], false);
let p8191: Vec<i32> = darwin_list_pids()?;
check_pid_seq(&p8191, 8191);
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384, 32768]);
pid_mock_ctrl::reset(vec![8192], false);
let p8192: Vec<i32> = darwin_list_pids()?;
check_pid_seq(&p8192, 8192);
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384, 32768, 65536]);
pid_mock_ctrl::reset(vec![8193], false);
let p8193: Vec<i32> = darwin_list_pids()?;
check_pid_seq(&p8193, 8193);
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384, 32768, 65536]);
Ok(())
}
});
}

#[test]
fn darwin_list_pids_retries_with_doubled_byte_buffers_while_the_process_table_grows() {
rt::testing::check(|| {
{
let _layer_14 = FakeDarwinPidList::provide();

pid_mock_ctrl::reset(vec![5000, 9000, 17000, 17000], false);
let pids: Vec<i32> = darwin_list_pids()?;
check_pid_seq(&pids, 17000);
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384, 32768, 65536, 131072]);
Ok(())
}
});
}

#[test]
fn darwin_list_pids_fails_cleanly_with_errno_on_negative_return() {
rt::testing::check(|| {
{
let _layer_17 = FakeDarwinPidList::provide();

pid_mock_ctrl::reset(vec![-1], false);
let err1: Option<i32> = match 'try_15: {
let _ = match darwin_list_pids() { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Errno { code }) => Some(code), };
assert!(err1 == Some(DARWIN_ENOMEM));
assert!(pid_mock_ctrl::calls() == vec![16384]);
pid_mock_ctrl::reset(vec![5000, -1], false);
let err2: Option<i32> = match 'try_16: {
let _ = match darwin_list_pids() { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Errno { code }) => Some(code), };
assert!(err2 == Some(DARWIN_ENOMEM));
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384, 32768]);
Ok(())
}
});
}

#[test]
fn darwin_list_pids_clamps_over_large_returns_and_stops_at_the_upper_cap() {
rt::testing::check(|| {
{
let _layer_18 = FakeDarwinPidList::provide();

pid_mock_ctrl::reset(vec![99999, 50], true);
let recovered: Vec<i32> = darwin_list_pids()?;
check_pid_seq(&recovered, 50);
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384, 32768]);
pid_mock_ctrl::reset(vec![i32::MAX], true);
let capped: Vec<i32> = darwin_list_pids()?;
assert_eq!(capped.len() as u64, PID_MAX_CAP);
assert_eq!(capped[0], 100);
assert_eq!(capped[(PID_MAX_CAP - 1) as usize], 200);
assert!(pid_mock_ctrl::lens_ok());
assert!(pid_mock_ctrl::calls() == vec![16384, 32768, 65536, 131072, 262144, 524288, 1048576, 2097152, 4194304]);
Ok(())
}
});
}

// ── detail (Linux & Darwin) ──
pub(crate) fn sim_detail_cell() -> std::sync::Arc<rt::sync::Mutex<SimFs>> {
let mut fs: SimFs = rt::sim::sim_fs(SimFsFaults { eio_at: 0, space: 0, eintr_mask: 0, read_eio_at: 0, meta_eio_at: 0, short_write_at: 0, drop_dirty_on_sync_eio: false, ordered_volatile: false, subsector_tear: false });
let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/proc/42/fd")));
let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/proc/43")));
let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::MakeDirAll(Str::lit("/proc/net")));
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/cwd", "/srv/app");
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/exe", "/usr/bin/app");
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/fd/0", "/var/log/dup.log");
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/fd/1", "/var/log/dup.log");
for i in 0..10u64 {
let _ = rt::sim::mem_tree_symlink(&mut fs.live, &rt::text(&[&"/proc/42/fd/", &(i + 2)]), &rt::text(&[&"/var/log/f", &i, &".log"]));
}
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/fd/12", "pipe:[9]");
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/fd/13", "socket:[4242]");
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/fd/14", "socket:[77]");
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/42/fd/15", "socket:[4343]");
let _ = rt::sim::mem_tree_symlink(&mut fs.live, "/proc/43/cwd", "/tmp/only-cwd");
let tcp: Str = Str::lit("  sl local rem st tx rx tr tm retr uid to inode\n   0: 0100007F:1F90 00000000:0000 0A 0:0 0:0 0 1000 0 4242\n   1: 0100007F:1F91 0100007F:9C40 01 0:0 0:0 0 1000 0 4343\n");
let udp6: Str = Str::lit("hdr\n  0: 00000000000000000000000000000000:0035 00000000000000000000000000000000:0000 07 0:0 0:0 0 0 0 77\n");
let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Write { path: Str::lit("/proc/net/tcp"), bytes: tcp.as_bytes().to_vec() });
let _ = rt::sim::sim_fs_run(&mut fs, &SimOp::Write { path: Str::lit("/proc/net/udp6"), bytes: udp6.as_bytes().to_vec() });
std::sync::Arc::new(rt::sync::Mutex::new(fs))
}

pub struct SimDetailDisk {
cell: std::sync::Arc<rt::sync::Mutex<SimFs>>,
}
impl SimDetailDisk {
pub fn provide() -> rt::service::Provided {
let cell = sim_detail_cell();
let layer = std::sync::Arc::new(Self { cell });
rt::sim::DISK.provide(layer)
}
}
impl rt::sim::Disk for SimDetailDisk {
fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
let mut got: Result<SimOut, IoError> = Err(rt::sys::io(IoKind::Invalid, ""));
(|m: &mut SimFs| -> ()  {
got = match 'try_20: {
Ok(Ok(match rt::sim::sim_fs_run(m, op) { Ok(v) => v, Err(e) => break 'try_20 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
})(&mut *self.cell.lock());
match got {
Ok(value) => Ok(value),
Err(error) => Err(error),
}
}
fn crash(&self, seed: u64) {
let _ = seed;
}
fn crash_from(&self, t: &mut Tape) {
let _ = t;
}
fn faults(&self, f: SimFsFaults) {
let _ = f;
}
fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
let _ = t;
let _ = max_eio_op;
let _ = max_space;
}
}

pub(crate) fn has_socket(xs: &[Socket], proto: Proto, addr: &str) -> bool {
'find_21: { for s in xs.iter() {
if s.proto == proto && s.addr == *addr {
break 'find_21 true;
}
}
false
 }
}

pub(crate) fn count_str(xs: &[Str], needle: &str) -> u64 {
let mut n: u64 = 0;
for s in xs.iter() {
if s == needle {
n += 1;
}
}
n
}

#[test]
fn linux_detail_reads_cwd_exe_deduplicated_capped_files_listening_sockets_and_missing_processes() {
rt::testing::check(|| {
{
let _layer_24 = SimDetailDisk::provide();
let _layer_25 = rt::sys::SimFs::provide();

let d: Detail = linux_detail(42);
assert!(d.cwd == Some(Str::lit("/srv/app")));
assert!(d.exe == Some(Str::lit("/usr/bin/app")));
assert!(d.fds == Some(16));
assert_eq!(d.files.len() as u64, DETAIL_FILES);
assert!(count_str(&d.files, "/var/log/dup.log") <= 1);
assert_eq!(count_str(&d.files, "pipe:[9]"), 0);
assert_eq!(d.listening.len() as u64, 2);
assert!(has_socket(&d.listening, Proto::Tcp, "127.0.0.1:8080"));
assert!(has_socket(&d.listening, Proto::Udp6, "[::]:53"));
let partial: Detail = linux_detail(43);
assert!(partial.cwd == Some(Str::lit("/tmp/only-cwd")));
assert!(matches!(partial.exe, None));
assert!(matches!(partial.fds, None));
let gone: Detail = linux_detail(999);
assert!(matches!(gone.cwd, None) && matches!(gone.exe, None) && matches!(gone.fds, None));
assert!(gone.files.is_empty() && gone.listening.is_empty());
Ok(())
}
});
}

pub(crate) fn write_str_at(b: &mut Vec<u8>, off: u64, s: &str) {
let t = s.as_bytes();
for i in 0..t.len() as u64 {
b[(off + i) as usize] = t[i as usize];
}
b[(off + t.len() as u64) as usize] = 0;
}

pub(crate) fn write_str_slice(b: &mut [u8], off: u64, s: &str) {
let t = s.as_bytes();
for i in 0..t.len() as u64 {
b[(off + i) as usize] = t[i as usize];
}
if (off + t.len() as u64) < b.len() as u64 {
b[(off + t.len() as u64) as usize] = 0;
}
}

pub(crate) fn put_le_slice(b: &mut [u8], at: u64, v: u64, n: u64) {
for k in 0..n {
b[(at + k) as usize] = ((v >> (k * 8)) & 0xFF) as u8;
}
}

pub(crate) fn zero_vec(n: u64) -> Vec<u8> {
let mut b: Vec<u8> = Vec::with_capacity(n as usize);
for _ in 0..n {
b.push(0);
}
b
}

#[test]
fn darwin_detail_decoders_parse_cwd_vnode_path_and_sockets_and_reject_invalid_records() {
rt::testing::check(|| {
let mut vnp: Vec<u8> = zero_vec(VNODEPATH_SIZE);
assert!(matches!(darwin_cdir(&vnp), None));
write_str_at(&mut vnp, VP_CDIR_PATH, "/Users/dev/work");
assert!(darwin_cdir(&vnp) == Some(Str::lit("/Users/dev/work")));
assert!(matches!(darwin_cdir(&(&vnp)[..100]), None));
let mut vf: Vec<u8> = zero_vec(VNODEFD_SIZE);
put_le(&mut vf, VF_VTYPE, DARWIN_VREG as u64, 4);
write_str_at(&mut vf, VF_PATH, "/var/log/app.log");
assert!(darwin_fd_vnode_path(&vf) == Some(Str::lit("/var/log/app.log")));
write_str_at(&mut vf, VF_PATH, "relative/path");
assert!(matches!(darwin_fd_vnode_path(&vf), None));
write_str_at(&mut vf, VF_PATH, "/tmp/dir");
put_le(&mut vf, VF_VTYPE, 2, 4);
assert!(matches!(darwin_fd_vnode_path(&vf), None));
assert!(matches!(darwin_fd_vnode_path(&(&vf)[..64]), None));
let mut s4: Vec<u8> = zero_vec(SOCKFD_SIZE);
put_le(&mut s4, SI_FAMILY, DARWIN_AF_INET as u64, 4);
put_le(&mut s4, SI_KIND, SOCKINFO_TCP as u64, 4);
put_le(&mut s4, SI_PROTOCOL, 6, 4);
put_le(&mut s4, SI_TCP_STATE, TSI_S_LISTEN as u64, 4);
s4[SI_LPORT as usize] = 0x30;
s4[(SI_LPORT + 1) as usize] = 0x39; // 12345 in network byte order
s4[SI_VFLAG as usize] = INI_IPV4;
s4[SI_ADDR4 as usize] = 127;
s4[(SI_ADDR4 + 1) as usize] = 0;
s4[(SI_ADDR4 + 2) as usize] = 0;
s4[(SI_ADDR4 + 3) as usize] = 1;
let Some(got4) = darwin_fd_socket(&s4) else {
assert!(false);
return Ok(());
};
assert!(got4.proto == Proto::Tcp && got4.addr == "127.0.0.1:12345");
// Non-listening TCP is skipped.
put_le(&mut s4, SI_TCP_STATE, 4, 4);
assert!(matches!(darwin_fd_socket(&s4), None));
// Listening TCP IPv6 loopback.
let mut s6: Vec<u8> = zero_vec(SOCKFD_SIZE);
put_le(&mut s6, SI_FAMILY, DARWIN_AF_INET6 as u64, 4);
put_le(&mut s6, SI_KIND, SOCKINFO_TCP as u64, 4);
put_le(&mut s6, SI_PROTOCOL, 6, 4);
put_le(&mut s6, SI_TCP_STATE, TSI_S_LISTEN as u64, 4);
s6[SI_LPORT as usize] = 0x01;
s6[(SI_LPORT + 1) as usize] = 0xBB; // 443
s6[SI_VFLAG as usize] = INI_IPV6;
s6[(SI_ADDR6 + 15) as usize] = 1;
let Some(got6) = darwin_fd_socket(&s6) else {
assert!(false);
return Ok(());
};
assert!(got6.proto == Proto::Tcp6 && got6.addr == "[::1]:443");
// Bound UDP IPv4, port-0 UDP rejected, mismatched vflag rejected, short buffer rejected.
let mut u4: Vec<u8> = zero_vec(SOCKFD_SIZE);
put_le(&mut u4, SI_FAMILY, DARWIN_AF_INET as u64, 4);
put_le(&mut u4, SI_KIND, SOCKINFO_IN as u64, 4);
put_le(&mut u4, SI_PROTOCOL, DARWIN_IPPROTO_UDP as u64, 4);
u4[SI_LPORT as usize] = 0x14;
u4[(SI_LPORT + 1) as usize] = 0xE9; // 5353
u4[SI_VFLAG as usize] = INI_IPV4;
let Some(got_u4) = darwin_fd_socket(&u4) else {
assert!(false);
return Ok(());
};
assert!(got_u4.proto == Proto::Udp && got_u4.addr == "0.0.0.0:5353");
u4[SI_LPORT as usize] = 0;
u4[(SI_LPORT + 1) as usize] = 0;
assert!(matches!(darwin_fd_socket(&u4), None));
u4[SI_LPORT as usize] = 0x00;
u4[(SI_LPORT + 1) as usize] = 0x35;
u4[SI_VFLAG as usize] = INI_IPV6;
assert!(matches!(darwin_fd_socket(&u4), None));
assert!(matches!(darwin_fd_socket(&(&u4)[..128]), None));
Ok(())
});
}

pub trait DetailMockCtrl: Send + Sync {
fn list_calls(&self) -> Vec<u64> {
rt::service::undefined("DetailMockCtrl.list_calls")
}
fn total_calls(&self) -> u64 {
rt::service::undefined("DetailMockCtrl.total_calls")
}
}
pub static DETAIL_MOCK_CTRL: rt::service::Service<dyn DetailMockCtrl> = rt::service::Service::new();
pub mod detail_mock_ctrl {
use super::*;
pub fn list_calls() -> Vec<u64> {
match DETAIL_MOCK_CTRL.active() {
Some(layer) => layer.list_calls(),
None => DETAIL_MOCK_CTRL.required("DetailMockCtrl").list_calls(),
}
}
pub fn total_calls() -> u64 {
match DETAIL_MOCK_CTRL.active() {
Some(layer) => layer.total_calls(),
None => DETAIL_MOCK_CTRL.required("DetailMockCtrl").total_calls(),
}
}
}

#[derive(Debug)]
pub(crate) struct DetailMockState {
pub(crate) list: Vec<u64>,
pub(crate) total: u64,
}

pub struct FakeDarwinDetailOps {
calls: std::sync::Arc<rt::sync::Mutex<DetailMockState>>,
}
impl FakeDarwinDetailOps {
pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
let calls = std::sync::Arc::new(rt::sync::Mutex::new(DetailMockState { list: Vec::new(), total: 0 }));
let layer = std::sync::Arc::new(Self { calls });
let guard_0 = DARWIN_DETAIL_OPS.provide(layer.clone());
let guard_1 = DETAIL_MOCK_CTRL.provide(layer);
(guard_1, guard_0)
}
}
impl DarwinDetailOps for FakeDarwinDetailOps {
fn pidinfo(&self, pid: i32, flavor: i32, buf: &mut [u8]) -> i32 {
(|st: &mut DetailMockState| -> ()  {
st.total += 1;
if flavor == PROC_PIDLISTFDS {
st.list.push(buf.len() as u64);
}
})(&mut *self.calls.lock());
if pid != 77 {
return 0;
}
if flavor == PROC_PIDVNODEPATHINFO && buf.len() as u64 >= VNODEPATH_SIZE {
write_str_slice(buf, VP_CDIR_PATH, "/tmp/work");
return VNODEPATH_SIZE as i32;
}
if flavor == PROC_PIDLISTFDS {
let total: u64 = 300;
let fit: u64 = buf.len() as u64 / FDINFO_SIZE;
let n: u64 = if total < fit {
total
} else {
fit
};
for k in 0..n {
let off: u64 = k * FDINFO_SIZE;
put_le_slice(buf, off, k, 4);
let ty: u32 = if k == 20 || k == 21 {
PROX_FDTYPE_SOCKET
} else if k <= 12 {
PROX_FDTYPE_VNODE
} else {
9
};
put_le_slice(buf, off + 4, ty as u64, 4);
}
return (n * FDINFO_SIZE) as i32;
}
0
}
fn pidpath(&self, pid: i32, buf: &mut [u8]) -> i32 {
(|st: &mut DetailMockState| -> ()  {
st.total += 1;
})(&mut *self.calls.lock());
if pid != 77 {
return 0;
}
let path: Str = Str::lit("/usr/local/bin/srv");
write_str_slice(buf, 0, &path);
path.len() as u64 as i32
}
fn pidfdinfo(&self, pid: i32, fd: i32, flavor: i32, buf: &mut [u8]) -> i32 {
(|st: &mut DetailMockState| -> ()  {
st.total += 1;
})(&mut *self.calls.lock());
if pid != 77 {
return 0;
}
for i in 0..buf.len() as u64 {
buf[i as usize] = 0;
}
if flavor == PROC_PIDFDVNODEPATHINFO && buf.len() as u64 >= VNODEFD_SIZE {
if fd == 0 {
put_le_slice(buf, VF_VTYPE, 2, 4); // VDIR skipped
write_str_slice(buf, VF_PATH, "/tmp/dir");
return VNODEFD_SIZE as i32;
}
put_le_slice(buf, VF_VTYPE, DARWIN_VREG as u64, 4);
let p: Str = if fd == 1 || fd == 2 {
Str::lit("/tmp/dup.dat")
} else {
rt::text(&[&"/tmp/file-", &fd, &".dat"])
};
write_str_slice(buf, VF_PATH, &p);
return VNODEFD_SIZE as i32;
}
if flavor == PROC_PIDFDSOCKETINFO && buf.len() as u64 >= SOCKFD_SIZE {
if fd == 20 {
put_le_slice(buf, SI_FAMILY, DARWIN_AF_INET as u64, 4);
put_le_slice(buf, SI_KIND, SOCKINFO_TCP as u64, 4);
put_le_slice(buf, SI_PROTOCOL, 6, 4);
put_le_slice(buf, SI_TCP_STATE, TSI_S_LISTEN as u64, 4);
buf[SI_LPORT as usize] = 0x1F;
buf[(SI_LPORT + 1) as usize] = 0x90; // 8080
buf[SI_VFLAG as usize] = INI_IPV4;
buf[SI_ADDR4 as usize] = 127;
buf[(SI_ADDR4 + 3) as usize] = 1;
return SOCKFD_SIZE as i32;
}
if fd == 21 {
put_le_slice(buf, SI_FAMILY, DARWIN_AF_INET6 as u64, 4);
put_le_slice(buf, SI_KIND, SOCKINFO_IN as u64, 4);
put_le_slice(buf, SI_PROTOCOL, DARWIN_IPPROTO_UDP as u64, 4);
buf[SI_LPORT as usize] = 0x00;
buf[(SI_LPORT + 1) as usize] = 0x35; // 53
buf[SI_VFLAG as usize] = INI_IPV6;
return SOCKFD_SIZE as i32;
}
}
0
}
}
impl DetailMockCtrl for FakeDarwinDetailOps {
fn list_calls(&self) -> Vec<u64> {
(|st: &mut DetailMockState| rt::clone_vec(&st.list))(&mut *self.calls.lock())
}
fn total_calls(&self) -> u64 {
(|st: &mut DetailMockState| st.total)(&mut *self.calls.lock())
}
}

#[test]
fn darwin_detail_with_grows_fd_buffer_collects_detail_fields_and_handles_inaccessible_pids() {
rt::testing::check(|| {
{
let _layer_32 = FakeDarwinDetailOps::provide();

let neg: Detail = darwin_detail_with(-1);
assert!(matches!(neg.fds, None) && detail_mock_ctrl::total_calls() == 0);
let d: Detail = darwin_detail_with(77);
assert!(d.cwd == Some(Str::lit("/tmp/work")));
assert!(d.exe == Some(Str::lit("/usr/local/bin/srv")));
assert!(d.fds == Some(300));
assert!(detail_mock_ctrl::list_calls() == vec![2048, 4096]);
assert_eq!(d.files.len() as u64, DETAIL_FILES);
assert_eq!(count_str(&d.files, "/tmp/dup.dat"), 1);
assert_eq!(count_str(&d.files, "/tmp/dir"), 0);
assert_eq!(d.listening.len() as u64, 2);
assert!(has_socket(&d.listening, Proto::Tcp, "127.0.0.1:8080"));
assert!(has_socket(&d.listening, Proto::Udp6, "[::]:53"));
let denied: Detail = darwin_detail_with(1);
assert!(matches!(denied.cwd, None) && matches!(denied.exe, None) && matches!(denied.fds, None));
assert!(denied.files.is_empty() && denied.listening.is_empty());
Ok(())
}
});
}

#[test]
fn linux_and_darwin_parsers_saturate_instead_of_overflowing_on_extreme_numeric_values() {
rt::testing::check(|| {
let max_kb: u64 = u64::MAX / 1024;
let exact_kb: Bytes = bytes_of(&rt::text(&[&"VmRSS:\t", &max_kb, &" kB\n"]));
assert!(key_number(&exact_kb, "VmRSS") == Some(max_kb * 1024));
let over_kb: Bytes = bytes_of(&rt::text(&[&"VmRSS:\t", &(max_kb + 1), &" kB\n"]));
assert!(key_number(&over_kb, "VmRSS") == Some(u64::MAX));
let huge_kb: Bytes = bytes_of("VmRSS:\t18446744073709551609 kB\n");
assert!(key_number(&huge_kb, "VmRSS") == Some(u64::MAX));
assert_eq!(parse_linux_status(&huge_kb).rss_bytes, u64::MAX);
let huge_raw: Bytes = bytes_of("Threads:\t18446744073709551609\n");
assert!(key_number(&huge_raw, "Threads") == Some(18_446_744_073_709_551_609));
let la1: Bytes = bytes_of("184467440737095516.15 184467440737095516.16 184467440737095516.2 1/1 1\n");
assert!(parse_loadavg(&la1) == Some((u64::MAX, u64::MAX, u64::MAX)));
let la2: Bytes = bytes_of("184467440737095517 18446744073709551609 0.50 1/1 1\n");
assert!(parse_loadavg(&la2) == Some((u64::MAX, u64::MAX, 50)));
let ns_per_tick: u64 = 1_000_000_000 / LINUX_HZ;
let max_ticks: u64 = u64::MAX / ns_per_tick;
let st_ok: LinuxStat = LinuxStat { pid: 1, comm: Str::lit("x"), kind: Kind::User, state: State::Running, ppid: 0, utime: max_ticks, stime: 0, threads: 1, start_ticks: 0 };
let empty_status: LinuxStatus = LinuxStatus { uid: 0, ruid: 0, rss_bytes: 0 };
assert_eq!(linux_proc(&st_ok, empty_status, Vec::new(), 0).cpu_ns, max_ticks * ns_per_tick);
let st_over: LinuxStat = LinuxStat { pid: 1, comm: Str::lit("x"), kind: Kind::User, state: State::Running, ppid: 0, utime: max_ticks + 1, stime: 0, threads: 1, start_ticks: 0 };
assert_eq!(linux_proc(&st_over, empty_status, Vec::new(), 0).cpu_ns, u64::MAX);
let st_sum: LinuxStat = LinuxStat { pid: 1, comm: Str::lit("x"), kind: Kind::User, state: State::Running, ppid: 0, utime: u64::MAX, stime: u64::MAX, threads: 1, start_ticks: 0 };
assert_eq!(linux_proc(&st_sum, empty_status, Vec::new(), 0).cpu_ns, u64::MAX);
let mut ti: Vec<u8> = Vec::new();
for _ in 0..TASKINFO_SIZE {
ti.push(0);
}
put_le(&mut ti, 16, u64::MAX, 8);
put_le(&mut ti, 24, u64::MAX, 8);
let mut p: Proc = proc_at(1, 0, 0);
darwin_task(&mut p, &ti, DarwinTimebase { numer: 125, denom: 3 });
assert_eq!(p.cpu_ns, u64::MAX);
put_le(&mut ti, 24, 0, 8);
darwin_task(&mut p, &ti, DarwinTimebase { numer: 1, denom: 1 });
assert_eq!(p.cpu_ns, u64::MAX);
darwin_task(&mut p, &ti, DarwinTimebase { numer: u32::MAX, denom: u32::MAX - 1 });
assert_eq!(p.cpu_ns, u64::MAX);
darwin_task(&mut p, &ti, DarwinTimebase { numer: u32::MAX - 1, denom: u32::MAX });
assert!(p.cpu_ns > 0 && p.cpu_ns < u64::MAX);
Ok(())
});
}

pub(crate) fn reading_error_kind(path_want: &str) -> Option<IoKind> {
match 'try_34: {
let _ = match linux_reading(5, 2000) { Ok(v) => v, Err(e) => break 'try_34 Err(e) };
Ok(None)
} { Ok(v) => v, Err(IoError { kind, path }) => {
if path != *path_want {
return None;
}
Some(kind)
}, }
}

#[test]
fn tenths_of_avoids_overflow_preserves_huge_ratios_and_saturates() {
rt::testing::check(|| {
let m: u64 = u64::MAX;
let lim: u64 = m / 1000;
assert_eq!(tenths_of(0, 0), 0);
assert_eq!(tenths_of(5, 0), 0);
assert_eq!(tenths_of(0, m), 0);
assert_eq!(tenths_of(1, 3), 333);
assert_eq!(tenths_of(2, 3), 667);
assert_eq!(tenths_of(1, 2000), 1);
assert_eq!(tenths_of(m, m), 1000);
assert_eq!(tenths_of(m / 2, m), 500);
assert_eq!(tenths_of(1u64 << 63, m), 500);
assert_eq!(tenths_of(lim, m), 1);
assert_eq!(tenths_of(lim + 1, m), 1);
// `lim * 1000` fits in u64, while adding `whole / 2` (1000) carries past 2^64.
assert_eq!(tenths_of(lim, 2000), 9_223_372_036_854_776);
assert_eq!(tenths_of(m, 1000), m);
assert_eq!(tenths_of(lim, 1), lim * 1000);
assert_eq!(tenths_of(lim + 1, 1), m);
assert_eq!(tenths_of(m, 999), m);
assert_eq!(tenths_of(m, 1), m);
Ok(())
});
}

#[test]
fn linux_reading_and_linux_start_time_fail_closed_on_missing_btime_or_memtotal() {
rt::testing::check(|| {
{
let _layer_35 = rt::sys::MemFs::provide();

rt::sys::fs::make_dir_all("/proc/1")?;
seed("/proc/1/stat", &stat_line(1, "init", 0, 1, 1, 1, 500))?;
seed("/proc/1/status", "Uid:\t0\t0\t0\t0\n")?;
assert!(reading_error_kind("/proc/stat") == Some(IoKind::NotFound));
assert!(matches!(linux_start_time(1), None));
seed("/proc/stat", "cpu 1 2\ncpu0 1 2\n")?;
assert!(reading_error_kind("/proc/stat") == Some(IoKind::Invalid));
assert!(matches!(linux_start_time(1), None));
seed("/proc/stat", "cpu 1 2\nbtime 1000\n")?;
assert!(reading_error_kind("/proc/meminfo") == Some(IoKind::NotFound));
seed("/proc/meminfo", "MemAvailable: 128 kB\n")?;
assert!(reading_error_kind("/proc/meminfo") == Some(IoKind::Invalid));
seed("/proc/meminfo", "MemTotal: 512 kB\n")?;
let r: Reading = linux_reading(5, 2000)?;
assert_eq!(r.boot_unix, 1000);
assert_eq!(r.ncpu, 1);
assert_eq!(r.mem_total, 512 * 1024);
assert!(matches!(r.mem_available, None));
assert!(matches!(r.load, None));
assert!(linux_start_time(1) == (Some(StartTime { secs: 1005, usec: 0 })));
Ok(())
}
});
}

#[test]
fn w23bpm_parse_passwd_skips_comment_lines_starting_with_hash() {
rt::testing::check(|| {
let m = parse_passwd(b"#root:x:0:0:root:/root:/bin/sh\nroot:x:0:0:root:/root:/bin/sh\n#ghost:x:42:42:g:/:/bin/false\n");
assert!(m.get_cloned(&0) == Some(Str::lit("root")));
assert!(matches!(m.get_cloned(&42), None));
Ok(())
});
}

// Windows pure decoders and live host checks
pub(crate) fn write_utf16le_at(b: &mut Vec<u8>, off: u64, units: &[u16]) {
for i in 0..units.len() as u64 {
let u: u16 = units[i as usize];
b[(off + i * 2) as usize] = (u & 0xFF) as u8;
b[(off + i * 2 + 1) as usize] = (u >> 8) as u8;
}
}

pub(crate) fn make_sid(auth: u64, subs: &[u32]) -> Vec<u8> {
let mut out: Vec<u8> = Vec::with_capacity((8 + subs.len() as u64 * 4) as usize);
out.push(1);
out.push(subs.len() as u64 as u8);
for i in 0..6u64 {
let shift: u64 = (5 - i) * 8;
out.push(((auth >> shift) & 0xFF) as u8);
}
for &s in subs.iter() {
out.push((s & 0xFF) as u8);
out.push(((s >> 8) & 0xFF) as u8);
out.push(((s >> 16) & 0xFF) as u8);
out.push(((s >> 24) & 0xFF) as u8);
}
out
}

#[test]
fn windows_utf_16le_and_unicode_string_decoders_handle_surrogates_nuls_and_bounds() {
rt::testing::check(|| {
// "a", U+00E9, U+1F600 (D83D DE00), lone high D800, NUL, trailing "z", odd byte.
let raw: [u8; 15] = [0x61, 0x00, 0xE9, 0x00, 0x3D, 0xD8, 0x00, 0xDE, 0x00, 0xD8, 0x00, 0x00, 0x7A, 0x00, 0x41];
assert_eq!(&*windows_utf16le_lossy(&raw), "a\u{00e9}\u{1f600}\u{fffd}");
let odd: [u8; 3] = [0x6F, 0x00, 0xFF];
assert_eq!(&*windows_utf16le_lossy(&odd), "o");
let base: u64 = 0x1000_0000;
let mut buf: Vec<u8> = zero_vec(32);
write_utf16le_at(&mut buf, 16, &[0x68, 0x69]);
// Empty Length yields Some("").
assert!(windows_unicode_string(&buf, 0, base) == Some(Str::new()));
// Valid in-bounds pointer.
put_le(&mut buf, 0, 4, 2);
put_le(&mut buf, 8, base + 16, 8);
assert!(windows_unicode_string(&buf, 0, base) == Some(Str::lit("hi")));
// Odd byte length rejected.
put_le(&mut buf, 0, 3, 2);
assert!(matches!(windows_unicode_string(&buf, 0, base), None));
// Pointer before base rejected.
put_le(&mut buf, 0, 4, 2);
put_le(&mut buf, 8, base - 2, 8);
assert!(matches!(windows_unicode_string(&buf, 0, base), None));
// Pointer + length past buffer end rejected.
put_le(&mut buf, 8, base + 30, 8);
assert!(matches!(windows_unicode_string(&buf, 0, base), None));
// Overflow-safe when base_addr is u64.MAX and truncated header rejected.
put_le(&mut buf, 8, u64::MAX, 8);
assert!(matches!(windows_unicode_string(&buf, 0, u64::MAX), None));
assert!(matches!(windows_unicode_string(&buf, 20, base), None));
Ok(())
});
}

#[test]
fn windows_filetime_and_boot_time_conversions_stay_exact_and_never_underflow() {
rt::testing::check(|| {
let epoch: u64 = 116_444_736_000_000_000;
assert!(windows_start_from_filetime(0, 1700000000) == (StartTime { secs: 1700000000, usec: 0 }));
assert!(windows_start_from_filetime(epoch, 0) == (StartTime { secs: 0, usec: 0 }));
let t: u64 = epoch + 1_700_000_000 * 10_000_000 + 250_123 * 10 + 9;
assert!(windows_start_from_filetime(t, 0) == (StartTime { secs: 1_700_000_000, usec: 250_123 }));
assert_eq!(windows_boot_unix(1000, 250_999), 750);
assert_eq!(windows_boot_unix(100, 250_000), 0);
assert_eq!(windows_boot_unix(1000, u64::MAX), 0);
assert_eq!(windows_boot_unix(-5, 0), 0);
Ok(())
});
}

#[test]
fn windows_thread_state_classifies_idle_unknown_running_stopped_dead_and_sleeping() {
rt::testing::check(|| {
assert!(windows_thread_state(0, 4, &[]) == State::Idle);
assert!(windows_thread_state(100, 0, &[]) == State::Unknown);
assert!(windows_thread_state(100, 2, &[]) == State::Unknown);
let mut tb: Vec<u8> = zero_vec(WIN_STI_SIZE * 2);
// Both waiting and suspended -> Stopped.
put_le(&mut tb, WIN_STI_THREAD_STATE, WIN_THREAD_WAITING as u64, 4);
put_le(&mut tb, WIN_STI_WAIT_REASON, WIN_WAIT_SUSPENDED as u64, 4);
put_le(&mut tb, WIN_STI_SIZE + WIN_STI_THREAD_STATE, WIN_THREAD_WAITING as u64, 4);
put_le(&mut tb, WIN_STI_SIZE + WIN_STI_WAIT_REASON, WIN_WAIT_SUSPENDED as u64, 4);
assert!(windows_thread_state(100, 2, &tb) == State::Stopped);
// Truncated array (1 of 2 visible) must not claim all threads are suspended.
assert!(windows_thread_state(100, 2, &(&tb)[..WIN_STI_SIZE as usize]) == State::Sleeping);
// One suspended, one waiting on UserRequest (6) -> Sleeping.
put_le(&mut tb, WIN_STI_SIZE + WIN_STI_WAIT_REASON, 6, 4);
assert!(windows_thread_state(100, 2, &tb) == State::Sleeping);
// One running -> Running.
put_le(&mut tb, WIN_STI_SIZE + WIN_STI_THREAD_STATE, WIN_THREAD_RUNNING as u64, 4);
assert!(windows_thread_state(100, 2, &tb) == State::Running);
// Both terminated -> Dead.
put_le(&mut tb, WIN_STI_THREAD_STATE, WIN_THREAD_TERMINATED as u64, 4);
put_le(&mut tb, WIN_STI_SIZE + WIN_STI_THREAD_STATE, WIN_THREAD_TERMINATED as u64, 4);
assert!(windows_thread_state(100, 2, &tb) == State::Dead);
Ok(())
});
}

#[test]
fn windows_processes_decodes_records_zeroes_idle_cpu_saturates_ticks_and_stops_on_bad_offsets() {
rt::testing::check(|| {
let base: u64 = 0x2000_0000;
let epoch: u64 = 116_444_736_000_000_000;
let e0_size: u64 = WIN_SPI_SIZE;
let e1_size: u64 = WIN_SPI_SIZE + WIN_STI_SIZE + 16;
let e2_size: u64 = WIN_SPI_SIZE + WIN_STI_SIZE + 32;
let e3_size: u64 = WIN_SPI_SIZE;
let mut buf: Vec<u8> = zero_vec(e0_size + e1_size + e2_size + e3_size);
// Entry 0: PID 0 (System Idle Process) with huge KernelTime and zero CreateTime.
put_le(&mut buf, WIN_SPI_NEXT, e0_size, 4);
put_le(&mut buf, WIN_SPI_THREADS, 8, 4);
put_le(&mut buf, WIN_SPI_KERNEL_TIME, 999_999_999, 8);
put_le(&mut buf, WIN_SPI_PID, 0, 8);
put_le(&mut buf, WIN_SPI_WORKING_SET, 8192, 8);
// Entry 1: PID 4 (System), 1 waiting thread, empty ImageName -> "System".
let o1: u64 = e0_size;
put_le(&mut buf, o1 + WIN_SPI_NEXT, e1_size, 4);
put_le(&mut buf, o1 + WIN_SPI_THREADS, 1, 4);
put_le(&mut buf, o1 + WIN_SPI_CREATE_TIME, epoch + 1000 * 10_000_000, 8);
put_le(&mut buf, o1 + WIN_SPI_USER_TIME, 10, 8);
put_le(&mut buf, o1 + WIN_SPI_KERNEL_TIME, 20, 8);
put_le(&mut buf, o1 + WIN_SPI_PID, 4, 8);
put_le(&mut buf, o1 + WIN_SPI_PPID, 0, 8);
put_le(&mut buf, o1 + WIN_SPI_WORKING_SET, 4096, 8);
put_le(&mut buf, o1 + WIN_SPI_SIZE + WIN_STI_THREAD_STATE, WIN_THREAD_WAITING as u64, 4);
put_le(&mut buf, o1 + WIN_SPI_SIZE + WIN_STI_WAIT_REASON, 6, 4);
// Entry 2: PID 420, ppid > u32.MAX (clamped to 0), overflowing CPU ticks, UTF-16 name "app.exe".
let o2: u64 = o1 + e1_size;
let name_off: u64 = o2 + WIN_SPI_SIZE + WIN_STI_SIZE;
let name_u16: [u16; 7] = [0x61, 0x70, 0x70, 0x2E, 0x65, 0x78, 0x65];
write_utf16le_at(&mut buf, name_off, &name_u16);
put_le(&mut buf, o2 + WIN_SPI_NEXT, e2_size, 4);
put_le(&mut buf, o2 + WIN_SPI_THREADS, 1, 4);
put_le(&mut buf, o2 + WIN_SPI_CREATE_TIME, epoch + 1500 * 10_000_000 + 500 * 10, 8);
put_le(&mut buf, o2 + WIN_SPI_USER_TIME, u64::MAX, 8);
put_le(&mut buf, o2 + WIN_SPI_KERNEL_TIME, u64::MAX, 8);
put_le(&mut buf, o2 + WIN_SPI_IMAGE_NAME, 14, 2);
put_le(&mut buf, o2 + WIN_SPI_IMAGE_NAME + WIN_USTR_BUF, base + name_off, 8);
put_le(&mut buf, o2 + WIN_SPI_PID, 420, 8);
put_le(&mut buf, o2 + WIN_SPI_PPID, u64::MAX, 8);
put_le(&mut buf, o2 + WIN_SPI_WORKING_SET, 2_097_152, 8);
put_le(&mut buf, o2 + WIN_SPI_SIZE + WIN_STI_THREAD_STATE, WIN_THREAD_RUNNING as u64, 4);
// Entry 3: PID > u32.MAX is skipped; NextEntryOffset == 0 ends the walk.
let o3: u64 = o2 + e2_size;
put_le(&mut buf, o3 + WIN_SPI_PID, u32::MAX as u64 + 1, 8);
let ps: Vec<Proc> = windows_processes(&buf, base, 999);
assert_eq!(ps.len() as u64, 3);
assert!(ps[0].pid == 0 && ps[0].kind == Kind::Kernel && ps[0].state == State::Idle);
assert!(ps[0].cpu_ns == 0 && ps[0].rss_bytes == 0 && ps[0].start_unix == 999);
assert!(ps[0].name == "System Idle Process" && ps[0].user == Some(Str::lit("SYSTEM")));
assert!(ps[1].pid == 4 && ps[1].kind == Kind::Kernel && ps[1].state == State::Sleeping);
assert!(ps[1].cpu_ns == 3000 && ps[1].rss_bytes == 4096 && ps[1].name == "System");
assert!(ps[0].uid == 0 && ps[0].ruid == 0 && ps[1].uid == 0 && ps[1].ruid == 0);
assert!(ps[2].pid == 420 && ps[2].ppid == 0 && ps[2].kind == Kind::User && ps[2].state == State::Running);
assert!(ps[2].uid == WIN_UNKNOWN_UID && ps[2].ruid == WIN_UNKNOWN_UID);
// SystemTimeOfDayInformation.BootTime gives a stable boot_unix for CreateTime == 0 (PID 4).
let mut stodi: Vec<u8> = zero_vec(WIN_STODI_SIZE);
assert!(matches!(win_boot_unix_from_stodi(&stodi), None));
assert!(matches!(win_boot_unix_from_stodi(&(&stodi)[..7]), None));
put_le(&mut stodi, 0, epoch - 10, 8);
assert!(matches!(win_boot_unix_from_stodi(&stodi), None));
put_le(&mut stodi, 0, u64::MAX, 8);
assert!(matches!(win_boot_unix_from_stodi(&stodi), None));
put_le(&mut stodi, 0, epoch + 1000 * 10_000_000 + 5_000_000, 8);
let boot_a: i64 = win_boot_unix_from_stodi(&stodi).unwrap_or(0);
put_le(&mut stodi, 8, epoch + 1001 * 10_000_000 + 2_000_000, 8);
let boot_b: i64 = win_boot_unix_from_stodi(&stodi).unwrap_or(0);
assert!(boot_a == 1000 && boot_b == 1000);
put_le(&mut buf, o1 + WIN_SPI_CREATE_TIME, 0, 8);
let s1: Vec<Proc> = windows_processes(&buf, base, boot_a);
put_le(&mut buf, o1 + WIN_SPI_KERNEL_TIME, 5_000_020, 8);
let s2: Vec<Proc> = windows_processes(&buf, base, boot_b);
let r_rows: Vec<Row> = rows_of(&reading(s1, 0), &reading(s2, 1_000_000_000), &rt::Map::new());
assert!(r_rows[1].pid == 4 && r_rows[1].start_unix == 1000 && r_rows[1].cpu_tenths == 500);
assert!(ps[2].cpu_ns == u64::MAX && ps[2].rss_bytes == 2_097_152);
assert!(ps[2].start() == (StartTime { secs: 1500, usec: 500 }));
assert!(ps[2].name == "app.exe" && ps[2].user == Some(Str::lit("-")));
// Short non-zero NextEntryOffset stops without looping or emitting the corrupt record.
put_le(&mut buf, o1 + WIN_SPI_NEXT, 16, 4);
assert_eq!(windows_processes(&buf, base, 999).len() as u64, 1);
// Out-of-bounds NextEntryOffset stops cleanly.
put_le(&mut buf, o1 + WIN_SPI_NEXT, 999_999, 4);
assert_eq!(windows_processes(&buf, base, 999).len() as u64, 1);
Ok(())
});
}

#[test]
fn windows_cmdline_splits_quoted_argv0_backslash_escapes_and_doubled_quotes() {
rt::testing::check(|| {
assert_eq!(windows_cmdline("").len() as u64, 0);
assert_eq!(windows_cmdline("   \t  ").len() as u64, 0);
assert!(windows_cmdline("C:\\Windows\\System32\\svchost.exe -k netsvcs -p") == vec![Str::lit("C:\\Windows\\System32\\svchost.exe"), Str::lit("-k"), Str::lit("netsvcs"), Str::lit("-p")]);
assert!(windows_cmdline("  \"C:\\Program Files\\App\\app.exe\" --msg \"hello world\" \"a\"\"b\" \"c\\\\\" \\\"q\\\"") == vec![Str::lit("C:\\Program Files\\App\\app.exe"), Str::lit("--msg"), Str::lit("hello world"), Str::lit("a\"b"), Str::lit("c\\"), Str::lit("\"q\"")]);
assert!(windows_cmdline("tool.exe C:\\dir\\") == vec![Str::lit("tool.exe"), Str::lit("C:\\dir\\")]);
Ok(())
});
}

#[test]
fn windows_sid_decoding_validates_token_user_bounds_and_preserves_distinct_owners_in_rows_of() {
rt::testing::check(|| {
let sys_sid: Vec<u8> = make_sid(5, &[18]);
let ls_sid: Vec<u8> = make_sid(5, &[19]);
let ns_sid: Vec<u8> = make_sid(5, &[20]);
let user_sid: Vec<u8> = make_sid(5, &[21, 100, 200, 300, 1001]);
let dwm_sid: Vec<u8> = make_sid(5, &[90, 0, 1]);
let umfd_sid: Vec<u8> = make_sid(5, &[96, 0, 1]);
let big_sid: Vec<u8> = make_sid(0x1_0000_0002, &[7]);
assert!(windows_well_known_sid_name(&sys_sid) == Some(Str::lit("SYSTEM")));
assert!(windows_well_known_sid_name(&ls_sid) == Some(Str::lit("LOCAL SERVICE")));
assert!(windows_well_known_sid_name(&ns_sid) == Some(Str::lit("NETWORK SERVICE")));
assert!(matches!(windows_well_known_sid_name(&user_sid), None));
assert_eq!(windows_sid_uid(&sys_sid), 0);
assert_eq!(windows_sid_uid(&ls_sid), 19);
assert_eq!(windows_sid_uid(&user_sid), 1001);
let umfd0_sid: Vec<u8> = make_sid(5, &[96, 0, 0]);
let empty_subs_sid: Vec<u8> = make_sid(5, &[]);
let no_bytes: &[u8] = &[];
assert_eq!(windows_sid_uid(&umfd0_sid), WIN_UNKNOWN_UID);
assert_eq!(windows_sid_uid(&empty_subs_sid), WIN_UNKNOWN_UID);
assert_eq!(windows_sid_uid(no_bytes), WIN_UNKNOWN_UID);
assert_eq!(WIN_UNKNOWN_UID, u32::MAX);
let static_users: Map<u64, Str> = windows_users();
assert!(static_users.len() == 3 && static_users.get_cloned(&0) == Some(Str::lit("SYSTEM")));
assert_eq!(&*windows_sid_key(&user_sid), "S-1-5-21-100-200-300-1001");
assert!(windows_sid_key(&dwm_sid) != windows_sid_key(&umfd_sid));
assert_eq!(&*windows_sid_key(&big_sid), "S-1-0x100000002-7");
let base: u64 = 0x3000_0000;
let mut tu: Vec<u8> = zero_vec(WIN_TOKEN_USER_HDR + user_sid.len() as u64);
put_le(&mut tu, 0, base + WIN_TOKEN_USER_HDR, 8);
for i in 0..user_sid.len() as u64 {
tu[(WIN_TOKEN_USER_HDR + i) as usize] = user_sid[i as usize];
}
assert!(win_token_user_sid_span(&tu, base) == Some((WIN_TOKEN_USER_HDR, user_sid.len() as u64)));
// Pointer inside TOKEN_USER header, before base, bad revision, too many subs, truncated.
put_le(&mut tu, 0, base + 8, 8);
assert!(matches!(win_token_user_sid_span(&tu, base), None));
put_le(&mut tu, 0, base - 4, 8);
assert!(matches!(win_token_user_sid_span(&tu, base), None));
put_le(&mut tu, 0, base + WIN_TOKEN_USER_HDR, 8);
tu[WIN_TOKEN_USER_HDR as usize] = 2;
assert!(matches!(win_token_user_sid_span(&tu, base), None));
tu[WIN_TOKEN_USER_HDR as usize] = 1;
tu[(WIN_TOKEN_USER_HDR + 1) as usize] = 16;
assert!(matches!(win_token_user_sid_span(&tu, base), None));
tu[(WIN_TOKEN_USER_HDR + 1) as usize] = 5;
assert!(matches!(win_token_user_sid_span(&(&tu)[..tu.len() - 1], base), None));
// rows_of prefers Proc.user so colliding RIDs and unreadable tokens stay distinct.
let mut p_dwm: Proc = proc_at(10, 0, 100);
p_dwm.uid = 1;
p_dwm.user = Some(Str::lit("DWM-1"));
let mut p_umfd: Proc = proc_at(11, 0, 100);
p_umfd.uid = 1;
p_umfd.user = Some(Str::lit("UMFD-1"));
let mut p_denied: Proc = proc_at(12, 0, 100);
p_denied.uid = 0;
p_denied.user = Some(Str::lit("-"));
let mut users: Map<u64, Str> = rt::Map::new();
users.insert(0, Str::lit("SYSTEM"));
users.insert(1, Str::lit("DWM-1"));
let r: Reading = reading(vec![p_dwm, p_umfd, p_denied], 0);
let rows: Vec<Row> = rows_of(&r, &r, &users);
assert_eq!(&*rows[0].user, "DWM-1");
assert_eq!(&*rows[1].user, "UMFD-1");
assert_eq!(&*rows[2].user, "-");
Ok(())
});
}

#[test]
fn windows_signal_allows_only_term_and_kill_and_refuses_non_terminating_signals_with_enotsup() {
rt::testing::check(|| {
assert!(windows_signal_supported(Signal::Term));
assert!(windows_signal_supported(Signal::Kill));
assert!(!windows_signal_supported(Signal::Int));
assert!(!windows_signal_supported(Signal::Hup));
assert!(!windows_signal_supported(Signal::Stop));
assert!(!windows_signal_supported(Signal::Cont));
{
let _layer_43 = rt::sys::SystemProcess::provide();

let me: u32 = rt::os::current_pid();
for &sig in [Signal::Int, Signal::Hup, Signal::Stop, Signal::Cont].iter() {
let err: Option<i32> = match 'try_41: {
match windows_signal(me, sig) { Ok(v) => v, Err(e) => break 'try_41 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Errno { code }) => Some(code), };
assert!(err == Some(libc::ENOTSUP));
}
let zero_err: Option<i32> = match 'try_42: {
match windows_signal(0, Signal::Term) { Ok(v) => v, Err(e) => break 'try_42 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Errno { code }) => Some(code), };
assert!(zero_err == Some(libc::EINVAL));
Ok(())
}
});
}

#[test]
fn windows_live_backend_reads_system_and_self_matches_start_time_and_resolves_detail() {
rt::testing::check(|| {
{
Ok(())
}
});
}
