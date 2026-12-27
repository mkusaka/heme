//! Translated from `std.tests.ffi_types`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ffi/types_tests.blood
#[test]
#[cfg(test)]
fn the_six_c_target_scalars_hold_one_8_byte_word_in_blood() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<CLong>() as u64, 8);
        assert_eq!(std::mem::size_of::<CULong>() as u64, 8);
        assert_eq!(std::mem::size_of::<CSize>() as u64, 8);
        assert_eq!(std::mem::size_of::<CSsize>() as u64, 8);
        assert_eq!(std::mem::size_of::<CNfds>() as u64, 8);
        assert_eq!(std::mem::align_of::<CNfds>() as u64, 8);
        assert_eq!(std::mem::size_of::<COff>() as u64, 8);
        assert_eq!(std::mem::align_of::<COff>() as u64, 8);
        Ok(())
    });
}
