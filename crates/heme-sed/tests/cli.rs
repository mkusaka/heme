//! Behaviour that depends on the operating system, and checks across buffer boundaries.
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn sed(dir: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hsed"))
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

/// A small deterministic generator, so failures can be repeated.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn text(rng: &mut Rng, size: usize) -> Vec<u8> {
    let mut v = vec![];
    while v.len() < size {
        for _ in 0..rng.below(60) {
            v.push(b"abc xyz019\xff"[rng.below(11)]);
        }
        v.push(b'\n');
    }
    v
}

/// `-u` always takes the general path, so it must agree with the whole-buffer plans.
#[test]
fn whole_buffer_plans_agree_with_the_general_path() {
    let dir = tempfile::tempdir().unwrap();
    let mut rng = Rng(42);
    let mut data = text(&mut rng, 560_000);
    let long = data.len();
    data.extend(std::iter::repeat_n(b'q', 300_000));
    data.extend_from_slice(b"ab\n\nabc");
    fs::write(dir.path().join("big"), &data).unwrap();
    fs::write(dir.path().join("chomped"), b"abc\nab").unwrap();
    assert!(long > 2 * 256 * 1024);
    let scripts: &[&[&str]] = &[
        &["s/ab/XYZ/g"],
        &["s/ab/XYZ/"],
        &["s/ab/XYZ/3"],
        &["s/[0-9][0-9]*/N/g"],
        &["-E", "s/([a-c]+) ([x-z]+)/\\2 \\1/g"],
        &["-E", "s/(a|ab)(c|bcd)?/<\\1>/g"],
        &["s/^/> /"],
        &["s/$/ </"],
        &["s/x*/-/g"],
        &["s/ *$//;s/a/A/g;s/^b/B/"],
        &["s/a/\\n/g"],
        &["y/abc/bca/"],
        &["y/a/\\n/"],
        &["/ab/d"],
        &["/ab/!d"],
        &["-n", "/^b.*c$/p"],
        &["-n", "/^$/!p"],
        &["-n", "/x*/p"],
        &["2000,2100d"],
        &["-n", "2000,+30p"],
        &["5d"],
        &["-n", "p"],
        &["p"],
        &[""],
        &["-s", "2d"],
        &["-s", "-n", "2,3p"],
    ];
    for script in scripts {
        for files in [&["big"][..], &["chomped", "chomped"]] {
            let args = [script, files].concat();
            let fast = sed(dir.path(), &args, b"");
            let slow = sed(dir.path(), &[&["-u"], &args[..]].concat(), b"");
            assert!(fast.status.success());
            assert!(fast.stdout == slow.stdout, "{args:?} differs");
        }
    }
}

#[test]
fn a_closed_pipe_ends_the_run_quietly() {
    let dir = tempfile::tempdir().unwrap();
    for script in ["s/a/b/", "p;=", ":a;p;ba"] {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "yes | \"$0\" \"$1\"; echo $? >&2"])
            .args([env!("CARGO_BIN_EXE_hsed"), script])
            .current_dir(dir.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut some = [0; 10];
        child.stdout.take().unwrap().read_exact(&mut some).unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stderr), "0\n", "{script}");
    }
}

#[test]
fn quit_does_not_wait_for_more_input() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hsed"))
        .arg("2q")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // The pipe stays open, so a program that insists on end of input would hang here.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"1\n2\n3\n").unwrap();
    let out = child.wait_with_output().unwrap();
    drop(stdin);
    assert_eq!(out.stdout, b"1\n2\n");
}

#[test]
fn unbuffered_output_appears_line_by_line() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hsed"))
        .args(["-u", "s/a/b/"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut got = [0; 3];
    for _ in 0..3 {
        stdin.write_all(b"xa\n").unwrap();
        stdout.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"xb\n");
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn in_place_keeps_permissions_and_leaves_no_temporary() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("f");
    for m in [0o644, 0o755, 0o600, 0o444, 0o666] {
        fs::write(&f, "a\n").unwrap();
        set_mode(&f, m);
        let out = sed(dir.path(), &["-i.bak", "s/a/b/", "f"], b"");
        assert!(out.status.success());
        assert_eq!(fs::read(&f).unwrap(), b"b\n");
        assert_eq!(fs::read(dir.path().join("f.bak")).unwrap(), b"a\n");
        assert_eq!(mode(&f), m);
        assert_eq!(names(dir.path()), ["f", "f.bak"]);
        fs::remove_file(&f).unwrap();
        fs::remove_file(dir.path().join("f.bak")).unwrap();
    }
}

/// Like GNU sed without `--follow-symlinks` and like Blood: the link becomes a file.
#[test]
fn in_place_replaces_a_symlink_and_a_hard_link() {
    let dir = tempfile::tempdir().unwrap();
    let at = |n: &str| dir.path().join(n);
    fs::write(at("target"), "a\n").unwrap();
    symlink("target", at("link")).unwrap();
    fs::hard_link(at("target"), at("hard")).unwrap();
    assert!(
        sed(dir.path(), &["-i", "s/a/b/", "link", "hard"], b"")
            .status
            .success()
    );
    assert!(fs::symlink_metadata(at("link")).unwrap().is_file());
    assert_eq!(fs::read(at("link")).unwrap(), b"b\n");
    assert_eq!(fs::read(at("hard")).unwrap(), b"b\n");
    assert_eq!(fs::read(at("target")).unwrap(), b"a\n");
    assert_ne!(
        fs::metadata(at("hard")).unwrap().ino(),
        fs::metadata(at("target")).unwrap().ino()
    );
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
    fs::write(&f, "a\n").unwrap();
    set_mode(&sub, 0o555);
    let out = sed(dir.path(), &["-i", "s/a/b/", "sub/f"], b"");
    set_mode(&sub, 0o755);
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "hsed: couldn't edit sub/f: cannot create temporary file\n"
    );
    set_mode(&f, 0);
    let out = sed(dir.path(), &["-i", "s/a/b/", "sub/f"], b"");
    set_mode(&f, 0o644);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "hsed: can't read sub/f: cannot open input file\n"
    );
    // A runtime error in the middle of the file.
    fs::write(&f, "a\na\n").unwrap();
    let out = sed(
        dir.path(),
        &["-i", "s/a/b/;2s/\\(b\\)/\\1/;2//s//\\2/", "sub/f"],
        b"",
    );
    assert_ne!(out.status.code(), Some(0));
    assert_eq!(fs::read(&f).unwrap(), b"a\na\n");
    assert_eq!(names(&sub), ["f"]);
}

#[test]
fn special_files_are_not_edited_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let out = sed(dir.path(), &["-i", "p", "/dev/null"], b"");
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "hsed: couldn't edit /dev/null: not a regular file\n"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_device_is_a_write_error() {
    let status = Command::new(env!("CARGO_BIN_EXE_hsed"))
        .args(["p", "/etc/passwd"])
        .stdout(fs::File::create("/dev/full").unwrap())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(4));
}

#[test]
fn long_file_names_leave_room_for_the_temporary() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["n".repeat(255), "é".repeat(120)] {
        fs::write(dir.path().join(&name), "a\n").unwrap();
        let out = sed(dir.path(), &["-i", "s/a/b/", &name], b"");
        assert!(out.status.success(), "{out:?}");
        assert_eq!(fs::read(dir.path().join(&name)).unwrap(), b"b\n");
    }
}

/// Runs the program with standard descriptors of the wrong direction: `/dev/null`, but only for writing or only for reading.
fn with_unusable(
    dir: &Path,
    args: &[&str],
    closed: &'static [i32],
) -> (Option<i32>, String, String) {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(env!("CARGO_BIN_EXE_hsed"));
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

/// Expected values come from `bsed`.
#[test]
fn unusable_standard_streams_are_errors() {
    let none = String::new;
    let write = || "hsed: write error\n".to_string();
    let info = || "hsed: write error: Bad file descriptor\n".to_string();
    let read = |what: &str| format!("hsed: {what}: Bad file descriptor\n");
    let twice = || "a\na\n".to_string();
    check_unusable(vec![
        (&["p", "t"], &[1], 4, none(), write()),
        (&["s/a/b/", "t"], &[1], 4, none(), write()),
        (&["1{p;p}", "t"], &[1], 4, none(), write()),
        (&["-n", "w /dev/stdout", "t"], &[1], 4, none(), write()),
        (&["p", "t"], &[0, 1], 4, none(), write()),
        (&["--help"], &[1], 4, none(), info()),
        (&["--version"], &[1], 4, none(), info()),
        // Nothing to print, so nothing is lost.
        (&["d", "t"], &[1], 0, none(), none()),
        (&["-i", "s/a/a/", "t"], &[0, 1, 2], 0, none(), none()),
        (&["p"], &[0], 4, none(), read("read error")),
        (&["s/a/b/"], &[0], 4, none(), read("read error")),
        (&["-u", "p"], &[0], 4, none(), read("read error on -")),
        (&["$!d"], &[0], 4, none(), read("read error on -")),
        (
            &["-f", "-", "t"],
            &[0],
            4,
            none(),
            read("couldn't read standard input"),
        ),
        (&["p", "t"], &[0], 0, twice(), none()),
        (&["p", "t"], &[2], 0, twice(), none()),
        (&["p", "t"], &[0, 1, 2], 4, none(), none()),
    ]);
}

/// A file opened by the script must not take over the number of a closed stream. `bsed` lets that
/// happen: it prints into the `w` file, or into the file being edited, and reports success.
#[test]
fn output_never_lands_in_a_file_that_took_a_closed_descriptor() {
    let dir = tempfile::tempdir().unwrap();
    let t = dir.path().join("t");
    fs::write(&t, "a\n").unwrap();
    for args in ["'w out' t", "-i 'w /dev/stdout' t"] {
        // `/dev/null` stands in the place of the closed stream.
        let out = Command::new("/bin/sh")
            .args(["-c", &format!("\"$0\" {args} >&-")])
            .arg(env!("CARGO_BIN_EXE_hsed"))
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_eq!((out.status.code(), &out.stderr[..]), (Some(0), &b""[..]));
        assert_eq!(fs::read(&t).unwrap(), b"a\n");
    }
    assert_eq!(fs::read(dir.path().join("out")).unwrap(), b"a\n");
    assert_eq!(names(dir.path()), ["out", "t"]);
}
