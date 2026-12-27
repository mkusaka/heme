//! Translated from `std.tests.sync_flight`.
pub use crate::made::types::*;
use crate::sync::Mutex;
use crate::*;
use std::sync::Arc;

// std/sync/flight_tests.blood
#[cfg(test)]
impl PartialEq for FlightSlow {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        let clock = rt::WaitFlag::new();
        for _ in 0u64..10_000 {
            if rt::tasks::scope_cancelled() {
                return self.id == other.id;
            }
            let _ = clock.wait_timeout(1_000_000);
        }
        assert!(false);
        false
    }
}
#[cfg(test)]
impl Eq for FlightSlow {}

// std/sync/flight_tests.blood
#[cfg(test)]
impl rt::Hash for FlightSlow {
    fn hash(&self) -> u64 {
        7
    }
}
