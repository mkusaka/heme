//! Every way a process can end or stop, on a pseudo-terminal of its own: the terminal is as it was, and what `term_exit_step_for`
//! registered to undo has been written once. Blood tests this in `pkg/terminal`; here it is for `hooks.rs`.
use crate::term_exit::*;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus};

fn mode(fd: i32) -> TtyMode {
    let mut m = te_zero_termios();
    assert_eq!(sys::tcgetattr(fd, &mut m), 0);
    m
}
fn read_until(fd: i32, got: &mut Vec<u8>, want: &[u8]) {
    let mut b = [0; 256];
    while !got.windows(want.len()).any(|w| w == want) {
        assert!(
            term_poll(fd, POLLIN, 20_000) > 0,
            "waited for {want:?}, got {:?}",
            String::from_utf8_lossy(got)
        );
        let n = sys::read_raw(fd, &mut b);
        assert!(
            n > 0,
            "ended before {want:?}, got {:?}",
            String::from_utf8_lossy(got)
        );
        got.extend_from_slice(&b[..n as usize]);
    }
}
/// The other side: this test again, on the terminal.
fn child(how: &str) {
    // macOS hands the flags of a parent's handlers down through `exec`, and the guard leaves an action with SA_SIGINFO
    // alone, as Blood does. nextest has such handlers.
    for i in 0..TE_NSIGNALS {
        te_sigaction_set(te_signal_at(i), SIG_DFL, 0, te_sigset_empty());
    }
    assert_eq!(term_exit_enter_raw(0, 1), 0);
    assert_eq!(term_exit_step_for(1, 1, b"<ON>", b"<OFF>"), 0);
    assert_eq!(term_exit_write_bounded(1, b"ready", 1000), 0);
    match how {
        "panic" => panic!("planned"),
        "thread panic" => _ = std::thread::spawn(|| -> () { panic!("planned") }).join(),
        "abort" => std::process::abort(),
        "fault" => {
            // SAFETY: not sound on purpose: the test wants the fault. The page below 4096 is never mapped.
            unsafe { std::ptr::with_exposed_provenance_mut::<u8>(16).write_volatile(1) }
        }
        "finish" => assert_eq!(term_exit_finish_for(1, 1), 0),
        _ => loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        },
    }
    std::process::exit(0);
}
fn run(
    name: &str,
    how: &str,
    act: impl FnOnce(i32, &mut Vec<u8>, &mut Child),
) -> (ExitStatus, crate::Str) {
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: two places for the descriptors; the rest is optional.
    let made = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(made, 0);
    // SAFETY: just opened, and owned by nobody else.
    let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
    let before = mode(slave.as_raw_fd());
    let mut p = Command::new(std::env::current_exe().unwrap())
        .args([
            &format!("term_exit::hooks_tests::{name}"),
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("TERM_EXIT_CHILD", how)
        // A group whose parent is in the same session: Linux does not stop an orphaned one.
        .process_group(0)
        .stdin(slave.try_clone().unwrap())
        .stdout(slave.try_clone().unwrap())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut got = vec![];
    read_until(master.as_raw_fd(), &mut got, b"ready");
    act(master.as_raw_fd(), &mut got, &mut p);
    let status = p.wait().unwrap();
    read_until(master.as_raw_fd(), &mut got, b"<OFF>");
    assert!(
        te_termios_eq(mode(slave.as_raw_fd()), before),
        "{how}: the terminal is not as it was"
    );
    let got = crate::Str::from(String::from_utf8_lossy(&got));
    assert_eq!(
        got.matches("<OFF>").count(),
        got.matches("<ON>").count(),
        "{how}: {got:?}"
    );
    (status, got)
}
macro_rules! ends {
    ($($name:ident $how:literal $check:expr;)*) => { $(
        #[test]
        fn $name() {
            if let Ok(how) = std::env::var("TERM_EXIT_CHILD") {
                return child(&how);
            }
            let (status, _) = run(stringify!($name), $how, |_, _, _| {});
            #[allow(clippy::redundant_closure_call)]
            { assert!(($check)(status), "{status}"); }
        }
    )* };
}
ends! {
    a_normal_end "finish" |s: ExitStatus| s.success();
    a_panic "panic" |s: ExitStatus| !s.success();
    a_panic_on_another_thread "thread panic" |_| true;
    an_abort "abort" |s: ExitStatus| s.signal() == Some(libc::SIGABRT);
    a_fault "fault" |s: ExitStatus| matches!(s.signal(), Some(libc::SIGSEGV | libc::SIGBUS));
}
#[test]
fn signals_that_end_the_process() {
    if let Ok(how) = std::env::var("TERM_EXIT_CHILD") {
        return child(&how);
    }
    for sig in [
        libc::SIGHUP,
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGTERM,
        libc::SIGSEGV,
    ] {
        let (status, _) = run("signals_that_end_the_process", "wait", |_, _, p| {
            assert_eq!(sys::kill(p.id() as i32, sig), 0)
        });
        assert_eq!(status.signal(), Some(sig));
    }
}
#[test]
fn a_stop_and_a_continue() {
    if let Ok(how) = std::env::var("TERM_EXIT_CHILD") {
        return child(&how);
    }
    run("a_stop_and_a_continue", "wait", |fd, got, p| {
        let pid = p.id() as i32;
        assert_eq!(sys::kill(pid, SIGTSTP), 0);
        read_until(fd, got, b"<OFF>");
        let mut st = 0;
        // SAFETY: a place for the status of our own child.
        assert_eq!(unsafe { libc::waitpid(pid, &mut st, libc::WUNTRACED) }, pid);
        assert!(libc::WIFSTOPPED(st));
        assert_eq!(sys::kill(pid, SIGCONT), 0);
        got.clear();
        read_until(fd, got, b"<ON>");
        assert_eq!(sys::kill(pid, libc::SIGTERM), 0);
    });
}
