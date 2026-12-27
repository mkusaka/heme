//! Translated from `std.tests.core`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/core_tests.blood
#[test]
#[cfg(test)]
fn len_and_is_empty_read_slices_mut_slices_and_fixed_arrays_with_zero_allocations() {
    rt::testing::check(|| {
        rt::check_slice_len_zero_alloc();
        Ok(())
    });
}

// std/core_tests.blood
#[test]
#[cfg(test)]
fn core_min_max_clamp_slice_len_and_scalar_show_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let arr: [u64; 3] = [10, 20, 30];
        let mut marr: [u64; 2] = [1, 2];
        let mut out: Str = Str::with_capacity(64);
        assert!(rt::core_zero_alloc_check(&arr[..3], &mut marr, &mut out));
        Ok(())
    });
}
