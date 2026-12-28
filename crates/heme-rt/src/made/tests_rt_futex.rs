//! Translated from `std.tests.rt_futex`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rt/futex_tests.blood
#[test]
#[cfg(test)]
fn rt_futex_a_stopped_or_backward_clock_charges_the_requested_sleep_once() {
    rt::testing::check(|| {
        for &now in [400u64, 5_000u64].iter() {
            let b: WaitBudget = WaitBudget {
                rem: 250_000,
                last_now: 5_000,
                stalled_retries: 7,
            };
            let one: WaitBudget = rt::rt::wait_budget_charge(b, now, 100_000);
            assert_eq!(one.rem, 150_000);
            assert_eq!(one.last_now, 105_000);
            assert_eq!(one.stalled_retries, 0);
            // The clock catches up to 205_000: only the 100_000 ns not yet charged come off.
            // The clock catches up to 205_000: only the 100_000 ns not yet charged come off.
            let caught_up: WaitBudget = rt::rt::wait_budget_charge(one, 205_000, 0);
            assert_eq!(caught_up.rem, 50_000);
            assert_eq!(caught_up.last_now, 205_000);
            let capped: WaitBudget = rt::rt::wait_budget_charge(one, now, 10_000_000);
            assert_eq!(capped.rem, 0);
            assert_eq!(capped.last_now, 255_000);
        }
        Ok(())
    });
}
