//! Translated from `std.sys.signals.test_control`.
pub use crate::made::types::*;
use crate::sys::signals::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals/test_layer.blood
/// Raises `sig` for every open watcher that watches it. A raise while the signal is already
/// pending is coalesced, as a blocked signal is: the mask bit stays set and the queue keeps
/// one delivery.
pub fn inject(sig: Signal) {
    match TEST_CONTROL.active() {
        Some(layer) => layer.inject(sig),
        None => TEST_CONTROL
            .required("std.sys.Signals.TestControl")
            .inject(sig),
    }
}
/// How many watchers are still open.
pub fn open_count() -> u64 {
    match TEST_CONTROL.active() {
        Some(layer) => layer.open_count(),
        None => TEST_CONTROL
            .required("std.sys.Signals.TestControl")
            .open_count(),
    }
}
/// Whether any open watcher watches `sig`.
pub fn is_watching(sig: Signal) -> bool {
    match TEST_CONTROL.active() {
        Some(layer) => layer.is_watching(sig),
        None => TEST_CONTROL
            .required("std.sys.Signals.TestControl")
            .is_watching(sig),
    }
}
