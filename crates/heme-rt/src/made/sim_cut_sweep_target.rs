//! Translated from `std.sim.cut_sweep_target`.
pub use crate::made::types::*;
use crate::sim::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sim/fs.blood
pub fn setup() -> Result<(), IoError> {
    match CUT_SWEEP_TARGET.active() {
        Some(layer) => layer.setup(),
        None => CUT_SWEEP_TARGET.required("std.sim.CutSweepTarget").setup(),
    }
}
pub fn run() -> Result<(), IoError> {
    match CUT_SWEEP_TARGET.active() {
        Some(layer) => layer.run(),
        None => CUT_SWEEP_TARGET.required("std.sim.CutSweepTarget").run(),
    }
}
pub fn verify() -> Result<bool, IoError> {
    match CUT_SWEEP_TARGET.active() {
        Some(layer) => layer.verify(),
        None => CUT_SWEEP_TARGET.required("std.sim.CutSweepTarget").verify(),
    }
}
