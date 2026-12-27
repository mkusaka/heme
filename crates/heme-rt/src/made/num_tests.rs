//! Translated from `std.num_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_WRAPPING_NEG_OK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    0u8.wrapping_neg() == 0
        && 1u8.wrapping_neg() == u8::MAX
        && u8::MAX.wrapping_neg() == 1
        && 0x80u8.wrapping_neg() == 0x80
        && 0u16.wrapping_neg() == 0
        && 1u16.wrapping_neg() == u16::MAX
        && u16::MAX.wrapping_neg() == 1
        && 0x8000u16.wrapping_neg() == 0x8000
        && 0u32.wrapping_neg() == 0
        && 1u32.wrapping_neg() == u32::MAX
        && u32::MAX.wrapping_neg() == 1
        && 0x8000_0000u32.wrapping_neg() == 0x8000_0000
        && 0u64.wrapping_neg() == 0
        && 1u64.wrapping_neg() == u64::MAX
        && u64::MAX.wrapping_neg() == 1
        && 0x8000_0000_0000_0000u64.wrapping_neg() == 0x8000_0000_0000_0000
        && 0i8.wrapping_neg() == 0
        && i8::MIN.wrapping_neg() == i8::MIN
        && i8::MAX.wrapping_neg() == -127
        && (-127i8).wrapping_neg() == i8::MAX
        && 0i16.wrapping_neg() == 0
        && i16::MIN.wrapping_neg() == i16::MIN
        && i16::MAX.wrapping_neg() == -32767
        && (-32767i16).wrapping_neg() == i16::MAX
        && 0i32.wrapping_neg() == 0
        && i32::MIN.wrapping_neg() == i32::MIN
        && i32::MAX.wrapping_neg() == -2147483647
        && (-2147483647i32).wrapping_neg() == i32::MAX
        && 0i64.wrapping_neg() == 0
        && i64::MIN.wrapping_neg() == i64::MIN
        && i64::MAX.wrapping_neg() == -9223372036854775807
        && (-9223372036854775807i64).wrapping_neg() == i64::MAX
        && i64::MIN.wrapping_neg().wrapping_neg() == i64::MIN
        && 1u64.wrapping_neg().wrapping_neg() == 1
        && 1u8.wrapping_neg() == u8::MAX
        && i64::MIN.wrapping_neg() == i64::MIN
});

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
