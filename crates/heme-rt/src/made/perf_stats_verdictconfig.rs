//! Translated from `std.perf.stats.VerdictConfig`.
pub use crate::made::types::*;
use crate::perf::stats::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf/stats.blood
impl VerdictConfig {
    pub fn default() -> VerdictConfig {
        VerdictConfig {
            bootstrap_resamples: 2000,
            confidence_permille: 950,
            min_effect_permille: 20,
            min_samples: 6,
            max_relative_iqr: 0.10,
            max_relative_mad: 0.08,
            max_relative_gap: 0.10,
        }
    }
}
