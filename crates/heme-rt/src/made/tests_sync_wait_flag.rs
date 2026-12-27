//! Translated from `std.tests.sync_wait_flag`.
pub use crate::made::types::*;
use crate::sync::Mutex;
use crate::*;
use std::sync::Arc;

// std/sync/wait_flag_tests.blood
#[test]
#[cfg(test)]
fn waitflag_zero_timeout_already_set_fast_path_and_idempotent_notify_all() {
    rt::testing::check(|| {
        let f = rt::WaitFlag::new();
        assert!(!f.is_set());
        assert!(!f.wait_timeout(0));
        f.notify_all();
        assert!(f.is_set());
        assert!(f.wait_timeout(0));
        assert!(f.wait_timeout(1_000_000_000));
        f.notify_all();
        assert!(f.is_set());
        rt::WaitFlag::close(f);
        Ok(())
    });
}
