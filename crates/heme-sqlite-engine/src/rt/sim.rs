//! The simulated disk (`std.sim`) of `heme-rt`, with the disks of the tests in front of it.

use super::fs::IoError;
use super::layers::{self, Provided, Service};
use super::tape::Tape;
use std::rc::Rc;
use std::sync::Arc;

pub use heme_rt::made::types::SimFs;
pub use heme_rt::sim::{
    CutSweep, sim_fs, sim_fs_crash, sim_fs_crash_from, sim_fs_cut_sweep, sim_fs_faults_from,
    sim_fs_run,
};
pub use heme_rt::{SimFsFaults, SimOp, SimOut};

/// `std.sim.Disk`.
pub trait Disk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError>;
    fn crash(&self, seed: u64);
    fn crash_from(&self, t: &mut Tape);
    fn faults(&self, f: SimFsFaults);
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64);
}

pub static DISK: Service<dyn Disk> = Service::new();

/// The innermost disk of a test, as a disk of `heme-rt`.
struct Front;

impl heme_rt::sim::Disk for Front {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        layers::service(&DISK).run(op)
    }
    fn crash(&self, seed: u64) {
        layers::service(&DISK).crash(seed);
    }
    fn crash_from(&self, t: &mut Tape) {
        layers::service(&DISK).crash_from(t);
    }
    fn faults(&self, f: SimFsFaults) {
        layers::service(&DISK).faults(f);
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        layers::service(&DISK).faults_from(t, max_eio_op, max_space);
    }
}

/// `std.sim.CutSweepTarget`.
pub trait CutSweepTarget {
    fn setup(&self) -> Result<(), IoError>;
    fn run(&self) -> Result<(), IoError>;
    fn verify(&self) -> Result<bool, IoError>;
}

static TARGET: Service<dyn CutSweepTarget> = Service::new();

impl heme_rt::sim::CutSweepTarget for Front {
    fn setup(&self) -> Result<(), IoError> {
        layers::service(&TARGET).setup()
    }
    fn run(&self) -> Result<(), IoError> {
        layers::service(&TARGET).run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        layers::service(&TARGET).verify()
    }
}

/// Install what a sweep over the places of a crash runs.
pub fn provide_target(item: Rc<dyn CutSweepTarget>) -> (heme_rt::service::Provided, Provided) {
    let ours = layers::provide(&TARGET, item);
    (
        heme_rt::sim::CUT_SWEEP_TARGET.provide(Arc::new(Front)),
        ours,
    )
}

/// Install a disk of a test.
pub fn provide_disk(item: Rc<dyn Disk>) -> (heme_rt::service::Provided, Provided) {
    let ours = layers::provide(&DISK, item);
    (heme_rt::sim::DISK.provide(Arc::new(Front)), ours)
}
