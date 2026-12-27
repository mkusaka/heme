//! Translated from `std.tests.sim_copy_spy_ctrl`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sim/fs_tests.blood
#[cfg(test)]
pub fn reset_trace(fail_resolve_at: u64) {
    match SIM_COPY_SPY_CTRL.active() {
        Some(layer) => layer.reset_trace(fail_resolve_at),
        None => SIM_COPY_SPY_CTRL
            .required("SimCopySpyCtrl")
            .reset_trace(fail_resolve_at),
    }
}
#[cfg(test)]
pub fn take_trace() -> Vec<Str> {
    match SIM_COPY_SPY_CTRL.active() {
        Some(layer) => layer.take_trace(),
        None => SIM_COPY_SPY_CTRL.required("SimCopySpyCtrl").take_trace(),
    }
}
#[cfg(test)]
pub fn read_live(path: &str) -> Vec<u8> {
    match SIM_COPY_SPY_CTRL.active() {
        Some(layer) => layer.read_live(path),
        None => SIM_COPY_SPY_CTRL.required("SimCopySpyCtrl").read_live(path),
    }
}
