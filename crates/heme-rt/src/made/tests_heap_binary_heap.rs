//! Translated from `std.tests.heap_binary_heap`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/heap/binary_heap_tests.blood
#[cfg(test)]
impl PartialEq for OrdOnly {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
#[cfg(test)]
impl Eq for OrdOnly {}
#[cfg(test)]
impl PartialOrd for OrdOnly {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[cfg(test)]
impl Ord for OrdOnly {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.rank < other.rank {
            Ordering::Less
        } else if self.rank > other.rank {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
}
