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
