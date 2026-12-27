//! Translated from `std.tests.stdio_record_log`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io_tests.blood
#[cfg(test)]
pub fn count() -> u64 {
    match STDIO_RECORD_LOG.active() {
        Some(layer) => layer.count(),
        None => STDIO_RECORD_LOG.required("StdioRecordLog").count(),
    }
}
#[cfg(test)]
pub fn take_chunks() -> Vec<Bytes> {
    match STDIO_RECORD_LOG.active() {
        Some(layer) => layer.take_chunks(),
        None => STDIO_RECORD_LOG.required("StdioRecordLog").take_chunks(),
    }
}
