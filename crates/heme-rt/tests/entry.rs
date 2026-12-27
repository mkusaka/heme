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
    sh_with(tail, "0")
}
fn sh_with(tail: &str, trace: &str) -> Output {
    let line = format!("exec '{}' {tail}", probe());
    Command::new("sh")
        .env("RUST_BACKTRACE", trace)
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

/// The name of a closed stream is no way around that. An empty answer would make a failure look like a success.
#[test]
fn a_closed_stream_cannot_be_read_by_its_name() {
    for tail in [
        "read /dev/stdin <&-",
        "read /dev/fd/0 <&-",
        "read /dev/stdout >&-",
        "read /dev/fd/1 >&-",
        "read /dev/fd/1 <&- >&-",
        "read /dev/stderr 2>&-",
        "read /dev/fd/2 2>&-",
        "read /dev/fd/2 >&- 2>&-",
        "read /dev/fd/2 <&- 2>&-",
        "read /dev/fd/1 <&- >&- 2>&-",
        "read /dev/fd/2 <&- >&- 2>&-",
    ] {
        assert_eq!(sh(tail).status.code(), Some(4), "{tail}");
    }
    assert_eq!(sh("read /dev/fd/0 </dev/null").status.code(), Some(0));
}

/// It is not there for a program that lists directories or writes files either. What stands in its place must not be found: a
/// search of `/dev/fd/2` would otherwise go through the whole file system.
#[test]
fn a_closed_output_has_no_name_that_can_be_used() {
    for name in ["/dev/fd/1", "/dev/stdout"] {
        for closed in [">&-", "<&- >&-", ">&- 2>&-", "<&- >&- 2>&-"] {
            let tail = format!("use {name} {closed}");
            assert_eq!(sh(&tail).status.code(), Some(4), "{tail}");
        }
    }
    for name in ["/dev/fd/2", "/dev/stderr"] {
        for closed in ["2>&-", "<&- 2>&-", ">&- 2>&-", "<&- >&- 2>&-"] {
            let tail = format!("use {name} {closed}");
            assert_eq!(sh(&tail).status.code(), Some(4), "{tail}");
        }
    }
    assert_eq!(sh("use / </dev/null").status.code(), Some(5));
}

/// A file that the program opens does not take the number of a closed output, and so not the output.
#[test]
fn a_new_file_does_not_receive_the_output_of_a_closed_stream() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    for closed in [
        ">&-",
        "2>&-",
        ">&- 2>&-",
        "<&- >&-",
        "<&- 2>&-",
        "<&- >&- 2>&-",
    ] {
        let out = sh(&format!("beside '{}' {closed}", file.display()));
        assert_eq!(out.status.code(), Some(0), "{closed}");
        assert_eq!(std::fs::read(&file).unwrap(), b"", "{closed}");
    }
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

/// The same in a build with `panic = "abort"`, where `no_backtrace!` stands in for the unwinder of the system
/// (`cargo nextest run --release --test entry`), and in one that unwinds, where it does not.
#[test]
fn every_way_to_stop_has_its_status_and_text() {
    for trace in ["0", "1", "full"] {
        let run = |how: &str| sh_with(&format!("stop {how}"), trace);
        for (how, kind, words) in [
            ("bounds", "bounds_check", "index 7 out of bounds for len 2"),
            ("division", "division_by_zero", "attempt to divide by zero"),
            ("panic", "panic", "text of a panic"),
            ("thread", "panic", "in a thread"),
            ("scope", "panic", "in a scope"),
            ("catch", "panic", "caught"),
        ] {
            let out = run(how);
            let text = String::from_utf8(out.stderr).unwrap();
            assert_eq!(out.status.code(), Some(101), "{how}: {text}");
            assert!(
                text.starts_with(&format!("trap: {kind} at ")),
                "{how}: {text}"
            );
            assert!(text.ends_with(&format!(": {words}\n")), "{how}: {text}");
            assert_eq!(text.lines().count(), 1, "{how}: {text}");
        }
        for (how, signal) in [
            ("abort", libc::SIGABRT),
            ("term", libc::SIGTERM),
            ("segv", libc::SIGSEGV),
            ("stack", libc::SIGSEGV),
        ] {
            let out = run(how);
            assert_eq!(
                (out.status.signal(), &out.stderr[..]),
                (Some(signal), &b""[..]),
                "{how}"
            );
        }
    }
}
