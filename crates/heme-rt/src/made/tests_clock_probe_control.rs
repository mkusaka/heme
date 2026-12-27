//! Translated from `std.tests.clock_probe_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock_tests.blood
#[cfg(test)]
pub fn reset(start_ns: u64) {
    match CLOCK_PROBE_CONTROL.active() {
        Some(layer) => layer.reset(start_ns),
        None => CLOCK_PROBE_CONTROL
            .required("ClockProbeControl")
            .reset(start_ns),
    }
}
#[cfg(test)]
pub fn jump_after_next_now(target_ns: u64) {
    match CLOCK_PROBE_CONTROL.active() {
        Some(layer) => layer.jump_after_next_now(target_ns),
        None => CLOCK_PROBE_CONTROL
            .required("ClockProbeControl")
            .jump_after_next_now(target_ns),
    }
}
#[cfg(test)]
pub fn jump_on_next_sleep(target_ns: u64) {
    match CLOCK_PROBE_CONTROL.active() {
        Some(layer) => layer.jump_on_next_sleep(target_ns),
        None => CLOCK_PROBE_CONTROL
            .required("ClockProbeControl")
            .jump_on_next_sleep(target_ns),
    }
}
#[cfg(test)]
pub fn snapshot() -> Calls {
    match CLOCK_PROBE_CONTROL.active() {
        Some(layer) => layer.snapshot(),
        None => CLOCK_PROBE_CONTROL.required("ClockProbeControl").snapshot(),
    }
}
