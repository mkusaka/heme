//! Translated from `std.tests.sys_process_io`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_interactive_full_duplex_ping_pong_on_stdout_and_stderr_with_close_stdin_and_eof() {
    rt::testing::check(|| {
        let fds_before: u64 = rt::io_test_fd_count()?;
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        {
            let _layer_4 = rt::sys::SystemProcess::provide();

            let script: Str = Str::lit(
                "while IFS= read -r line; do printf 'out:%s\\n' \"$line\"; printf 'err:%s\\n' \"$line\" >&2; done",
            );
            let mut c: IoChild =
                rt::sys::spawn_io(&rt::io_test_sh(&script), &rt::SpawnOptions::piped())?;
            assert!(c.pid() > 0);
            let mut out1: Bytes = Bytes::new();
            let mut err1: Bytes = Bytes::new();
            let mut out2: Bytes = Bytes::new();
            let mut err2: Bytes = Bytes::new();
            let mut eof_buf: Bytes = Bytes::new();
            let mut write_after_all: Option<IoKind> = None;
            let mut write_after_some: Option<IoKind> = None;
            let mut out_eof: u64 = 99;
            let mut err_eof: u64 = 99;
            let step_err: Option<IoError> = match 'try_1: {
                match c.write_all(b"alpha\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::io_test_read_line(&mut c, false, &mut out1, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::io_test_read_line(&mut c, true, &mut err1, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match c.write_all(b"beta\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::io_test_read_line(&mut c, false, &mut out2, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::io_test_read_line(&mut c, true, &mut err2, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                c.close_stdin();
                c.close_stdin();
                write_after_all = match 'try_2: {
                    match c.write_all(b"late\n") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                write_after_some = match 'try_3: {
                    let _ = match c.write_some(b"late\n") {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                out_eof = match c.read_stdout_within(&mut eof_buf, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                err_eof = match c.read_stderr_within(&mut eof_buf, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            if let Some(err) = &step_err {
                c.abort();
                return Err(err.clone().into());
            }
            let status: Exit = c.close_exit()?;
            assert!(status == Exit::Code(0));
            assert_eq!(&*bytes_to_str(&out1)?, "out:alpha\n");
            assert_eq!(&*bytes_to_str(&err1)?, "err:alpha\n");
            assert_eq!(&*bytes_to_str(&out2)?, "out:beta\n");
            assert_eq!(&*bytes_to_str(&err2)?, "err:beta\n");
            assert!(write_after_all == Some(IoKind::BrokenPipe));
            assert!(write_after_some == Some(IoKind::BrokenPipe));
            assert!(out_eof == 0 && err_eof == 0 && eof_buf.is_empty());
        }
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_cat_close_drains_remaining_output_mergestdout_combines_streams_and_null_stdin_fails_brokenpipe()
 {
    rt::testing::check(|| {
        let fds_before: u64 = rt::io_test_fd_count()?;
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        {
            let _layer_5 = rt::sys::SystemProcess::provide();

            // 1. cat with trailing unread line returned by close(move c)
            // 1. cat with trailing unread line returned by close(move c)
            let mut cat: IoChild =
                rt::sys::spawn_io(&rt::sys::command("/bin/cat"), &rt::SpawnOptions::piped())?;
            let mut line1: Bytes = Bytes::new();
            let cat_err: Option<IoError> = match 'try_1: {
                let wrote: u64 = match cat.write_some(b"first\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                assert!(wrote > 0);
                if wrote < 6 {
                    match cat.write_all((&"first\n"[wrote as usize..6]).as_bytes()) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                }
                match rt::io_test_read_line(&mut cat, false, &mut line1, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match cat.write_all(b"second\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            if let Some(err) = &cat_err {
                cat.abort();
                return Err(err.clone().into());
            }
            let out: Output = cat.close()?;
            assert!(out.status == Exit::Code(0));
            assert_eq!(&*bytes_to_str(&line1)?, "first\n");
            assert_eq!(&*out.stdout, "second\n");
            assert_eq!(&*out.stderr, "");
            // 2. MergeStdout folds stderr into stdout while read_stderr_within returns 0
            // 2. MergeStdout folds stderr into stdout while read_stderr_within returns 0
            let merged_opts: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Null,
                stdout: Stream::Capture,
                stderr: Stream::MergeStdout,
                own_group: true,
                reset_sigpipe: true,
                detached: false,
            };
            let mut merged: IoChild =
                rt::sys::spawn_io(&rt::io_test_sh("printf 'A'; printf 'B' >&2"), &merged_opts)?;
            let mut merged_buf: Bytes = Bytes::new();
            let mut stderr_empty: Bytes = Bytes::new();
            let mut null_write_broken: bool = false;
            let mut stderr_n: u64 = 99;
            let m_err: Option<IoError> = match 'try_2: {
                null_write_broken = match 'try_3: {
                    match merged.write_all(b"x") {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::BrokenPipe),
                };
                stderr_n = match merged.read_stderr_within(&mut stderr_empty, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                while (match merged.read_stdout_within(&mut merged_buf, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) > 0
                {}
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            if let Some(err) = &m_err {
                merged.abort();
                return Err(err.clone().into());
            }
            let m_exit: Exit = merged.close_exit()?;
            assert!(m_exit == Exit::Code(0));
            assert!(null_write_broken);
            assert!(stderr_n == 0 && stderr_empty.is_empty());
            let merged_text: Str = bytes_to_str(&merged_buf)?;
            assert!(
                merged_text.contains("A") && merged_text.contains("B") && merged_text.len() == 2
            );
        }
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_read_stdout_within_and_read_stderr_within_time_out_cleanly_and_abort_kills_sleep_and_grandchild()
 {
    rt::testing::check(|| {
        let fds_before: u64 = rt::io_test_fd_count()?;
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        {
            let _layer_6 = rt::sys::SystemProcess::provide();

            // 1. Both stdout and stderr captured: zero and 20 ms timeouts preserve buffer
            // 1. Both stdout and stderr captured: zero and 20 ms timeouts preserve buffer
            let mut sleeper: IoChild =
                rt::sys::spawn_io(&rt::io_test_sh("sleep 30"), &rt::SpawnOptions::piped())?;
            let sleeper_pid: i32 = sleeper.pid() as i32;
            assert!(sleeper_pid > 0);
            let mut buf: Bytes = Bytes::new();
            rt::push_byte(&mut buf, b'z');
            for &timeout_ns in [0u64, 20_000_000u64].iter() {
                let t0: u64 = rt::rt::monotonic_ns();
                let out_to: bool = match 'try_2: {
                    let _ = match sleeper.read_stdout_within(&mut buf, timeout_ns) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
                };
                assert!(out_to && buf.len() == 1 && buf[0] == b'z');
                if timeout_ns > 0 {
                    assert!(rt::rt::monotonic_ns() - t0 >= timeout_ns);
                }
                let err_to: bool = match 'try_3: {
                    let _ = match sleeper.read_stderr_within(&mut buf, timeout_ns) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
                };
                assert!(err_to && buf.len() == 1 && buf[0] == b'z');
            }
            let abort_t0: u64 = rt::rt::monotonic_ns();
            sleeper.abort();
            assert!(rt::rt::monotonic_ns() - abort_t0 < 5_000_000_000);
            assert!(rt::io_test_gone(sleeper_pid));
            // 2. Single captured pipe (stderr = Null) exercises read_fd_within path directly
            // 2. Single captured pipe (stderr = Null) exercises read_fd_within path directly
            let single_opts: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Null,
                stdout: Stream::Capture,
                stderr: Stream::Null,
                own_group: true,
                reset_sigpipe: true,
                detached: false,
            };
            let single: IoChild = rt::sys::spawn_io(&rt::io_test_sh("sleep 30"), &single_opts)?;
            let mut single_scope = Scoped::new(single, rt::IoChild::abort);
            let single = &mut *single_scope;
            let mut sbuf: Bytes = Bytes::new();
            let single_to: bool = match 'try_4: {
                let _ = match single.read_stdout_within(&mut sbuf, 15_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
            };
            assert!(single_to && sbuf.is_empty() && sbuf.capacity() == 0);
            // 3. Process-group abort kills background grandchild and leader without zombie
            // 3. Process-group abort kills background grandchild and leader without zombie
            let mut tree: IoChild = rt::sys::spawn_io(
                &rt::io_test_sh("sleep 30 & echo $!; wait"),
                &rt::SpawnOptions::piped(),
            )?;
            let leader_pid: i32 = tree.pid() as i32;
            let mut pid_buf: Bytes = Bytes::new();
            let tree_err: Option<IoError> = match 'try_5: {
                match rt::io_test_read_line(&mut tree, false, &mut pid_buf, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            tree.abort();
            if let Some(err) = &tree_err {
                return Err(err.clone().into());
            }
            let gc_pid: i32 =
                rt::num::parse_u64(bytes_to_str(&pid_buf)?.trim_ascii()).unwrap_or(0) as i32;
            assert!(gc_pid > 0);
            assert!(rt::io_test_gone(leader_pid));
            assert!(rt::io_test_gone(gc_pid));
        }
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_write_all_returns_brokenpipe_without_sigpipe_crash_and_restores_sigpipe_on_close_stdin()
{
    rt::testing::check(|| {
        let before_sig: u64 = rt::io_test_query_sigpipe();
        {
            let _layer_5 = rt::sys::SystemProcess::provide();

            let opts: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Pipe,
                stdout: Stream::Null,
                stderr: Stream::Null,
                own_group: true,
                reset_sigpipe: true,
                detached: false,
            };
            let mut c: IoChild = rt::sys::spawn_io(&rt::io_test_sh("exec 0<&-; sleep 2"), &opts)?;
            let pid: i32 = c.pid() as i32;
            assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_IGN);
            let saw_epipe: bool = {
                let mut turn: u64 = 0;
                loop {
                    let step: Option<IoKind> = match 'try_2: {
                        match c.write_all(b"0123456789abcdef0123456789abcdef") {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => Some(kind),
                    };
                    if let Some(kind) = step {
                        break matches!(kind, IoKind::BrokenPipe);
                    }
                    if turn >= 200 {
                        break false;
                    }
                    rt::raw::sys::sleep_sys::usleep(5_000);
                    {
                        turn = turn + 1;
                        continue;
                    };
                }
            };
            c.close_stdin();
            if before_sig == rt::os::SIG_DFL {
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
            }
            c.abort();
            assert!(saw_epipe);
            assert!(rt::io_test_gone(pid));
            // write_some returns WouldBlock when stdin pipe buffer fills without blocking forever
            // write_some returns WouldBlock when stdin pipe buffer fills without blocking forever
            let blocker: IoChild = rt::sys::spawn_io(&rt::io_test_sh("sleep 30"), &opts)?;
            let mut blocker_scope = Scoped::new(blocker, rt::IoChild::abort);
            let blocker = &mut *blocker_scope;
            let mut block_chunk: Bytes = Bytes::new();
            block_chunk.resize(4096, b'k');
            let saw_wouldblock: bool = {
                let mut turn: u64 = 0;
                loop {
                    let step: Result<u64, IoKind> = match 'try_4: {
                        Ok(Ok(match blocker.write_some(&block_chunk) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        }))
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => Err(kind),
                    };
                    match step {
                        Ok(n) => {
                            assert!(n > 0);
                            if turn >= 1024 {
                                break false;
                            }
                            {
                                turn = turn + 1;
                                continue;
                            };
                        }
                        Err(kind) => break matches!(kind, IoKind::WouldBlock),
                    }
                }
            };
            assert!(saw_wouldblock);
        }
        if before_sig == rt::os::SIG_DFL {
            assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
        };
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn pipechild_write_all_returns_brokenpipe_and_restores_sigpipe_without_leaking_sig_ign() {
    rt::testing::check(|| {
        let saved_sigpipe: IoTestSavedSigpipe = rt::io_test_reset_sigpipe_dfl()?;
        let end_1__ = 'defer_1: {
            {
                let _layer_2 = rt::sys::SystemProcess::provide();
                let _layer_3 = rt::sys::SystemEnv::provide();

                // 1. Non-blocking spawn_stdin (timeout set): BrokenPipe and restore on close_stdin.
                // 1. Non-blocking spawn_stdin (timeout set): BrokenPipe and restore on close_stdin.
                let mut nb_cmd: Command = rt::io_test_sh("exec 0<&-; sleep 2");
                nb_cmd.stdout = Stream::Null;
                nb_cmd.stderr = Stream::Null;
                rt::sys::timeout(&mut nb_cmd, 5_000_000_000);
                let mut nb: PipeChild = match rt::sys::spawn_stdin(&nb_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let nb_pid: i32 = nb.pid() as i32;
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_IGN);
                let nb_epipe: bool = rt::io_test_pipe_saw_epipe(&mut nb);
                nb.close_stdin();
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
                nb.abort();
                assert!(nb_epipe);
                assert!(rt::io_test_gone(nb_pid));
                // 2. Blocking spawn_stdin (no capture, no timeout): BrokenPipe and restore on close.
                // 2. Blocking spawn_stdin (no capture, no timeout): BrokenPipe and restore on close.
                let mut blk_cmd: Command = rt::io_test_sh("exec 0<&-; exit 0");
                blk_cmd.stdout = Stream::Null;
                blk_cmd.stderr = Stream::Null;
                let mut blk: PipeChild = match rt::sys::spawn_stdin(&blk_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_IGN);
                let blk_epipe: bool = rt::io_test_pipe_saw_epipe(&mut blk);
                let blk_out: Output = match blk.close() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(blk_epipe);
                assert!(blk_out.status == Exit::Code(0));
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
                // 3. abort without close_stdin restores SIGPIPE.
                // 3. abort without close_stdin restores SIGPIPE.
                let mut ab_cmd: Command = rt::io_test_sh("sleep 30");
                ab_cmd.stdout = Stream::Null;
                ab_cmd.stderr = Stream::Null;
                let ab: PipeChild = match rt::sys::spawn_stdin(&ab_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let ab_pid: i32 = ab.pid() as i32;
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_IGN);
                ab.abort();
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
                assert!(rt::io_test_gone(ab_pid));
                // 4. spawn_stdin_raw: BrokenPipe and restore on close_exit without close_stdin.
                // 4. spawn_stdin_raw: BrokenPipe and restore on close_exit without close_stdin.
                let raw_opts: SpawnOptions = SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: false,
                    detached: false,
                };
                let mut raw: PipeChild = match rt::sys::spawn_stdin_raw(
                    &(match rt::sys::raw_shell_command_for(PathFlavor::Posix, b"exec 0<&-; exit 0")
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    &raw_opts,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_IGN);
                let raw_epipe: bool = rt::io_test_pipe_saw_epipe(&mut raw);
                let raw_exit: Exit = match raw.close_exit() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(raw_epipe);
                assert!(raw_exit == Exit::Code(0));
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
                // 5. Neither the spawned PipeChild nor a sibling spawn inherits the temporary SIG_IGN.
                // 5. Neither the spawned PipeChild nor a sibling spawn inherits the temporary SIG_IGN.
                let mut self_cmd: Command = rt::io_test_sh("kill -PIPE $$; exit 0");
                self_cmd.stdout = Stream::Null;
                self_cmd.stderr = Stream::Null;
                let self_pc: PipeChild = match rt::sys::spawn_stdin(&self_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let sibling_res =
                    rt::sys::process::run_status(&rt::io_test_sh("kill -PIPE $$; exit 0"));
                let self_exit: Exit = match self_pc.close_exit() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let sibling: Output = match sibling_res {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(self_exit == Exit::Signal(13));
                assert!(sibling.status == Exit::Signal(13));
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
                let raw_self: PipeChild = match rt::sys::spawn_stdin_raw(
                    &(match rt::sys::raw_shell_command_for(
                        PathFlavor::Posix,
                        b"kill -PIPE $$; exit 0",
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    &raw_opts,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    (match raw_self.close_exit() {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == Exit::Signal(13)
                );
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
                Ok(())
            }
        };
        rt::io_test_restore_sigpipe(&saved_sigpipe);
        end_1__
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_try_wait_wait_within_and_wait_keep_stdin_open_and_preserve_buffered_output() {
    rt::testing::check(|| {
        let fds_before: u64 = rt::io_test_fd_count()?;
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        {
            let _layer_3 = rt::sys::SystemProcess::provide();

            // 1. try_wait and wait_within keep stdin open so a later write finishes the child
            // 1. try_wait and wait_within keep stdin open so a later write finishes the child
            let script: Str = Str::lit("IFS= read -r line; printf 'got:%s\\n' \"$line\"; exit 42");
            let mut c: IoChild =
                rt::sys::spawn_io(&rt::io_test_sh(&script), &rt::SpawnOptions::piped())?;
            let mut polled: Option<Exit> = None;
            let mut early: Option<Exit> = None;
            let mut finished: Option<Exit> = None;
            let step_err: Option<IoError> = match 'try_1: {
                polled = match c.try_wait() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                early = match c.wait_within(25_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match c.write_all(b"hello\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                finished = match c.wait_within(5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            if let Some(err) = &step_err {
                c.abort();
                return Err(err.clone().into());
            }
            assert_eq!(c.pid(), 0);
            let out: Output = c.close()?;
            assert!(matches!(polled, None));
            assert!(matches!(early, None));
            assert!(finished == Some(Exit::Code(42)));
            assert!(out.status == Exit::Code(42));
            assert_eq!(&*out.stdout, "got:hello\n");
            // 2. wait(move c) keeps stdin open while waiting and discards unread output
            // 2. wait(move c) keeps stdin open while waiting and discards unread output
            let mut w: IoChild = rt::sys::spawn_io(
                &rt::io_test_sh("IFS= read -r _; printf 'ignored\\n'; exit 7"),
                &rt::SpawnOptions::piped(),
            )?;
            let w_err: Option<IoError> = match 'try_2: {
                match w.write_all(b"go\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            if let Some(err) = &w_err {
                w.abort();
                return Err(err.clone().into());
            }
            let w_status: Exit = w.wait()?;
            assert!(w_status == Exit::Code(7));
        }
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_handles_large_bidirectional_transfer_without_deadlocking_and_drains_large_stderr() {
    rt::testing::check(|| {
        let fds_before: u64 = rt::io_test_fd_count()?;
        {
            let _layer_5 = rt::sys::SystemProcess::provide();

            let mut payload: Bytes = Bytes::new();
            let total: u64 = 262_144;
            payload.resize(total as usize, b'x');
            let mut cat: IoChild =
                rt::sys::spawn_io(&rt::sys::command("/bin/cat"), &rt::SpawnOptions::piped())?;
            let mut recv: Bytes = Bytes::new();
            let err: Option<IoError> = match 'try_1: {
                match cat.write_all(&payload) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                cat.close_stdin();
                while (match cat.read_stdout_some(&mut recv) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }) > 0
                {}
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            if let Some(e) = &err {
                cat.abort();
                return Err(e.clone().into());
            }
            let status: Exit = cat.close_exit()?;
            assert!(status == Exit::Code(0));
            assert_eq!(recv.len() as u64, total);
            // Child writes 128 KiB to stderr before writing "done" to stdout
            // Child writes 128 KiB to stderr before writing "done" to stdout
            let mut noisy: IoChild = rt::sys::spawn_io(
                &rt::io_test_sh(
                    "{ dd if=/dev/zero bs=1024 count=128 2>/dev/null; } 1>&2; printf 'done\\n'",
                ),
                &rt::SpawnOptions::piped(),
            )?;
            let mut nout: Bytes = Bytes::new();
            let mut nerr_buf: Bytes = Bytes::new();
            let n_err: Option<IoError> = match 'try_3: {
                match rt::io_test_read_line(&mut noisy, false, &mut nout, 10_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                while (match noisy.read_stderr_some(&mut nerr_buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }) > 0
                {}
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            if let Some(e) = &n_err {
                noisy.abort();
                return Err(e.clone().into());
            }
            assert!(noisy.close_exit()? == Exit::Code(0));
            assert_eq!(&*bytes_to_str(&nout)?, "done\n");
            assert_eq!(nerr_buf.len() as u64, 131_072);
        }
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_refuses_non_native_process_layers_and_cleans_up_on_spawn_failures_without_fd_leaks() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::process::Test::provide();

            assert!(rt::io_test_expect_spawn_kind(
                &rt::sys::command("/bin/sh"),
                &rt::SpawnOptions::piped(),
                IoKind::Denied
            ));
        }
        let fds_before: u64 = rt::io_test_fd_count()?;
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        {
            let _layer_3 = rt::sys::SystemProcess::provide();

            let bad_merge: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Pipe,
                stdout: Stream::MergeStdout,
                stderr: Stream::Null,
                own_group: true,
                reset_sigpipe: true,
                detached: false,
            };
            for _turn in 0u64..8 {
                assert!(rt::io_test_expect_spawn_kind(
                    &rt::sys::command(""),
                    &rt::SpawnOptions::piped(),
                    IoKind::NotFound
                ));
                assert!(rt::io_test_expect_spawn_kind(
                    &rt::sys::command("/bin/sh"),
                    &bad_merge,
                    IoKind::Invalid
                ));
                let missing_bin: Command = rt::sys::command("/no-such-dir/b2-missing-io-child");
                assert!(rt::io_test_expect_spawn_kind(
                    &missing_bin,
                    &rt::SpawnOptions::piped(),
                    IoKind::NotFound
                ));
                let mut bad_dir: Command = rt::sys::command("/bin/sh");
                rt::sys::in_dir(&mut bad_dir, "/no-such-dir/b2-missing-io-cwd");
                assert!(rt::io_test_expect_spawn_kind(
                    &bad_dir,
                    &rt::SpawnOptions::piped(),
                    IoKind::NotFound
                ));
            }
        }
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_respects_cancelled_task_scope_promptly_and_abort_if_cancelled_reaps_child() {
    rt::testing::check(|| {
        if rt::rt::fibers_active() {
            return Ok(());
        }
        {
            let _layer_5 = rt::sys::SystemProcess::provide();

            let ok: bool = rt::tasks::scope(|scope_1__| {
                let single_opts: SpawnOptions = SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Capture,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                };
                let spawned: Result<IoChild, IoError> = match 'try_2: {
                    Ok(Ok(
                        match rt::sys::spawn_io(&rt::io_test_sh("sleep 30"), &single_opts) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(e) => Err(e),
                };
                match spawned {
                    Err(..) => false,
                    Ok(mut child) => {
                        let pid: i32 = child.pid() as i32;
                        rt::tasks::scope_token().cancel();
                        let t0: u64 = rt::rt::monotonic_ns();
                        let mut buf: Bytes = Bytes::new();
                        let read_eintr: bool = match 'try_3: {
                            let _ = match child.read_stdout_within(&mut buf, 10_000_000_000) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Other(libc::EINTR),
                        };
                        let wait_none: bool = match 'try_4: {
                            Ok(matches!(
                                (match child.wait_within(10_000_000_000) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_4 Err(e),
                                }),
                                None
                            ))
                        } {
                            Ok(v) => v,
                            Err(IoError { .. }) => false,
                        };
                        let elapsed: u64 = rt::rt::monotonic_ns() - t0;
                        let left: Option<IoChild> = child.abort_if_cancelled();
                        let was_aborted: bool = match left {
                            None => true,
                            Some(value) => {
                                value.abort();
                                false
                            }
                        };
                        read_eintr
                            && wait_none
                            && elapsed < 1_000_000_000
                            && was_aborted
                            && rt::io_test_gone(pid)
                    }
                }
            });
            assert!(ok);
            Ok(())
        }
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_read_stdout_within_enters_blocking_once_for_timed_reads_and_zero_times_for_zero_timeout_reads()
 {
    rt::testing::check(|| {
        let rc: i32 = rt::tasks::scope(|scope_1__| {
            let t = scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(rt::io_test_check_blocking_entries())
            });
            match t.join() {
                Ok(code) => code,
                Err(..) => -1,
            }
        });
        if rt::rt::pool_width() >= 2 {
            assert_eq!(rc, 0);
            Ok(())
        } else {
            assert!((rc == 0 || rc == 100));
            Ok(())
        }
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn a_blocking_child_wait_gives_up_the_runnable_token_exactly_once() {
    rt::testing::check(|| {
        let rc: i32 = rt::tasks::scope(|scope_1__| {
            let t = scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(rt::io_test_check_child_wait())
            });
            match t.join() {
                Ok(code) => code,
                Err(..) => -1,
            }
        });
        if rt::rt::pool_width() >= 2 {
            assert_eq!(rc, 0);
            Ok(())
        } else {
            assert!((rc == 0 || rc == 100));
            Ok(())
        }
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_abort_if_cancelled_preserves_live_child_when_scope_is_not_cancelled() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemProcess::provide();

        let c: IoChild = rt::sys::spawn_io(&rt::io_test_sh("exit 0"), &rt::SpawnOptions::piped())?;
        let kept: Option<IoChild> = c.abort_if_cancelled();
        match kept {
            Some(live) => {
                {
                    assert!(live.wait()? == Exit::Code(0));
                };
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_forwards_custom_env_and_enforces_timeout_ns_in_wait() {
    rt::testing::check(|| {
        let fds_before: u64 = rt::io_test_fd_count()?;
        {
            let _layer_2 = rt::sys::SystemProcess::provide();

            let mut env_cmd: Command = rt::io_test_sh("printf '%s' \"$IO_CHILD_TEST_VAR\"");
            env_cmd.env = Some(vec![Str::lit("IO_CHILD_TEST_VAR=hello-env")]);
            let c_env: IoChild = rt::sys::spawn_io(&env_cmd, &rt::SpawnOptions::piped())?;
            let out: Output = c_env.close()?;
            assert!(out.status == Exit::Code(0));
            assert_eq!(&*out.stdout, "hello-env");
            let mut slow: Command = rt::io_test_sh("sleep 30");
            rt::sys::timeout(&mut slow, 30_000_000);
            let c_slow: IoChild = rt::sys::spawn_io(&slow, &rt::SpawnOptions::piped())?;
            let pid: i32 = c_slow.pid() as i32;
            let timed_out: bool = match 'try_1: {
                let _ = match c_slow.wait() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
            };
            assert!(timed_out);
            assert!(rt::io_test_gone(pid));
        }
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_piped_stdin_does_not_leak_sig_ign_to_unrelated_spawns_while_preserving_inherited_sig_ign()
 {
    rt::testing::check(|| {
        let saved_sigpipe: IoTestSavedSigpipe = rt::io_test_reset_sigpipe_dfl()?;
        let end_1__ = 'defer_1: {
            let opts_keep: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Null,
                stdout: Stream::Null,
                stderr: Stream::Null,
                own_group: false,
                reset_sigpipe: false,
                detached: false,
            };
            let opts_reset: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Null,
                stdout: Stream::Null,
                stderr: Stream::Null,
                own_group: false,
                reset_sigpipe: true,
                detached: false,
            };
            {
                let _layer_2 = rt::sys::SystemProcess::provide();

                // 1. Parent started at SIG_DFL: owning SigpipeGuard ignores SIGPIPE in parent, while
                //    plain spawns and spawn_io(..., reset_sigpipe: false) still receive SIG_DFL.
                // 1. Parent started at SIG_DFL: owning SigpipeGuard ignores SIGPIPE in parent, while
                //    plain spawns and spawn_io(..., reset_sigpipe: false) still receive SIG_DFL.
                let _ = {
                    let holder: IoChild = match rt::sys::spawn_io(
                        &rt::io_test_sh("sleep 30"),
                        &rt::SpawnOptions::piped(),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut holder_scope = Scoped::new(holder, rt::IoChild::abort);
                    let holder = &mut *holder_scope;
                    assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_IGN);
                    let plain: Output = match rt::sys::process::run_status(&rt::io_test_sh(
                        "kill -PIPE $$; exit 0",
                    )) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(plain.status == Exit::Signal(13));
                    let sibling: IoChild = match rt::sys::spawn_io(
                        &rt::io_test_sh("kill -PIPE $$; exit 0"),
                        &opts_keep,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let sib_status: Exit = match sibling.wait() {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(sib_status == Exit::Signal(13));
                };
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_DFL);
                // 2. Parent already had SIG_IGN: sigpipe_owned is false, so plain spawns and
                //    reset_sigpipe: false keep SIG_IGN while reset_sigpipe: true still resets to SIG_DFL.
                // 2. Parent already had SIG_IGN: sigpipe_owned is false, so plain spawns and
                //    reset_sigpipe: false keep SIG_IGN while reset_sigpipe: true still resets to SIG_DFL.
                let set_ign_ok: bool = if cfg!(target_os = "linux") {
                    let ign: LinuxSigaction = LinuxSigaction {
                        handler: rt::os::SIG_IGN,
                        mask: [0u64; 16],
                        flags: 0,
                        pad: 0,
                        restorer: 0,
                    };
                    let mut dummy: LinuxSigaction = LinuxSigaction {
                        handler: 0,
                        mask: [0u64; 16],
                        flags: 0,
                        pad: 0,
                        restorer: 0,
                    };
                    rt::raw::sys::proc_sys::linux_sigaction(rt::sys::SIGPIPE, Some(ign), &mut dummy)
                        .is_ok()
                } else {
                    let ign: DarwinSigaction = DarwinSigaction {
                        handler: rt::os::SIG_IGN,
                        mask: 0,
                        flags: 0,
                    };
                    let mut dummy: DarwinSigaction = DarwinSigaction {
                        handler: 0,
                        mask: 0,
                        flags: 0,
                    };
                    rt::raw::sys::proc_sys::darwin_sigaction(
                        rt::sys::SIGPIPE,
                        Some(ign),
                        &mut dummy,
                    )
                    .is_ok()
                };
                assert!(set_ign_ok);
                let _ = {
                    let holder_ign: IoChild = match rt::sys::spawn_io(
                        &rt::io_test_sh("sleep 30"),
                        &rt::SpawnOptions::piped(),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut holder_ign_scope = Scoped::new(holder_ign, rt::IoChild::abort);
                    let holder_ign = &mut *holder_ign_scope;
                    let plain_ign: Output = match rt::sys::process::run_status(&rt::io_test_sh(
                        "kill -PIPE $$; exit 0",
                    )) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(plain_ign.status == Exit::Code(0));
                    let sib_keep: IoChild = match rt::sys::spawn_io(
                        &rt::io_test_sh("kill -PIPE $$; exit 0"),
                        &opts_keep,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(
                        (match sib_keep.wait() {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == Exit::Code(0)
                    );
                    let sib_reset: IoChild = match rt::sys::spawn_io(
                        &rt::io_test_sh("kill -PIPE $$; exit 0"),
                        &opts_reset,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(
                        (match sib_reset.wait() {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == Exit::Signal(13)
                    );
                };
                assert_eq!(rt::io_test_query_sigpipe(), rt::os::SIG_IGN);
                Ok(())
            }
        };
        rt::io_test_restore_sigpipe(&saved_sigpipe);
        end_1__
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_abort_kills_surviving_process_group_grandchild_after_leader_is_reaped() {
    rt::testing::check(|| {
        let fds_before: u64 = rt::io_test_fd_count()?;
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        {
            let _layer_2 = rt::sys::SystemProcess::provide();

            let mut c: IoChild = rt::sys::spawn_io(
                &rt::io_test_sh("sleep 30 </dev/null >/dev/null 2>&1 & echo $!"),
                &rt::SpawnOptions::piped(),
            )?;
            let mut pid_buf: Bytes = Bytes::new();
            let mut leader_exit: Option<Exit> = None;
            let step_err: Option<IoError> = match 'try_1: {
                match rt::io_test_read_line(&mut c, false, &mut pid_buf, 5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                leader_exit = match c.wait_within(5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            let pid_after_reap: u32 = c.pid();
            let gc_pid: i32 = match bytes_to_str(&pid_buf) {
                Ok(text) => rt::num::parse_u64(text.trim_ascii()).unwrap_or(0) as i32,
                Err(_) => 0,
            };
            let alive_before_abort: bool = if gc_pid > 0 {
                rt::sys::process::kill(gc_pid as u64, 0).is_ok()
            } else {
                false
            };
            c.abort();
            if let Some(err) = &step_err {
                if gc_pid > 0 {
                    let _ = rt::sys::process::kill(gc_pid as u64, rt::sys::SIGKILL);
                }
                return Err(err.clone().into());
            }
            assert!(gc_pid > 0);
            assert!(leader_exit == Some(Exit::Code(0)));
            assert_eq!(pid_after_reap, 0);
            assert!(alive_before_abort);
            assert!(rt::io_test_gone(gc_pid));
            // When no descendant remains after reaping, abort still succeeds without retaining pgid.
            // When no descendant remains after reaping, abort still succeeds without retaining pgid.
            let mut solo: IoChild =
                rt::sys::spawn_io(&rt::io_test_sh("exit 0"), &rt::SpawnOptions::piped())?;
            let solo_exit: Option<Exit> = match solo.wait_within(5_000_000_000) {
                Ok(v) => v,
                Err(e) => {
                    solo.abort();
                    return Err(e.into());
                }
            };
            let solo_empty_pgid: bool = matches!(
                solo.child.phase,
                ChildPhase::Reaped {
                    exit: _,
                    pgid: None
                }
            );
            solo.abort();
            assert!(solo_exit == Some(Exit::Code(0)));
            assert!(solo_empty_pgid);
        }
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_io_exit_poll_step_backs_off_exponentially_without_overflow_or_busy_spin() {
    rt::testing::check(|| {
        let want: [u64; 10] = [
            50_000,
            100_000,
            200_000,
            400_000,
            800_000,
            1_600_000,
            3_200_000,
            6_400_000,
            rt::RUN_EXIT_POLL_NS,
            rt::RUN_EXIT_POLL_NS,
        ];
        let mut nap: u64 = rt::IO_EXIT_POLL_INIT_NS;
        for &expected in want.iter() {
            let (sleep_ns, next_nap): (u64, u64) = rt::io_exit_poll_step(rt::RUN_EXIT_POLL_NS, nap);
            assert_eq!(sleep_ns, expected);
            assert!(next_nap >= rt::IO_EXIT_POLL_INIT_NS && next_nap <= rt::RUN_EXIT_POLL_NS);
            nap = next_nap;
        }
        assert_eq!(nap, rt::RUN_EXIT_POLL_NS);
        // Zero and smaller remaining slices are preserved instead of overshooting deadline/budget.
        // Zero and smaller remaining slices are preserved instead of overshooting deadline/budget.
        assert!(rt::io_exit_poll_step(0, rt::IO_EXIT_POLL_INIT_NS) == (0, 100_000));
        assert!(rt::io_exit_poll_step(12_345, rt::IO_EXIT_POLL_INIT_NS) == (12_345, 100_000));
        assert!(rt::io_exit_poll_step(500_000, 1_600_000) == (500_000, 3_200_000));
        // Out-of-range nap values clamp safely: never 0-ns busy-spin and never overflow on doubling.
        // Out-of-range nap values clamp safely: never 0-ns busy-spin and never overflow on doubling.
        assert!(
            rt::io_exit_poll_step(rt::RUN_EXIT_POLL_NS, 0) == (rt::IO_EXIT_POLL_INIT_NS, 100_000)
        );
        assert!(
            rt::io_exit_poll_step(rt::RUN_EXIT_POLL_NS, u64::MAX)
                == (rt::RUN_EXIT_POLL_NS, rt::RUN_EXIT_POLL_NS)
        );
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_wait_within_handles_post_eof_exit_still_live_child_zero_timeout_and_budget() {
    rt::testing::check(|| {
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        let fds_before: u64 = rt::io_test_fd_count()?;
        {
            let _layer_7 = rt::sys::SystemProcess::provide();

            // 1. Exiting child after draining stdout to EOF (issue #709 path), plus cached zero-timeout wait.
            // 1. Exiting child after draining stdout to EOF (issue #709 path), plus cached zero-timeout wait.
            let mut echo_cmd: Command = rt::sys::command("/bin/echo");
            rt::sys::arg(&mut echo_cmd, "hi");
            let mut echo_child: IoChild = rt::sys::spawn_io(
                &echo_cmd,
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Capture,
                    stderr: Stream::MergeStdout,
                    own_group: false,
                    reset_sigpipe: true,
                    detached: false,
                },
            )?;
            let mut echo_buf: Bytes = Bytes::new();
            let mut echo_exit: Option<Exit> = None;
            let mut echo_zero: Option<Exit> = None;
            let echo_err: Option<IoError> = match 'try_1: {
                loop {
                    if (match echo_child.read_stdout_some(&mut echo_buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }) == 0
                    {
                        break;
                    }
                }
                echo_exit = match echo_child.wait_within(5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                echo_zero = match echo_child.wait_within(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            if let Some(err) = &echo_err {
                echo_child.abort();
                return Err(err.clone().into());
            }
            assert!(&echo_buf == b"hi\n");
            assert!(echo_exit == Some(Exit::Code(0)));
            assert!(echo_zero == Some(Exit::Code(0)));
            assert!(echo_child.close_exit()? == Exit::Code(0));
            // 2. Still-live child that closes stdout/stderr early: stays None across zero timeout and
            // past the full backoff ramp, then returns its exit status once released via stdin.
            // 2. Still-live child that closes stdout/stderr early: stays None across zero timeout and
            // past the full backoff ramp, then returns its exit status once released via stdin.
            let live_script: Str =
                Str::lit("printf 'ready\\n'; exec 1>&- 2>&-; IFS= read -r _; exit 11");
            let mut live: IoChild = rt::sys::spawn_io(
                &rt::io_test_sh(&live_script),
                &SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Capture,
                    stderr: Stream::MergeStdout,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                },
            )?;
            let mut live_buf: Bytes = Bytes::new();
            let mut live_zero: Option<Exit> = Some(Exit::Unknown);
            let mut live_early: Option<Exit> = Some(Exit::Unknown);
            let mut live_pid: u32 = 0;
            let mut live_done: Option<Exit> = None;
            let live_err: Option<IoError> = match 'try_3: {
                loop {
                    if (match live.read_stdout_some(&mut live_buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    }) == 0
                    {
                        break;
                    }
                }
                live_zero = match live.wait_within(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                live_early = match live.wait_within(25_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                live_pid = live.pid();
                match live.write_all(b"go\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                live_done = match live.wait_within(5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            if let Some(err) = &live_err {
                live.abort();
                return Err(err.clone().into());
            }
            assert!(&live_buf == b"ready\n");
            assert!(matches!(live_zero, None));
            assert!(matches!(live_early, None));
            assert!(live_pid != 0);
            assert!(live_done == Some(Exit::Code(11)));
            assert!(live.close_exit()? == Exit::Code(11));
            // 3. Still-live child with no open pipes still fails TimedOut when cmd.timeout_ns expires,
            // including on a subsequent zero-timeout wait.
            // 3. Still-live child with no open pipes still fails TimedOut when cmd.timeout_ns expires,
            // including on a subsequent zero-timeout wait.
            let mut budgeted: Command = rt::io_test_sh("sleep 30");
            rt::sys::timeout(&mut budgeted, 25_000_000);
            let bc: IoChild = rt::sys::spawn_io(
                &budgeted,
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                },
            )?;
            let mut bc_scope = Scoped::new(bc, rt::IoChild::abort);
            let bc = &mut *bc_scope;
            let timed_out: bool = match 'try_5: {
                let _ = match bc.wait_within(5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
            };
            let zero_after_budget: bool = match 'try_6: {
                let _ = match bc.wait_within(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
            };
            assert!(timed_out && zero_after_budget);
        }
        // 4. Zero-timeout wait_within on a live child with no open pipes does not enter blocking.
        // 4. Zero-timeout wait_within on a live child with no open pipes does not enter blocking.
        {
            let rc: i32 = rt::tasks::scope(|scope_8__| {
                let t = scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(rt::io_test_check_wait_zero_blocking())
                });
                match t.join() {
                    Ok(code) => code,
                    Err(..) => -1,
                }
            });
            if rt::rt::pool_width() >= 2 {
                assert_eq!(rc, 0);
            } else {
                assert!((rc == 0 || rc == 100));
            }
        }
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_wait_within_caps_wait_slice_by_remaining_command_budget_and_fails_timedout() {
    rt::testing::check(|| {
        assert_eq!(
            rt::io_wait_step_ns(Some(2_000_000), Some(100_000_000), 10_000_000),
            2_000_000
        );
        assert_eq!(
            rt::io_wait_step_ns(Some(5_000_000), Some(3_000_000), 10_000_000),
            3_000_000
        );
        assert_eq!(
            rt::io_wait_step_ns(None, Some(50_000_000), 10_000_000),
            10_000_000
        );
        assert_eq!(
            rt::io_wait_step_ns(None, None, 50_000_000),
            rt::IO_CANCEL_SLICE_NS
        );
        assert_eq!(
            rt::io_wait_step_ns(Some(1_000_000), None, 10_000_000),
            1_000_000
        );
        {
            let _layer_2 = rt::sys::SystemProcess::provide();

            let mut slow: Command = rt::io_test_sh("sleep 30");
            rt::sys::timeout(&mut slow, 25_000_000);
            let c: IoChild = rt::sys::spawn_io(&slow, &rt::SpawnOptions::piped())?;
            let mut c_scope = Scoped::new(c, rt::IoChild::abort);
            let c = &mut *c_scope;
            let t0: u64 = rt::rt::monotonic_ns();
            let timed_out: bool = match 'try_1: {
                let _ = match c.wait_within(5_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
            };
            let elapsed: u64 = rt::rt::monotonic_ns() - t0;
            assert!(timed_out && elapsed < 1_000_000_000);
            Ok(())
        }
    });
}

// std/sys/process/io_tests.blood
#[test]
#[cfg(test)]
fn iochild_spawn_io_detached_starts_a_new_session_detaches_without_blocking_appends_log_and_leaks_no_fds()
 {
    rt::testing::check(|| {
        let lowest_before: i32 = rt::io_test_lowest_fd()?;
        let fds_before: u64 = rt::io_test_fd_count()?;
        let sigpipe_before: u64 = rt::io_test_query_sigpipe();
        {
            let _layer_5 = rt::sys::SystemFs::provide();
            let _layer_6 = rt::sys::SystemProcess::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_io_detach")?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let log: Str = rt::path::join(&root, "job.log");
                    let ready: Str = rt::path::join(&root, "ready");
                    let stop: Str = rt::path::join(&root, "stop");
                    match rt::sys::write_text(&log, "seed\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let mut cmd: Command = rt::sys::command("/bin/sh");
                    rt::sys::arg(&mut cmd, "-c");
                    rt::sys::arg(
                        &mut cmd,
                        "printf 'started\\n'; : > \"$1\"; i=0; while [ ! -f \"$2\" ] && [ \"$i\" -lt 250 ]; do sleep 0.02; i=$((i+1)); done; printf 'done\\n'; printf 'err\\n' >&2",
                    );
                    rt::sys::arg(&mut cmd, "_");
                    rt::sys::arg(&mut cmd, &ready);
                    rt::sys::arg(&mut cmd, &stop);
                    let opts: SpawnOptions = SpawnOptions {
                        stdin: StdinMode::Null,
                        stdout: Stream::File {
                            path: log.clone(),
                            append: true,
                        },
                        stderr: Stream::MergeStdout,
                        own_group: false,
                        reset_sigpipe: true,
                        detached: true,
                    };
                    let t0: u64 = rt::rt::monotonic_ns();
                    let c: IoChild = match rt::sys::spawn_io(&cmd, &opts) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let spawn_pid: u32 = c.pid();
                    let dpid: u32 = match rt::io_test_detach_ok(c) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let detach_elapsed: u64 = rt::rt::monotonic_ns() - t0;
                    let mut reaped_1: bool = false;
                    let end_2__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_2: {
                        rt::Flow::Value({
                            assert!(dpid > 0 && dpid == spawn_pid);
                            assert!(detach_elapsed < 2_000_000_000);
                            // Wait until the detached child writes its ready marker while staying alive for stop.
                            // Wait until the detached child writes its ready marker while staying alive for stop.
                            let saw_ready: bool = {
                                let mut turn: u64 = 0;
                                loop {
                                    if match rt::sys::fs::exists(&ready) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                    } {
                                        break true;
                                    }
                                    if turn >= 250 {
                                        break false;
                                    }
                                    rt::raw::sys::sleep_sys::usleep(20_000);
                                    {
                                        turn = turn + 1;
                                        continue;
                                    };
                                }
                            };
                            assert!(saw_ready);
                            assert!(rt::sys::process::kill(dpid as u64, 0).is_ok());
                            let (my_sid, child_sid, child_pgid): (i32, i32, i32) = (
                                match rt::raw::sys::io_test_session_sys::getsid(0) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                },
                                match rt::raw::sys::io_test_session_sys::getsid(dpid as i32) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                },
                                match rt::raw::sys::io_test_session_sys::getpgid(dpid as i32) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                },
                            );
                            assert_eq!(child_sid, dpid as i32);
                            assert_eq!(child_pgid, dpid as i32);
                            assert!(child_sid != my_sid);
                            match rt::sys::write_text(&stop, "go") {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            rt::io_test_reap_pid(dpid, false);
                            reaped_1 = true;
                            assert_eq!(
                                &*(match rt::sys::fs::read_text(&log) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                }),
                                "seed\nstarted\ndone\nerr\n"
                            );
                            // Case 2: detaching a piped child closes stdin (sending EOF), closes stdout/stderr pipes,
                            // and restores the scoped SIGPIPE guard without leaking descriptors.
                            // Case 2: detaching a piped child closes stdin (sending EOF), closes stdout/stderr pipes,
                            // and restores the scoped SIGPIPE guard without leaking descriptors.
                            let piped_out: Str = rt::path::join(&root, "piped.log");
                            let mut pcmd: Command = rt::sys::command("/bin/sh");
                            rt::sys::arg(&mut pcmd, "-c");
                            rt::sys::arg(&mut pcmd, "cat >> \"$1\"");
                            rt::sys::arg(&mut pcmd, "_");
                            rt::sys::arg(&mut pcmd, &piped_out);
                            let mut pc: IoChild = match rt::sys::spawn_io(
                                &pcmd,
                                &SpawnOptions {
                                    stdin: StdinMode::Pipe,
                                    stdout: Stream::Capture,
                                    stderr: Stream::Capture,
                                    own_group: true,
                                    reset_sigpipe: true,
                                    detached: true,
                                },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            let w_err: Option<IoError> = match 'try_4: {
                                match pc.write_all(b"from-stdin\n") {
                                    Ok(v) => v,
                                    Err(e) => break 'try_4 Err(e),
                                };
                                Ok(None)
                            } {
                                Ok(v) => v,
                                Err(e) => Some(e.clone()),
                            };
                            let dpid2: u32 = if let Some(err) = &w_err {
                                pc.abort();
                                break 'defer_2 rt::Flow::Return(Err(err.clone().into()));
                            } else {
                                match rt::io_test_detach_ok(pc) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                }
                            };
                            assert!(dpid2 > 0);
                            rt::io_test_reap_pid(dpid2, false);
                            assert_eq!(
                                &*(match rt::sys::fs::read_text(&piped_out) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                }),
                                "from-stdin\n"
                            );
                            // Case 3: detaching an already-reaped IoChild returns 0 cleanly.
                            // Case 3: detaching an already-reaped IoChild returns 0 cleanly.
                            let mut done_child: IoChild = match rt::sys::spawn_io(
                                &rt::io_test_sh("exit 0"),
                                &SpawnOptions {
                                    stdin: StdinMode::Null,
                                    stdout: Stream::Null,
                                    stderr: Stream::Null,
                                    own_group: false,
                                    reset_sigpipe: true,
                                    detached: true,
                                },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            };
                            let waited: Option<Exit> = match done_child.wait_within(5_000_000_000) {
                                Ok(v) => v,
                                Err(e) => {
                                    done_child.abort();
                                    break 'defer_2 rt::Flow::Return(Err(e.into()));
                                }
                            };
                            match waited {
                                Some(exit) => {
                                    let dp: u32 = match rt::io_test_detach_ok(done_child) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                    };
                                    assert!(dp == 0 && exit == Exit::Code(0));
                                }
                                None => {
                                    done_child.abort();
                                    assert!(false);
                                }
                            }
                        })
                    };
                    if !reaped_1 {
                        rt::io_test_reap_pid(dpid, true);
                    }
                    match end_2__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 rt::Flow::Return(v),
                    }
                })
            };
            {
                let _ = rt::os::remove_all(&root);
            }
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        assert_eq!(rt::io_test_query_sigpipe(), sigpipe_before);
        assert_eq!(rt::io_test_lowest_fd()?, lowest_before);
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}
