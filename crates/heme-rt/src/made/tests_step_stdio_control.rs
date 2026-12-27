//! Translated from `std.tests.step_stdio_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn feed(bytes: &[u8]) {
    match STEP_STDIO_CONTROL.active() {
        Some(layer) => layer.feed(bytes),
        None => STEP_STDIO_CONTROL.required("StepStdioControl").feed(bytes),
    }
}
#[cfg(test)]
pub fn fail_with(at: u64, code: i32) {
    match STEP_STDIO_CONTROL.active() {
        Some(layer) => layer.fail_with(at, code),
        None => STEP_STDIO_CONTROL
            .required("StepStdioControl")
            .fail_with(at, code),
    }
}
#[cfg(test)]
pub fn reads_pos() -> u64 {
    match STEP_STDIO_CONTROL.active() {
        Some(layer) => layer.reads_pos(),
        None => STEP_STDIO_CONTROL.required("StepStdioControl").reads_pos(),
    }
}
