//! Process-level behavior: pipes, signals, terminals, closed descriptors, and streaming. Output
//! that depends only on the arguments and the input is covered by the conformance cases.
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_hjq");

fn hjq(args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args).stdin(Stdio::null());
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    c.env_remove("NO_COLOR");
    c
}

fn run(c: &mut Command, input: &[u8]) -> Output {
    let mut p = c.stdin(Stdio::piped()).spawn().unwrap();
    let mut stdin = p.stdin.take().unwrap();
    let input = input.to_vec();
    // A program that stops reading early closes the pipe, which is fine here.
    let writer = std::thread::spawn(move || drop(stdin.write_all(&input)));
    let out = p.wait_with_output().unwrap();
    writer.join().unwrap();
    out
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

fn set_sigpipe(c: &mut Command, action: libc::sighandler_t) {
    // SAFETY: `signal` is async-signal-safe, and the closure touches nothing else.
    unsafe {
        c.pre_exec(move || {
            libc::signal(libc::SIGPIPE, action);
            Ok(())
        });
    }
}

#[test]
fn an_early_closed_pipe_ends_the_process_by_signal() {
    let mut c = hjq(&["-n", "range(100000000)"]);
    set_sigpipe(&mut c, libc::SIG_DFL);
    let mut p = c.spawn().unwrap();
    let mut line = String::new();
    BufReader::new(p.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "0\n");
    assert_eq!(p.wait().unwrap().signal(), Some(libc::SIGPIPE));
}

#[test]
fn an_early_closed_pipe_is_a_write_error_when_the_signal_is_ignored() {
    let mut c = hjq(&["-n", "range(100000000)"]);
    set_sigpipe(&mut c, libc::SIG_IGN);
    let mut p = c.spawn().unwrap();
    drop(p.stdout.take());
    let out = p.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        text(&out.stderr),
        "jq: error: writing output failed: Broken pipe\n"
    );
}

fn with_unusable(args: &[&str], fd: i32) -> Output {
    let mut c = hjq(args);
    // SAFETY: the calls are async-signal-safe, and nothing in the child uses the descriptor.
    unsafe {
        c.pre_exec(move || {
            let how = if fd == 0 {
                libc::O_WRONLY
            } else {
                libc::O_RDONLY
            };
            libc::dup2(libc::open(c"/dev/null".as_ptr(), how), fd);
            Ok(())
        });
    }
    c.output().unwrap()
}

#[test]
fn unusable_descriptors_are_reported() {
    let out = with_unusable(&["-n", "1"], 1);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        text(&out.stderr),
        "jq: error: writing output failed: Bad file descriptor\n"
    );
    assert_eq!(with_unusable(&["--version"], 1).status.code(), Some(2));
    assert_eq!(with_unusable(&["--help"], 1).status.code(), Some(0));

    let out = with_unusable(&["."], 0);
    assert_eq!(out.status.code(), Some(2));
    let want = "jq: error: Could not open file <stdin>: Bad file descriptor\n";
    assert_eq!(text(&out.stderr), want);
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_device_is_a_write_error() {
    let full = File::options().write(true).open("/dev/full").unwrap();
    let out = hjq(&["-n", "1"]).stdout(full).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("jq: error: writing output failed: "));
}

#[test]
fn an_interrupt_ends_the_process() {
    let mut c = hjq(&["."]);
    let mut p = c.stdin(Stdio::piped()).spawn().unwrap();
    p.stdin.as_mut().unwrap().write_all(b"1\n").unwrap();
    let mut out = BufReader::new(p.stdout.take().unwrap());
    // The first result shows that the program is running.
    out.read_line(&mut String::new()).unwrap();
    // SAFETY: the child has not been waited for, so its id still names it.
    unsafe { libc::kill(p.id() as i32, libc::SIGINT) };
    assert_eq!(p.wait().unwrap().signal(), Some(libc::SIGINT));
}

#[test]
fn results_appear_before_the_input_ends() {
    for args in [
        &["-c", "."][..],
        &["-c", "[.]|.[0]"],
        &["-c", "select(.[0] < 3)"],
    ] {
        let mut p = hjq(args).stdin(Stdio::piped()).spawn().unwrap();
        let mut stdin = p.stdin.take().unwrap();
        let mut out = BufReader::new(p.stdout.take().unwrap());
        for n in 0..3 {
            writeln!(stdin, "[{n}]").unwrap();
            let mut line = String::new();
            out.read_line(&mut line).unwrap();
            assert!(line.contains(&format!("[{n}]")), "{args:?}: {line:?}");
        }
        drop(stdin);
        assert!(p.wait().unwrap().success());
    }
    let mut p = hjq(&["-c", "."]).stdin(Stdio::piped()).spawn().unwrap();
    let mut stdin = p.stdin.take().unwrap();
    let mut out = BufReader::new(p.stdout.take().unwrap());
    // The document arrives in two writes, and its line has no newline yet.
    stdin.write_all(b"[1,").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    stdin.write_all(b"2]").unwrap();
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    assert_eq!(line, "[1,2]\n");
    drop(stdin);
    assert!(p.wait().unwrap().success());
}

/// Where Blood reads ahead, so does `hjq`: these write only when the input ends or the output buffer is full.
#[test]
fn some_queries_wait_for_the_end_of_the_input() {
    for (args, want) in [
        (&["-R", "."][..], "\"[0]\"\n"),
        (&["-c", "--stream", "."], "[[0],0]\n[[0]]\n"),
        (&["-c", "[.,input_line_number]"], "[[0],1]\n"),
    ] {
        let mut p = hjq(args).stdin(Stdio::piped()).spawn().unwrap();
        let mut stdin = p.stdin.take().unwrap();
        stdin.write_all(b"[0]\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let out = p.stdout.take().unwrap();
        let mut ready = libc::pollfd {
            fd: out.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `ready` is one entry, and the call does not wait.
        let waiting = unsafe { libc::poll(&mut ready, 1, 0) };
        assert_eq!(waiting, 0, "{args:?}");
        drop(stdin);
        assert_eq!(std::io::read_to_string(out).unwrap(), want, "{args:?}");
        assert!(p.wait().unwrap().success());
    }
}

/// Runs with stdout on a new terminal and returns what it shows.
fn on_terminal(args: &[&str], no_color: Option<&str>) -> String {
    let (mut master, mut slave) = (0, 0);
    let null = std::ptr::null_mut();
    // SAFETY: both descriptors are valid out pointers, and the other arguments may be null.
    let ok = unsafe { libc::openpty(&mut master, &mut slave, null, null as _, null as _) };
    assert_eq!(ok, 0);
    // SAFETY: openpty just returned these descriptors, so nothing else owns them.
    let (master, slave) = unsafe { (File::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
    let mut c = hjq(args);
    // This side stays open until all is read: macOS can drop what is unread when the last copy closes.
    c.stdout(slave.try_clone().unwrap());
    if let Some(v) = no_color {
        c.env("NO_COLOR", v);
    }
    let mut p = c.spawn().unwrap();
    let reader = std::thread::spawn(move || {
        let (mut master, mut all, mut buf) = (master, vec![], [0; 4096]);
        while let Ok(n @ 1..) = master.read(&mut buf) {
            all.extend_from_slice(&buf[..n]);
            if all.ends_with(b"<END>") {
                break;
            }
        }
        all
    });
    assert!(p.wait().unwrap().success());
    File::from(slave).write_all(b"<END>").unwrap();
    let out = text(&reader.join().unwrap());
    out.strip_suffix("<END>").unwrap().to_string()
}

#[test]
fn a_terminal_gets_color() {
    let plain = "1\r\n";
    assert_eq!(on_terminal(&["-n", "1"], None), "\x1b[0;39m1\x1b[0m\r\n");
    assert_eq!(
        on_terminal(&["-n", "1"], Some("")),
        "\x1b[0;39m1\x1b[0m\r\n"
    );
    assert_eq!(on_terminal(&["-n", "1"], Some("1")), plain);
    assert_eq!(on_terminal(&["-nM", "1"], None), plain);
    assert_eq!(
        on_terminal(&["-nC", "1"], Some("1")),
        "\x1b[0;39m1\x1b[0m\r\n"
    );
}

#[test]
fn usage_errors_start_with_the_name_the_program_was_run_as() {
    let usage = |args: &[&str]| {
        let out = hjq(args).arg0("dir/jq").output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&out.stdout), "");
        text(&out.stderr)
    };
    let tail = "\nUse dir/jq --help for help with command-line options,\nor see the jq manpage, or online docs  at https://jqlang.github.io/jq\n";
    for (args, want) in [
        (&["--foo"][..], "unknown flag '--foo'"),
        (&["-cz", "."], "unknown flag '-z'"),
        (&["-é"], "unknown flag '-é'"),
        (&["--slurp=1"], "flag '--slurp' takes no value (got '1')"),
        (&["--indent"], "flag '--indent' needs a value"),
        (&["-L"], "flag '-L' needs a value"),
        (&["--arg", "x"], "flag '--arg' needs two values"),
        (
            &["--indent", "8"],
            "--indent takes a number between -1 and 7",
        ),
        (
            &["--argjson", "a", "{"],
            "invalid JSON text passed to --argjson",
        ),
        (
            &[".", "--jsonargs", "{"],
            "invalid JSON text passed to --jsonargs",
        ),
        (&["--indent", "8", "--foo"], "unknown flag '--foo'"),
    ] {
        assert_eq!(usage(args), format!("dir/jq: {want}{tail}"));
    }
    let missing = "No such file or directory\n";
    let want = format!("dir/jq: Could not open nofile: {missing}");
    assert_eq!(usage(&["-f", "nofile"]), want);
    let want =
        format!("dir/jq: Bad JSON in --slurpfile a nofile: Could not open nofile: {missing}");
    assert_eq!(usage(&["--slurpfile", "a", "nofile", "."]), want);
}

#[test]
fn arguments_that_are_not_utf8_are_named_by_position() {
    use std::os::unix::ffi::OsStrExt;
    let bad = std::ffi::OsStr::from_bytes(b"x\xff");
    let out = hjq(&["-n", "--arg", "a"])
        .arg(bad)
        .arg0("jq")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let want = "jq: argument 4 is not valid UTF-8 (byte 1: 0xff)\n";
    assert!(text(&out.stderr).starts_with(want));
    // A path may hold any bytes.
    let out = hjq(&["."]).arg(bad).output().unwrap();
    let want = "jq: error: Could not open file x\\xff: No such file or directory\n";
    assert_eq!(text(&out.stderr), want);
}

#[test]
fn version_and_help_use_the_new_name() {
    let out = |a: &str| text(&hjq(&[a]).output().unwrap().stdout);
    assert_eq!(out("-V"), format!("hjq {}\n", env!("CARGO_PKG_VERSION")));
    assert_eq!(out("--build-configuration"), "hjq: Rust native\n");
    assert!(out("-h").starts_with("hjq - a streaming JSON query tool\n\nUsage: hjq [options]"));
}

#[test]
fn module_errors_name_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().canonicalize().unwrap();
    std::fs::write(lib.join("bad.jq"), "def f: ;\n").unwrap();
    let out = hjq(&["-n", "-L"])
        .arg(&lib)
        .arg("import \"bad\" as b; 1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let want = format!(
        "jq: error: syntax error, unexpected ';' (Unix shell quoting issues?) at {}/bad.jq, line 1:\ndef f: ;       \njq: 1 compile error\n",
        lib.display()
    );
    assert_eq!(text(&out.stderr), want);
}

#[test]
fn documents_cross_read_boundaries() {
    // Records of varying length put every kind of token on a buffer edge.
    let mut input = String::new();
    for i in 0..40_000 {
        let pad = "é\\n".repeat(i % 13);
        input += &format!("{{\"i\":{i},\"s\":\"{pad}\",\"t\":[true,null,-1.50e3]}}\n");
    }
    for filter in [".", "[.]|.[0]", "{i,s,t}"] {
        let out = run(&mut hjq(&["-c", filter]), input.as_bytes());
        assert!(out.status.success());
        let want = input.replace("-1.50e3", "-1.50E+3");
        assert!(text(&out.stdout) == want, "{filter}");
    }
    let one = format!("[{}]", vec!["\"é\""; 300_000].join(","));
    let out = run(&mut hjq(&["length"]), one.as_bytes());
    assert_eq!(text(&out.stdout), "300000\n");
}

#[test]
fn a_late_error_keeps_the_earlier_output() {
    let input = "[1]\n".repeat(100_000) + "}\n";
    let out = run(&mut hjq(&["-c", "."]), input.as_bytes());
    assert_eq!(out.status.code(), Some(5));
    assert_eq!(out.stdout.len(), 400_000);
    let want = "jq: parse error: Unmatched '}' at line 100001, column 1\n";
    assert_eq!(text(&out.stderr), want);
}

#[test]
fn deep_values_do_not_overflow_the_stack() {
    let deep = "def d: reduce range(65000) as $i (null; [.]); ";
    for (filter, want) in [
        ("[d,d] | sort | .[0] == .[1]", "true\n"),
        // The time of `walk` grows with the square of the depth, as in Blood.
        (
            "reduce range(2000) as $i (null; [.]) | [walk(.) | ..] | length",
            "2001\n",
        ),
        ("d | tojson | length", "130004\n"),
    ] {
        let out = hjq(&["-n", &(deep.to_string() + filter)]).output().unwrap();
        assert_eq!(text(&out.stdout), want, "{filter}");
    }
}

/// The limit comes from the size of the stack, as in Blood: 4,096 calls where the program can raise it, and what 8 MiB hold on macOS,
/// which fixes the stack of the main thread when a program starts.
#[test]
fn calls_go_as_deep_as_the_stack_allows_and_then_stop_with_an_error() {
    let calls = if cfg!(target_os = "macos") { 178 } else { 4096 };
    // The usual soft limit of macOS, whatever this shell has. The program raises it where the system lets it.
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` fills in the struct that it gets.
    let got = unsafe { libc::getrlimit(libc::RLIMIT_STACK, &mut limit) };
    assert_eq!(got, 0);
    limit.rlim_cur = 8_372_224.min(limit.rlim_max);
    let deep = |filter: &str| {
        let mut c = hjq(&["-n", filter]);
        // SAFETY: `setrlimit` is async-signal-safe, and `limit` outlives the call.
        unsafe {
            c.pre_exec(move || {
                libc::setrlimit(libc::RLIMIT_STACK, &limit);
                Ok(())
            });
        }
        c.output().unwrap()
    };
    // `0 | f` is one call, and each step is one more.
    for f in ["(. + 1 | f)", "try (. + 1 | f) catch error"] {
        let out = deep(&format!(
            "def f: if . < {} then {f} else . end; 0 | f",
            calls - 1
        ));
        assert_eq!(text(&out.stdout), format!("{}\n", calls - 1), "{f}");
    }
    let one_more = format!("def f: if . < {calls} then (. + 1 | f) else . end; 0 | f");
    for filter in [&one_more, "def f: [f]; f", "def f: f; f"] {
        let out = deep(filter);
        assert_eq!(out.status.code(), Some(5), "{filter}");
        assert_eq!(text(&out.stdout), "", "{filter}");
        let want = "jq: error (at <unknown>): recursion limit exceeded\n";
        assert_eq!(text(&out.stderr), want, "{filter}");
    }
}

#[test]
fn a_seekable_stdin_is_read_from_its_offset() {
    let mut f = tempfile::tempfile().unwrap();
    f.write_all(b"1 2 3\n").unwrap();
    // SAFETY: the descriptor is open, and lseek only moves its offset.
    assert_eq!(unsafe { libc::lseek(f.as_raw_fd(), 2, libc::SEEK_SET) }, 2);
    let out = hjq(&["."]).stdin(f).output().unwrap();
    assert_eq!(text(&out.stdout), "2\n3\n");
}
