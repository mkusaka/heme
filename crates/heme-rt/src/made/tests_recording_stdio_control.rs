//! Translated from `std.tests.recording_stdio_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn reset(data: &[u8], chunk_cap: u64) {
    match RECORDING_STDIO_CONTROL.active() {
        Some(layer) => layer.reset(data, chunk_cap),
        None => RECORDING_STDIO_CONTROL
            .required("RecordingStdioControl")
            .reset(data, chunk_cap),
    }
}
#[cfg(test)]
pub fn left() -> u64 {
    match RECORDING_STDIO_CONTROL.active() {
        Some(layer) => layer.left(),
        None => RECORDING_STDIO_CONTROL
            .required("RecordingStdioControl")
            .left(),
    }
}
#[cfg(test)]
pub fn pulled() -> u64 {
    match RECORDING_STDIO_CONTROL.active() {
        Some(layer) => layer.pulled(),
        None => RECORDING_STDIO_CONTROL
            .required("RecordingStdioControl")
            .pulled(),
    }
}
#[cfg(test)]
pub fn peak_cap() -> u64 {
    match RECORDING_STDIO_CONTROL.active() {
        Some(layer) => layer.peak_cap(),
        None => RECORDING_STDIO_CONTROL
            .required("RecordingStdioControl")
            .peak_cap(),
    }
}
#[cfg(test)]
pub fn max_ask() -> u64 {
    match RECORDING_STDIO_CONTROL.active() {
        Some(layer) => layer.max_ask(),
        None => RECORDING_STDIO_CONTROL
            .required("RecordingStdioControl")
            .max_ask(),
    }
}
