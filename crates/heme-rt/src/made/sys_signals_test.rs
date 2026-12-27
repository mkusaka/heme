//! Translated from `std.sys.signals.Test`.
pub use crate::made::types::*;
use crate::sys::signals::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals/test_layer.blood
impl Test {
    /// Raises `sig` for every open watcher watching it on the active `std.sys.Signals.Test`.
    #[inline]
    pub fn inject(sig: Signal) {
        rt::sys::signals::test_control::inject(sig);
    }
}

// std/sys/signals/test_layer.blood
impl Test {
    /// Returns whether any open watcher on the active `std.sys.Signals.Test` watches `sig`.
    #[inline]
    pub fn is_watching(sig: Signal) -> bool {
        rt::sys::signals::test_control::is_watching(sig)
    }
}

// std/sys/signals/test_layer.blood
impl Test {
    /// Returns how many watchers are still open on the active `std.sys.Signals.Test`.
    #[inline]
    pub fn open_count() -> u64 {
        rt::sys::signals::test_control::open_count()
    }
}
