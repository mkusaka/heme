//! Translated from `std.tests.mock_tty_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn reset() {
    match MOCK_TTY_CONTROL.active() {
        Some(layer) => layer.reset(),
        None => MOCK_TTY_CONTROL.required("MockTtyControl").reset(),
    }
}
#[cfg(test)]
pub fn set_fail_raw(code: Option<i32>) {
    match MOCK_TTY_CONTROL.active() {
        Some(layer) => layer.set_fail_raw(code),
        None => MOCK_TTY_CONTROL
            .required("MockTtyControl")
            .set_fail_raw(code),
    }
}
#[cfg(test)]
pub fn set_fail_restore(code: Option<i32>) {
    match MOCK_TTY_CONTROL.active() {
        Some(layer) => layer.set_fail_restore(code),
        None => MOCK_TTY_CONTROL
            .required("MockTtyControl")
            .set_fail_restore(code),
    }
}
#[cfg(test)]
pub fn set_saved(mode: TtyMode) {
    match MOCK_TTY_CONTROL.active() {
        Some(layer) => layer.set_saved(mode),
        None => MOCK_TTY_CONTROL.required("MockTtyControl").set_saved(mode),
    }
}
#[cfg(test)]
pub fn snapshot() -> MockTtyState {
    match MOCK_TTY_CONTROL.active() {
        Some(layer) => layer.snapshot(),
        None => MOCK_TTY_CONTROL.required("MockTtyControl").snapshot(),
    }
}
