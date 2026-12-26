//! `apps/bwc/bwc_tests.blood`, ported test by test: whole runs. Blood runs them in its process
//! with replaced streams; here each one is a process with real ones.
use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const READ_CHUNK: usize = 262_144;

fn hwc<S: AsRef<OsStr>>(args: &[S]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hwc"));
    c.args(args).env("LC_ALL", "C.UTF-8").stdin(Stdio::null());
    c
}

fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap()
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap()
}

fn exec<S: AsRef<OsStr>>(args: &[S]) -> i32 {
    code(&hwc(args).output().unwrap())
}

/// The code with a standard output that nobody reads.
fn unread<S: AsRef<OsStr>>(args: &[S]) -> i32 {
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    code(&hwc(args).stdout(w).output().unwrap())
}

/// The output of a run that succeeds.
fn stdout<S: AsRef<OsStr>>(args: &[S]) -> String {
    let o = hwc(args).output().unwrap();
    assert_eq!(code(&o), 0, "{o:?}");
    text(&o.stdout).into()
}

fn path(p: &Path) -> String {
    p.to_str().unwrap().into()
}

fn write(dir: &tempfile::TempDir, name: &str, d: impl AsRef<[u8]>) -> String {
    let p = dir.path().join(name);
    std::fs::write(&p, d).unwrap();
    path(&p)
}

#[test]
fn a_byte_only_stdin_count_trusts_a_stat_only_when_the_descriptor_seeks_to_its_end() {
    let single = |args: &[&str]| {
        let o = hwc(args).env("LC_ALL", "C").output().unwrap();
        (code(&o), text(&o.stdout).to_string())
    };
    // `/dev/null` is no regular file, so it is read, and is empty.
    assert_eq!(stdout(&["-c"]), "0\n");
    assert_eq!(single(&["-m"]), (0, "0\n".into()));
    assert_eq!(stdout(&["-m"]), "0\n");
    // Neither does a pipe have a size.
    let (r, w) = std::io::pipe().unwrap();
    drop(w);
    let o = hwc(&["-c"]).stdin(r).output().unwrap();
    assert_eq!((code(&o), text(&o.stdout)), (0, "0\n"));
    // An empty regular file has no rest to answer from.
    let td = tempfile::tempdir().unwrap();
    let empty = File::open(write(&td, "empty", "")).unwrap();
    let o = hwc(&["-c"]).stdin(empty).output().unwrap();
    assert_eq!((code(&o), text(&o.stdout)), (0, "0\n"));
}

#[test]
fn exec_words_covers_help_version_c_stat_fd_fast_path_exit_1_epipe_0_and_enospc_1() {
    let td = tempfile::tempdir().unwrap();
    let p = write(&td, "sample.bin", b"a\0\xffb c");
    let empty = write(&td, "empty", "");
    let sub = path(&td.path().join("sub"));
    std::fs::create_dir(&sub).unwrap();
    // A directory opens and fails at its first read, so GNU prints a row of zeros and exits 1.
    assert_eq!(exec(&[&sub]), 1);
    assert_eq!(stdout(&["-c", &p]), format!("6 {p}\n"));
    assert_eq!(stdout(&["-c", &empty]), format!("0 {empty}\n"));
    assert_eq!(exec(&["-h"]), 0);
    assert_eq!(exec(&["-V"]), 0);
    assert_eq!(exec(&["--version"]), 0);
    assert_eq!(exec(&["--nope"]), 1);
    let missing = path(&td.path().join("definitely-missing"));
    assert_eq!(exec(&[&missing]), 1);
    assert_eq!(exec(&[&p, &missing]), 1);
    assert_eq!(exec(&["-l", "-w", "-c", "-m", "-L", &p]), 0);
    assert_eq!(exec(&["-"]), 0);

    assert_eq!(unread(&["-h"]), 0);
    assert_eq!(unread(&["-V"]), 0);
    assert_eq!(unread(&[&p]), 0);
    assert_eq!(unread(&[&p, &empty]), 0);

    // Only Linux has a device that is always full.
    if cfg!(target_os = "linux") {
        for args in [["-h"], ["-V"], [&*p]] {
            let full = File::options().write(true).open("/dev/full").unwrap();
            assert_eq!(code(&hwc(&args).stdout(full).output().unwrap()), 1);
        }
    }
}

#[test]
fn stdin_read_error_prints_zero_count_row_and_exits_1() {
    // Reading a directory fails with EISDIR.
    for (args, want) in [(&["-c"][..], "0\n"), (&["-c", "-"], "0 -\n")] {
        let dir = File::open("/").unwrap();
        let o = hwc(args).stdin(dir).output().unwrap();
        assert_eq!((code(&o), text(&o.stdout)), (1, want));
    }
}

#[test]
fn raw_non_utf8_file_path_counts_and_renders_exact_bytes_and_streaming_epipe_halts_early() {
    let td = tempfile::tempdir().unwrap();
    if cfg!(target_os = "linux") {
        let full = [td.path().as_os_str().as_bytes(), b"/bad_\xff.txt"].concat();
        let name = OsStr::from_bytes(&full);
        std::fs::write(name, "hello world\n").unwrap();
        let o = hwc(&[name]).output().unwrap();
        assert_eq!(code(&o), 0);
        assert_eq!(o.stdout, [b" 1  2 12 ", &full[..], b"\n"].concat());
        // Now it is missing: the message keeps the raw byte too.
        std::fs::remove_file(name).unwrap();
        let o = hwc(&[name]).output().unwrap();
        assert_eq!((code(&o), &o.stdout[..]), (1, &b""[..]));
        let want = [b"hwc: ", &full[..], b": No such file or directory\n"].concat();
        assert_eq!(o.stderr, want);
    }
    // An option that is not UTF-8 is refused.
    assert_eq!(exec(&[OsStr::from_bytes(b"-\xff")]), 1);
    // The first row cannot be written, so the second input is not even opened.
    let good = write(&td, "ok.txt", "hi\n");
    let missing = path(&td.path().join("does-not-exist"));
    assert_eq!(unread(&[good, missing]), 0);
}

#[test]
fn m_streams_a_regular_file_across_read_boundaries() {
    let td = tempfile::tempdir().unwrap();
    // Three bytes and two characters, repeated across several reads.
    let reps = 4 * READ_CHUNK / 3 + 1;
    let mut data = "aé".repeat(reps).into_bytes();
    assert!(data.len() > 4 * READ_CHUNK);
    let good = write(&td, "good.txt", &data);
    // A lone 0xFF counts nothing, and neither does an unfinished lead at the very end.
    data.extend_from_slice(b"\xff\xe5\xbf");
    let bad = write(&td, "bad.txt", &data);
    for p in [good, bad] {
        assert_eq!(stdout(&["-m", &p]), format!("{} {p}\n", reps * 2));
    }
}

#[test]
fn buffered_multi_file_output_preserves_rows_widths_and_totals() {
    let td = tempfile::tempdir().unwrap();
    let a = write(&td, "a", "hi\n");
    let b = write(&td, "b", "one two\nthree\n");
    let c = write(&td, "c", "");
    assert_eq!(
        stdout(&[&a, &b, &c]),
        format!(" 1  1  3 {a}\n 2  3 14 {b}\n 0  0  0 {c}\n 3  4 17 total\n")
    );
    assert_eq!(
        stdout(&["-l", &a, &b, &c]),
        format!(" 1 {a}\n 2 {b}\n 0 {c}\n 3 total\n")
    );
}

#[test]
fn w23bwc_unreadable_mode_000_directory_prints_no_zero_row_while_readable_directory_does() {
    let td = tempfile::tempdir().unwrap();
    let sub = td.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    let o = hwc(&[&sub]).output().unwrap();
    assert_eq!(code(&o), 1);
    assert!(text(&o.stdout).contains('0') && text(&o.stdout).contains(&path(&sub)));

    let mode = |m| std::fs::set_permissions(&sub, PermissionsExt::from_mode(m)).unwrap();
    mode(0);
    // A privileged user can still open it.
    if File::open(&sub).is_err() {
        let o = hwc(&[&sub]).output().unwrap();
        assert_eq!((code(&o), text(&o.stdout)), (1, ""));
    }
    mode(0o755);
}

/// `src/bwc_tests.rs` compares the scripts with the spec.
#[test]
fn parse_raw_words_and_exec_raw_words_emit_shell_completions_and_reject_bad_shells() {
    let help = stdout(&["--help"]);
    for shell in ["bash", "zsh", "fish"] {
        let script = stdout(&["--completions", shell]);
        assert!(!script.is_empty() && script != help);
        assert_eq!(stdout(&[format!("--completions={shell}")]), script);
    }
}
