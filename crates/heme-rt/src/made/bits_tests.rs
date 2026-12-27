//! Translated from `std.bits_tests`.
pub use crate::made::types::*;
use crate::sys::*;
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

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_prefix_xor(x: u64) -> u64 {
    let mut out: u64 = 0;
    let mut parity: u64 = 0;
    for i in 0u64..64 {
        parity ^= (x >> i) & 1;
        out |= parity << i;
    }
    out
}

// std/bits_tests.blood
#[cfg(test)]
/// Each row is `a`, `b`, incoming carry, expected low sum, expected carry out.
#[cfg(test)]
pub const ADD_CARRY_CASES: [(u64, u64, u64, u64, u64); 10] = [
    (0, 0, 0, 0, 0),
    (0, 0, 1, 1, 0),
    (u64::MAX, 0, 1, 0, 1),
    (0, u64::MAX, 1, 0, 1),
    (u64::MAX, u64::MAX, 0, 0xffff_ffff_ffff_fffe, 1),
    (u64::MAX, u64::MAX, 1, u64::MAX, 1),
    (1, u64::MAX, 0, 0, 1),
    (0, 0, 2, 1, 0),
    (u64::MAX, u64::MAX, 7, u64::MAX, 1),
    (0, 0, u64::MAX, 1, 0),
];

// std/bits_tests.blood
#[cfg(test)]
/// Compile-time parity for `add_carry` and `sub_borrow`: the same boundaries the runtime tables
/// below walk, evaluated by the BIR VM instead of codegen. `MAX + MAX + 1` wraps to `(MAX, 1)`
/// and `0 - 0 - 1` borrows to `(MAX, 1)`.
#[cfg(test)]
pub static CONST_ADD_CARRY_MAX: std::sync::LazyLock<(u64, u64)> =
    std::sync::LazyLock::new(|| rt::u64_::add_carry(u64::MAX, u64::MAX, 1));

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_ADD_CARRY_NORM: std::sync::LazyLock<(u64, u64)> =
    std::sync::LazyLock::new(|| rt::u64_::add_carry(u64::MAX, 0, 2));

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_REVERSE_BITS_PARITY: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    0u8.reverse_bits() == 0
        && 1u8.reverse_bits() == 0x80
        && 0x80u8.reverse_bits() == 1
        && u8::MAX.reverse_bits() == u8::MAX
        && 0x12u8.reverse_bits() == 0x48
        && 0u16.reverse_bits() == 0
        && 1u16.reverse_bits() == 0x8000
        && 0x0123u16.reverse_bits() == 0xc480
        && 0xaaaau16.reverse_bits() == 0x5555
        && 0u32.reverse_bits() == 0
        && 1u32.reverse_bits() == 0x8000_0000
        && 0x0123_4567u32.reverse_bits() == 0xe6a2_c480
        && 0xaaaa_aaaau32.reverse_bits() == 0x5555_5555
        && 0u64.reverse_bits() == 0
        && 1u64.reverse_bits() == 0x8000_0000_0000_0000
        && 0x0123_4567_89ab_cdefu64.reverse_bits() == 0xf7b3_d591_e6a2_c480
        && 0xaaaa_aaaa_aaaa_aaaau64.reverse_bits() == 0x5555_5555_5555_5555
        && 1i8.reverse_bits() == i8::MIN
        && i8::MIN.reverse_bits() == 1
        && i8::MAX.reverse_bits() == -2
        && (-1i8).reverse_bits() == -1
        && 1i16.reverse_bits() == i16::MIN
        && i16::MIN.reverse_bits() == 1
        && 1i32.reverse_bits() == i32::MIN
        && i32::MIN.reverse_bits() == 1
        && 1i64.reverse_bits() == i64::MIN
        && i64::MIN.reverse_bits() == 1
});

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ref_reverse_bits(x: u64, width: u64) -> u64 {
    let mut out: u64 = 0;
    for i in 0..width {
        if ((x >> i) & 1) != 0 {
            out |= 1u64 << (width - 1 - i);
        }
    }
    out
}

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static CONST_DIV_REM_WIDE_PARITY: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    rt::bits_tests::expect_div_rem_wide_zero(0, 0)
        && rt::bits_tests::expect_div_rem_wide_zero(u64::MAX, u64::MAX)
        && rt::bits_tests::expect_div_rem_wide_overflow(7, 0, 7)
        && rt::bits_tests::expect_div_rem_wide_overflow(u64::MAX, u64::MAX, u64::MAX)
        && rt::bits_tests::expect_div_rem_wide_eq(0, 7, 3, 2, 1)
        && rt::bits_tests::expect_div_rem_wide_eq(
            u64::MAX - 1,
            u64::MAX,
            u64::MAX,
            u64::MAX,
            u64::MAX - 1,
        )
        && rt::bits_tests::expect_div_rem_wide_eq(1u64 << 63, 0, (1u64 << 63) + 1, u64::MAX - 1, 2)
        && rt::bits_tests::expect_div_rem_wide_eq(
            0x8000_0000_0000_0000,
            0,
            0x8000_0000_ffff_ffff,
            0xffff_fffe_0000_0005,
            0x7fff_fff9_0000_0005,
        )
        && rt::bits_tests::expect_div_rem_wide_eq(
            0x4000_0000_0000_0000,
            0,
            0x4000_0000_7fff_ffff,
            0xffff_fffe_0000_0007,
            0x3fff_fffa_8000_0007,
        )
        && rt::bits_tests::expect_div_rem_wide_eq(
            0x1_0000_0000,
            0x8000_0000_0000_0001,
            0x1_0000_0001,
            0xffff_ffff_8000_0000,
            0x8000_0001,
        )
        && rt::bits_tests::expect_div_rem_wide_eq(
            0x8000_0000,
            0,
            0x8000_0000_ffff_ffff,
            0xffff_fffe,
            0x2_ffff_fffe,
        )
});

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn expect_div_rem_wide_overflow(hi: u64, lo: u64, d: u64) -> bool {
    match 'try_1: {
        let _ = match rt::u64_::div_rem_wide(rt::u64_::Wide { hi, lo }, d) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(DivByZero {})) => false,
        Err(rt::OneOf2::B(Overflow {})) => true,
    }
}

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn expect_div_rem_wide_zero(hi: u64, lo: u64) -> bool {
    match 'try_1: {
        let _ = match rt::u64_::div_rem_wide(rt::u64_::Wide { hi, lo }, 0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(DivByZero {})) => true,
        Err(rt::OneOf2::B(Overflow {})) => false,
    }
}

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn expect_div_rem_wide_eq(hi: u64, lo: u64, d: u64, want_q: u64, want_r: u64) -> bool {
    match 'try_1: {
        let (q, r) = match rt::u64_::div_rem_wide(rt::u64_::Wide { hi, lo }, d) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(q == want_q && r == want_r)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(DivByZero {})) => false,
        Err(rt::OneOf2::B(Overflow {})) => false,
    }
}

// std/bits_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_wide_decomp(hi: u64, lo: u64, d: u64) {
    let q_hi: u64 = hi / d;
    let r_hi: u64 = hi % d;
    let (q_lo, rem): (u64, u64) = match rt::u64_::div_rem_wide(rt::u64_::Wide { hi: r_hi, lo }, d) {
        Ok(v) => v,
        Err(rt::OneOf2::A(DivByZero {})) => (0, d),
        Err(rt::OneOf2::B(Overflow {})) => (0, d),
    };
    assert!(rem < d);
    let p: rt::u64_::Wide = rt::u64_::mul_wide(q_lo, d);
    let (got_lo, c): (u64, u64) = rt::u64_::add_carry(p.lo, rem, 0);
    let got_hi: u64 = q_hi * d + p.hi + c;
    assert!(got_lo == lo && got_hi == hi);
}
