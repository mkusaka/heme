//! Translated from `std.sim.disk`.
pub use crate::made::types::*;
use crate::sim::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sim/fs.blood
pub fn run(op: &SimOp) -> Result<SimOut, IoError> {
    match DISK.active() {
        Some(layer) => layer.run(op),
        None => DISK.required("std.sim.Disk").run(op),
    }
}
pub fn crash(seed: u64) {
    match DISK.active() {
        Some(layer) => layer.crash(seed),
        None => DISK.required("std.sim.Disk").crash(seed),
    }
}
pub fn crash_from(t: &mut Tape) {
    match DISK.active() {
        Some(layer) => layer.crash_from(t),
        None => DISK.required("std.sim.Disk").crash_from(t),
    }
}
/// Replaces the fault policy. The operation counts carry on, except that a different
/// `eintr_mask` restarts its own.
pub fn faults(f: SimFsFaults) {
    match DISK.active() {
        Some(layer) => layer.faults(f),
        None => DISK.required("std.sim.Disk").faults(f),
    }
}
pub fn faults_from(t: &mut Tape, max_eio_op: u64, max_space: u64) {
    match DISK.active() {
        Some(layer) => layer.faults_from(t, max_eio_op, max_space),
        None => DISK
            .required("std.sim.Disk")
            .faults_from(t, max_eio_op, max_space),
    }
}
