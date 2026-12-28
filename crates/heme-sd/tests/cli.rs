//! Behaviour that depends on the operating system, and checks across buffer boundaries.
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn sd(dir: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hsd"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    // The child may exit without reading everything, so a write error is fine.
    let feeder = std::thread::spawn(move || drop(stdin.write_all(&input)));
    let out = child.wait_with_output().unwrap();
    feeder.join().unwrap();
    out
}

fn mode(p: &Path) -> u32 {
    fs::metadata(p).unwrap().permissions().mode() & 0o7777
}

fn set_mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn permissions_survive_an_edit() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("f");
    let large = "foo bar\n".repeat(100_000);
    for body in ["foo bar\n", &large] {
        for m in [0o644, 0o755, 0o600, 0o444, 0o666] {
            fs::write(&f, body).unwrap();
            set_mode(&f, m);
            let out = sd(dir.path(), &["foo", "quux", "f"], b"");
            assert!(out.status.success(), "{out:?}");
            assert!(fs::read_to_string(&f).unwrap() == body.replace("foo", "quux"));
            assert_eq!(mode(&f), m);
            assert_eq!(names(dir.path()), ["f"]);
            fs::remove_file(&f).unwrap();
        }
    }
}

#[test]
fn a_file_without_matches_is_not_touched() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("f");
    fs::write(&f, "foo\n").unwrap();
    let before = fs::metadata(&f).unwrap();
    assert!(sd(dir.path(), &["zzz", "x", "f"], b"").status.success());
    let after = fs::metadata(&f).unwrap();
    assert_eq!(before.ino(), after.ino());
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    // A match replaces the file, even when the text comes out the same.
    assert!(sd(dir.path(), &["foo", "foo", "f"], b"").status.success());
    assert_ne!(before.ino(), fs::metadata(&f).unwrap().ino());
}

#[test]
fn symlinks_and_special_files_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let at = |n: &str| dir.path().join(n);
    fs::write(at("target"), "foo\n").unwrap();
    fs::create_dir(at("d")).unwrap();
    symlink("target", at("link")).unwrap();
    symlink("nowhere", at("dangling")).unwrap();
    symlink("d", at("dirlink")).unwrap();
    let cases = [
        ("link", "refusing to replace symlink"),
        ("dangling", "refusing to replace symlink"),
        ("d", "is_dir"),
        ("/dev/null", "not a regular file"),
    ];
    for (name, why) in cases {
        let out = sd(dir.path(), &["foo", "bar", name], b"");
        assert_eq!(out.status.code(), Some(2));
        let want = format!("hsd: {name}: {why}\n");
        assert_eq!(String::from_utf8_lossy(&out.stderr), want);
    }
    assert_eq!(fs::read(at("target")).unwrap(), b"foo\n");
    assert!(fs::symlink_metadata(at("link")).unwrap().is_symlink());
    // A preview only reads, so it follows links.
    let out = sd(dir.path(), &["-p", "foo", "bar", "link", "dirlink"], b"");
    assert!(String::from_utf8_lossy(&out.stdout).contains("+bar\n"));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "hsd: dirlink: is_dir\n"
    );
}

#[test]
fn other_hard_links_keep_the_old_text() {
    let dir = tempfile::tempdir().unwrap();
    let at = |n: &str| dir.path().join(n);
    fs::write(at("a"), "foo\n").unwrap();
    fs::hard_link(at("a"), at("b")).unwrap();
    assert!(sd(dir.path(), &["foo", "bar", "a"], b"").status.success());
    assert_eq!(fs::read(at("a")).unwrap(), b"bar\n");
    assert_eq!(fs::read(at("b")).unwrap(), b"foo\n");
}

#[test]
fn a_failed_edit_leaves_the_original_alone() {
    // Permission checks do not apply to root.
    if fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let f = sub.join("f");
    for body in ["foo\n".to_string(), "foo\n".repeat(100_000)] {
        fs::write(&f, &body).unwrap();
        set_mode(&sub, 0o555);
        let out = sd(dir.path(), &["--json", "foo", "bar", "sub/f"], b"");
        set_mode(&sub, 0o755);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            "hsd: sub/f: Permission denied\n"
        );
        // The matches are still counted, but the file is not.
        let n = body.len() / 4;
        let want = format!("{{\"files_scanned\":1,\"files_changed\":0,\"replacements\":{n}}}\n");
        assert_eq!(String::from_utf8_lossy(&out.stdout), want);
        assert!(fs::read_to_string(&f).unwrap() == body);
        assert_eq!(names(&sub), ["f"]);
    }
    set_mode(&f, 0);
    let out = sd(dir.path(), &["foo", "bar", "sub/f"], b"");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "hsd: sub/f: Permission denied\n"
    );
}

#[test]
fn long_file_names_leave_room_for_the_temporary() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["n".repeat(255), "é".repeat(120)] {
        fs::write(dir.path().join(&name), "foo\n").unwrap();
        let out = sd(dir.path(), &["foo", "bar", &name], b"");
        assert!(out.status.success(), "{out:?}");
        assert_eq!(fs::read(dir.path().join(&name)).unwrap(), b"bar\n");
    }
}

/// Streams are rewritten piece by piece; the preview path always sees the whole input, and so
/// does a file that fits in one piece. All of them must agree.
#[test]
fn pieces_do_not_change_the_result() {
    let dir = tempfile::tempdir().unwrap();
    let block = "foo bar  baz\n\nab abc é foo\n x\u{17f}y\n";
    let text = block.repeat(20_000);
    let patterns = [
        ("foo", "X"),
        ("foo", "longer than before"),
        (r"\bab\b", "<$0>"),
        ("^", "> "),
        ("$", " <"),
        ("^$", "empty"),
        (" *$", ""),
        ("x*", "-"),
        (r"(\w+) (\w+)", "$2 $1"),
        ("a|ab|abc", "[$0]"),
        ("(?i)XS", "!"),
        ("o(?!o)", "0"),
        (r"\B", "."),
        (r"\s+", " "),
        ("z\n", "Z"),
    ];
    for (find, with) in patterns {
        let one = sd(dir.path(), &[find, with], block.as_bytes());
        let many = sd(dir.path(), &[find, with], text.as_bytes());
        assert!(one.status.success() && many.status.success());
        fs::write(dir.path().join("f"), &text).unwrap();
        assert!(sd(dir.path(), &[find, with, "f"], b"").status.success());
        let file = fs::read(dir.path().join("f")).unwrap();
        assert!(file == many.stdout, "{find}: file and stream differ");
        // One block ends in a newline, where an empty pattern matches once more. That tail
        // belongs to the end of the input only.
        let tail: &[u8] = match find {
            "^" => b"> ",
            "$" => b" <",
            "^$" => b"empty",
            "x*" => b"-",
            _ => b"",
        };
        if find == r"\s+" || find == r"\B" {
            continue;
        }
        let body = one.stdout.strip_suffix(tail).unwrap();
        let want = [&body.repeat(20_000)[..], tail].concat();
        assert!(many.stdout == want, "{find}: pieces differ");
    }
}

#[test]
fn a_closed_pipe_is_a_success() {
    let mut child = Command::new("/bin/sh")
        .args(["-c", "yes foo | \"$0\" foo bar; echo $? >&2"])
        .arg(env!("CARGO_BIN_EXE_hsd"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut some = [0; 4];
    child.stdout.take().unwrap().read_exact(&mut some).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(&some, b"bar\n");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "0\n");
}

#[test]
fn a_stream_is_rewritten_as_it_arrives() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hsd"))
        .args(["(f)oo", "$1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut got = [0; 2];
    for _ in 0..3 {
        stdin.write_all(b"foo\n").unwrap();
        stdout.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"f\n");
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_device_is_reported() {
    let out = Command::new(env!("CARGO_BIN_EXE_hsd"))
        .args(["--", "x", "y"])
        .stdin(fs::File::open("/etc/passwd").unwrap())
        .stdout(fs::File::create("/dev/full").unwrap())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stderr.starts_with(b"hsd: stdout: "));
}

/// Runs the program with standard descriptors of the wrong direction: `/dev/null`, but only for writing or only for reading.
fn with_unusable(
    dir: &Path,
    args: &[&str],
    closed: &'static [i32],
) -> (Option<i32>, String, String) {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(env!("CARGO_BIN_EXE_hsd"));
    c.args(args).current_dir(dir).stdin(Stdio::null());
    // SAFETY: the calls are async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            closed.iter().for_each(|fd| {
                let how = if *fd == 0 {
                    libc::O_WRONLY
                } else {
                    libc::O_RDONLY
                };
                libc::dup2(libc::open(c"/dev/null".as_ptr(), how), *fd);
            });
            Ok(())
        });
    }
    let out = c.output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code(), text(out.stdout), text(out.stderr))
}

type Closed = (&'static [&'static str], &'static [i32], i32, String, String);

fn check_unusable(cases: Vec<Closed>) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("t"), "a\n").unwrap();
    for (args, closed, code, out, err) in cases {
        let got = with_unusable(dir.path(), args, closed);
        assert_eq!(got, (Some(code), out, err), "{args:?} without {closed:?}");
    }
    assert_eq!(fs::read(dir.path().join("t")).unwrap(), b"a\n");
}

/// Expected values come from `blood-sd`.
#[test]
fn unusable_standard_streams_are_errors() {
    let none = String::new;
    let output = || "hsd: stdout: <stdout> Bad file descriptor\n".to_string();
    let input = || "hsd: <stdin>: Bad file descriptor\n".to_string();
    let json =
        |n| format!("{{\"files_scanned\":{n},\"files_changed\":{n},\"replacements\":{n}}}\n");
    check_unusable(vec![
        (&["-p", "a", "X", "t"], &[1], 2, none(), output()),
        (&["--json", "a", "a", "t"], &[1], 2, none(), output()),
        (&["--help"], &[1], 2, none(), output()),
        (&["-V"], &[1], 2, none(), output()),
        (&["--completions", "zsh"], &[1], 2, none(), output()),
        (&["a", "X"], &[0], 2, none(), input()),
        (&["(?s)a.", "X"], &[0], 2, none(), input()),
        (&["-p", "a", "X"], &[0], 2, none(), input()),
        (&["--json", "a", "X"], &[0], 2, json(0), input()),
        (
            &["--json", "a", "X"],
            &[0, 1],
            2,
            none(),
            input() + &output(),
        ),
        // An edit prints nothing, so nothing is lost.
        (&["a", "a", "t"], &[0, 1, 2], 0, none(), none()),
        (&["--json", "a", "a", "t"], &[0], 0, json(1), none()),
        (&["--json", "a", "a", "t"], &[2], 0, json(1), none()),
    ]);
}

#[test]
fn a_rewritten_stream_without_a_destination_is_an_error() {
    let out = Command::new("/bin/sh")
        .args(["-c", "echo a | \"$0\" a X 1</dev/null"])
        .arg(env!("CARGO_BIN_EXE_hsd"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(err, "hsd: stdout: <stdout> Bad file descriptor\n");
}

#[test]
fn a_stream_after_a_failed_file_ends_after_its_first_block() {
    // As in Blood, which drops the rest. The exit code tells of the file that failed.
    let dir = tempfile::tempdir().unwrap();
    let text = "foo\n".repeat(300_000);
    let out = sd(dir.path(), &["foo", "bar", "missing", "-"], text.as_bytes());
    assert_eq!(out.status.code(), Some(2));
    let whole = text.replace("foo", "bar");
    assert!(!out.stdout.is_empty() && out.stdout.len() < whole.len());
    assert!(whole.as_bytes().starts_with(&out.stdout));
}

#[test]
fn a_preview_of_many_files_is_the_previews_of_each() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["a", "b", "c", "d", "e"];
    let long = "foo a=1 12\nbar\nK\u{212a} foo b=22\n".repeat(40);
    // A short file after a long one, one without a match, and an empty one.
    for (name, text) in files
        .iter()
        .zip(["foo a=1\n", &long, "", "none\n", "K foo c=3 4"])
    {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    for find in [
        &["-F", "foo", "x"][..],
        &["-f", "i", "k", "x"],
        &["[0-9]+", "n"],
        &["(\\w+)=(\\d+)", "$2=$1"],
        &["(\\w+) (\\w)\\b", "$2 $1"],
        &["^bar$", "x"],
        &["fo*?o", "x"],
        &["", "-"],
    ] {
        let run = |files: &[&str]| {
            let args = [&["-p"], find, files].concat();
            let out = sd(dir.path(), &args, b"");
            assert!(out.status.success(), "{args:?}");
            out.stdout
        };
        let each: Vec<u8> = files.iter().flat_map(|f| run(&[f])).collect();
        assert!(!each.is_empty());
        assert_eq!(run(&files), each, "{find:?}");
    }
}
