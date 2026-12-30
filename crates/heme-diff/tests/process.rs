//! Behavior that depends on times, links, permissions and pipes, and a round trip through patches.
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, UNIX_EPOCH};

fn hdiff(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hdiff"));
    c.args(args)
        .current_dir(dir)
        .env("TZ", "UTC")
        .stdin(Stdio::null());
    c
}

fn text(o: &Output) -> (Option<i32>, String, String) {
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.code(), s(&o.stdout), s(&o.stderr))
}

fn dir(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, body) in files {
        let p = d.path().join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    d
}

#[test]
fn headers_show_local_times() {
    let d = dir(&[("a", "1\n"), ("b", "2\n")]);
    for (name, t) in [
        ("a", Duration::new(86_400, 5)),
        ("b", Duration::new(1_700_000_000, 0)),
    ] {
        let f = std::fs::File::options()
            .write(true)
            .open(d.path().join(name));
        f.unwrap().set_modified(UNIX_EPOCH + t).unwrap();
    }
    let run = |zone: &str, flag: &str| {
        let o = hdiff(d.path(), &[flag, "a", "b"]).env("TZ", zone).output();
        let out = text(&o.unwrap()).1;
        out.lines().take(2).map(String::from).collect::<Vec<_>>()
    };
    assert_eq!(
        run("UTC", "-u"),
        [
            "--- a\t1970-01-02 00:00:00.000000005 +0000",
            "+++ b\t2023-11-14 22:13:20.000000000 +0000"
        ]
    );
    // Half an hour west of UTC, in POSIX notation.
    assert_eq!(
        run("XXX3:30", "-u")[0],
        "--- a\t1970-01-01 20:30:00.000000005 -0330"
    );
    assert_eq!(
        run("UTC", "-c"),
        [
            "*** a\t1970-01-02 00:00:00.000000005 +0000",
            "--- b\t2023-11-14 22:13:20.000000000 +0000"
        ]
    );
}

#[test]
fn links_and_special_files_in_directories() {
    let d = dir(&[("x/f", "1\n"), ("y/f", "1\n"), ("x/k", "1\n"), ("y/t", "")]);
    let p = d.path();
    symlink("f", p.join("x/l")).unwrap();
    symlink("t", p.join("y/l")).unwrap();
    symlink("nowhere", p.join("x/m")).unwrap();
    symlink("nowhere", p.join("y/m")).unwrap();
    let made = Command::new("mkfifo").arg(p.join("y/k")).status();
    assert!(made.unwrap().success());
    let (code, out, err) = text(&hdiff(p, &["-r", "x", "y"]).output().unwrap());
    assert_eq!(code, Some(2));
    assert_eq!(
        out,
        "File x/k is a regular file while file y/k is a fifo\n\
         diff -r x/l y/l\n1d0\n< 1\nOnly in y: t\n"
    );
    let missing = "No such file or directory\n";
    assert_eq!(err, format!("hdiff: x/m: {missing}hdiff: y/m: {missing}"));
    let o = hdiff(p, &["-r", "--no-dereference", "x", "y"])
        .output()
        .unwrap();
    let (code, out, err) = text(&o);
    assert_eq!(code, Some(1));
    assert_eq!(
        out,
        "File x/k is a regular file while file y/k is a fifo\n\
         Symbolic links 'x/l' -> 'f' and 'y/l' -> 't' differ\n\
         Only in y: t\n"
    );
    assert!(err.is_empty());
}

#[test]
fn directory_loops_end() {
    let d = dir(&[("x/f", "1\n"), ("y/f", "1\n")]);
    symlink("..", d.path().join("x/up")).unwrap();
    symlink("..", d.path().join("y/up")).unwrap();
    symlink(".", d.path().join("x/s")).unwrap();
    symlink(".", d.path().join("y/s")).unwrap();
    let (code, _, err) = text(&hdiff(d.path(), &["-r", "x", "y"]).output().unwrap());
    assert_eq!(code, Some(2));
    assert_eq!(err, "hdiff: x/s: recursive directory loop\n");
}

#[test]
fn both_unreadable_files_are_reported() {
    let d = dir(&[("a", "1\n"), ("b", "22\n"), ("c", "3\n")]);
    for name in ["a", "b", "c"] {
        let none = std::fs::Permissions::from_mode(0o000);
        std::fs::set_permissions(d.path().join(name), none).unwrap();
    }
    if std::fs::read(d.path().join("a")).is_ok() {
        return; // root
    }
    let (code, _, err) = text(&hdiff(d.path(), &["a", "c"]).output().unwrap());
    assert_eq!(code, Some(2));
    assert_eq!(
        err,
        "hdiff: a: Permission denied\nhdiff: c: Permission denied\n"
    );
    // Different sizes are enough for -q.
    let (code, out, _) = text(&hdiff(d.path(), &["-q", "a", "b"]).output().unwrap());
    assert_eq!((code, &out[..]), (Some(1), "Files a and b differ\n"));
}

#[test]
fn a_reader_that_leaves_ends_the_run() {
    let long: String = (0..40_000).map(|i| format!("{i}\n")).collect();
    let d = dir(&[("a", &long), ("b", "")]);
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    let mut c = hdiff(d.path(), &["a", "b"]);
    // SAFETY: signal is async-signal-safe and touches only the child.
    unsafe {
        c.pre_exec(|| {
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
            Ok(())
        });
    }
    let status = c.stdout(w).status().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGPIPE));
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    let mut c = hdiff(d.path(), &["a", "b"]);
    // SAFETY: as above.
    unsafe {
        c.pre_exec(|| {
            libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            Ok(())
        });
    }
    let o = c.stdout(w).stderr(Stdio::piped()).spawn().unwrap();
    let o = o.wait_with_output().unwrap();
    assert_eq!(
        text(&o),
        (
            Some(2),
            String::new(),
            "hdiff: standard output: Broken pipe\n".into()
        )
    );
}

#[test]
fn a_brief_comparison_stops_at_the_first_difference() {
    let d = dir(&[("a", "x")]);
    let zero = std::fs::File::open("/dev/zero").unwrap();
    let o = hdiff(d.path(), &["-q", "-", "a"])
        .stdin(zero)
        .output()
        .unwrap();
    assert_eq!(text(&o).1, "Files - and a differ\n");
}

/// For random inputs of every size class, the patch rebuilds the second file, and `-d` never needs
/// more lines than the default.
#[test]
fn patches_rebuild_the_second_file() {
    let d = tempfile::tempdir().unwrap();
    let mut seed = 42u64;
    let mut rnd = |n: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for round in 0..60 {
        let size = [5, 40, 400, 3000][round % 4];
        let kinds = [3, 20, size * 2][round % 3];
        let mut lines: Vec<String> = (0..size)
            .map(|_| format!("line {}\n", rnd(kinds)))
            .collect();
        let a = lines.concat();
        for _ in 0..=rnd(12) {
            let at = rnd(lines.len() + 1);
            let end = (at + rnd(20)).min(lines.len());
            let new: Vec<String> = (0..rnd(20))
                .map(|_| format!("line {}\n", rnd(kinds)))
                .collect();
            lines.splice(at..end, new);
        }
        let mut b = lines.concat();
        if round % 5 == 0 {
            b.pop();
        }
        std::fs::write(d.path().join("a"), &a).unwrap();
        std::fs::write(d.path().join("b"), &b).unwrap();
        let mut sizes = Vec::new();
        for flag in ["-u", "-ud"] {
            let o = hdiff(d.path(), &[flag, "a", "b"]).output().unwrap();
            if a == b {
                assert!(o.stdout.is_empty());
                continue;
            }
            std::fs::write(d.path().join("p"), &o.stdout).unwrap();
            let done = hdiff(d.path(), &["--apply", "p", "a"]).output().unwrap();
            assert_eq!(
                text(&done),
                (Some(0), b.clone(), String::new()),
                "round {round}"
            );
            let changed = |l: &&str| l.starts_with(['+', '-']);
            sizes.push(text(&o).1.lines().filter(changed).count());
        }
        assert!(
            sizes.is_sorted_by(|x, y| x >= y),
            "round {round}: {sizes:?}"
        );
    }
}
