//! Translated from `std.perf.HwSample`.
pub use crate::made::types::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf.blood
impl HwSample {
    pub fn any(self) -> bool {
        matches!(self.instructions, Some(_))
            || matches!(self.cycles, Some(_))
            || matches!(self.branch_misses, Some(_))
            || matches!(self.cache_misses, Some(_))
    }
}
