//! Translated from `std.tests.sort`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sort_tests.blood
#[cfg(test)]
impl PartialEq for OwnedOrdKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
#[cfg(test)]
impl Eq for OwnedOrdKey {}
#[cfg(test)]
impl PartialOrd for OwnedOrdKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for OwnedOrdKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank.cmp(&other.rank)
    }
}

// std/sort_tests.blood
#[cfg(test)]
impl PartialOrd for WrapU64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for WrapU64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.v.cmp(&other.v)
    }
}
