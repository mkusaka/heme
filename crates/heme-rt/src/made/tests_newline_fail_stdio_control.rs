//! Translated from `std.tests.newline_fail_stdio_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn feed(bytes: &[u8]) {
    match NEWLINE_FAIL_STDIO_CONTROL.active() {
        Some(layer) => layer.feed(bytes),
        None => NEWLINE_FAIL_STDIO_CONTROL
            .required("NewlineFailStdioControl")
            .feed(bytes),
    }
}
#[cfg(test)]
pub fn err_write_count() -> u64 {
    match NEWLINE_FAIL_STDIO_CONTROL.active() {
        Some(layer) => layer.err_write_count(),
        None => NEWLINE_FAIL_STDIO_CONTROL
            .required("NewlineFailStdioControl")
            .err_write_count(),
    }
}
