//! Translated from `std.tests.which_fs_tape`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn add(path: &str, kind: FileKind, mode: u16, target: &str) {
    match WHICH_FS_TAPE.active() {
        Some(layer) => layer.add(path, kind, mode, target),
        None => WHICH_FS_TAPE
            .required("WhichFsTape")
            .add(path, kind, mode, target),
    }
}
#[cfg(test)]
pub fn stat(path: &str) -> Result<Stat, IoError> {
    match WHICH_FS_TAPE.active() {
        Some(layer) => layer.stat(path),
        None => WHICH_FS_TAPE.required("WhichFsTape").stat(path),
    }
}
#[cfg(test)]
pub fn resolve(path: &str) -> Result<Str, IoError> {
    match WHICH_FS_TAPE.active() {
        Some(layer) => layer.resolve(path),
        None => WHICH_FS_TAPE.required("WhichFsTape").resolve(path),
    }
}
