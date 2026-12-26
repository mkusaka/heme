//! Blood's tests of the macOS reader, one for one.
use super::*;
use crate::procs::blood::proc_at;

fn put(b: &mut [u8], at: usize, v: u64, n: usize) {
    b[at..at + n].copy_from_slice(&v.to_le_bytes()[..n]);
}

fn put_text(b: &mut [u8], at: usize, s: &str) {
    b[at..at + s.len()].copy_from_slice(s.as_bytes());
    if let Some(end) = b.get_mut(at + s.len()) {
        *end = 0;
    }
}

#[test]
fn a_kinfo_proc_record_decodes_pid_parent_uid_state_start_and_name() {
    let mut k = [0; KINFO];
    put(&mut k, 0, 1_700_000_000, 8);
    k[36] = 2;
    put(&mut k, 40, 321, 4);
    put(&mut k, 392, 501, 4);
    put(&mut k, 420, 0, 4);
    put(&mut k, 560, 1, 4);
    put_text(&mut k, 243, "launchd");
    let p = from_kinfo(&k);
    assert_eq!((p.pid, p.ppid, p.uid, p.ruid), (321, 1, 0, 501));
    assert_eq!(p.state, State::Running);
    assert_eq!(p.start, (1_700_000_000, 0));
    assert_eq!(p.name, "launchd");
    let mut start = |usec| {
        put(&mut k, 8, usec, 4);
        from_kinfo(&k).start
    };
    assert_eq!(start(654_321), (1_700_000_000, 654_321));
    assert_ne!(start(654_321), start(654_322));
    assert_eq!(start(1_500_000).1, 0);
    // The table is cut into whole records, so there is no short one.
}

#[test]
fn task_info_scales_mach_ticks_by_the_timebase() {
    let mut t = [0; TASK_SIZE];
    put(&mut t, 8, 4096, 8);
    put(&mut t, 16, 300, 8);
    put(&mut t, 24, 300, 8);
    put(&mut t, 84, 7, 4);
    let mut p = proc_at(1, 0, (0, 0));
    apply_usage(&mut p, &t, (125, 3));
    assert_eq!((p.rss, p.threads, p.cpu_ns), (4096, 7, 25_000));
    assert_eq!(p.state, State::Sleeping);
}

#[test]
fn procargs_skip_the_exec_path_and_its_padding() {
    let b = b"\x02\0\0\0/bin/sleep\0\0\0sleep\x005\0PATH=/x\0";
    assert_eq!(split_args(b), ["sleep", "5"]);
}

#[test]
fn loadavg_divides_by_fscale() {
    let mut b = [0; 24];
    put(&mut b, 0, 2048, 4);
    put(&mut b, 4, 1024, 4);
    put(&mut b, 8, 512, 4);
    put(&mut b, 16, 2048, 8);
    assert_eq!(parse_load(&b), Some([100, 50, 25]));
}

#[test]
fn task_ticks_saturate_instead_of_overflowing() {
    let mut t = [0; TASK_SIZE];
    put(&mut t, 16, u64::MAX, 8);
    put(&mut t, 24, u64::MAX, 8);
    let mut p = proc_at(1, 0, (0, 0));
    apply_usage(&mut p, &t, (125, 3));
    assert_eq!(p.cpu_ns, u64::MAX);
    put(&mut t, 24, 0, 8);
    apply_usage(&mut p, &t, (1, 1));
    assert_eq!(p.cpu_ns, u64::MAX);
    apply_usage(&mut p, &t, (u32::MAX, u32::MAX - 1));
    assert_eq!(p.cpu_ns, u64::MAX);
    apply_usage(&mut p, &t, (u32::MAX - 1, u32::MAX));
    assert!(p.cpu_ns > 0 && p.cpu_ns < u64::MAX);
}

fn socket_record(family: i32, kind: u64, protocol: u64, port: u16, version: u8) -> Vec<u8> {
    let mut b = vec![0; SOCKET_FD_SIZE];
    put(&mut b, SOCKET_FAMILY, family as u64, 4);
    put(&mut b, SOCKET_KIND, kind, 4);
    put(&mut b, SOCKET_PROTOCOL, protocol, 4);
    put(&mut b, SOCKET_TCP_STATE, (kind == 2) as u64, 4);
    b[SOCKET_PORT..SOCKET_PORT + 2].copy_from_slice(&port.to_be_bytes());
    b[SOCKET_VERSION] = version;
    b
}

fn found(b: &[u8]) -> Option<(&'static str, String)> {
    socket(b).map(|s| (s.proto, s.addr))
}

#[test]
fn detail_decoders_parse_cwd_vnode_path_and_sockets_and_reject_invalid_records() {
    let mut dir = vec![0; CDIR_SIZE];
    assert_eq!(path_at(&dir, CDIR_PATH), None);
    put_text(&mut dir, CDIR_PATH, "/Users/dev/work");
    assert_eq!(path_at(&dir, CDIR_PATH).as_deref(), Some("/Users/dev/work"));
    assert_eq!(path_at(&dir[..100], CDIR_PATH), None);

    let mut f = vec![0; VNODE_FD_SIZE];
    put(&mut f, VNODE_FD_TYPE, 1, 4);
    put_text(&mut f, VNODE_FD_PATH, "/var/log/app.log");
    assert_eq!(file_path(&f).as_deref(), Some("/var/log/app.log"));
    put_text(&mut f, VNODE_FD_PATH, "relative/path");
    assert_eq!(file_path(&f), None);
    put_text(&mut f, VNODE_FD_PATH, "/tmp/dir");
    put(&mut f, VNODE_FD_TYPE, 2, 4);
    assert_eq!(file_path(&f), None);
    assert_eq!(file_path(&f[..64]), None);

    let mut s = socket_record(libc::AF_INET, 2, 6, 12345, 1);
    s[SOCKET_V4..SOCKET_V4 + 4].copy_from_slice(&[127, 0, 0, 1]);
    assert_eq!(found(&s), Some(("tcp", "127.0.0.1:12345".into())));
    // Not listening.
    put(&mut s, SOCKET_TCP_STATE, 4, 4);
    assert_eq!(found(&s), None);

    let mut s = socket_record(libc::AF_INET6, 2, 6, 443, 2);
    s[SOCKET_V6 + 15] = 1;
    assert_eq!(found(&s), Some(("tcp6", "[::1]:443".into())));

    let udp = libc::IPPROTO_UDP as u64;
    let s = socket_record(libc::AF_INET, 1, udp, 5353, 1);
    assert_eq!(found(&s), Some(("udp", "0.0.0.0:5353".into())));
    assert_eq!(found(&socket_record(libc::AF_INET, 1, udp, 0, 1)), None);
    let mismatch = socket_record(libc::AF_INET, 1, udp, 53, 2);
    assert_eq!(found(&mismatch), None);
    assert_eq!(found(&mismatch[..128]), None);
}

thread_local! {
    static LISTED: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(vec![]) };
    static CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Process 77 has 300 descriptors, and no other process may be inspected.
const FAKE: Ops = Ops {
    pidinfo: |pid, flavor, buf| {
        CALLS.set(CALLS.get() + 1);
        if flavor == PIDLISTFDS {
            LISTED.with_borrow_mut(|l| l.push(buf.len()));
        }
        match flavor {
            _ if pid != 77 => 0,
            PIDVNODEPATHINFO => {
                put_text(buf, CDIR_PATH, "/tmp/work");
                CDIR_SIZE
            }
            PIDLISTFDS => {
                let n = (buf.len() / 8).min(300);
                for (k, f) in buf.as_chunks_mut::<8>().0[..n].iter_mut().enumerate() {
                    let kind = match k {
                        20 | 21 => 2,
                        0..=12 => 1,
                        _ => 9,
                    };
                    put(f, 0, k as u64, 4);
                    put(f, 4, kind, 4);
                }
                n * 8
            }
            _ => 0,
        }
    },
    pidpath: |pid, buf| {
        CALLS.set(CALLS.get() + 1);
        let path = "/usr/local/bin/srv";
        if pid != 77 {
            return 0;
        }
        put_text(buf, 0, path);
        path.len()
    },
    fdinfo: |pid, fd, flavor, buf| {
        CALLS.set(CALLS.get() + 1);
        if pid != 77 {
            return 0;
        }
        buf.fill(0);
        if flavor == PIDFDVNODEPATHINFO {
            let path = match fd {
                0 => "/tmp/dir".into(),
                1 | 2 => "/tmp/dup.dat".into(),
                _ => format!("/tmp/file-{fd}.dat"),
            };
            put(buf, VNODE_FD_TYPE, if fd == 0 { 2 } else { 1 }, 4);
            put_text(buf, VNODE_FD_PATH, &path);
            return VNODE_FD_SIZE;
        }
        let mut s = if fd == 20 {
            socket_record(libc::AF_INET, 2, 6, 8080, 1)
        } else {
            socket_record(libc::AF_INET6, 1, libc::IPPROTO_UDP as u64, 53, 2)
        };
        if fd == 20 {
            s[SOCKET_V4..SOCKET_V4 + 4].copy_from_slice(&[127, 0, 0, 1]);
        }
        buf.copy_from_slice(&s);
        SOCKET_FD_SIZE
    },
};

#[test]
fn detail_grows_the_fd_buffer_collects_fields_and_handles_inaccessible_pids() {
    let none = detail_with(&FAKE, -1);
    assert_eq!((none.fds, CALLS.get()), (None, 0));

    let d = detail_with(&FAKE, 77);
    assert_eq!(d.cwd.as_deref(), Some("/tmp/work"));
    assert_eq!(d.exe.as_deref(), Some("/usr/local/bin/srv"));
    assert_eq!(d.fds, Some(300));
    assert_eq!(LISTED.take(), [2048, 4096]);
    assert_eq!(d.files.len(), DETAIL_FILES);
    let count = |name| d.files.iter().filter(|f| *f == name).count();
    assert_eq!((count("/tmp/dup.dat"), count("/tmp/dir")), (1, 0));
    let found: Vec<_> = d.listening.iter().map(|s| (s.proto, &s.addr[..])).collect();
    assert_eq!(found, [("tcp", "127.0.0.1:8080"), ("udp6", "[::]:53")]);

    let denied = detail_with(&FAKE, 1);
    assert_eq!((denied.cwd, denied.exe, denied.fds), (None, None, None));
    assert!(denied.files.is_empty() && denied.listening.is_empty());
}
