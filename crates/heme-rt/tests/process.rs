//! `std.sys.Process.run_status` on the machine, and `std.sys.Fs.Empty`.
use heme_rt::sys::fs::Empty as EmptyFs;
use heme_rt::sys::*;
use heme_rt::*;
use libc::{ENOSYS, ENOTSUP};

fn sh(script: &str) -> Command {
    Command {
        args: vec!["-c".into(), script.into()],
        ..command("sh")
    }
}

#[test]
fn run_status_keeps_both_streams_and_the_status_apart() {
    let got = process::run_status(&sh("cat; echo out; echo err >&2; exit 3")).unwrap();
    assert_eq!(
        (got.status, &*got.stdout, &*got.stderr),
        (Exit::Code(3), "out\n", "err\n")
    );
    let got = process::run_status(&sh("kill -9 $$")).unwrap();
    assert_eq!(got.status, Exit::Signal(9));
    let got = process::run_status(&sh("printf 'a\\377'")).unwrap();
    assert_eq!(got.stdout, "a\u{fffd}");
}

#[test]
fn run_status_takes_large_output_on_both_streams() {
    let script = "head -c 300000 /dev/zero | tr '\\0' a; head -c 300000 /dev/zero | tr '\\0' b >&2";
    let got = process::run_status(&sh(script)).unwrap();
    assert_eq!((got.stdout.len(), got.stderr.len()), (300_000, 300_000));
}

#[test]
fn run_status_names_what_failed() {
    let run = |c: Command| process::run_status(&c).unwrap_err();
    assert_eq!(run(command("")), io(IoKind::NotFound, ""));
    assert_eq!(
        run(command("no-such-program-here")),
        io(IoKind::NotFound, "no-such-program-here")
    );
    assert_eq!(
        run(Command {
            args: vec!["a\0".into()],
            ..command("true")
        }),
        io(IoKind::Invalid, "true")
    );
    assert_eq!(
        run(Command {
            env: Some(vec!["=x".into()]),
            ..command("true")
        }),
        io(IoKind::Invalid, "true")
    );
    assert_eq!(
        run(Command {
            stdout: Stream::MergeStdout,
            ..command("true")
        })
        .kind,
        IoKind::Invalid
    );
    let file = Stream::File {
        path: "/no/such/dir/f".into(),
        append: false,
    };
    assert_eq!(
        run(Command {
            stdout: file,
            ..command("true")
        }),
        io(IoKind::NotFound, "/no/such/dir/f")
    );
}

#[test]
fn run_status_stops_everything_when_the_time_is_up() {
    let start = std::time::Instant::now();
    let slow = Command {
        timeout_ns: 300_000_000,
        ..sh("sleep 30 & sleep 30")
    };
    assert_eq!(process::run_status(&slow), Err(io(IoKind::TimedOut, "sh")));
    assert!(start.elapsed().as_secs() < 20);
    let fast = Command {
        timeout_ns: 60_000_000_000,
        ..sh("echo ok")
    };
    assert_eq!(process::run_status(&fast).unwrap().stdout, "ok\n");
}

#[test]
fn run_status_sends_streams_where_it_was_told() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("log").to_str().unwrap().to_string();
    let file = |append| Stream::File {
        path: path.as_str().into(),
        append,
    };
    let both = |append| Command {
        stdout: file(append),
        stderr: file(append),
        ..sh("echo o; echo e >&2")
    };
    process::run_status(&both(false)).unwrap();
    process::run_status(&both(false)).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "o\ne\n");
    process::run_status(&both(true)).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "o\ne\no\ne\n");
    let merged = Command {
        stderr: Stream::MergeStdout,
        ..sh("echo o; echo e >&2")
    };
    assert_eq!(process::run_status(&merged).unwrap().stdout, "o\ne\n");
    let here = Command {
        cwd: "/".into(),
        env: Some(vec!["A=1=2".into(), "PATH=/bin:/usr/bin".into()]),
        ..sh("pwd; echo \"$A$HOME\"")
    };
    assert_eq!(process::run_status(&here).unwrap().stdout, "/\n1=2\n");
}

#[test]
fn fs_empty_has_a_root_and_nothing_else() {
    let _l = EmptyFs::provide();
    assert_eq!(fs::read("/"), Err(io(IoKind::IsDir, "/")));
    assert_eq!(fs::read("/a"), Err(io(IoKind::NotFound, "/a")));
    assert_eq!(fs::write("/a", &vec![]), Err(io(IoKind::Denied, "/a")));
    assert_eq!(fs::list("/"), Ok(vec![]));
    assert_eq!(fs::exists("/"), Ok(true));
    assert_eq!(fs::exists("/etc"), Ok(false));
    assert_eq!(fs::stat("/").unwrap().kind, FileKind::Dir);
    assert_eq!(
        fs::open("/a", OpenHow::Read).unwrap_err().kind,
        IoKind::NotFound
    );
    assert_eq!(
        fs::open("/a", OpenHow::Append).unwrap_err().kind,
        IoKind::Denied
    );
    assert_eq!(fs::make_dir_all("/"), Ok(()));
    assert_eq!(fs::close(Fd { raw: 1 }).unwrap_err().kind, IoKind::Invalid);
    assert_eq!(fs::temp_seed("x"), (0, 0));
    assert!(
        fs::native_fd(Fd { raw: 0 }).is_none() && !fs::allow_native_child_mutations(Fd { raw: 0 })
    );
    // What the layer leaves out has the default of the service.
    assert_eq!(fs::symlink("a", "/b"), Err(io_of(ENOSYS, "/b")));
    assert_eq!(fs::exchange("/a", "/b"), Err(io_of(ENOTSUP, "")));
    assert_eq!(
        fs::read_some_max(Fd { raw: 0 }, &mut vec![], 0),
        Err(io_of(ENOTSUP, ""))
    );
}

#[test]
fn run_status_ends_with_the_child_although_something_it_started_keeps_the_streams_open() {
    let start = std::time::Instant::now();
    let got = process::run_status(&sh("sleep 5 & echo out; echo err >&2; exit 4")).unwrap();
    assert_eq!(
        (got.status, &*got.stdout, &*got.stderr),
        (Exit::Code(4), "out\n", "err\n")
    );
    assert!(start.elapsed().as_secs() < 4);
}

#[test]
fn run_status_gives_the_variables_as_they_are_and_searches_the_path_of_the_caller() {
    let env = ["B=1", "A=2", "B=3", "PATH=/nowhere"]
        .map(Str::from)
        .to_vec();
    let got = process::run_status(&Command {
        env: Some(env),
        ..command("env")
    });
    assert_eq!(&*got.unwrap().stdout, "B=1\nA=2\nB=3\nPATH=/nowhere\n");
}

#[test]
fn run_status_leaves_an_ignored_sigpipe_ignored() {
    // The test itself was started with the signal ignored.
    // SAFETY: nothing else in this process changes signals.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let state = "sleep 0.01; kill -PIPE $$; echo alive";
    let got = process::run_status(&sh(state)).unwrap();
    assert_eq!((got.status, &*got.stdout), (Exit::Signal(13), ""));
    process::ignore_sigpipe();
    let got = process::run_status(&sh(state)).unwrap();
    assert_eq!((got.status, &*got.stdout), (Exit::Code(0), "alive\n"));
}

#[test]
fn run_status_keeps_no_more_than_128_mib_and_names_the_error_file_too_large() {
    let got = process::run_status(&sh("head -c 134217729 /dev/zero")).unwrap_err();
    assert_eq!((got.kind, &*got.path), (IoKind::Other(27), "sh"));
}
