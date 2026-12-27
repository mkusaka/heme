//! Translated from `std.sys.clock.test_control`.
pub use crate::made::types::*;
use crate::sys::clock::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
/// Adds `d` to the reading when `d.ns > 0` (saturating at `std.u64.MAX`).
pub fn advance(d: Duration) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.advance(d),
        None => TEST_CONTROL
            .required("std.sys.Clock.TestControl")
            .advance(d),
    }
}
/// Makes every later `now` or `wall` add `d` after returning (clamped at `0` for `d.ns <= 0`).
pub fn set_step(d: Duration) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.set_step(d),
        None => TEST_CONTROL
            .required("std.sys.Clock.TestControl")
            .set_step(d),
    }
}
/// Returns the clock to `0` with no step.
pub fn reset() {
    match TEST_CONTROL.active() {
        Some(layer) => layer.reset(),
        None => TEST_CONTROL.required("std.sys.Clock.TestControl").reset(),
    }
}
/// The reading the next `now` returns, without stepping.
pub fn reading() -> u64 {
    match TEST_CONTROL.active() {
        Some(layer) => layer.reading(),
        None => TEST_CONTROL.required("std.sys.Clock.TestControl").reading(),
    }
}
