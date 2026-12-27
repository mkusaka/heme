//! Translated from `std.tests.arena`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/arena_tests.blood
#[cfg(test)]
impl DenseId for TestItemId {
    fn of(value: u64) -> TestItemId {
        TestItemId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

// std/arena_tests.blood
#[cfg(test)]
impl DenseId for OneBasedId {
    fn of(value: u64) -> OneBasedId {
        OneBasedId {
            raw: (value + 1) as u32,
        }
    }
    fn index(&self) -> u64 {
        if self.raw == 0 {
            u64::MAX
        } else {
            (self.raw - 1) as u64
        }
    }
}
