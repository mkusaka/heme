//! Translated from `std.tests.growing_read_ctrl`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs_tests.blood
#[cfg(test)]
pub fn reset(cfg: GrowingReadState) {
    match GROWING_READ_CTRL.active() {
        Some(layer) => layer.reset(cfg),
        None => GROWING_READ_CTRL.required("GrowingReadCtrl").reset(cfg),
    }
}
#[cfg(test)]
pub fn counts() -> (u64, u64, u64, u64) {
    match GROWING_READ_CTRL.active() {
        Some(layer) => layer.counts(),
        None => GROWING_READ_CTRL.required("GrowingReadCtrl").counts(),
    }
}
#[cfg(test)]
pub fn last_how() -> Option<OpenHow> {
    match GROWING_READ_CTRL.active() {
        Some(layer) => layer.last_how(),
        None => GROWING_READ_CTRL.required("GrowingReadCtrl").last_how(),
    }
}
#[cfg(test)]
pub fn on_open(how: OpenHow) {
    match GROWING_READ_CTRL.active() {
        Some(layer) => layer.on_open(how),
        None => GROWING_READ_CTRL.required("GrowingReadCtrl").on_open(how),
    }
}
#[cfg(test)]
pub fn on_stat_fd() -> (Option<IoKind>, Stat) {
    match GROWING_READ_CTRL.active() {
        Some(layer) => layer.on_stat_fd(),
        None => GROWING_READ_CTRL.required("GrowingReadCtrl").on_stat_fd(),
    }
}
#[cfg(test)]
pub fn on_read_some() -> (Option<IoKind>, u64) {
    match GROWING_READ_CTRL.active() {
        Some(layer) => layer.on_read_some(),
        None => GROWING_READ_CTRL.required("GrowingReadCtrl").on_read_some(),
    }
}
#[cfg(test)]
pub fn on_close() {
    match GROWING_READ_CTRL.active() {
        Some(layer) => layer.on_close(),
        None => GROWING_READ_CTRL.required("GrowingReadCtrl").on_close(),
    }
}
