//! Translated from `std.tests.ord`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ord_tests.blood
#[test]
#[cfg(test)]
fn std_ordering_hash_runs_with_zero_heap_allocs_and_produces_distinct_hashes() {
    rt::testing::check(|| {
        let hl: u64 = rt::ord_tests::ord_hash_zero_alloc(Ordering::Less);
        let he: u64 = rt::ord_tests::ord_hash_zero_alloc(Ordering::Equal);
        let hg: u64 = rt::ord_tests::ord_hash_zero_alloc(Ordering::Greater);
        assert!(hl != he && hl != hg && he != hg);
        Ok(())
    });
}
