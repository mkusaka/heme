//! Translated from `std.tests.ffi_cfn`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ffi/cfn_tests.blood
#[test]
#[cfg(test)]
fn a_cfn_is_one_word_so_a_c_table_of_them_is_c_s_own_layout() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<CFn<fn(i64) -> i64>>() as u64, 8);
        assert_eq!(std::mem::align_of::<CFn<fn(i64) -> i64>>() as u64, 8);
        Ok(())
    });
}
