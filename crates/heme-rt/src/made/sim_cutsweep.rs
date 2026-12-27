//! Translated from `std.sim.CutSweep`.
pub use crate::made::types::*;
use crate::sim::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sim/fs.blood
impl CutSweep {
    /// Whether the uncut baseline operation succeeded.
    pub fn baseline(self) -> bool {
        self.baseline_ok
    }
}

// std/sim/fs.blood
impl CutSweep {
    /// Mutating write/sync/rename-style edges the baseline pass counted.
    pub fn edges(self) -> u64 {
        self.edges
    }
}

// std/sim/fs.blood
impl CutSweep {
    /// The first edge whose recovery check failed (`0`: none or a post-completion crash), and
    /// whether it cut before the edge; `(0, true)` names a failure after `run` completed.
    pub fn first_bad(self) -> (u64, bool) {
        (self.first_bad_at, self.first_bad_before)
    }
}

// std/sim/fs.blood
impl CutSweep {
    /// Whether the baseline operation ran and every before/after cut recovered.
    pub fn passed(self) -> bool {
        self.passed
    }
}

// std/sim/fs.blood
#[cfg(test)]
impl CutSweep {
    /// Crash checks this sweep ran: every seed after a completed run, then every seed at every
    /// before/after edge.
    pub fn checks(self) -> u64 {
        self.checks
    }
}
