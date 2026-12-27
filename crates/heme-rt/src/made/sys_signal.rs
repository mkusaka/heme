//! Translated from `std.sys.Signal`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals.blood
impl Signal {
    /// The number the host gives `s`: `SIGINT` 2, `SIGTERM` 15, `SIGHUP` 1, `SIGQUIT` 3, and
    /// `SIGUSR1`/`SIGUSR2`, whose numbers differ between Linux and Darwin.
    pub fn number(self) -> i32 {
        match self {
            Signal::Int => rt::os::SIGINT,
            Signal::Term => rt::os::SIGTERM,
            Signal::Hup => rt::os::SIGHUP,
            Signal::Quit => rt::os::SIGQUIT,
            Signal::Usr1 => rt::os::SIGUSR1,
            Signal::Usr2 => rt::os::SIGUSR2,
        }
    }
}

// std/sys/signals.blood
impl Signal {
    /// The watched signal the host number `n` names, or `None` for a signal this service does not
    /// watch (the same table answers the reverse lookup, so a new signal is one row).
    pub fn from_number(n: i32) -> Option<Signal> {
        for i in 0..rt::sys::WATCHED_BITS {
            if rt::Signal::number(rt::sys::WATCHED_SIGNALS[i as usize]) == n {
                return Some(rt::sys::WATCHED_SIGNALS[i as usize]);
            }
        }
        None
    }
}

// std/sys/signals.blood
impl Signal {
    /// `s`'s bit in a watcher mask, as `1u8 << i` for its row in [[std.sys.WATCHED_SIGNALS]].
    pub fn mask_bit(self) -> u8 {
        let bit: u64 = 'find_1: {
            for i in 0..rt::sys::WATCHED_BITS {
                if rt::sys::WATCHED_SIGNALS[i as usize] == self {
                    break 'find_1 i;
                }
            }
            0
        };
        (1u64 << bit) as u8
    }
}
