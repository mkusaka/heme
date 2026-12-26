//! Test bodies that need a process of their own, because they change signals, descriptors or the
//! environment. Blood forks; here the test binary runs itself again with only `entry` selected.
use super::{detect_git, io_pager};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};

const NAME: &str = "HBAT_TEST_CHILD";
const ROOT: &str = "HBAT_TEST_ROOT";

/// The command that runs the body called `name` with `root`.
pub fn command(name: &str, root: &Path) -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "tests::child::entry", "--nocapture"])
        .env(NAME, name)
        .env(ROOT, root)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    cmd
}

pub fn spawn(name: &str, root: &Path) -> Child {
    command(name, root).spawn().unwrap()
}

/// The child left through its body with `code`, not by a signal.
#[track_caller]
pub fn assert_exit(status: ExitStatus, code: i32) {
    assert_eq!(status.code(), Some(code), "{status}");
}

#[track_caller]
pub fn run(name: &str, root: &Path) {
    assert_exit(spawn(name, root).wait().unwrap(), 0);
}

/// Not a test by itself: does nothing unless `command` started this process.
#[test]
fn entry() {
    let Ok(name) = std::env::var(NAME) else {
        return;
    };
    let root = PathBuf::from(std::env::var_os(ROOT).unwrap());
    let body: fn(&Path) -> i32 = match &*name {
        "wildcard" => detect_git::verify_wildcard_child,
        "pathspec_env" => detect_git::verify_pathspec_env_child,
        "pgrp_and_stdout" => io_pager::pt_child_pgrp_and_stdout,
        "broken_pipe" => io_pager::pt_child_broken_pipe,
        "survives_sigint" => io_pager::pt_child_survives_sigint,
        "spawn_fails" => io_pager::pt_child_spawn_fails,
        "quit_early" => io_pager::pt_child_quit_early,
        "wait_readable" => io_pager::pt_child_wait_readable,
        "fail_early" => io_pager::pt_child_fail_early,
        "sigpipe_pager" => io_pager::pt_child_sigpipe_pager,
        "blocked_sigchld" => io_pager::pt_child_blocked_sigchld,
        "ignored_sigchld" => io_pager::pt_child_ignored_sigchld,
        "delayed_fifo" => io_pager::pt_child_delayed_fifo,
        "nonblocking_pipe" => io_pager::pt_child_nonblocking_pipe,
        _ => panic!("unknown child {name}"),
    };
    // SAFETY: `alarm` has no preconditions. It ends a child that hangs.
    unsafe { libc::alarm(15) };
    let code = body(&root);
    // SAFETY: `_exit` has no preconditions. Leaving here keeps the harness from printing to a
    // redirected standard output.
    unsafe { libc::_exit(code) }
}
