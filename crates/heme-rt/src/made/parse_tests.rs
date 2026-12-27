//! Translated from `std.parse_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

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
/// `len` ASCII `1`s with `bad` at `at`: a number that goes wrong in one byte.
#[cfg(test)]
pub(crate) fn one_byte_off(bad: u8, at: u64, len: u64) -> Str {
    let mut bs: Vec<u8> = Vec::with_capacity(len as usize);
    for i in 0..len {
        bs.push(if i == at { bad } else { 49 });
    }
    bytes_to_str(&bs).unwrap_or_default()
}

// std/parse_tests.blood
#[cfg(test)]
/// A value of every width, spread over the whole range.
#[cfg(test)]
pub(crate) fn spread(i: u64) -> u64 {
    let mut x: u64 = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 32)
}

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
/// Malformed byte offset reported by `parse_f64`, or `-1` when accepted.
#[cfg(test)]
pub(crate) fn f64_bad_at(s: &str) -> i64 {
    match 'try_1: {
        let _ = match rt::num::parse_f64(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at as i64,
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
#[cfg(test)]
pub(crate) fn parse_f64_bad(s: &str) -> i64 {
    match 'try_1: {
        let _ = match rt::num::parse_f64(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at as i64,
    }
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_f64_bytes_zero_alloc_check() -> bool {
    let _budget = AllocBudget::new(0);
    let a: f64 = rt::num::parse_f64_bytes(b"3.141592653589793").unwrap_or(0.0);
    let b: f64 = rt::num::parse_f64_bytes(b"-1.7976931348623157e+308").unwrap_or(0.0);
    let c: f64 = rt::num::parse_f64_bytes(b"5e-324").unwrap_or(0.0);
    let d: f64 = rt::num::parse_f64_bytes(b"-0.0").unwrap_or(1.0);
    let e: f64 = rt::num::parse_f64_bytes(b"9007199254740993.0").unwrap_or(0.0);
    let f: f64 = rt::num::parse_f64_bytes(b"0.12345678901234567890123456789").unwrap_or(0.0);
    let g: f64 = rt::num::parse_f64_bytes(b"inf").unwrap_or(0.0);
    let h: f64 = rt::num::parse_f64_bytes(b"-INFINITY").unwrap_or(0.0);
    let n: f64 = rt::num::parse_f64_bytes(b"NaN").unwrap_or(0.0);
    let p: f64 = rt::num::parse_f64_bytes(b"123.456789012345678").unwrap_or(0.0);
    let q: f64 = rt::num::parse_f64_bytes(b"9007199254740995").unwrap_or(0.0);
    let r: f64 = rt::num::parse_f64_bytes(b"1.23456789012345e-123").unwrap_or(0.0);
    a == 3.141592653589793
        && b == -1.7976931348623157e+308
        && c == 5e-324
        && d.to_bits() == 0x8000_0000_0000_0000
        && e == 9007199254740992.0
        && f == 0.12345678901234568
        && g.is_infinite()
        && g > 0.0
        && h.is_infinite()
        && h < 0.0
        && n.is_nan()
        && p.to_bits() == 0x405edd3c07fb4c99
        && q.to_bits() == 0x4340000000000002
        && r.to_bits() == 0x266a1da47cb534b7
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_parse_hex_radix_zero_alloc() {
    let _budget = AllocBudget::new(0);
    assert_eq!(rt::num::parse_i64_radix("-aBcD", 16).unwrap_or(0), -0xabcd);
    assert_eq!(
        rt::num::parse_i64_radix("+123AbCd", 16).unwrap_or(0),
        0x123abcd
    );
    assert_eq!(
        rt::num::parse_i64_radix("-deadBEEF", 16).unwrap_or(0),
        -0xdeadbeef
    );
    assert_eq!(
        rt::num::parse_i64_radix("12345678a", 16).unwrap_or(0),
        0x12345678a
    );
    assert_eq!(
        rt::num::parse_i64_radix("7fffffffffffffff", 16).unwrap_or(0),
        i64::MAX
    );
    assert_eq!(rt::parse_tests::parse_i64_radix_status("12_4", 16), 2);
    assert_eq!(rt::parse_tests::parse_i64_radix_status("-abcdex", 16), 6);
    assert_eq!(rt::parse_tests::parse_i64_radix_status("+g2345678", 16), 1);
    assert_eq!(rt::parse_tests::parse_i64_radix_status("-12345678g", 16), 9);
    assert_eq!(
        rt::parse_tests::parse_i64_radix_status("+0123456789abzdef", 16),
        13
    );
    // Signed bounds are checked after parsing, but a u64 overflow stops the scan.
    // Signed bounds are checked after parsing, but a u64 overflow stops the scan.
    assert_eq!(
        rt::parse_tests::parse_i64_radix_status("-8000000000000001x", 16),
        17
    );
    assert_eq!(
        rt::parse_tests::parse_i64_radix_status("-10000000000000000x", 16),
        -2
    );
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_i64_radix_status(s: &str, radix: u8) -> i64 {
    match 'try_1: {
        let _: i64 = match rt::num::parse_i64_radix(s, radix) {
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
pub(crate) fn check_parse_bounds_zero_alloc() {
    let _budget = AllocBudget::new(0);
    assert!(
        rt::num::parse_bool("true").unwrap_or(false)
            && !rt::num::parse_bool("false").unwrap_or(true)
    );
    let bad_bools: [Str; 12] = [
        Str::new(),
        Str::lit("True"),
        Str::lit("TRUE"),
        Str::lit("False"),
        Str::lit("FALSE"),
        Str::lit("1"),
        Str::lit("0"),
        Str::lit("yes"),
        Str::lit("no"),
        Str::lit(" true"),
        Str::lit("true "),
        Str::lit("t"),
    ];
    for i in 0u64..12 {
        assert_eq!(rt::parse_tests::parse_bool_bad(&bad_bools[i as usize]), 0);
    }
    assert!(rt::num::parse_u8("0").unwrap_or(9) == 0 && rt::num::parse_u8("+0").unwrap_or(9) == 0);
    assert!(
        rt::num::parse_u8("255").unwrap_or(0) == u8::MAX
            && rt::num::parse_u8("+255").unwrap_or(0) == u8::MAX
    );
    assert!(
        rt::parse_tests::parse_u8_status("256") == -2
            && rt::parse_tests::parse_u8_status("+256") == -2
            && rt::parse_tests::parse_u8_status("99999999999999999999") == -2
    );
    assert!(
        rt::parse_tests::parse_u8_status("") == 0
            && rt::parse_tests::parse_u8_status("+") == 1
            && rt::parse_tests::parse_u8_status("-1") == 0
            && rt::parse_tests::parse_u8_status("25x") == 2
    );
    assert!(
        rt::num::parse_u16("0").unwrap_or(9) == 0
            && rt::num::parse_u16("65535").unwrap_or(0) == u16::MAX
    );
    assert_eq!(rt::num::parse_u16("+65535").unwrap_or(0), u16::MAX);
    assert!(
        rt::parse_tests::parse_u16_status("65536") == -2
            && rt::parse_tests::parse_u16_status("99999999999999999999") == -2
    );
    assert!(
        rt::parse_tests::parse_u16_status("") == 0
            && rt::parse_tests::parse_u16_status("-1") == 0
            && rt::parse_tests::parse_u16_status("12a") == 2
    );
    assert!(
        rt::num::parse_u32("0").unwrap_or(9) == 0
            && rt::num::parse_u32("4294967295").unwrap_or(0) == u32::MAX
    );
    assert_eq!(rt::num::parse_u32("+4294967295").unwrap_or(0), u32::MAX);
    assert!(
        rt::parse_tests::parse_u32_status("4294967296") == -2
            && rt::parse_tests::parse_u32_status("99999999999999999999") == -2
    );
    assert!(
        rt::parse_tests::parse_u32_status("") == 0
            && rt::parse_tests::parse_u32_status("-1") == 0
            && rt::parse_tests::parse_u32_status("429496729x") == 9
    );
    assert!(
        rt::num::parse_i8("-128").unwrap_or(0) == i8::MIN
            && rt::num::parse_i8("127").unwrap_or(0) == i8::MAX
    );
    assert!(
        rt::num::parse_i8("+127").unwrap_or(0) == i8::MAX
            && rt::num::parse_i8("-0").unwrap_or(1) == 0
    );
    assert!(
        rt::parse_tests::parse_i8_status("-129") == -2
            && rt::parse_tests::parse_i8_status("128") == -2
            && rt::parse_tests::parse_i8_status("+128") == -2
    );
    assert!(
        rt::parse_tests::parse_i8_status("") == 0
            && rt::parse_tests::parse_i8_status("+") == 1
            && rt::parse_tests::parse_i8_status("-") == 1
            && rt::parse_tests::parse_i8_status("--1") == 1
    );
    assert!(
        rt::num::parse_i16("-32768").unwrap_or(0) == i16::MIN
            && rt::num::parse_i16("32767").unwrap_or(0) == i16::MAX
    );
    assert!(
        rt::parse_tests::parse_i16_status("-32769") == -2
            && rt::parse_tests::parse_i16_status("32768") == -2
            && rt::parse_tests::parse_i16_status("") == 0
            && rt::parse_tests::parse_i16_status("+-1") == 1
    );
    assert!(
        rt::num::parse_i32("-2147483648").unwrap_or(0) == i32::MIN
            && rt::num::parse_i32("2147483647").unwrap_or(0) == i32::MAX
    );
    assert!(
        rt::parse_tests::parse_i32_status("-2147483649") == -2
            && rt::parse_tests::parse_i32_status("2147483648") == -2
            && rt::parse_tests::parse_i32_status("") == 0
            && rt::parse_tests::parse_i32_status("-+1") == 1
    );
    // parse_i64_radix across radixes 2, 8, 10, 16, and 36 (MIN, MAX, MIN-1, MAX+1, signs).
    // parse_i64_radix across radixes 2, 8, 10, 16, and 36 (MIN, MAX, MIN-1, MAX+1, signs).
    assert!(
        rt::num::parse_i64_radix("0", 16).unwrap_or(1) == 0
            && rt::num::parse_i64_radix("-0", 16).unwrap_or(1) == 0
            && rt::num::parse_i64_radix("+0", 2).unwrap_or(1) == 0
    );
    assert!(
        rt::num::parse_i64_radix("-ff", 16).unwrap_or(0) == -255
            && rt::num::parse_i64_radix("+Ff", 16).unwrap_or(0) == 255
    );
    assert_eq!(
        rt::num::parse_i64_radix(
            "-1000000000000000000000000000000000000000000000000000000000000000",
            2
        )
        .unwrap_or(0),
        i64::MIN
    );
    assert_eq!(
        rt::num::parse_i64_radix(
            "111111111111111111111111111111111111111111111111111111111111111",
            2
        )
        .unwrap_or(0),
        i64::MAX
    );
    assert_eq!(
        rt::parse_tests::parse_i64_radix_status(
            "-1000000000000000000000000000000000000000000000000000000000000001",
            2
        ),
        -2
    );
    assert_eq!(
        rt::parse_tests::parse_i64_radix_status(
            "1000000000000000000000000000000000000000000000000000000000000000",
            2
        ),
        -2
    );
    assert_eq!(
        rt::num::parse_i64_radix("-1000000000000000000000", 8).unwrap_or(0),
        i64::MIN
    );
    assert_eq!(
        rt::num::parse_i64_radix("777777777777777777777", 8).unwrap_or(0),
        i64::MAX
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("-1000000000000000000001", 8) == -2
            && rt::parse_tests::parse_i64_radix_status("1000000000000000000000", 8) == -2
    );
    assert_eq!(
        rt::num::parse_i64_radix("-9223372036854775808", 10).unwrap_or(0),
        i64::MIN
    );
    assert_eq!(
        rt::num::parse_i64_radix("9223372036854775807", 10).unwrap_or(0),
        i64::MAX
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("-9223372036854775809", 10) == -2
            && rt::parse_tests::parse_i64_radix_status("9223372036854775808", 10) == -2
    );
    assert_eq!(
        rt::num::parse_i64_radix("-8000000000000000", 16).unwrap_or(0),
        i64::MIN
    );
    assert_eq!(
        rt::num::parse_i64_radix("-00000000000000008000000000000000", 16).unwrap_or(0),
        i64::MIN
    );
    assert_eq!(
        rt::num::parse_i64_radix("+7fffffffffffffff", 16).unwrap_or(0),
        i64::MAX
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("-8000000000000001", 16) == -2
            && rt::parse_tests::parse_i64_radix_status("8000000000000000", 16) == -2
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("-10000000000000000", 16) == -2
            && rt::parse_tests::parse_i64_radix_status("10000000000000000", 16) == -2
    );
    assert_eq!(
        rt::num::parse_i64_radix("-1y2p0ij32e8e8", 36).unwrap_or(0),
        i64::MIN
    );
    assert_eq!(
        rt::num::parse_i64_radix("-1Y2P0IJ32E8E8", 36).unwrap_or(0),
        i64::MIN
    );
    assert_eq!(
        rt::num::parse_i64_radix("1y2p0ij32e8e7", 36).unwrap_or(0),
        i64::MAX
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("-1y2p0ij32e8e9", 36) == -2
            && rt::parse_tests::parse_i64_radix_status("1y2p0ij32e8e8", 36) == -2
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("", 16) == 0
            && rt::parse_tests::parse_i64_radix_status("+", 16) == 1
            && rt::parse_tests::parse_i64_radix_status("-", 16) == 1
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("++1", 16) == 1
            && rt::parse_tests::parse_i64_radix_status("--1", 16) == 1
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("+-1", 16) == 1
            && rt::parse_tests::parse_i64_radix_status("-+1", 16) == 1
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("-0x10", 16) == 2
            && rt::parse_tests::parse_i64_radix_status("-102", 2) == 3
            && rt::parse_tests::parse_i64_radix_status("-78", 8) == 2
    );
    assert!(
        rt::parse_tests::parse_i64_radix_status("-8000000000000000x", 16) == 17
            && rt::parse_tests::parse_i64_radix_status(" 1", 16) == 0
    );
}

// std/parse_tests.blood
#[cfg(test)]
/// Malformed byte offset reported by `parse_f32`, or `-1` when accepted.
#[cfg(test)]
pub(crate) fn f32_bad_at(s: &str) -> i64 {
    match 'try_1: {
        let _ = match rt::num::parse_f32(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at as i64,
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
pub static PARSE_U64_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::parse_tests::parse_u64_const_probe());

// std/parse_tests.blood
#[cfg(test)]
/// `len` bytes of `'1'` with a valid two-byte UTF-8 `é` at `at`, so the parser sees a high
/// non-digit byte at `at` without breaking the string's UTF-8 invariants.
#[cfg(test)]
pub(crate) fn utf8_off(at: u64, len: u64) -> Str {
    let ones: Str = Str::lit("11111111111111111111");
    rt::str_concat(
        &rt::str_concat(&ones[..at as usize], "é"),
        &ones[(at + 2) as usize..len as usize],
    )
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PARSE_W1_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::parse_tests::parse_w1_const_probe());

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PARSE_W2_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::parse_tests::parse_w2_const_probe());

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub static PARSE_W2_SIMD_CONST_OK: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| rt::parse_tests::parse_w2_simd_const_probe());

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn f64_padded_bad_at(padded: &[u8], lo: u64, hi: u64) -> i64 {
    match 'try_1: {
        let _ = match rt::num::parse_f64_bytes(&padded[lo as usize..hi as usize]) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at as i64,
    }
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn f64_padded_bits(padded: &[u8], lo: u64, hi: u64) -> u64 {
    match 'try_1: {
        Ok(
            (match rt::num::parse_f64_bytes(&padded[lo as usize..hi as usize]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            })
            .to_bits(),
        )
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => 0xDEAD_BEEF_DEAD_BEEF,
    }
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_bool_bad(s: &str) -> i64 {
    match 'try_1: {
        let _ = match rt::num::parse_bool(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(-1)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at as i64,
    }
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_i16_status(s: &str) -> i64 {
    match 'try_1: {
        let _: i16 = match rt::num::parse_i16(s) {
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
pub(crate) fn parse_i32_status(s: &str) -> i64 {
    match 'try_1: {
        let _: i32 = match rt::num::parse_i32(s) {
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
pub(crate) fn parse_i8_status(s: &str) -> i64 {
    match 'try_1: {
        let _: i8 = match rt::num::parse_i8(s) {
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
pub(crate) fn parse_u16_status(s: &str) -> i64 {
    match 'try_1: {
        let _: u16 = match rt::num::parse_u16(s) {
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
pub(crate) fn parse_u32_status(s: &str) -> i64 {
    match 'try_1: {
        let _: u32 = match rt::num::parse_u32(s) {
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
pub(crate) fn parse_u8_status(s: &str) -> i64 {
    match 'try_1: {
        let _: u8 = match rt::num::parse_u8(s) {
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
/// Const-eval parity for the SWAR decimal widths, leading plus, overflow, and malformed offsets.
#[cfg(test)]
pub(crate) fn parse_u64_const_probe() -> bool {
    let a: u64 = match rt::num::parse_u64("7") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let b: u64 = match rt::num::parse_u64("1234") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let c: u64 = match rt::num::parse_u64("+1234567") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let d: u64 = match rt::num::parse_u64("12345678") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let e: u64 = match rt::num::parse_u64("123456789") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let f: u64 = match rt::num::parse_u64("1234567890123456") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let g: u64 = match rt::num::parse_u64("18446744073709551615") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let h: u64 = match rt::num::parse_u64("+18446744073709551615") {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    };
    let ov: u64 = match 'try_1: {
        match rt::num::parse_u64("18446744073709551616") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::B(Overflow {})) => 1,
        Err(rt::OneOf2::A(Malformed { .. })) => 2,
    };
    let bad: u64 = match 'try_2: {
        match rt::num::parse_u64("123456789x") {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { at })) => at,
        Err(rt::OneOf2::B(Overflow {})) => 99,
    };
    a == 7
        && b == 1234
        && c == 1234567
        && d == 12345678
        && e == 123456789
        && f == 1234567890123456
        && g == 18446744073709551615
        && h == 18446744073709551615
        && ov == 1
        && bad == 9
}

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

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_w2_const_probe() -> bool {
    let a: f64 = match rt::num::parse_f64("42.123456789012345") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let b: f64 = match rt::num::parse_f64("-123.123456789012345") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let c: f64 = match rt::num::parse_f64("1.2345678901234567e-123") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let d: f64 = match rt::num::parse_f64("1.5e-3") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let e: f64 = match rt::num::parse_f64("9E9") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let f: f64 = match rt::num::parse_f64("-0.0000000000000000e5") {
        Ok(v) => v,
        Err(Malformed { .. }) => 1.0,
    };
    let g: f64 = match rt::num::parse_f64("000000000000000000000000123.456") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let h: f64 = match rt::num::parse_f64("-Infinity") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    a.to_bits() == 0x40450fcd6e9ba37b
        && b.to_bits() == 0xc05ec7e6b74dd1be
        && c.to_bits() == 0x266a1da47cb534df
        && d.to_bits() == 0x3f589374bc6a7efa
        && e == 9000000000.0
        && f.to_bits() == 0x8000_0000_0000_0000
        && g == 123.456
        && h.to_bits() == 0xfff0_0000_0000_0000
}

// std/parse_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parse_w2_simd_const_probe() -> bool {
    let a: f64 = match rt::num::parse_f64("9007199254740995") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let b: f64 = match rt::num::parse_f64("123.456789012345") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let c: f64 = match rt::num::parse_f64("12.3456789012345") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let d: f64 = match rt::num::parse_f64("1.23456789012345e-123") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let e: f64 = match rt::num::parse_f64("1.2e+00000000000005") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let f: f64 = match rt::num::parse_f64("1e+0308") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    let g: f64 = match rt::num::parse_f64("0.10000000000000002") {
        Ok(v) => v,
        Err(Malformed { .. }) => 0.0,
    };
    a.to_bits() == 0x4340000000000002
        && b.to_bits() == 0x405edd3c07fb4c69
        && c.to_bits() == 0x4028b0fcd32f7054
        && d.to_bits() == 0x266a1da47cb534b7
        && e.to_bits() == 0x40fd4c0000000000
        && f.to_bits() == 0x7fe1ccf385ebc8a0
        && g.to_bits() == 0x3fb999999999999b
}
