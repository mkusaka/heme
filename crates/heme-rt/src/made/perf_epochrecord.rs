//! Translated from `std.perf.EpochRecord`.
pub use crate::made::types::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf/epoch_lock.blood
impl EpochRecord {
    /// Whether `r` still holds the lock at clock reading `now_ns`.
    pub fn is_live(&self, now_ns: u64, cfg: EpochLockConfig) -> bool {
        matches!(self.state, EpochState::Held)
            && now_ns >= self.since_ns
            && now_ns - self.since_ns < cfg.stale_after_ns
    }
}
