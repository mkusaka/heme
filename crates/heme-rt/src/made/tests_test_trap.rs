//! Translated from `std.tests.test_trap`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/trap_tests.blood
#[test]
#[cfg(test)]
fn collect_child_report_closes_read_fd_and_reaps_child_on_eagain_and_ebadf() {
    rt::testing::check(|| {
        let st_eagain: i32 = rt::test::run_child(|| {
            let code: i32 = match rt::test::check_reap_on_nonblock_eagain() {
                Ok(v) => v,
                Err(Errno { .. }) => 98,
            };
            rt::raw::sys::proc_sys::_exit(code);
        })?;
        assert!((st_eagain & 127) == 0 && ((st_eagain >> 8i32) & 255) == 0);
        let st_ebadf: i32 = rt::test::run_child(|| {
            let code: i32 = match rt::test::check_reap_on_ebadf() {
                Ok(v) => v,
                Err(Errno { .. }) => 97,
            };
            rt::raw::sys::proc_sys::_exit(code);
        })?;
        assert!((st_ebadf & 127) == 0 && ((st_ebadf >> 8i32) & 255) == 0);
        Ok(())
    });
}
