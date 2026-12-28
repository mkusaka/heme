//! In-place edits, links, permissions and descriptors.
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn htoml(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_htoml"));
    c.args(args).current_dir(dir).stdin(Stdio::null());
    c
}

fn run(dir: &Path, args: &[&str]) -> (i32, String, String) {
    text(&htoml(dir, args).output().unwrap())
}

fn text(o: &Output) -> (i32, String, String) {
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.code().unwrap(), s(&o.stdout), s(&o.stderr))
}

fn names(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).unwrap();
    let mut names: Vec<_> = entries
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().mode() & 0o7777
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn in_place_replaces_the_file_and_keeps_its_permissions() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("f");
    std::fs::write(&f, "a=1\n").unwrap();
    set_mode(&f, 0o754);
    let inode = std::fs::metadata(&f).unwrap().ino();
    assert_eq!(run(d.path(), &["set", "-i", "a=1", "f"]).0, 0);
    // Nothing changed, so nothing was written.
    assert_eq!(std::fs::metadata(&f).unwrap().ino(), inode);
    assert_eq!(run(d.path(), &["fmt", "-i", "f"]).0, 0);
    assert_eq!(std::fs::read(&f).unwrap(), b"a = 1\n");
    assert_ne!(std::fs::metadata(&f).unwrap().ino(), inode);
    assert_eq!(mode(&f), 0o754);
    assert_eq!(names(d.path()), ["f"]);
}

#[test]
fn in_place_edits_what_a_link_points_to() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    std::fs::write(d.path().join("sub/real"), "a=1\n").unwrap();
    symlink("sub/real", d.path().join("one")).unwrap();
    symlink("one", d.path().join("two")).unwrap();
    symlink("nothing", d.path().join("dangling")).unwrap();
    assert_eq!(run(d.path(), &["set", "-i", "a=2", "two"]).0, 0);
    assert_eq!(std::fs::read(d.path().join("sub/real")).unwrap(), b"a=2\n");
    assert_eq!(names(&d.path().join("sub")), ["real"]);
    let link = std::fs::read_link(d.path().join("two")).unwrap();
    assert_eq!(link, Path::new("one"));
    let (code, _, err) = run(d.path(), &["set", "-i", "a=2", "dangling"]);
    assert_eq!(
        (code, &*err),
        (2, "htoml: dangling: No such file or directory\n")
    );
}

#[test]
fn output_replaces_a_link_and_creates_private_files() {
    let d = tempfile::tempdir().unwrap();
    let path = |n: &str| d.path().join(n);
    std::fs::write(path("f"), "a=1\n").unwrap();
    set_mode(&path("f"), 0o644);
    symlink("f", path("link")).unwrap();
    for out in ["link", "new"] {
        assert_eq!(run(d.path(), &["fmt", "-o", out, "f"]).0, 0);
        assert!(std::fs::symlink_metadata(path(out)).unwrap().is_file());
        assert_eq!(mode(&path(out)), 0o600);
    }
    assert_eq!(std::fs::read(path("f")).unwrap(), b"a=1\n");
    assert_eq!(run(d.path(), &["fmt", "-o", "/dev/null", "f"]).0, 0);
}

#[test]
fn a_failed_save_leaves_the_file_alone() {
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("f"), "a=1\n").unwrap();
    set_mode(&sub, 0o555);
    // Root ignores permissions.
    let as_root = std::fs::write(sub.join("probe"), "").is_ok();
    let result = run(d.path(), &["set", "-i", "a=2", "sub/f"]);
    set_mode(&sub, 0o755);
    if !as_root {
        assert_eq!(result.0, 2);
        assert_eq!(result.2, "htoml: sub/f: Permission denied\n");
        assert_eq!(names(&sub), ["f"]);
        assert_eq!(std::fs::read(sub.join("f")).unwrap(), b"a=1\n");
    }
}

#[test]
fn long_names_can_be_edited() {
    let d = tempfile::tempdir().unwrap();
    let name = "é".repeat(127);
    std::fs::write(d.path().join(&name), "a=1\n").unwrap();
    assert_eq!(run(d.path(), &["set", "-i", "a=2", &name]).0, 0);
    assert_eq!(std::fs::read(d.path().join(&name)).unwrap(), b"a=2\n");
    assert_eq!(names(d.path()), [name]);
}

#[test]
fn in_place_does_not_wait_for_a_fifo() {
    let d = tempfile::tempdir().unwrap();
    let made = Command::new("mkfifo").arg(d.path().join("p")).status();
    assert!(made.unwrap().success());
    let (code, _, err) = run(d.path(), &["fmt", "-i", "p"]);
    assert_eq!((code, &*err), (2, "htoml: p: Invalid argument\n"));
}

#[test]
fn a_fifo_can_be_read() {
    let d = tempfile::tempdir().unwrap();
    let fifo = d.path().join("p");
    let made = Command::new("mkfifo").arg(&fifo).status();
    assert!(made.unwrap().success());
    let child = htoml(d.path(), &["p"]).stdout(Stdio::piped()).spawn();
    std::fs::write(&fifo, "a = 1\n").unwrap();
    let o = child.unwrap().wait_with_output().unwrap();
    assert_eq!(text(&o), (0, "{\"a\":1}\n".into(), String::new()));
}

#[test]
fn a_reader_that_goes_away_is_not_an_error() {
    let d = tempfile::tempdir().unwrap();
    let body: String = (0..200_000).map(|i| format!("key{i} = {i}\n")).collect();
    std::fs::write(d.path().join("f"), body).unwrap();
    for args in [&["f"][..], &["fmt", "f"], &["set", "a=1", "f"]] {
        let mut c = htoml(d.path(), args);
        let mut child = c
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let o = child.wait_with_output().unwrap();
        assert_eq!(text(&o), (0, String::new(), String::new()));
    }
}

#[test]
fn an_unwritable_stdout_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    let mut c = htoml(d.path(), &["set", "a=1"]);
    // SAFETY: the calls are async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY), 1);
            Ok(())
        })
    };
    let (code, _, err) = text(&c.output().unwrap());
    assert_eq!((code, &*err), (2, "htoml: <stdout>: Bad file descriptor\n"));
}

#[test]
fn stdin_is_read_in_pieces() {
    let d = tempfile::tempdir().unwrap();
    let mut child = htoml(d.path(), &["--get", "b"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for part in ["a = 1\nb", " = [1,\n", "2]\n"] {
        stdin.write_all(part.as_bytes()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    drop(stdin);
    let o = child.wait_with_output().unwrap();
    assert_eq!(text(&o).1, "[1,2]\n");
}
