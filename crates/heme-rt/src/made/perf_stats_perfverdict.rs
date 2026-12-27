//! Translated from `std.perf.stats.PerfVerdict`.
pub use crate::made::types::*;
use crate::perf::stats::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf/stats.blood
impl PerfVerdict {
    /// The verdict's confidence interval, low then high.
    pub fn ci(self) -> (f64, f64) {
        match self {
            PerfVerdict::Faster { ci_lo, ci_hi, .. } => (ci_lo, ci_hi),
            PerfVerdict::Slower { ci_lo, ci_hi, .. } => (ci_lo, ci_hi),
            PerfVerdict::Inconclusive { ci_lo, ci_hi, .. } => (ci_lo, ci_hi),
        }
    }
}
