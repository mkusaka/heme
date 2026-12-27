//! The start of a program, seen from outside.
use std::io::{BufRead, BufReader};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Output, Stdio};

fn probe() -> String {
    // The examples are built next to the tests.
    let mut p = std::env::current_exe().unwrap();
    while !p.join("examples").is_dir() {
        assert!(p.pop(), "no directory of examples");
    }
    p.join("examples/probe").to_str().unwrap().to_string()
}
fn sh(tail: &str) -> Output {
    let line = format!("exec '{}' {tail}", probe());
    Command::new("sh")
        .args(["-c", &line])
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn closed_standard_streams_are_errors() {
    assert_eq!(sh("in <&-").stderr, b"<stdin>:Other(9)\n");
    assert_eq!(sh("out >&-").stderr, b"<stdout>:Other(9)\n");
    assert_eq!(sh("in </dev/null").stderr, b"0\n");
    // Nothing that was opened in the place of a closed stream takes the output.
    assert_eq!(sh("out <&- >&-").stderr, b"<stdout>:Other(9)\n");
    assert!(sh("out 2>&-").status.success());
}

#[test]
fn arguments_keep_their_bytes() {
    assert_eq!(
        sh("args \"$(printf 'a\\377')\" '' é").stdout,
        b"args|a\xff||\xc3\xa9"
    );
}

/// Reads one line and leaves.
fn early_close(how: &str) -> Output {
    let mut child = Command::new(probe())
        .arg(how)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn a_closed_pipe_ends_the_program_unless_it_asked_for_the_error() {
    // Rust's `Command` puts the default action of the signal back in the child.
    assert_eq!(early_close("plain").status.signal(), Some(libc::SIGPIPE));
    for how in ["ignore", "nosig"] {
        let out = early_close(how);
        assert_eq!(
            (out.status.code(), &out.stderr[..]),
            (Some(3), &b"<stdout>:BrokenPipe\n"[..]),
            "{how}"
        );
    }
}

/// Blood ends a program that a trap stops with this status, on every thread.
#[test]
fn a_trap_ends_the_program_with_status_101() {
    let out = sh("trap");
    assert_eq!(out.status.code(), Some(101));
    let text = String::from_utf8(out.stderr).unwrap();
    assert!(text.starts_with("trap: bounds_check at "), "{text}");
    assert!(
        text.ends_with(": index 5 out of bounds for len 2\n"),
        "{text}"
    );
    assert_eq!(sh("trap-in-task").status.code(), Some(101));
}
