//! Translated from `std.scalars_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bind/scalars_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn read_uleb128_zero_alloc(bytes: &[u8], at: u64) -> VarintStatus {
    let _budget = AllocBudget::new(0);
    rt::bind::read_uleb128(bytes, at)
}
