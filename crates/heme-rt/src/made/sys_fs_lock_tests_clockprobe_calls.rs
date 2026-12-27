//! Translated from `std.sys.fs_lock_tests.ClockProbe.Calls`.
pub use crate::made::types::*;
use crate::sys::fs_lock_tests::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
impl Calls {
    pub(crate) fn empty() -> Calls {
        Calls {
            now_ns: 0,
            now_calls: 0,
            sleeps: Vec::new(),
            jump_after_now: None,
            jump_on_sleep: None,
        }
    }
}
