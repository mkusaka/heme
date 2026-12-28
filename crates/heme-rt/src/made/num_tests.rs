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

// std/num_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_CHECKED_SAT_OK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    u8::MAX.saturating_add(1) == u8::MAX
        && 20u8.saturating_mul(20) == u8::MAX
        && 15u8.saturating_mul(17) == 255
        && 300u16.saturating_mul(300) == u16::MAX
        && 70000u32.saturating_mul(70000) == u32::MAX
        && 1u32.saturating_sub(5) == 0
        && u64::MAX.saturating_add(1) == u64::MAX
        && u64::MAX.saturating_mul(2) == u64::MAX
        && 1u64.saturating_sub(5) == 0
        && i8::MAX.saturating_add(1) == i8::MAX
        && i8::MIN.saturating_add(-1) == i8::MIN
        && i8::MIN.saturating_mul(-1) == i8::MAX
        && i16::MIN.saturating_mul(-1) == i16::MAX
        && i32::MIN.saturating_sub(1) == i32::MIN
        && i32::MAX.saturating_sub(-1) == i32::MAX
        && i32::MIN.saturating_mul(-1) == i32::MAX
        && i64::MAX.saturating_add(1) == i64::MAX
        && i64::MIN.saturating_add(-1) == i64::MIN
        && i64::MIN.saturating_sub(1) == i64::MIN
        && i64::MAX.saturating_sub(-1) == i64::MAX
        && i64::MIN.saturating_mul(-1) == i64::MAX
        && i64::MIN.checked_mul(-1).ok_or(Overflow {}).unwrap_or(0) == 0
        && i64::MAX.checked_mul(-1).ok_or(Overflow {}).unwrap_or(0) == i64::MIN + 1
        && i64::MAX.checked_add(1).ok_or(Overflow {}).unwrap_or(0) == 0
        && i64::MIN.checked_sub(1).ok_or(Overflow {}).unwrap_or(0) == 0
});

// std/num_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_ISQRT_OK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    rt::u8_::isqrt(0u8) == 0
        && rt::u8_::isqrt(1u8) == 1
        && rt::u8_::isqrt(3u8) == 1
        && rt::u8_::isqrt(4u8) == 2
        && rt::u8_::isqrt(224u8) == 14
        && rt::u8_::isqrt(225u8) == 15
        && rt::u8_::isqrt(u8::MAX) == 15
        && rt::u16_::isqrt(0u16) == 0
        && rt::u16_::isqrt(1u16) == 1
        && rt::u16_::isqrt(3u16) == 1
        && rt::u16_::isqrt(4u16) == 2
        && rt::u16_::isqrt(65024u16) == 254
        && rt::u16_::isqrt(65025u16) == 255
        && rt::u16_::isqrt(u16::MAX) == 255
        && rt::u32_::isqrt(0u32) == 0
        && rt::u32_::isqrt(u32::MAX) == 65535
        && rt::u64_::isqrt(0u64) == 0
        && rt::u64_::isqrt(1u64) == 1
        && rt::u64_::isqrt(2u64) == 1
        && rt::u64_::isqrt(3u64) == 1
        && rt::u64_::isqrt(4u64) == 2
        && rt::u64_::isqrt(0xffff_fffe_0000_0000u64) == 0xffff_fffe
        && rt::u64_::isqrt(0xffff_fffe_0000_0001u64) == 0xffff_ffff
        && rt::u64_::isqrt(u64::MAX) == 0xffff_ffff
});
