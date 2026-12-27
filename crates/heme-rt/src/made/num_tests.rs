//! Translated from `std.num_tests`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn cmp_str_zero_alloc(a: &str, b: &str) -> Ordering {
    let _budget = AllocBudget::new(0);
    a.cmp(b)
}

// std/num_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn hash_zero_alloc<T: rt::Hash>(v: &T) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::Hash::hash(v)
}
