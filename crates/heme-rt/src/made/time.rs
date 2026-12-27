//! Translated from `std.time`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/time.blood
/// A `Duration` of `ns` nanoseconds, saturated at `std.i64.MAX` (about 292 years) so a
/// `u64` count never wraps negative.
#[cfg(test)]
pub fn nanos(ns: u64) -> Duration {
    Duration {
        ns: ns.min(i64::MAX as u64) as i64,
    }
}
