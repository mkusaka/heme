//! Translated from `std.tests.fs_probe_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock_tests.blood
#[cfg(test)]
pub fn reset() {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.reset(),
        None => FS_PROBE_CONTROL.required("FsProbeControl").reset(),
    }
}
#[cfg(test)]
pub fn set_error_path(path: &str) {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.set_error_path(path),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .set_error_path(path),
    }
}
#[cfg(test)]
pub fn error_path() -> Str {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.error_path(),
        None => FS_PROBE_CONTROL.required("FsProbeControl").error_path(),
    }
}
#[cfg(test)]
pub fn set_open_error(kind: Option<IoKind>) {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.set_open_error(kind),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .set_open_error(kind),
    }
}
#[cfg(test)]
pub fn set_unlock_error(kind: Option<IoKind>) {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.set_unlock_error(kind),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .set_unlock_error(kind),
    }
}
#[cfg(test)]
pub fn set_stat_fault(fault: StatFault) {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.set_stat_fault(fault),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .set_stat_fault(fault),
    }
}
#[cfg(test)]
pub fn set_lock_fault(fault: LockFault) {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.set_lock_fault(fault),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .set_lock_fault(fault),
    }
}
#[cfg(test)]
pub fn record_open(path: &str, how: OpenHow) -> Option<IoKind> {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.record_open(path, how),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .record_open(path, how),
    }
}
#[cfg(test)]
pub fn record_opened_fd(raw: i32) {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.record_opened_fd(raw),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .record_opened_fd(raw),
    }
}
#[cfg(test)]
pub fn record_stat() -> StatFault {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.record_stat(),
        None => FS_PROBE_CONTROL.required("FsProbeControl").record_stat(),
    }
}
#[cfg(test)]
pub fn record_lock(how: FlockMode) -> Option<IoKind> {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.record_lock(how),
        None => FS_PROBE_CONTROL.required("FsProbeControl").record_lock(how),
    }
}
#[cfg(test)]
pub fn record_unlock() -> Option<IoKind> {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.record_unlock(),
        None => FS_PROBE_CONTROL.required("FsProbeControl").record_unlock(),
    }
}
#[cfg(test)]
pub fn record_close(raw: i32) {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.record_close(raw),
        None => FS_PROBE_CONTROL
            .required("FsProbeControl")
            .record_close(raw),
    }
}
#[cfg(test)]
pub fn snapshot() -> Record {
    match FS_PROBE_CONTROL.active() {
        Some(layer) => layer.snapshot(),
        None => FS_PROBE_CONTROL.required("FsProbeControl").snapshot(),
    }
}
