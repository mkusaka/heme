//! Translated from `std.replace_mode_probe`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/tree.blood
pub fn lstat_code(path: &[u8], st: &mut CStat) -> i32 {
    match REPLACE_MODE_PROBE.active() {
        Some(layer) => layer.lstat_code(path, st),
        None => REPLACE_MODE_PROBE
            .required("ReplaceModeProbe")
            .lstat_code(path, st),
    }
}
