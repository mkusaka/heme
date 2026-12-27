//! Translated from `std.ord_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ord_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ord_hash_zero_alloc(o: Ordering) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::Hash::hash(&o)
}
