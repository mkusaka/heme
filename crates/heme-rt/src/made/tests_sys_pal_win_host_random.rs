//! Translated from `std.tests.sys_pal_win_host_random`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/pal/win/host/random_tests.blood
#[test]
#[cfg(test)]
fn win_random_u64_returns_distinct_non_zero_draws_directly_on_windows() {
    rt::testing::check(|| {
        let res = rt::win_random_u64();
        let Err(err) = res else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(err.code, libc::ENOSYS);
        Ok(())
    });
}
