//! Behavior that depends on signals, descriptors, terminals or timing.
//!
//! Every expectation was checked against the pinned Blood binary. Set `HAWK_TEST_BIN` to
//! run the same tests on another executable.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Output, Stdio};
use std::ptr::null_mut;

fn bin() -> String {
    std::env::var("HAWK_TEST_BIN").unwrap_or_else(|_| env!("CARGO_BIN_EXE_hawk").into())
}

/// A command whose SIGPIPE action is set explicitly, whatever the test runner uses.
fn hawk(sigpipe: libc::sighandler_t) -> Command {
    let mut c = Command::new(bin());
    c.env("LC_ALL", "C.UTF-8");
    // SAFETY: `signal` is async-signal-safe.
    unsafe {
        c.pre_exec(move || {
            libc::signal(libc::SIGPIPE, sigpipe);
            Ok(())
        })
    };
    c
}

fn output(c: &mut Command) -> Output {
    c.stdin(Stdio::null()).output().unwrap()
}

fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap()
}

/// Runs an endless program, closes its output early, and returns the exit status.
fn close_early(sigpipe: libc::sighandler_t, prog: &str) -> (Option<i32>, Option<i32>, String) {
    let mut child = hawk(sigpipe)
        .arg(prog)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    out.read_exact(&mut [0; 16]).unwrap();
    drop(out);
    let r = child.wait_with_output().unwrap();
    let err = text(&r.stderr).to_string();
    (r.status.code(), r.status.signal(), err)
}

const FOREVER: &str = "BEGIN { while (1) print \"some output\" }";

#[test]
fn dies_from_sigpipe_by_default() {
    let r = close_early(libc::SIG_DFL, FOREVER);
    assert_eq!(r, (None, Some(libc::SIGPIPE), String::new()));
}

#[test]
fn exits_quietly_with_2_when_sigpipe_is_ignored() {
    let r = close_early(libc::SIG_IGN, FOREVER);
    assert_eq!(r, (Some(2), None, String::new()));
}

#[test]
fn an_output_pipe_makes_a_closed_stdout_an_exit_status() {
    let prog = "BEGIN { print 1 | \"cat >/dev/null\"; while (1) print \"some output\" }";
    let r = close_early(libc::SIG_DFL, prog);
    assert_eq!(r, (Some(2), None, String::new()));
}

#[test]
fn children_get_the_inherited_sigpipe_action() {
    let prog = "BEGIN { system(\"kill -PIPE $$; echo alive\"); print \"x\" | \"cat\"; close(\"cat\"); system(\"kill -PIPE $$; echo alive\") }";
    let r = output(hawk(libc::SIG_DFL).arg(prog));
    assert_eq!(text(&r.stdout), "x\n");
    let r = output(hawk(libc::SIG_IGN).arg(prog));
    assert_eq!(text(&r.stdout), "alive\nx\nalive\n");
}

#[test]
fn sigint_ends_a_waiting_process() {
    let mut child = hawk(libc::SIG_DFL)
        .arg("{ print; fflush() }")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // The echoed line proves that the program is running.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"ready\n").unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "ready\n");
    // SAFETY: sends a signal to a child that has not been waited for.
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
    assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGINT));
}

#[test]
fn an_unwritable_stdout_is_an_error() {
    let script = format!(
        "printf 'unwritable stdout\\n' | '{}' '{{ print }}' 1</dev/null",
        bin()
    );
    let r = output(Command::new("/bin/sh").args(["-c", &script]));
    assert_eq!(r.status.code(), Some(2));
    assert!(text(&r.stderr).ends_with(": error writing standard output\n"));
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_device_is_an_error() {
    let full = std::fs::File::options()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let r = hawk(libc::SIG_DFL)
        .arg("BEGIN { print \"full device\" }")
        .stdout(full)
        .output()
        .unwrap();
    assert_eq!(r.status.code(), Some(2));
}

#[test]
fn records_are_processed_as_they_arrive() {
    let mut child = hawk(libc::SIG_DFL)
        .arg("{ print NR, $1; fflush() }")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    for i in 1..=3 {
        writeln!(stdin, "line{i} rest").unwrap();
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert_eq!(line, format!("{i} line{i}\n"));
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn works_on_a_terminal() {
    let (mut master, mut slave) = (0, 0);
    // SAFETY: both descriptors are written by a successful call and owned from then on.
    let (master, slave) = unsafe {
        assert_eq!(
            libc::openpty(&mut master, &mut slave, null_mut(), null_mut(), null_mut()),
            0
        );
        (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave))
    };
    let mut master = std::fs::File::from(master);
    let mut child = hawk(libc::SIG_DFL)
        .arg("NR == 2 { print toupper($2); exit }")
        .stdin(slave.try_clone().unwrap())
        .stdout(Stdio::piped())
        .stderr(slave)
        .spawn()
        .unwrap();
    master.write_all(b"one two\nthree four\n").unwrap();
    assert!(child.wait().unwrap().success());
    let mut out = String::new();
    child.stdout.unwrap().read_to_string(&mut out).unwrap();
    assert_eq!(out, "FOUR\n");
}

#[test]
fn waits_for_children_at_exit() {
    let prog = "BEGIN { print \"late\" | \"sleep 0.3; cat\"; print \"early\" }";
    let r = output(hawk(libc::SIG_DFL).arg(prog));
    assert_eq!(text(&r.stdout), "early\nlate\n");
}

#[test]
fn argv0_is_the_name_used_to_start() {
    let r = output(
        hawk(libc::SIG_DFL)
            .arg0("custom")
            .arg("BEGIN { print ARGV[0] }"),
    );
    assert_eq!(text(&r.stdout), "custom\n");
}

#[test]
fn srand_without_a_seed_uses_the_time() {
    let r = output(hawk(libc::SIG_DFL).arg("BEGIN { srand(); print (srand() > 1700000000) }"));
    assert_eq!(text(&r.stdout), "1\n");
}

/// The processor picks the sign of a NaN from an invalid operation, and Blood prints it as it is.
/// `log` is the exception: its NaN is positive everywhere.
#[test]
fn nan_signs_follow_the_processor() {
    let o = output(hawk(libc::SIG_DFL).arg("BEGIN{x=-1;i=2^1024;print log(x),sqrt(x),i%3}"));
    let want = if cfg!(target_arch = "x86_64") {
        "+nan -nan -nan\n"
    } else {
        "+nan +nan +nan\n"
    };
    assert_eq!(text(&o.stdout), want);
}
