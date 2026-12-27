//! Translated from `std.tests.atomic_fault_ctrl`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs_tests.blood
#[cfg(test)]
pub fn reset(cfg: AtomicFaultCfg) {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.reset(cfg),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").reset(cfg),
    }
}
#[cfg(test)]
pub fn snapshot() -> AtomicFaultCfg {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.snapshot(),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").snapshot(),
    }
}
#[cfg(test)]
pub fn on_open_new() -> bool {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.on_open_new(),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").on_open_new(),
    }
}
#[cfg(test)]
pub fn on_write() -> bool {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.on_write(),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").on_write(),
    }
}
#[cfg(test)]
pub fn on_close() -> bool {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.on_close(),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").on_close(),
    }
}
#[cfg(test)]
pub fn on_rename() -> bool {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.on_rename(),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").on_rename(),
    }
}
#[cfg(test)]
pub fn on_remove() {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.on_remove(),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").on_remove(),
    }
}
#[cfg(test)]
pub fn on_sync(how: SyncMode) -> bool {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.on_sync(how),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").on_sync(how),
    }
}
#[cfg(test)]
pub fn on_sync_dir() -> bool {
    match ATOMIC_FAULT_CTRL.active() {
        Some(layer) => layer.on_sync_dir(),
        None => ATOMIC_FAULT_CTRL.required("AtomicFaultCtrl").on_sync_dir(),
    }
}
