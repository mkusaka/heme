//! Translated from `std.sys.SignalWatcher`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals.blood
#[cfg(test)]
impl SignalWatcher {
    /// `w`'s service close, so a caller holding the handle writes `w.close()`.
    pub fn close(self) -> Result<(), IoError> {
        rt::sys::signals::close(self)
    }
}
