//! Behavior that depends on the process environment: signals, pipes, limits,
//! temporary files and threads.
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

fn hsort(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hsort"));
    c.current_dir(dir).env("TMPDIR", dir);
    c
}

fn feed(c: &mut Command, input: &[u8]) -> Output {
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    std::thread::scope(|s| {
        // The child may exit without reading everything.
        s.spawn(move || drop(stdin.write_all(input)));
        child.wait_with_output().unwrap()
    })
}

fn sorted(dir: &Path, args: &[&str], input: &[u8]) -> Vec<u8> {
    let out = feed(hsort(dir).args(args), input);
    assert!(out.status.success(), "{args:?}: {out:?}");
    out.stdout
}

fn temporaries(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .filter(|e| {
            let name = e.as_ref().unwrap().file_name();
            name.to_string_lossy().starts_with(".hsort.heme-tmp")
        })
        .count()
}

/// Deterministic pseudo-random lines with many ties and shared prefixes.
fn lines(n: usize) -> Vec<u8> {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut out = Vec::new();
    for i in 0..n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let (a, b) = (x % 50, x >> 40 & 0xFFFF);
        writeln!(out, "shared-prefix-{a} {b} {}", i % 7).unwrap();
    }
    out
}

fn wait(mut child: Child) -> std::process::ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "still running");
        std::thread::sleep(Duration::from_millis(5));
    }
}

// Process half of bsort's worker caps, RAM and regular stdin test. Use exec rather
// than running the sorter after fork in a multithreaded Rust test process.
#[test]
fn regular_stdin_stays_buffered() -> std::io::Result<()> {
    use std::fs::{File, OpenOptions};

    let dir = tempfile::tempdir()?;
    let input = dir.path().join("alias.txt");
    let command = |path: &Path| -> std::io::Result<Command> {
        let mut cmd = hsort(dir.path());
        cmd.arg("--parallel=1").stdin(File::open(path)?);
        // SAFETY: alarm is async-signal-safe and the timer survives exec.
        unsafe {
            cmd.pre_exec(|| {
                libc::alarm(10);
                Ok(())
            });
        }
        Ok(cmd)
    };

    // Independent <f 1<>f descriptors must not clobber unread records.
    let z = "z".repeat(524_287) + "\n";
    let a = "a".repeat(524_287) + "\n";
    std::fs::write(&input, format!("{z}{a}"))?;
    let status = command(&input)?
        .arg("-k1,1")
        .stdout(OpenOptions::new().read(true).write(true).open(&input)?)
        .status()?;
    assert!(status.success());
    assert!(std::fs::read_to_string(&input)? == format!("{a}{z}"));

    // Two MiB exceeds both the mapping threshold and a 1 MiB pipe. Truncate
    // after the first output arrives: a mapping could now fault with SIGBUS.
    let input = dir.path().join("trunc.txt");
    let mut desc = Vec::new();
    let mut asc = Vec::new();
    for i in 0..131_072 {
        writeln!(desc, "{:015}", 131_071 - i)?;
        writeln!(asc, "{i:015}")?;
    }
    std::fs::write(&input, desc)?;
    let mut child = command(&input)?.stdout(Stdio::piped()).spawn()?;
    let mut pipe = child.stdout.take().unwrap();
    let mut out = vec![0; 4096];
    let first = pipe.read(&mut out)?;
    out.truncate(first);
    File::create(&input)?;
    pipe.read_to_end(&mut out)?;
    let status = child.wait()?;
    assert!(first > 0);
    assert!(status.success());
    assert!(out == asc);
    Ok(())
}

#[test]
fn threads_and_spilling_do_not_change_the_result() {
    let dir = tempfile::tempdir().unwrap();
    let input = lines(60_000);
    std::fs::write(dir.path().join("in"), &input).unwrap();
    for keys in [
        &[][..],
        &["-r"],
        &["-u", "-k1,1"],
        &["-s", "-k1,1"],
        &["-k1,1", "-k2,2nr"],
        &["-s", "-k3,3n", "-k1.15,1n"],
    ] {
        let run = |extra: &[&str]| sorted(dir.path(), &[keys, extra].concat(), &input);
        let want = run(&["--parallel=1"]);
        assert_eq!(run(&["--parallel=8"]), want, "{keys:?} in parallel");
        assert_eq!(run(&["-S", "100K"]), want, "{keys:?} spilled");
        assert_eq!(
            run(&["-S20K", "--batch-size=3"]),
            want,
            "{keys:?} in passes"
        );
        assert_eq!(run(&["in"]), want, "{keys:?} from a mapped file");
    }
    assert_eq!(temporaries(dir.path()), 0);
}

#[test]
fn stable_sorting_keeps_input_order_within_keys() {
    let dir = tempfile::tempdir().unwrap();
    let mut input = Vec::new();
    for i in 0..50_000 {
        writeln!(input, "{} {i}", i * 7919 % 13).unwrap();
    }
    for args in [
        &["-s", "-n", "-k1,1"][..],
        &["-s", "-rn", "-k1,1"],
        &["-s", "-k1,1", "-S50K"],
    ] {
        let out = String::from_utf8(sorted(dir.path(), args, &input)).unwrap();
        let mut last: HashMap<&str, u32> = HashMap::new();
        for line in out.lines() {
            let (key, seq) = line.split_once(' ').unwrap();
            let seq = seq.parse().unwrap();
            assert!(
                last.insert(key, seq).is_none_or(|p| p < seq),
                "{args:?}: {line}"
            );
        }
        assert_eq!(last.len(), 13);
    }
}

#[test]
fn random_order_is_a_grouped_permutation() {
    let dir = tempfile::tempdir().unwrap();
    let input = lines(2_000);
    let out = sorted(dir.path(), &["-R", "-k1,1"], &input);
    let key = |l: &[u8]| l.split(|b| *b == b' ').next().unwrap().to_vec();
    let rows: Vec<&[u8]> = out.split_inclusive(|b| *b == b'\n').collect();
    let mut groups: Vec<_> = rows.iter().map(|l| key(l)).collect();
    groups.dedup();
    let runs = groups.len();
    groups.sort();
    groups.dedup();
    assert_eq!(runs, groups.len(), "equal keys are adjacent");
    assert_eq!(
        sorted(dir.path(), &[], &out),
        sorted(dir.path(), &[], &input)
    );
}

#[test]
fn a_closed_pipe_raises_sigpipe_after_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&[][..], &["-S50K"], &["-m"]] {
        let mut child = hsort(dir.path())
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let _ = child.stdin.take().unwrap().write_all(&lines(60_000));
        assert_eq!(wait(child).signal(), Some(libc::SIGPIPE), "{args:?}");
        assert_eq!(temporaries(dir.path()), 0);
    }
}

#[test]
fn a_closed_pipe_is_an_error_when_sigpipe_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = hsort(dir.path());
    // SAFETY: `signal` is async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            Ok(())
        });
    }
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let _ = child.stdin.take().unwrap().write_all(&lines(60_000));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert_eq!(wait(child).code(), Some(2));
    assert_eq!(stderr, "hsort: write error: Broken pipe\n");
}

#[test]
fn termination_removes_runs() {
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        let dir = tempfile::tempdir().unwrap();
        let mut child = hsort(dir.path())
            .arg("-S50K")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(&lines(60_000)).unwrap();
        let start = Instant::now();
        while temporaries(dir.path()) == 0 {
            assert!(start.elapsed() < Duration::from_secs(60), "never spilled");
            std::thread::sleep(Duration::from_millis(5));
        }
        // SAFETY: `kill` takes no pointers, and the child has not been reaped.
        unsafe { libc::kill(child.id() as i32, signal) };
        // As in bsort, a signal is noticed after the next read. The program may be gone before that.
        drop(stdin.write_all(b"more\n"));
        assert_eq!(wait(child).signal(), Some(signal));
        drop(stdin);
        assert_eq!(temporaries(dir.path()), 0);
    }
}

/// bsort handles the signal although its parent had it ignored, and then ends with a status.
#[test]
fn an_ignored_hangup_ends_the_program_with_a_status() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = hsort(dir.path());
    // SAFETY: `signal` is async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            Ok(())
        });
    }
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    // SAFETY: `kill` takes no pointers, and the child has not been reaped.
    unsafe { libc::kill(child.id() as i32, libc::SIGHUP) };
    // The program may be gone before it reads this.
    drop(child.stdin.take().unwrap().write_all(b"b\na\n"));
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        (out.status.code(), &out.stdout[..]),
        (Some(128 + libc::SIGHUP), &b""[..])
    );
}

#[test]
fn the_merge_fan_in_respects_the_descriptor_limit() {
    let dir = tempfile::tempdir().unwrap();
    let run = |limit: u32, args: &str| {
        let script = format!("ulimit -n {limit}; exec \"$0\" {args}");
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(script).arg(env!("CARGO_BIN_EXE_hsort"));
        c.current_dir(dir.path()).env("TMPDIR", dir.path());
        feed(&mut c, &lines(5_000))
    };
    let out = run(20, "--batch-size=15");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "hsort: --batch-size argument '15' too large\n\
         hsort: maximum --batch-size argument with current rlimit is 14\n"
    );
    // The default fan-in shrinks to what the limit allows.
    let out = run(20, "-S1b");
    assert_eq!(out.stdout, sorted(dir.path(), &[], &lines(5_000)));
}

#[test]
fn an_unusable_temporary_directory_is_only_noticed_when_spilling() {
    let dir = tempfile::tempdir().unwrap();
    let out = feed(hsort(dir.path()).args(["-T", "missing"]), b"b\na\n");
    assert_eq!(out.stdout, b"a\nb\n");
    let out = feed(
        hsort(dir.path()).args(["-T", "missing", "-S1b"]),
        &lines(100),
    );
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.starts_with("hsort: cannot create temporary file missing/"),
        "{stderr}"
    );
}

#[test]
fn merging_over_an_input_keeps_its_inode_links_and_mode() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = |n: &str| dir.path().join(n);
    std::fs::write(path("a"), "a\nc\n").unwrap();
    std::fs::write(path("b"), "b\n").unwrap();
    std::fs::hard_link(path("a"), path("hard")).unwrap();
    std::os::unix::fs::symlink("a", path("soft")).unwrap();
    std::fs::set_permissions(path("a"), PermissionsExt::from_mode(0o640)).unwrap();
    let before = std::fs::metadata(path("a")).unwrap();
    for (out, want) in [("hard", "a\nb\nc\n"), ("soft", "a\nb\nb\nc\n")] {
        assert_eq!(sorted(dir.path(), &["-m", "-o", out, "a", "b"], b""), b"");
        assert_eq!(std::fs::read_to_string(path("a")).unwrap(), want);
    }
    let after = std::fs::metadata(path("a")).unwrap();
    assert_eq!((after.ino(), after.mode()), (before.ino(), before.mode()));
    assert_eq!(temporaries(dir.path()), 0);
}

#[test]
fn large_checks_report_the_first_disorder() {
    let dir = tempfile::tempdir().unwrap();
    let mut rows: Vec<String> = (0..100_000).map(|i| format!("{i:08}")).collect();
    let write = |rows: &[String]| std::fs::write(dir.path().join("f"), rows.join("\n")).unwrap();
    write(&rows);
    assert!(
        hsort(dir.path())
            .args(["-c", "f"])
            .status()
            .unwrap()
            .success()
    );
    for at in [77_777, 50_001, 1] {
        rows[at] = "0".into();
        write(&rows);
        let out = hsort(dir.path()).args(["-c", "f"]).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        let want = format!("hsort: f:{}: disorder: 0\n", at + 1);
        assert_eq!(String::from_utf8_lossy(&out.stderr), want);
    }
}

#[test]
fn unusable_standard_streams_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), "b\na\n").unwrap();
    let run = |script: &str| {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", script, env!("CARGO_BIN_EXE_hsort")]);
        let out = c.current_dir(dir.path()).output().unwrap();
        (out.status.code(), String::from_utf8(out.stderr).unwrap())
    };
    let bad = "hsort: cannot write to standard output (Bad file descriptor)\n";
    assert_eq!(run("\"$0\" f 1</dev/null"), (Some(2), bad.into()));
    let bad = "hsort: read failed on standard input\n";
    assert_eq!(run("\"$0\" 0>/dev/null"), (Some(2), bad.into()));
    assert_eq!(run("\"$0\" -o out f >&-"), (Some(0), String::new()));
}

#[test]
fn huge_records_are_written_whole() {
    let dir = tempfile::tempdir().unwrap();
    let rows: Vec<String> = [("c", 700_000), ("b", 3), ("a", 2_000_000), ("d", 600_000)]
        .iter()
        .map(|(c, n)| c.repeat(*n))
        .collect();
    std::fs::write(dir.path().join("f"), rows.join("\n")).unwrap();
    let mut want = rows.clone();
    want.sort();
    let want = want.join("\n") + "\n";
    for args in [&["f"][..], &["--parallel=1", "f"], &["-S1K", "f"]] {
        assert!(sorted(dir.path(), args, b"") == want.as_bytes(), "{args:?}");
    }
}
