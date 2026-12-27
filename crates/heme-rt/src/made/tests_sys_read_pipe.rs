//! Translated from `std.tests.sys_read_pipe`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/read_pipe_tests.blood
#[test]
#[cfg(test)]
fn readpipechild_timeout_preserves_the_buffer_and_a_later_read_receives_the_pending_output() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemProcess::provide();
        let _layer_4 = rt::sys::SystemEnv::provide();

        let script = { "sleep 1; printf x" };
        let child = rt::stdout_test_child(script)?;
        let mut child_scope = Scoped::new(child, rt::ReadPipeChild::abort);
        let child = &mut *child_scope;
        assert!(child.pid() > 0);
        let mut buf = Bytes::new();
        rt::push_byte(&mut buf, b'a');
        for &timeout_ns in [0u64, 20_000_000u64].iter() {
            let start = rt::rt::monotonic_ns();
            let timed_out = match 'try_2: {
                let _ = match child.read_within(&mut buf, timeout_ns) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
            };
            assert!(timed_out && rt::rt::monotonic_ns() - start >= timeout_ns);
            assert!(buf.len() == 1 && buf[0] == b'a');
        }
        assert!(child.read_within(&mut buf, 5_000_000_000)? > 0);
        assert_eq!(buf[1], b'x');
        Ok(())
    });
}

// std/sys/read_pipe_tests.blood
#[test]
#[cfg(test)]
fn readpipechild_reads_stdout_through_hangup_and_zero_time_polls_preserve_eof() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemProcess::provide();
        let _layer_3 = rt::sys::SystemEnv::provide();

        let child = rt::stdout_test_child("echo hello")?;
        let mut child_scope = Scoped::new(child, rt::ReadPipeChild::abort);
        let child = &mut *child_scope;
        let mut buf = Bytes::new();
        while child.read_within(&mut buf, 5_000_000_000)? > 0 {}
        assert!(bytes_to_str(&buf)?.starts_with("hello"));
        assert_eq!(child.read_within(&mut buf, 0)?, 0);
        Ok(())
    });
}

// std/sys/read_pipe_tests.blood
#[test]
#[cfg(test)]
fn readpipechild_read_within_preserves_empty_cap_handles_nonblocking_timeouts_and_closes_stdout_on_eof()
 {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::SystemProcess::provide();

            // Silent child: zero-timeout leaves empty buffer unallocated; O_NONBLOCK fails TimedOut, not WouldBlock.
            // Silent child: zero-timeout leaves empty buffer unallocated; O_NONBLOCK fails TimedOut, not WouldBlock.
            let silent = rt::posix_sh_child("sleep 2")?;
            let mut silent_scope = Scoped::new(silent, rt::ReadPipeChild::abort);
            let silent = &mut *silent_scope;
            let mut sbuf = Bytes::new();
            let z_timeout = match 'try_1: {
                let _ = match silent.read_within(&mut sbuf, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
            };
            assert!(z_timeout && sbuf.is_empty() && sbuf.capacity() == 0);
            let sfd = rt::raw_of(silent.stdout);
            rt::os::fcntl_nonblocking(sfd, true)?;
            for &timeout_ns in [0u64, 10_000_000u64].iter() {
                let timed_out = match 'try_3: {
                    let _ = match silent.read_within(&mut sbuf, timeout_ns) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
                };
                assert!(timed_out && sbuf.is_empty() && sbuf.capacity() == 0);
            }
            // Non-blocking fd still reads ready bytes and cleans up stdout on EOF.
            // Non-blocking fd still reads ready bytes and cleans up stdout on EOF.
            let nb = rt::posix_sh_child("printf ok")?;
            let mut nb_scope = Scoped::new(nb, rt::ReadPipeChild::abort);
            let nb = &mut *nb_scope;
            rt::os::fcntl_nonblocking(rt::raw_of(nb.stdout), true)?;
            let mut nbuf = Bytes::new();
            while nb.read_within(&mut nbuf, 5_000_000_000)? > 0 {}
            assert!(bytes_to_str(&nbuf)? == "ok" && nb.eof && rt::raw_of(nb.stdout) < 0);
            // Ready bytes on a zero-timeout poll drain before EOF, and EOF marks and closes stdout.
            // Ready bytes on a zero-timeout poll drain before EOF, and EOF marks and closes stdout.
            let fast = rt::posix_sh_child("printf hi")?;
            let mut fast_scope = Scoped::new(fast, rt::ReadPipeChild::abort);
            let fast = &mut *fast_scope;
            let ffd = rt::raw_of(fast.stdout);
            assert!(rt::wait_fd_readable(ffd));
            let mut fbuf = Bytes::new();
            assert_eq!(fast.read_within(&mut fbuf, 0)?, 2);
            assert!(!fast.eof && rt::raw_of(fast.stdout) == ffd);
            assert_eq!(fast.read_within(&mut fbuf, 5_000_000_000)?, 0);
            assert!(fast.eof && rt::raw_of(fast.stdout) < 0);
            assert_eq!(fast.read_within(&mut fbuf, 0)?, 0);
            assert_eq!(&*bytes_to_str(&fbuf)?, "hi");
            Ok(())
        }
    });
}

// std/sys/read_pipe_tests.blood
#[test]
#[cfg(test)]
fn readpipechild_read_within_enters_blocking_once_for_timed_reads_and_zero_times_for_zero_timeout_reads()
 {
    rt::testing::check(|| {
        let rc: i32 = rt::tasks::scope(|scope_1__| {
            let t = scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(rt::check_read_within_blocking_entries())
            });
            match t.join() {
                Ok(code) => code,
                Err(_) => -1,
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
