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
