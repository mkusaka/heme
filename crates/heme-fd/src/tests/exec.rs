//! `exec_tests.blood`: how the output of a command is passed on, and its exit codes.

use super::support::*;
use crate::exec::{self, Exec, Finished, Stop, forward};
use crate::walk::ExtFilter;

fn output(stdout: &str, stderr: &[u8]) -> Finished {
    Finished {
        stdout: stdout.into(),
        stderr: stderr.to_vec(),
        ok: true,
    }
}

fn forward_out(output: Finished) -> Result<bool, Stop> {
    captured(|| forward(Ok(output)))
}

/// Where the name that starts at `from` ends: at its NUL, or at `to`. Blood wrote this search by
/// hand; the listing of `heme_walk` uses `memchr`.
fn name_end(bytes: &[u8], from: usize, to: usize) -> usize {
    memchr::memchr(0, &bytes[from..to]).map_or(to, |at| from + at)
}

/// forward_out distinguishes Ok, Epipe, and non-EPIPE stdout write errors
#[test]
fn forward_out_distinguishes_ok_epipe_and_non_epipe_stdout_write_errors() {
    let sample = || output("hello\n", b"");
    assert_eq!(forward_out(sample()), Ok(true));
    assert_eq!(stdout_text(), "hello\n");
    assert_eq!(stderr_text(), "");

    clear_stderr();
    set_stdout(Stdout::Fails(libc::EPIPE));
    assert_eq!(forward_out(sample()), Err(Stop::Closed));
    assert_eq!(stderr_text(), "");

    clear_stderr();
    set_stdout(Stdout::Fails(libc::ENOSPC));
    assert_eq!(forward_out(sample()), Err(Stop::Failed));
    assert!(stderr_text().contains("hfd: could not forward a command's output"));

    assert_eq!(forward_out(output("", b"")), Ok(true));
}

/// forward_out writes raw child stderr bytes through Stdio and ignores stderr write errors
#[test]
fn forward_out_writes_raw_child_stderr_bytes_through_stdio_and_ignores_stderr_write_errors() {
    let sample = || output("out\n", b"err\xff\x00\n");
    assert_eq!(forward_out(sample()), Ok(true));
    assert_eq!(stdout_bytes(), b"out\n");
    assert_eq!(stderr_bytes(), b"err\xff\x00\n");

    clear_stdout();
    clear_stderr();
    set_stdout(Stdout::Fails(libc::EPIPE));
    assert_eq!(forward_out(sample()), Err(Stop::Closed));
    assert_eq!(stderr_bytes(), b"");

    clear_stdout();
    clear_stderr();
    set_stdout(Stdout::Tape);
    set_stderr_fails(true);
    assert_eq!(forward_out(sample()), Ok(true));
    assert_eq!(stdout_bytes(), b"out\n");
    assert_eq!(stderr_bytes(), b"");
}

/// Exec.run and Exec.run_many exit 0 on Epipe and 1 on non-EPIPE stdout write failure
#[test]
fn exec_run_and_exec_run_many_exit_0_on_epipe_and_1_on_non_epipe_stdout_write_failure() {
    let exec = |words: Words, batch| Exec::parse(&words, batch).unwrap();
    let one = [exec(words!["echo", "ok:{}"], false)];
    let batch = [exec(words!["echo", "batch:{}"], true)];
    let stacked = [
        exec(words!["echo", "ok:{}"], false),
        exec(words!["echo", "next:{}"], false),
    ];
    let run = |specs: &[Exec], stdout| {
        clear_stderr();
        set_stdout(stdout);
        let code = captured(|| exec::run(specs, b"alpha\0beta", 1, None, 0));
        (code, stderr_text())
    };
    let lost = "hfd: could not forward a command's output";

    let closed = Stdout::Fails(libc::EPIPE);
    let full = Stdout::Fails(libc::ENOSPC);
    assert_eq!(run(&one, closed), (0, String::new()));
    let (code, err) = run(&one, full);
    assert!(code == 1 && err.contains(lost));

    let (code, err) = run(&batch, full);
    assert!(code == 1 && err.contains(lost));

    assert_eq!(run(&stacked, closed), (0, String::new()));
    let (code, err) = run(&stacked, full);
    assert!(code == 1 && err.contains(lost));
}

/// fast batch helpers: ExtFilter widths and SIMD cstr_end
#[test]
fn fast_batch_helpers_extfilter_widths_and_simd_cstr_end() {
    for (ext, good, bad) in [
        ("", "a.", "."),
        ("c", "a.C", ".c"),
        ("RS", "a.Rs", "ars"),
        ("txt", "f.TXT", ".txt"),
        ("Toml", "a.TOML", "a.tom"),
        ("blood", "main.BLOOD", "main.bloo"),
        ("custom", "x.Custom", "x.custo"),
        ("RS", "a.RS", "a.xs"),
        ("txt", "f.txt", "f.axt"),
        ("txt", "f.txt", "f_txt"),
        ("Toml", "a.toml", "a.xoml"),
        ("blood", "main.blood", "main.bxood"),
        ("custom", "x.custom", "x.cuxtom"),
        ("mp4", "a.MP4", "a.mq4"),
        ("7z", "a.7Z", "a.8z"),
    ] {
        let filter = ExtFilter::new(&words![ext]);
        assert!(filter.matches(good.as_bytes()), "{ext} {good}");
        assert!(!filter.matches(bad.as_bytes()), "{ext} {bad}");
    }

    for len in [1, 5, 15, 16, 17, 31, 32, 33, 40, 48, 70] {
        let bytes = [&vec![b'a'; len][..], b"\0z\0"].concat();
        assert_eq!(name_end(&bytes, 0, bytes.len()), len);
    }
    // A start past an earlier NUL, and an end before the next one.
    for len in [40, 48, 70] {
        let mut bytes = vec![b'a'; 96];
        bytes[2] = 0;
        bytes[7 + len] = 0;
        assert_eq!(name_end(&bytes, 7, 96), 7 + len);
        assert_eq!(name_end(&bytes, 7, 7 + len - 5), 7 + len - 5);
    }
    let mut bytes = vec![b'a'; 52];
    bytes[40] = 0;
    assert_eq!(name_end(&bytes, 0, 52), 40);
    assert_eq!(name_end(&bytes, 0, 36), 36);
    let bytes = vec![b'x'; 72];
    assert_eq!(name_end(&bytes, 0, 72), 72);
    assert_eq!(name_end(&bytes, 5, 50), 50);
    assert_eq!(name_end(&bytes, 0, 48), 48);
    assert_eq!(name_end(b"abcdef", 0, 6), 6);
}
