//! `std/test/layers_tests.blood`, the tests of the layers that are here.
use heme_rt::sys::env::Test as EnvTest;
use heme_rt::sys::stdio::{BrokenPipe, Capture, Full as FullStdio, Null as NullStdio};
use heme_rt::sys::*;
use heme_rt::*;
use libc::{EIO, ENOSPC};
use std::sync::Arc;

#[test]
fn stdio_null_reads_end_of_input_drops_every_write_and_is_never_a_tty() {
    let _l = NullStdio::provide();
    let mut buf = Vec::new();
    assert_eq!(stdio::read_in(&mut buf), Ok(0));
    assert!(buf.is_empty());
    stdio::write_out(b"hi").unwrap();
    stdio::eprintln("dropped");
    assert!(!stdio::is_tty(0) && !stdio::is_tty(1) && !stdio::is_tty(2));
}

#[test]
fn stdio_broken_pipe_fails_writes_broken_pipe_while_stderr_still_takes_a_line() {
    let _l = BrokenPipe::provide();
    assert_eq!(
        stdio::write_out(&[1]),
        Err(io(IoKind::BrokenPipe, "<stdout>"))
    );
    stdio::eprintln("still here");
    assert_eq!(stdio::read_in(&mut Vec::new()), Ok(0));
    assert!(!stdio::is_tty(1));
}

#[test]
fn stdio_full_fails_stdout_with_enospc_while_stderr_still_takes_a_line() {
    let _l = FullStdio::provide();
    assert_eq!(
        stdio::write_out(&[1]).unwrap_err().kind,
        IoKind::Other(ENOSPC)
    );
    stdio::eprintln("diagnostic survives");
    assert_eq!(stdio::read_in(&mut Vec::new()), Ok(0));
    assert!(!stdio::is_tty(1));
}

#[test]
fn stdio_capture_feeds_stdin_captures_stdout_and_stderr_without_draining_and_configures_tty() {
    let _l = Capture::provide();
    assert_eq!(Capture::stdin_left(), 0);
    Capture::feed_text("hello");
    Capture::feed(b"!");
    assert_eq!(Capture::stdin_left(), 6);
    let mut buf = Vec::new();
    assert_eq!(stdio::read_in(&mut buf), Ok(6));
    assert_eq!(buf, b"hello!");
    assert_eq!(Capture::stdin_left(), 0);
    stdio::write_out(b"out").unwrap();
    stdio::write_err_bytes(b"\xfferr").unwrap();
    stdio::eprintln("line");
    assert_eq!(Capture::stdout_text().unwrap(), "out");
    assert_eq!(Capture::stdout_text().unwrap(), "out");
    assert_eq!(Capture::stderr_bytes(), b"\xfferrline\n");
    assert!(!stdio::is_tty(1));
    Capture::set_tty(true);
    assert!(stdio::is_tty(1) && !stdio::is_tty(-1));
    Capture::clear_stdout();
    Capture::clear_stderr();
    assert!(Capture::stdout_bytes().is_empty() && Capture::stderr_bytes().is_empty());
}

#[test]
fn stdio_capture_keeps_invalid_utf8_as_bytes_and_text_reads_refuse_it() {
    let _l = Capture::provide();
    stdio::write_out(&[255]).unwrap();
    assert_eq!(Capture::stdout_bytes().len(), 1);
    assert!(Capture::stdout_text().is_err());
    Capture::feed(&[255]);
    let mut buf = Vec::new();
    assert_eq!(stdio::read_in(&mut buf), Ok(1));
    assert_eq!(buf, [255]);
}

struct FailStdinForwardOut;
impl Stdio for FailStdinForwardOut {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(io_of(EIO, "<stdin>"))
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        stdio::write_out(bytes)
    }
}

#[test]
fn stdio_capture_and_env_test_start_fresh_and_isolate_nested_scopes() {
    {
        let _outer = Capture::provide();
        Capture::feed_text("outer-in");
        stdio::write_out(b"A").unwrap();
        {
            let _inner = Capture::provide();
            assert_eq!(Capture::stdin_left(), 0);
            assert!(Capture::stdout_bytes().is_empty());
            Capture::feed_text("inner");
            stdio::write_out(b"B").unwrap();
            assert_eq!(Capture::stdout_text().unwrap(), "B");
        }
        assert_eq!(Capture::stdin_left(), 8);
        assert_eq!(Capture::stdout_text().unwrap(), "A");
        {
            let _l = STDIO.provide(Arc::new(FailStdinForwardOut));
            assert!(stdio::read_in(&mut Vec::new()).is_err());
            stdio::write_out(b"C").unwrap();
            assert_eq!(Capture::stdout_text().unwrap(), "AC");
        }
        assert_eq!(Capture::stdout_text().unwrap(), "AC");
    }
    {
        let _l = Capture::provide();
        assert!(Capture::stdin_left() == 0 && Capture::stdout_bytes().is_empty());
    }
    {
        let _outer = EnvTest::provide();
        EnvTest::set("OUTER", "1");
        EnvTest::push_arg("o");
        {
            let _inner = EnvTest::provide();
            assert_eq!(EnvTest::var_count(), 0);
            assert_eq!(env::var("OUTER"), None);
            assert_eq!(env::arg(0), None);
            EnvTest::set("INNER", "2");
            assert_eq!(EnvTest::var_count(), 1);
        }
        assert_eq!(EnvTest::var_count(), 1);
        assert_eq!(env::var("OUTER").as_deref(), Some("1"));
        assert_eq!(env::var("INNER"), None);
    }
    let _l = EnvTest::provide();
    assert_eq!(EnvTest::var_count(), 0);
    assert_eq!(env::var("OUTER"), None);
}

#[test]
fn env_test_seeds_variables_arguments_and_host_name_from_memory() {
    let _l = EnvTest::provide();
    assert_eq!(env::var("HOME"), None);
    EnvTest::set("HOME", "/home/test");
    EnvTest::set("TERM", "dumb");
    assert_eq!(EnvTest::var_count(), 2);
    assert_eq!(env::var("HOME").as_deref(), Some("/home/test"));
    EnvTest::unset("TERM");
    assert_eq!(EnvTest::var_count(), 1);
    assert_eq!(env::var("TERM"), None);
    assert_eq!(env::arg(0), None);
    EnvTest::push_arg("--verbose");
    EnvTest::push_arg("path");
    assert_eq!(env::arg(0).as_deref(), Some("--verbose"));
    assert_eq!(env::arg(1).as_deref(), Some("path"));
    assert_eq!(env::arg(2), None);
    EnvTest::push_arg_bytes(b"\xff");
    assert_eq!(env::arg(2).as_deref(), Some("\u{fffd}"));
    assert_eq!(env::arg_bytes(2).as_deref(), Some(&b"\xff"[..]));
    assert_eq!(env::hostname().unwrap(), "test-host");
    EnvTest::set_hostname("box");
    assert_eq!(env::hostname().unwrap(), "box");
    EnvTest::clear_args();
    assert_eq!(env::arg(0), None);
}
