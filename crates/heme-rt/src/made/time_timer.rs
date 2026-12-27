//! Translated from `std.time.Timer`.
pub use crate::made::types::*;
use crate::time::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/time.blood
#[cfg(test)]
impl Timer {
    /// The whole milliseconds since `t` started, a fraction of one cut off.
    #[inline]
    pub fn elapsed_ms(self) -> u64 {
        self.elapsed_ns() / 1000000
    }
}

// std/time.blood
#[cfg(test)]
impl Timer {
    /// A timer that starts at the clock's reading now.
    #[inline]
    pub fn start() -> Timer {
        Timer {
            start_ns: rt::sys::clock::now(),
        }
    }
}

// std/time.blood
#[cfg(test)]
impl Timer {
    /// The nanoseconds since `t` started, saturated at `0` if a clock reading precedes `start_ns`.
    #[inline]
    pub fn elapsed_ns(self) -> u64 {
        let now: u64 = rt::sys::clock::now();
        if now >= self.start_ns {
            now - self.start_ns
        } else {
            0
        }
    }
}
