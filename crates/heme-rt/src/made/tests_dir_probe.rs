//! Translated from `std.tests.dir_probe`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/os_tests.blood
#[cfg(test)]
pub fn saw_once(path: &str, mode: u32) -> bool {
    match DIR_PROBE.active() {
        Some(layer) => layer.saw_once(path, mode),
        None => DIR_PROBE.required("DirProbe").saw_once(path, mode),
    }
}
