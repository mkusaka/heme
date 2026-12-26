//! Blood's tests of the Linux reader, one for one. They run on every system, over a directory
//! laid out like `/proc`.
use super::*;
use std::os::unix::fs::symlink;

/// A temporary directory laid out like `/proc`.
pub struct Tree(tempfile::TempDir);

impl Tree {
    pub fn new() -> Tree {
        Tree(tempfile::tempdir().unwrap())
    }

    pub fn file(&self, path: &str, text: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn link(&self, path: &str, to: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        symlink(to, path).unwrap();
    }

    pub fn process(&self, pid: u32, ppid: u32, name: &str, args: &str) {
        self.file(
            &format!("{pid}/stat"),
            &stat_line(pid, name, ppid, 5, 5, 1, 100),
        );
        self.file(&format!("{pid}/status"), "Uid:\t0\t0\t0\t0\nVmRSS:\t8 kB\n");
        self.file(&format!("{pid}/cmdline"), args);
    }

    pub fn read(&self) -> Reading {
        read_from(self.0.path(), true).unwrap()
    }

    fn error(&self) -> Option<ReadError> {
        read_from(self.0.path(), true).err()
    }

    fn start(&self, pid: u32) -> Option<Start> {
        start_time_from(self.0.path(), pid)
    }
}

fn stat_line(pid: u32, name: &str, ppid: u32, u: u64, s: u64, threads: u64, start: u64) -> String {
    format!(
        "{pid} ({name}) S {ppid} 1 1 0 -1 4194304 100 0 0 0 {u} {s} 0 0 20 0 {threads} 0 {start} \
         1000000 250 0\n"
    )
}

fn stat(line: &str) -> Option<Stat> {
    parse_stat(line.as_bytes())
}

#[test]
fn a_stat_line_reads_its_fields_after_the_last_parenthesis() {
    let s = stat(&stat_line(42, "a) R 7 (x", 7, 150, 50, 3, 12345)).unwrap();
    assert_eq!(s.name, "a) R 7 (x");
    assert_eq!((s.ppid, s.state), (7, State::Sleeping));
    assert_eq!((s.ticks, s.threads, s.start), (200, 3, 12345));
    assert!(!s.kernel);
}

#[test]
fn the_pf_kthread_flag_marks_a_kernel_thread() {
    let line = "33 (kworker/0:1-events) I 2 0 0 0 -1 69238880 0 0 0 0 0 4 0 0 20 0 1 0 50 0 0 0\n";
    let s = stat(line).unwrap();
    assert!(s.kernel);
    assert_eq!(s.state, State::Idle);
}

#[test]
fn a_stat_name_keeps_spaces_control_bytes_and_escape_sequences_as_they_are() {
    let s = stat(&stat_line(9, "evil \x1b[2J\n(name)", 1, 0, 0, 1, 1)).unwrap();
    assert_eq!((&s.name[..], s.ppid), ("evil \x1b[2J\n(name)", 1));
}

#[test]
fn a_truncated_or_unparenthesised_stat_line_is_refused() {
    assert_eq!(stat("12 (x) S 1 2"), None);
    let none = "12 x S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20";
    assert_eq!(stat(none), None);
}

#[test]
fn status_gives_the_effective_uid_the_real_one_beside_it_and_the_resident_set() {
    let s = "Name:\tbash\nState:\tS (sleeping)\nUid:\t1000\t1000\t1000\t1000\n\
             VmRSS:\t    2048 kB\nThreads:\t1\n";
    assert_eq!(parse_status(s), (1000, 1000, 2048 * 1024));
    assert_eq!(parse_status("Name:\tkthreadd\nUid:\t0\t0\t0\t0\n").2, 0);
}

fn plain_stat(name: &str, ticks: u64) -> Stat {
    Stat {
        name: name.into(),
        kernel: false,
        state: State::Sleeping,
        ppid: 1,
        ticks,
        threads: 1,
        start: 0,
    }
}

#[test]
fn a_setuid_process_shows_its_effective_uid_with_the_real_one_kept_as_ruid() {
    let status = "Name:\tfusermount3\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\t1000\t1000\n";
    let p = proc_of(9, plain_stat("fusermount3", 0), status, vec![], 0);
    assert_eq!((p.uid, p.ruid), (0, 1000));
    let r = Reading {
        procs: vec![p],
        taken: Instant::now(),
        now: 0,
        ncpu: 1,
        mem_total: 1,
        mem_available: None,
        load: None,
    };
    let mut users = Users::of(&[(0, "root"), (1000, "alice")]);
    let rows = rows(&r, &r, &mut users);
    assert_eq!(rows[0].user, "root");
    assert_eq!((rows[0].p.uid, rows[0].p.ruid), (0, 1000));
}

#[test]
fn cmdline_splits_on_nul_and_keeps_a_title_rewritten_without_one() {
    assert_eq!(parse_args(b"sleep\x00300\0"), ["sleep", "300"]);
    assert_eq!(parse_args(b"sshd: user [priv]").len(), 1);
    assert_eq!(parse_args(b"").len(), 0);
}

#[test]
fn loadavg_reads_hundredths() {
    assert_eq!(
        parse_load("0.52 1.2 13.00 2/641 99\n"),
        Some([52, 120, 1300])
    );
}

#[test]
fn proc_stat_gives_boot_time_and_the_cpu_count() {
    let s = "cpu  1 2 3\ncpu0 1 2 3\ncpu1 1 2 3\nintr 5\nbtime 1700000000\n";
    assert_eq!(parse_boot(s), (Some(1_700_000_000), 2));
}

#[test]
fn passwd_maps_uids_to_names_and_skips_junk_lines() {
    let m = parse_passwd(
        "# comment\nroot:x:0:0::/root:/bin/sh\n\nbad line\nalice:x:1000:1000::/home/alice:/bin/zsh\n",
    );
    assert_eq!(m.len(), 2);
    assert_eq!((&m[&1000][..], &m[&0][..]), ("alice", "root"));
}

#[test]
fn passwd_skips_comment_lines_starting_with_hash() {
    let m = parse_passwd(
        "#root:x:0:0:root:/root:/bin/sh\nroot:x:0:0:root:/root:/bin/sh\n\
         #ghost:x:42:42:g:/:/bin/false\n",
    );
    assert_eq!(m.get(&0).unwrap(), "root");
    assert_eq!(m.get(&42), None);
}

#[test]
fn same_second_pid_reuse_with_different_sub_second_ticks_changes_the_start_time() {
    let t = Tree::new();
    t.file("stat", "cpu 1 2\nbtime 1000\n");
    t.file("42/stat", &stat_line(42, "w", 1, 0, 0, 1, 505));
    assert_eq!(t.start(42), Some((1005, 50_000)));
    t.file("42/stat", &stat_line(42, "w", 1, 0, 0, 1, 506));
    assert_eq!(t.start(42), Some((1005, 60_000)));
}

#[test]
fn a_linux_reading_walks_proc_skips_non_pids_and_vanished_processes() {
    let t = Tree::new();
    t.file("self/stat", "");
    t.file("stat", "cpu 1 2\ncpu0 1 2\nbtime 1000\n");
    t.file("meminfo", "MemTotal: 1000 kB\nMemAvailable: 250 kB\n");
    t.file("loadavg", "1.00 0.50 0.25 1/2 3\n");
    t.file("1/stat", &stat_line(1, "init", 0, 10, 10, 1, 500));
    t.file("1/status", "Uid:\t0\t0\t0\t0\nVmRSS:\t4 kB\n");
    t.file("1/cmdline", "/sbin/init");
    t.file(
        "77/stat",
        &stat_line(77, "x\x1b]0;pwn\x07", 1, 0, 0, 2, 600),
    );
    t.file("77/status", "Uid:\t1000\t1000\t1000\t1000\n");
    // This one ended before its status was read.
    t.file("88/stat", &stat_line(88, "gone", 1, 0, 0, 1, 600));
    let r = t.read();
    assert_eq!((r.procs.len(), r.ncpu), (2, 1));
    assert_eq!(
        (r.mem_total, r.mem_available),
        (1000 << 10, Some(250 << 10))
    );
    assert_eq!(r.load, Some([100, 50, 25]));
    let init = r.procs.iter().find(|p| p.pid == 1).unwrap();
    assert_eq!(init.start.0, 1005);
    assert_eq!((init.cpu_ns, init.rss), (200_000_000, 4096));
    assert_eq!(init.args.len(), 1);
}

#[test]
fn reading_and_start_time_fail_closed_on_missing_btime_or_memtotal() {
    let t = Tree::new();
    t.file("1/stat", &stat_line(1, "init", 0, 1, 1, 1, 500));
    t.file("1/status", "Uid:\t0\t0\t0\t0\n");
    assert_eq!(t.error(), Some((libc::ENOENT, "/proc/stat")));
    assert_eq!(t.start(1), None);
    t.file("stat", "cpu 1 2\ncpu0 1 2\n");
    assert_eq!(t.error(), Some((libc::EINVAL, "/proc/stat")));
    assert_eq!(t.start(1), None);
    t.file("stat", "cpu 1 2\nbtime 1000\n");
    assert_eq!(t.error(), Some((libc::ENOENT, "/proc/meminfo")));
    t.file("meminfo", "MemAvailable: 128 kB\n");
    assert_eq!(t.error(), Some((libc::EINVAL, "/proc/meminfo")));
    t.file("meminfo", "MemTotal: 512 kB\n");
    let r = t.read();
    assert_eq!((r.ncpu, r.mem_total), (1, 512 << 10));
    assert_eq!((r.mem_available, r.load), (None, None));
    assert_eq!(t.start(1), Some((1005, 0)));
}

fn table(text: &str, proto: &'static str) -> Vec<(u64, Socket)> {
    text.lines()
        .skip(1)
        .filter_map(|l| socket(l, proto))
        .collect()
}

#[test]
fn socket_tables_give_listening_tcp_and_bound_udp_with_their_inodes() {
    let tcp = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 4242 1 0 100 0 0 10 0\n   1: 0100007F:1F91 0100007F:9C40 01 00000000:00000000 00:00000000 00000000  1000        0 4343 1 0 100 0 0 10 0\n";
    let found = table(tcp, "tcp");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].0, &found[0].1.addr[..]), (4242, "127.0.0.1:8080"));
    let udp6 = "hdr\n  0: 00000000000000000000000000000000:0035 00000000000000000000000000000000:0000 07 00000000:00000000 00:00000000 00000000 0 0 77 2\n  1: 00000000000000000000000001000000:0000 00000000000000000000000000000000:0000 07 00000000:00000000 00:00000000 00000000 0 0 78 2\n";
    let found = table(udp6, "udp6");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1.addr, "[::]:53");
}

#[test]
fn an_ipv6_address_prints_its_groups_and_loopback_is_short() {
    let addr = |s| parse_address(s).map(|a| a.0);
    let lo = addr("00000000000000000000000001000000:0016");
    assert_eq!(lo.as_deref(), Some("[::1]:22"));
    let full = addr("B80D0120000000000000000001000000:0050");
    assert_eq!(full.as_deref(), Some("[2001:db8:0:0:0:0:0:1]:80"));
    assert_eq!(addr("XYZ:1"), None);
}

#[test]
fn a_descriptor_link_names_a_socket_inode_only_in_socket_form() {
    assert_eq!(socket_inode("socket:[12345]"), Some(12345));
    assert_eq!(socket_inode("/tmp/socket:[1]"), None);
    assert_eq!(socket_inode("pipe:[9]"), None);
}

#[test]
fn detail_reads_cwd_exe_deduplicated_capped_files_listening_sockets_and_missing_processes() {
    let t = Tree::new();
    t.link("42/cwd", "/srv/app");
    t.link("42/exe", "/usr/bin/app");
    t.link("42/fd/0", "/var/log/dup.log");
    t.link("42/fd/1", "/var/log/dup.log");
    for i in 0..10 {
        t.link(&format!("42/fd/{}", i + 2), &format!("/var/log/f{i}.log"));
    }
    t.link("42/fd/12", "pipe:[9]");
    t.link("42/fd/13", "socket:[4242]");
    t.link("42/fd/14", "socket:[77]");
    t.link("42/fd/15", "socket:[4343]");
    t.link("43/cwd", "/tmp/only-cwd");
    let tcp = "  sl local rem st tx rx tr tm retr uid to inode\n   0: 0100007F:1F90 00000000:0000 0A 0:0 0:0 0 1000 0 4242\n   1: 0100007F:1F91 0100007F:9C40 01 0:0 0:0 0 1000 0 4343\n";
    t.file("net/tcp", tcp);
    let udp6 = "hdr\n  0: 00000000000000000000000000000000:0035 00000000000000000000000000000000:0000 07 0:0 0:0 0 0 0 77\n";
    t.file("net/udp6", udp6);
    let d = detail_from(t.0.path(), 42);
    assert_eq!(d.cwd.as_deref(), Some("/srv/app"));
    assert_eq!(d.exe.as_deref(), Some("/usr/bin/app"));
    assert_eq!((d.fds, d.files.len()), (Some(16), DETAIL_FILES));
    let count = |name| d.files.iter().filter(|f| *f == name).count();
    assert!(count("/var/log/dup.log") <= 1);
    assert_eq!(count("pipe:[9]"), 0);
    let mut found: Vec<_> = d.listening.iter().map(|s| (s.proto, &s.addr[..])).collect();
    found.sort_unstable();
    assert_eq!(found, [("tcp", "127.0.0.1:8080"), ("udp6", "[::]:53")]);

    let partial = detail_from(t.0.path(), 43);
    assert_eq!(partial.cwd.as_deref(), Some("/tmp/only-cwd"));
    assert_eq!((partial.exe, partial.fds), (None, None));
    let gone = detail_from(t.0.path(), 999);
    assert_eq!((gone.cwd, gone.exe, gone.fds), (None, None, None));
    assert!(gone.files.is_empty() && gone.listening.is_empty());
}

#[test]
fn parsers_saturate_instead_of_overflowing_on_extreme_numeric_values() {
    let max = u64::MAX / 1024;
    let rss = |n: u64| key_number(&format!("VmRSS:\t{n} kB\n"), "VmRSS");
    assert_eq!(rss(max), Some(max * 1024));
    assert_eq!(rss(max + 1), Some(u64::MAX));
    let huge = "VmRSS:\t18446744073709551609 kB\n";
    assert_eq!(key_number(huge, "VmRSS"), Some(u64::MAX));
    assert_eq!(parse_status(huge).2, u64::MAX);
    let raw = "Threads:\t18446744073709551609\n";
    assert_eq!(key_number(raw, "Threads"), Some(18_446_744_073_709_551_609));

    let load = "184467440737095516.15 184467440737095516.16 184467440737095516.2 1/1 1\n";
    assert_eq!(parse_load(load), Some([u64::MAX; 3]));
    let load = "184467440737095517 18446744073709551609 0.50 1/1 1\n";
    assert_eq!(parse_load(load), Some([u64::MAX, u64::MAX, 50]));

    let tick = 1_000_000_000 / HZ;
    let max = u64::MAX / tick;
    let cpu = |ticks| proc_of(1, plain_stat("x", ticks), "", vec![], 0).cpu_ns;
    assert_eq!(cpu(max), max * tick);
    assert_eq!(cpu(max + 1), u64::MAX);
    let sum = stat(&stat_line(1, "x", 0, u64::MAX, u64::MAX, 1, 0)).unwrap();
    assert_eq!(proc_of(1, sum, "", vec![], 0).cpu_ns, u64::MAX);
}
