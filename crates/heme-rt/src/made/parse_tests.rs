//! Translated from `std.parse_tests`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/parse_tests.blood
#[cfg(test)]
/// Parsed `f64` bit pattern, or `0xDEAD_BEEF_DEAD_BEEFu64` when malformed.
#[cfg(test)]
pub(crate) fn f64_bits(s: &str) -> u64 {
    match 'try_1: {
        Ok((match rt::num::parse_f64(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .to_bits())
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => 0xDEAD_BEEF_DEAD_BEEF,
    }
}

// std/parse_tests.blood
#[cfg(test)]
/// What `parse_u64` makes of `s`: the byte it named, -1 when it read a number, -2 on overflow.
#[cfg(test)]
pub(crate) fn at_of(s: &str) -> i64 {
    match 'try_1: {
        let _: u64 = match rt::num::parse_u64(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => at as i64,
        Err(rt::OneOf2::B(Overflow {})) => -2,
    }
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_i64_status(s: &str) -> i64 {
    match 'try_1: {
        let _: i64 = match rt::num::parse_i64(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => at as i64,
        Err(rt::OneOf2::B(Overflow {})) => -2,
    }
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_radix_status(s: &str, radix: u8) -> i64 {
    match 'try_1: {
        let _: u64 = match rt::num::parse_u64_radix(s, radix) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => at as i64,
        Err(rt::OneOf2::B(Overflow {})) => -2,
    }
}

// std/parse_tests.blood
#[cfg(test)]
/// Parsed `f32` bit pattern, or `0xDEAD_BEEFu32` when malformed.
#[cfg(test)]
pub(crate) fn f32_bits(s: &str) -> u32 {
    match 'try_1: {
        Ok((match rt::num::parse_f32(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .to_bits())
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => 0xDEAD_BEEF,
    }
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_f32_bytes_zero_alloc_check() -> bool {
    let _budget = AllocBudget::new(0);
    let a: f32 = rt::num::parse_f32_bytes(b"3.1415927").unwrap_or(0.0f32);
    let b: f32 = rt::num::parse_f32_bytes(b"7.038531e-26").unwrap_or(0.0f32);
    let c: f32 = rt::num::parse_f32_bytes(b"-3.4028235677973366e38").unwrap_or(0.0f32);
    let d: f32 = rt::num::parse_f32_bytes(b"7.006492321624086e-46").unwrap_or(0.0f32);
    let e: f32 = rt::num::parse_f32_bytes(b"-0.0").unwrap_or(1.0f32);
    let f: f32 = rt::num::parse_f32_bytes(b"-INFINITY").unwrap_or(0.0f32);
    let n: f32 = rt::num::parse_f32_bytes(b"NaN").unwrap_or(0.0f32);
    a.to_bits() == 0x4049_0fdb
        && b.to_bits() == 0x15ae_43fd
        && c.to_bits() == 0xff7f_ffff
        && d.to_bits() == 0x0000_0001
        && e.to_bits() == 0x8000_0000
        && f.to_bits() == 0xff80_0000
        && n.is_nan()
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_int_zero_alloc_check(long_zeros: &str) -> bool {
    let _budget = AllocBudget::new(0);
    let u_ok: bool = rt::num::parse_u64("0").unwrap_or(1) == 0
        && rt::num::parse_u64("+42").unwrap_or(0) == 42
        && rt::num::parse_u64("18446744073709551615").unwrap_or(0) == u64::MAX
        && rt::num::parse_u64(long_zeros).unwrap_or(0) == 7;
    let i_ok: bool = rt::num::parse_i64("-0").unwrap_or(1) == 0
        && rt::num::parse_i64("+123456789").unwrap_or(0) == 123456789
        && rt::num::parse_i64("-9223372036854775808").unwrap_or(0) == i64::MIN
        && rt::num::parse_i64("9223372036854775807").unwrap_or(0) == i64::MAX;
    let r_ok: bool = rt::num::parse_u64_radix("101101", 2).unwrap_or(0) == 45
        && rt::num::parse_u64_radix("777", 8).unwrap_or(0) == 511
        && rt::num::parse_u64_radix("deadBEEF", 16).unwrap_or(0) == 0xdead_beef
        && rt::num::parse_u64_radix("ffffffffffffffff", 16).unwrap_or(0) == u64::MAX
        && rt::num::parse_u64_radix("3w5e11264sgsf", 36).unwrap_or(0) == u64::MAX;
    let u_err: bool = match 'try_1: {
        let _ = match rt::num::parse_u64("18446744073709551616") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::B(Overflow {})) => true,
        Err(rt::OneOf2::A(Malformed { .. })) => false,
    };
    let i_err: bool = match 'try_2: {
        let _ = match rt::num::parse_i64("-12x") {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => at == 3,
        Err(rt::OneOf2::B(Overflow {})) => false,
    };
    let r_err: bool = match 'try_3: {
        let _ = match rt::num::parse_u64_radix("1g", 16) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => at == 1,
        Err(rt::OneOf2::B(Overflow {})) => false,
    };
    u_ok && i_ok && r_ok && u_err && i_err && r_err
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PARSE_W1_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::parse_tests::parse_w1_const_probe());

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_w1_const_probe() -> bool {
    let z40: Str = Str::lit("0000000000000000000000000000000000000000");
    let b64: u64 = match rt::num::parse_u64_radix(
        "1111111111111111111111111111111100000000000000000000000000000001",
        2,
    ) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let o21: u64 = match rt::num::parse_u64_radix("777777777777777777777", 8) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let h16: u64 = match rt::num::parse_u64_radix("0123456789ABCDEF", 16) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let h8: u64 = match rt::num::parse_u64_radix("deadBEEF", 16) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let h12: u64 = match rt::num::parse_u64_radix("123456789abc", 16) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let r36: u64 = match rt::num::parse_u64_radix("3w5e11264sgsf", 36) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let zp: u64 = match rt::num::parse_u64(&rt::str_concat(&z40, "987654321")) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let ps: u64 = match rt::num::parse_u64("+42") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let fl: f64 = match rt::num::parse_f64("3.141592653589793238462643383279") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let ft: f64 = match rt::num::parse_f64("1.000000000000000000000000000000") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    b64 == 0xffff_ffff_0000_0001
        && o21 == 0x7fff_ffff_ffff_ffff
        && h16 == 0x0123_4567_89ab_cdef
        && h8 == 0xdead_beef
        && h12 == 0x1234_5678_9abc
        && r36 == u64::MAX
        && zp == 987654321
        && ps == 42
        && fl.to_bits() == 0x4009_21fb_5444_2d18
        && ft.to_bits() == 0x3ff0_0000_0000_0000
        && rt::num::digit_value(b'f') == 15
        && rt::num::digit_value(b'Z') == 35
        && rt::num::digit_value(b'/') == 255
}
