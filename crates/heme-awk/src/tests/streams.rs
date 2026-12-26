//! Port of `streams_tests.blood`: buffered output, redirections and pipes.

use super::*;
use crate::regex;
use crate::tests::*;

fn table() -> Streams {
    Streams::new(false)
}

/// Lets commands run for real.
fn with_processes() -> MemFs {
    let fs = MemFs::new();
    crate::sys::with(|w| w.processes = true);
    fs
}

fn written_to_stdout(fs: &MemFs) -> String {
    lossy(fs.stdout())
}

/// The next record of an open input.
fn next(st: &mut Streams, i: usize, utf8: bool) -> Option<Vec<u8>> {
    let rdr = &mut st.inputs[i].reader;
    let mut cache = regex::Cache::new(utf8, false, 0);
    let r = rdr.next(b"\n", &mut cache, utf8).unwrap();
    r.map(|(lo, hi)| rdr.data()[lo..hi].to_vec())
}

fn vacant(st: &Streams) -> usize {
    st.files.iter().filter(|f| f.is_none()).count()
}

fn is_open(st: &Streams, i: usize) -> bool {
    st.files[i].as_ref().is_some_and(|f| f.file.is_some())
}

/// Blood queues ranges of the input buffer and joins adjacent ones before it copies them.
/// Here text is copied to the output buffer at once and written when that is full.
#[test]
fn streams_outbuf_borrowed_coalescing_and_flush_pending_borrow() {
    let fs = MemFs::new();
    let mut st = table();
    let rv = b"alpha\nbeta\ngamma\ndelta\n";
    for (at, len) in [(0, 6), (6, 5)] {
        st.write(Redir::Trunc, b"/dev/stdout", &rv[at..at + len])
            .unwrap();
    }
    assert!(st.out.len() == 11 && fs.stdout().is_empty());
    st.write(Redir::Trunc, b"/dev/stdout", &rv[17..23]).unwrap();
    assert!(st.out.len() == 17);
    st.flush_all().unwrap();
    st.close_all();
    assert!(written_to_stdout(&fs) == "alpha\nbeta\ndelta\n");
}

#[test]
fn streams_file_trunc_append_fflush_close_and_slot_reuse() {
    let fs = MemFs::new();
    let mut st = table();
    st.write(Redir::Trunc, b"/out.txt", b"line1\n").unwrap();
    st.write(Redir::Trunc, b"/out.txt", b"line2\n").unwrap();
    assert!(st.fflush(b"/out.txt") == 0);
    assert!(st.fflush(b"/missing.txt") == -1);
    assert!(eq(fs.read("/out.txt"), "line1\nline2\n"));
    assert!(st.close(b"/out.txt") == 0);
    assert!(st.close(b"/out.txt") == -1);
    assert!(vacant(&st) == 1);

    // Opening it again for append takes the vacant slot.
    st.write(Redir::Append, b"/out.txt", b"line3\n").unwrap();
    assert!(vacant(&st) == 0);
    assert!(st.files.len() == 1);
    assert!(st.fflush(b"") == 0);
    assert!(eq(fs.read("/out.txt"), "line1\nline2\nline3\n"));
    st.close_all();
}

/// Blood checks for safe mode again when a stream is opened. Here the parser is the only
/// place that does, and nothing it accepts can get further.
#[test]
fn streams_safe_mode_process_test_refusal_empty_command_dev_stdout_and_raw_dev_stderr() {
    let fs = MemFs::new();
    for src in [
        r#"BEGIN { print "a" > "/x" }"#,
        r#"BEGIN { print "a" >> "/x" }"#,
        r#"BEGIN { print "a" | "cat" }"#,
        r#"BEGIN { getline < "/x" }"#,
        r#"BEGIN { "cat" | getline }"#,
        r#"BEGIN { system("id") }"#,
    ] {
        let r = crate::parser::parse(src.as_bytes(), false, UTF8, true);
        assert!(r.is_err_and(|e| e.safe));
    }

    let mut st = table();
    assert!(st.write(Redir::Trunc, b"", b"a").is_err());
    assert!(st.write(Redir::Pipe, b"", b"a").is_err());
    assert!(st.input(b"", true).is_err());

    // Commands cannot be started here.
    let denied = st.write(Redir::Pipe, b"cat", b"a");
    assert!(denied.is_err_and(|e| !e.safe));
    assert!(st.pipes.is_empty());
    assert!(st.input(b"echo hi", true).unwrap().is_none());
    assert!(st.system(b"true").unwrap() == -1);
    assert!(st.system(b"").unwrap() == 0);

    st.write(Redir::Trunc, b"/dev/stdout", b"hello\n").unwrap();
    st.write(Redir::Trunc, b"/dev/stderr", b"\xff\x00\x80A")
        .unwrap();
    st.flush_all().unwrap();
    st.close_all();
    assert!(written_to_stdout(&fs) == "hello\n");
    assert!(eq(fs.stderr(), b"\xff\x00\x80A"));
}

#[test]
fn streams_ensure_in_file_flushes_matching_open_output_file_and_returns_none_on_missing() {
    let _fs = MemFs::new();
    let mut st = table();
    assert!(st.input(b"/nope.txt", false).unwrap().is_none());
    st.write(Redir::Trunc, b"/rw.txt", b"first\nsecond\n")
        .unwrap();
    let i = st.input(b"/rw.txt", false).unwrap().unwrap();
    assert!(next(&mut st, i, UTF8).unwrap() == b"first");
    assert!(st.close(b"/rw.txt") == 0);
    assert!(st.close(b"/rw.txt") == 0);
    assert!(st.close(b"/rw.txt") == -1);
    st.close_all();
}

/// Closed pipes leave the list, so there are no slots to use again.
#[test]
fn streams_output_pipe_write_fflush_close_wait_status_slot_reuse_stdout_flush_and_close_all() {
    let fs = with_processes();
    let cmd1 = format!("cat > '{}'", fs.place("/pipe1").display());
    let cmd2 = format!("cat > '{}'", fs.place("/pipe2").display());
    let (cmd1, cmd2) = (cmd1.as_bytes(), cmd2.as_bytes());
    let mut st = table();

    // A NUL in a command is refused.
    let nul = st.write(Redir::Pipe, b"echo \0x", b"a");
    assert!(nul.is_err_and(|e| !e.safe) && st.pipes.is_empty());

    // Text printed so far goes out before a command starts.
    st.write(Redir::Trunc, b"/dev/stdout", b"head\n").unwrap();
    assert!(st.out.len() == 5);
    st.write(Redir::Pipe, cmd1, b"alpha\n").unwrap();
    assert!(st.out.is_empty());
    st.write(Redir::Pipe, cmd1, b"beta\n").unwrap();
    assert!(st.fflush(cmd1) == 0);
    assert!(st.pipes[0].buf.is_empty());
    assert!(st.fflush(b"") == 0);
    assert!(st.close(cmd1) == 0);
    assert!(st.close(cmd1) == -1);
    assert!(st.pipes.is_empty());

    // The exit status of the command.
    st.write(Redir::Pipe, b"cat >/dev/null; exit 7", b"ignored\n")
        .unwrap();
    assert!(st.pipes.len() == 1);
    assert!(st.close(b"cat >/dev/null; exit 7") == 7);

    // A pipe left open is written and waited for at the end.
    st.write(Redir::Pipe, cmd2, b"tail\n").unwrap();
    st.close_all();

    assert!(written_to_stdout(&fs) == "head\n");
    assert!(eq(fs.read("/pipe1"), "alpha\nbeta\n"));
    assert!(eq(fs.read("/pipe2"), "tail\n"));
}

#[test]
fn streams_input_pipe_streaming_raw_bytes_exit_code_sigpipe_hygiene_broken_pipe_and_system() {
    let _fs = with_processes();
    let mut st = table();

    // 1. Several records, no `fflush` on input, the end and the exit status.
    let c_in = b"printf 'one\\ntwo\\n'; exit 5";
    let i = st.input(c_in, true).unwrap().unwrap();
    assert!(next(&mut st, i, SINGLE).unwrap() == b"one");
    assert!(st.fflush(c_in) == -1);
    assert!(next(&mut st, i, SINGLE).unwrap() == b"two");
    assert!(next(&mut st, i, SINGLE).is_none());
    assert!(st.close(c_in) == 5);
    assert!(st.close(c_in) == -1);

    // 2. Bytes that are not UTF-8.
    let c_raw = b"printf '\\377\\200\\n'";
    let i = st.input(c_raw, true).unwrap().unwrap();
    assert!(next(&mut st, i, SINGLE).unwrap() == b"\xff\x80");
    assert!(st.close(c_raw) == 0);

    // 3. A NUL in a command.
    assert!(st.input(b"echo \0y", true).unwrap().is_none());

    // 4. A command that reads nothing of more than a pipe holds does not kill this
    //    process, and its own exit status is reported.
    let chunk = [b'x'; 4096];
    for _ in 0..128 {
        st.write(Redir::Pipe, b"exit 0", &chunk).unwrap();
    }
    st.fflush(b"exit 0");
    assert!(st.close(b"exit 0") == 0);

    // 5. `SIGPIPE` is ignored here by now, but not in new commands: `yes` ends.
    let i = st.input(b"yes", true).unwrap().unwrap();
    assert!(next(&mut st, i, SINGLE).unwrap() == b"y");
    assert!(st.close(b"yes") != -1);

    // 6. The exit status of `system`.
    assert!(st.system(b"exit 3").unwrap() == 3);
    assert!(st.system(b"").unwrap() == 0);
    st.close_all();
}

#[test]
fn streams_non_regular_output_fd_stays_open_past_limit_and_epipe_hit_skips_pipe_spawn() {
    let _fs = with_processes();
    let mut st = table();
    st.write(Redir::Trunc, b"/dev/null", b"hi\n").unwrap();
    assert!(st.open_count() == 0);
    assert!(is_open(&st, 0));
    for i in 0..129 {
        st.write(Redir::Trunc, format!("/reg{i}").as_bytes(), b"v\n")
            .unwrap();
    }
    assert!(st.open_count() == 128);
    assert!(is_open(&st, 0));
    assert!(st.close(b"/dev/null") == 0);
    assert!(st.open_count() == 128);
    assert!(!is_open(&st, 0));

    st.epipe = true;
    st.write(Redir::Pipe, b"exit 1", b"hi\n").unwrap();
    assert!(st.pipes.is_empty());
    st.close_all();
}

fn fail_next_write() {
    crate::sys::with(|w| w.bad_writes = 1);
}

#[test]
fn streams_ensure_in_file_fails_when_flushing_matching_output_file_fails() {
    let _fs = MemFs::new();
    let mut st = table();
    st.write(Redir::Trunc, b"/rw_err.txt", b"buffered\n")
        .unwrap();
    fail_next_write();
    let err = st.input(b"/rw_err.txt", false).err().map(|e| e.msg);
    assert!(err.as_deref() == Some("error writing file /rw_err.txt"));
    assert!(st.inputs.is_empty());
    assert!(st.files.len() == 1 && st.files[0].as_ref().is_some_and(|f| f.buf.is_empty()));
    assert!(st.failed);
    st.close_all();
}

#[test]
fn streams_recycle_flush_failure_propagates_to_write_redir_flush_all_and_fflush_named() {
    let open = |st: &mut Streams, prefix: &str, n: usize| {
        for i in 0..n {
            st.write(Redir::Trunc, format!("/{prefix}{i}").as_bytes(), b"v\n")
                .unwrap();
        }
    };

    // 1. Opening one file too many reports the failed write to the one closed for it.
    {
        let fs = MemFs::new();
        let mut st = table();
        open(&mut st, "r", 128);
        fail_next_write();
        let err = st
            .write(Redir::Trunc, b"/r128", b"new\n")
            .err()
            .map(|e| e.msg);
        assert!(err.as_deref() == Some("error writing file /r0"));
        assert!(st.files.len() == 128 && !is_open(&st, 0));
        assert!(st.open_count() == 127 && st.failed);
        st.close_all();
        assert!(!fs.exists("/r128"));
    }

    // 2. The same when writing everything opens a closed file again.
    {
        let fs = MemFs::new();
        let mut st = table();
        open(&mut st, "f", 129);
        st.write(Redir::Trunc, b"/f0", b"tail\n").unwrap();
        fail_next_write();
        let err = st.flush_all().err().map(|e| e.msg);
        assert!(err.as_deref() == Some("error writing file /f1"));
        assert!(st.files.len() == 129 && is_open(&st, 0) && !is_open(&st, 1));
        assert!(st.open_count() == 128 && st.failed);
        st.close_all();
        assert!(eq(fs.read("/f0"), "v\ntail\n"));
    }

    // 3. And `fflush` of one file returns -1.
    {
        let fs = MemFs::new();
        let mut st = table();
        open(&mut st, "g", 129);
        st.write(Redir::Trunc, b"/g0", b"more\n").unwrap();
        fail_next_write();
        assert!(st.fflush(b"/g0") == -1);
        assert!(st.files.len() == 129 && !is_open(&st, 1));
        assert!(st.failed);
        st.close_all();
        assert!(eq(fs.read("/g0"), "v\nmore\n"));
    }
}

/// Blood remembers only the input used last and searches the list for others. Here the
/// list is always searched, without allocating.
#[test]
fn bawk2_streams_entry_points_perform_zero_heap_allocations() {
    let fs = MemFs::new();
    fs.write("/first.txt", "one\n");
    fs.write("/second.txt", "two\n");
    let mut st = table();
    assert!(st.input(b"/first.txt", false).unwrap() == Some(0));
    assert!(st.input(b"/second.txt", false).unwrap() == Some(1));
    assert!(st.inputs.len() == 2);
    without_heap(|| {
        // An output file of the same name would be looked up as well; there is none.
        assert!(matches!(st.input(b"/second.txt", false), Ok(Some(1))));
        assert!(matches!(st.input(b"/first.txt", false), Ok(Some(0))));
    });
    // A command and a file of the same name are different inputs.
    st.inputs[1].pipe = true;
    assert!(st.input(b"/second.txt", false).unwrap() == Some(2));
    st.inputs[1].pipe = false;
    st.close_all();
}
