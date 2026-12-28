//! Large inputs, threads, pipes and descriptors.
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};

fn hfzf(args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hfzf"));
    c.args(args).stdin(Stdio::null());
    c
}

fn text(o: &Output) -> (i32, String, String) {
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (o.status.code().unwrap(), s(&o.stdout), s(&o.stderr))
}

/// Above the size from which several threads are used.
fn large() -> String {
    let dirs = ["src", "lib", "foo/bar", "Test", "über"];
    let line = |i: usize| {
        format!(
            "{}/file_{}.rs\n",
            dirs[i % 5],
            i.wrapping_mul(7919) % 100_003
        )
    };
    (0..90_000).map(line).collect()
}

#[test]
fn the_number_of_threads_does_not_change_the_result() {
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), large()).unwrap();
    let path = f.path().to_str().unwrap();
    for args in [
        &["-f", "src7"][..],
        &["-f", "foo 9$ | 7.rs", "--limit", "500"],
        &["-f", "bar", "--limit", "7"],
    ] {
        let run = |j: &str| {
            let args = [args, &["--score", j, path]].concat();
            hfzf(&args).output().unwrap()
        };
        let one = run("-j1");
        assert_eq!(one.status.code(), Some(0));
        assert!(!one.stdout.is_empty());
        for j in ["-j2", "-j5", "-j8"] {
            assert!(run(j).stdout == one.stdout, "{args:?} {j}");
        }
    }
}

#[test]
fn a_limit_gives_the_start_of_the_whole_ranking() {
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), large()).unwrap();
    let path = f.path().to_str().unwrap();
    let run = |args: &[&str]| {
        let o = hfzf(&[args, &["-f", "f1", path]].concat()).output();
        text(&o.unwrap()).1
    };
    let all = run(&[]);
    for n in [1, 100, 5000] {
        let start: String = all.split_inclusive('\n').take(n).collect();
        assert!(run(&["--limit", &n.to_string()]) == start, "{n}");
    }
}

#[test]
fn a_reader_that_goes_away_is_not_an_error() {
    let f = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(f.path(), large()).unwrap();
    let path = f.path().to_str().unwrap();
    for args in [&["rs", path][..], &["--no-sort", "rs", path], &["", path]] {
        let mut child = hfzf(args)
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
    let mut c = hfzf(&["--help"]);
    // SAFETY: the calls are async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY), 1);
            Ok(())
        })
    };
    let (code, _, err) = text(&c.output().unwrap());
    assert_eq!((code, &*err), (2, "hfzf: <stdout>: Bad file descriptor\n"));
}

#[test]
fn an_unreadable_stdin_is_an_error() {
    let mut c = hfzf(&["a"]);
    // SAFETY: the calls are async-signal-safe.
    unsafe {
        c.pre_exec(|| {
            libc::dup2(libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY), 0);
            Ok(())
        })
    };
    let (code, _, err) = text(&c.output().unwrap());
    assert_eq!((code, &*err), (2, "hfzf: <stdin>: Bad file descriptor\n"));
}

#[test]
fn stdin_is_read_in_pieces() {
    let mut child = hfzf(&["ab"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for part in ["xa", "b\na", "b"] {
        stdin.write_all(part.as_bytes()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    drop(stdin);
    let o = child.wait_with_output().unwrap();
    assert_eq!(text(&o), (0, "ab\nxab\n".into(), String::new()));
}
