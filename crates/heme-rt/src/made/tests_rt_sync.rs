//! Translated from `std.tests.rt_sync`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rt/sync_tests.blood
/// The CPU count is asked once per process and kept in the pool's page.
#[test]
#[cfg(test)]
fn cpu_count_asked_once_kept_and_at_least_one() {
    rt::testing::check(|| {
        let n: u64 = rt::rt::cpu_count();
        assert!(n >= 1 && rt::rt::cpu_count() == n && rt::os::cpu_count() == n);
        Ok(())
    });
}
