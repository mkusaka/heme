//! Behavior that depends on descriptors, pipes and large files.
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const ABC: &str = "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85";

fn hhash(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hhash"));
    c.args(args).current_dir(dir).stdin(Stdio::null());
    c
}

fn text(o: &Output) -> (Option<i32>, String, String) {
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.code(), s(&o.stdout), s(&o.stderr))
}

fn dir(files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, body) in files {
        std::fs::write(d.path().join(name), body).unwrap();
    }
    d
}

#[test]
fn an_unwritable_stdout_is_an_error() {
    let d = dir(&[("a", b"abc")]);
    let mut c = hhash(d.path(), &["a"]);
    // SAFETY: the calls are async-signal-safe and touches only the child.
    unsafe {
        c.pre_exec(|| {
            libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY), 1);
            Ok(())
        });
    }
    let want = "hhash: <stdout>: Bad file descriptor\n";
    assert_eq!(
        text(&c.output().unwrap()),
        (Some(2), String::new(), want.into())
    );
}

/// Runs `args` with a standard output nobody reads.
fn unread(d: &Path, args: &[&str]) -> Option<i32> {
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    hhash(d, args).stdout(w).status().unwrap().code()
}

#[test]
fn an_early_close_keeps_the_result_of_a_check() {
    let bad = format!("{ABC}  a\n{ABC}  b\n");
    let d = dir(&[("a", b"abc"), ("b", b"b"), ("list", bad.as_bytes())]);
    assert_eq!(unread(d.path(), &["a", "b"]), Some(0));
    assert_eq!(unread(d.path(), &["-c", "list"]), Some(1));
}

/// As in Blood: the row of a file that is done waits for the input behind it.
#[test]
fn rows_come_out_after_an_input_that_is_still_open() {
    use std::os::fd::AsRawFd;
    let d = dir(&[("a", b"abc")]);
    let mut c = hhash(d.path(), &["a", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // More than a pipe holds: once all of it is written, the program is reading this input, and `a` is done.
    let mut input = c.stdin.take().unwrap();
    input.write_all(&vec![b'x'; 4 << 20]).unwrap();
    let mut out = libc::pollfd {
        fd: c.stdout.as_ref().unwrap().as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `out` is one live entry, and the call waits for nothing.
    assert_eq!(unsafe { libc::poll(&mut out, 1, 0) }, 0);
    drop(input);
    let o = c.wait_with_output().unwrap();
    let rows: Vec<&[u8]> = o.stdout.split_inclusive(|&b| b == b'\n').collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], format!("{ABC}  a\n").as_bytes());
    assert!(rows[1].ends_with(b"  -\n"));
    assert!(o.status.success());
}

#[test]
fn a_large_file_hashes_the_same_from_every_source() {
    let data: Vec<u8> = (0..5_000_001u32).map(|i| (i % 251) as u8).collect();
    let d = dir(&[("big", &data)]);
    let row = |o: Output| text(&o).1[..64].to_string();
    for alg in ["--blake3", "--sha256"] {
        let by_name = row(hhash(d.path(), &[alg, "big"]).output().unwrap());
        let mut f = std::fs::File::open(d.path().join("big")).unwrap();
        let redirected = row(hhash(d.path(), &[alg])
            .stdin(f.try_clone().unwrap())
            .output()
            .unwrap());
        assert_eq!(f.stream_position().unwrap(), data.len() as u64);
        let mut c = hhash(d.path(), &[alg])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(&data).unwrap();
        assert_eq!(by_name, redirected);
        assert_eq!(by_name, row(c.wait_with_output().unwrap()));
        // From the middle of a file, only the rest is hashed.
        f.seek(SeekFrom::Start(4_999_998)).unwrap();
        let rest = row(hhash(d.path(), &[alg]).stdin(f).output().unwrap());
        std::fs::write(d.path().join("tail"), &data[4_999_998..]).unwrap();
        assert_eq!(rest, row(hhash(d.path(), &[alg, "tail"]).output().unwrap()));
    }
}

/// Lines over 1 MiB are malformed, or skipped when they are comments, and keep the numbering.
#[test]
fn list_lines_have_a_length_limit() {
    let fits = format!("{ABC}  {}\n", "z".repeat(1024 * 1024 - 66));
    let over = format!("{ABC}  {}\n", "z".repeat(1024 * 1024 - 65));
    let comment = format!("#{}\n", "z".repeat(1024 * 1024));
    let list = format!("{over}{comment}{ABC}  a\n{fits}junk\n");
    let d = dir(&[("a", b"abc"), ("list", list.as_bytes())]);
    let (code, out, err) = text(&hhash(d.path(), &["-c", "list"]).output().unwrap());
    assert_eq!(code, Some(1));
    assert!(out.starts_with("a: OK\nzzz") && out.ends_with("z: FAILED open or read\n"));
    let lines: Vec<&str> = err.lines().filter(|l| l.contains("list:")).collect();
    assert_eq!(
        lines,
        [
            "hhash: list: 1: improperly formatted checksum line",
            "hhash: list: 5: improperly formatted checksum line"
        ]
    );
}
