//! Translated from `std.bits_tests`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_BITS_PARITY: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    rt::u64_::bit(0x8000_0000_0000_0001u64, 0)
        && rt::u64_::bit(0x8000_0000_0000_0001u64, 63)
        && !rt::u64_::bit(0x8000_0000_0000_0001u64, 32)
        && rt::u64_::clear_lowest(0u64) == 0
        && rt::u64_::clear_lowest(0x1040u64) == 0x1000
        && rt::u64_::mask_below(0u64) == 0
        && rt::u64_::mask_below(64u64) == 0xffff_ffff_ffff_ffff
        && rt::u64_::prefix_xor(((1u64 << 3) | (1u64 << 9)))
            == (((1u64 << 9) - 1) & !((1u64 << 3) - 1))
});
