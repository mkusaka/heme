//! Behavior that depends on files, pipes, terminals and threads.
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

fn hcsv(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hcsv"));
    c.current_dir(dir);
    c
}

fn run(dir: &Path, args: &[&str]) -> Output {
    hcsv(dir).args(args).stdin(Stdio::null()).output().unwrap()
}

fn text(dir: &Path, args: &[&str]) -> String {
    let out = run(dir, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// Records with quotes, line breaks and doubled quotes at irregular places.
fn table(rows: usize) -> String {
    let mut out = String::from("id,note,amount\n");
    for i in 0..rows {
        match i % 11 {
            3 => out += &format!("{i},\"a\nb\",{}.5\n", i % 97),
            7 => out += &format!("{i},\"say \"\"x,y\"\"\",-{}\n", i % 13),
            _ => out += &format!("{i},plain,{}\n", i * 31 % 1009),
        }
    }
    out
}

/// A sidecar is only trusted when it is newer than its source.
fn index(dir: &Path, args: &[&str]) {
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(text(dir, args), "");
}

#[test]
fn a_sidecar_gives_the_same_answers() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), table(5_000)).unwrap();
    let queries = [
        &["count", "f"][..],
        &["slice", "--start", "4990", "f"],
        &["slice", "--start", "1000", "--len", "30", "f"],
        &["slice", "--len", "0", "f"],
        &["slice", "--start", "9999", "f"],
        &["--jobs", "2", "stats", "amount", "f"],
    ];
    let before: Vec<_> = queries.iter().map(|q| text(dir.path(), q)).collect();
    for stride in ["1", "7", "256", "100000"] {
        index(dir.path(), &["index", "--stride", stride, "f"]);
        for (q, want) in queries.iter().zip(&before) {
            assert_eq!(&text(dir.path(), q), want, "{q:?} with stride {stride}");
        }
    }
}

#[test]
fn a_sidecar_is_used_only_while_it_matches() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    std::fs::write(&path, "a,b\n1,2\n3,4\n").unwrap();
    index(dir.path(), &["index", "f"]);
    let side = dir.path().join("f.idx");
    let good = std::fs::read(&side).unwrap();

    // Prove that it is read at all: a forged row count with a valid checksum.
    let mut forged = good.clone();
    let body = forged.len() - 8;
    forged[40..48].copy_from_slice(&1u64.to_le_bytes());
    let sum = xxhash_rust::xxh64::xxh64(&forged[..body], 0);
    forged[body..].copy_from_slice(&sum.to_le_bytes());
    std::fs::write(&side, &forged).unwrap();
    assert_eq!(text(dir.path(), &["count", "f"]), "1\t2\n");

    // Another dialect, damage, or a tighter field limit fall back to reading.
    assert_eq!(text(dir.path(), &["--strict", "count", "f"]), "2\t2\n");
    assert_eq!(
        text(dir.path(), &["--max-field-bytes", "9", "count", "f"]),
        "2\t2\n"
    );
    forged[50] ^= 1;
    std::fs::write(&side, &forged).unwrap();
    assert_eq!(text(dir.path(), &["count", "f"]), "2\t2\n");

    // So does an edit of the same size.
    std::fs::write(&side, &good).unwrap();
    std::thread::sleep(Duration::from_millis(30));
    std::fs::write(&path, "a,b\n1,2\n3\n4\n").unwrap();
    assert_eq!(text(dir.path(), &["count", "f"]), "3\t2\n");
}

#[test]
fn indexes_do_not_depend_on_threads() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), table(60_000)).unwrap();
    std::fs::write(dir.path().join("crlf"), table(60_000).replace('\n', "\r\n")).unwrap();
    for f in ["f", "crlf"] {
        index(dir.path(), &["index", "--stride", "100", "-o", "one", f]);
        index(
            dir.path(),
            &["index", "--stride", "100", "-o", "many", "--jobs", "5", f],
        );
        let read = |n: &str| std::fs::read(dir.path().join(n)).unwrap();
        assert_eq!(read("one"), read("many"));
        assert_eq!(
            text(dir.path(), &["count", f]),
            text(dir.path(), &["--jobs=5", "count", f])
        );
    }
}

#[test]
fn parallel_runs_report_the_same_errors() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), table(60_000) + "1,\"open\n").unwrap();
    std::fs::write(
        dir.path().join("g"),
        table(60_000) + "1,x\"y\n" + &table(9_000),
    )
    .unwrap();
    for args in [
        &["count", "f"][..],
        &["stats", "amount", "f"],
        &["--strict", "count", "g"],
    ] {
        let one = run(dir.path(), args);
        let many = run(dir.path(), &[&["--jobs", "4"], args].concat());
        assert_eq!(one.status.code(), Some(2));
        assert_eq!((one.stdout, one.stderr), (many.stdout, many.stderr));
    }
}

#[test]
fn records_may_cross_any_read_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let long = format!("\"{}\"", "line\n".repeat(60_000));
    let data = format!("a,b\n1,{long}\n{}2,{long}", table(4_000));
    std::fs::write(dir.path().join("f"), &data).unwrap();
    let whole = text(dir.path(), &["dump", "f"]);
    assert_eq!(whole.lines().count(), 4_004);
    // The same bytes, a few at a time.
    let mut child = hcsv(dir.path())
        .arg("dump")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    std::thread::scope(|s| {
        s.spawn(move || {
            for piece in data.as_bytes().chunks(7_919) {
                stdin.write_all(piece).unwrap();
            }
        });
        let mut got = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut got)
            .unwrap();
        assert_eq!(got, whole);
    });
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_closed_pipe_is_a_quiet_success() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), table(200_000)).unwrap();
    for args in [&["to-json", "f"][..], &["select", "1", "f"], &["--help"]] {
        let mut child = hcsv(dir.path())
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            (out.status.code(), out.stderr),
            (Some(0), vec![]),
            "{args:?}"
        );
    }
}

#[test]
fn headers_answers_before_the_input_ends() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = hcsv(dir.path())
        .arg("headers")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"a,b\n").unwrap();
    let mut got = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut got)
        .unwrap();
    assert_eq!(got, "1\ta\n2\tb\n");
    assert!(child.wait().unwrap().success());
    drop(stdin);
}

#[test]
fn a_terminal_is_read_only_on_request() {
    let dir = tempfile::tempdir().unwrap();
    let (mut main, mut side) = (0, 0);
    // SAFETY: both descriptors are valid out pointers and the rest may be null.
    let rc = unsafe {
        libc::openpty(
            &mut main,
            &mut side,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(rc, 0);
    // SAFETY: `openpty` just returned these descriptors, and nothing else owns them.
    let (mut main, side) = unsafe {
        use std::os::fd::FromRawFd;
        (
            std::fs::File::from_raw_fd(main),
            std::fs::File::from_raw_fd(side),
        )
    };
    let out = hcsv(dir.path())
        .arg("count")
        .stdin(side.try_clone().unwrap())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "hcsv: no input file (pass FILE, pipe stdin, or pass '-' to read from a terminal)\n"
    );
    main.write_all(b"a\n1\n\x04").unwrap();
    let out = hcsv(dir.path())
        .args(["count", "-"])
        .stdin(side)
        .output()
        .unwrap();
    assert_eq!(out.stdout, b"1\t1\n");
}

#[test]
fn an_index_replaces_its_target_atomically() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), "a\n1\n").unwrap();
    let target = dir.path().join("out.idx");
    std::fs::write(&target, "old").unwrap();
    std::fs::set_permissions(&target, PermissionsExt::from_mode(0o644)).unwrap();
    index(dir.path(), &["index", "-oout.idx", "f"]);
    let mode = std::fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o644);
    assert_eq!(std::fs::read(&target).unwrap()[..8], *b"BCSVX1\0\0");
    let names = std::fs::read_dir(dir.path()).unwrap().count();
    assert_eq!(names, 2, "no temporary file is left");
}

#[test]
fn unusable_standard_streams_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), "a\n1\n").unwrap();
    let run = |script: &str| {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", script, env!("CARGO_BIN_EXE_hcsv")]);
        let out = c.current_dir(dir.path()).output().unwrap();
        (out.status.code(), String::from_utf8(out.stderr).unwrap())
    };
    let bad = |stream: &str| (Some(2), format!("hcsv: <{stream}>: Bad file descriptor\n"));
    assert_eq!(run("\"$0\" count f 1</dev/null"), bad("stdout"));
    assert_eq!(run("\"$0\" count 0>/dev/null"), bad("stdin"));
}
