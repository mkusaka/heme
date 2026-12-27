//! Translated from `std.tests.sim_win_console_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn reset(units: &[u16], handle: u64) {
    match SIM_WIN_CONSOLE_CONTROL.active() {
        Some(layer) => layer.reset(units, handle),
        None => SIM_WIN_CONSOLE_CONTROL
            .required("SimWinConsoleControl")
            .reset(units, handle),
    }
}
#[cfg(test)]
pub fn reads() -> u64 {
    match SIM_WIN_CONSOLE_CONTROL.active() {
        Some(layer) => layer.reads(),
        None => SIM_WIN_CONSOLE_CONTROL
            .required("SimWinConsoleControl")
            .reads(),
    }
}
