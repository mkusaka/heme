//! Translated from `std.tests.sys_time`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_time_tests.blood
#[test]
#[cfg(test)]
fn clock_live_reads_the_host_s_epoch_time_and_a_monotonic_clock_that_moves() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::clock::Live::provide();

        assert!(rt::time::wall_ns() > 1700000000000000000);
        let start = rt::sys::clock::now();
        rt::sys::clock::sleep(rt::Duration { ns: 1 * 1_000_000 });
        assert!(start > 0 && rt::sys::clock::now() > start);
        Ok(())
    });
}
