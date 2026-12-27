//! Translated from `std.tests.map_ordered`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/map/ordered_tests.blood
#[cfg(test)]
impl rt::Hash for Jam {
    fn hash(&self) -> u64 {
        7
    }
}
