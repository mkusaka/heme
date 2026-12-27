//! Translated from `std.sys.clock.Test`.
pub use crate::made::types::*;
use crate::sys::clock::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
impl Test {
    /// Adds `d` to the active `std.sys.Clock.Test` reading when `d.ns > 0` (saturating at `std.u64.MAX`).
    #[inline]
    pub fn advance(d: Duration) {
        rt::sys::clock::test_control::advance(d);
    }
}

// std/test/layers.blood
impl Test {
    /// Returns the active `std.sys.Clock.Test` reading without applying its per-read step.
    #[inline]
    pub fn reading() -> u64 {
        rt::sys::clock::test_control::reading()
    }
}

// std/test/layers.blood
impl Test {
    /// Makes every later `now` or `wall` on the active `std.sys.Clock.Test` add `d` after returning
    /// (clamped at `0` for `d.ns <= 0`).
    #[inline]
    pub fn set_step(d: Duration) {
        rt::sys::clock::test_control::set_step(d);
    }
}

// std/test/layers.blood
#[cfg(test)]
impl Test {
    /// Resets the active `std.sys.Clock.Test` to `0` with no per-read step.
    #[inline]
    pub fn reset() {
        rt::sys::clock::test_control::reset();
    }
}
