//! Translated from `std.i64`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
/// Division rounding down, where plain `/` truncates toward zero: `div_floor(-1, 2)` is -1.
pub fn div_floor(a: i64, b: i64) -> i64 {
    let q: i64 = a / b;
    if a % b != 0 && (a < 0) != (b < 0) {
        q - 1
    } else {
        q
    }
}

// std/num.blood
/// The remainder `div_floor` leaves, with the sign of `b`: `rem_floor(-1, 2)` is 1.
pub fn rem_floor(a: i64, b: i64) -> i64 {
    let r: i64 = a % b;
    if r != 0 && (a < 0) != (b < 0) {
        r + b
    } else {
        r
    }
}

// std/num.blood
/// The magnitude of `x`, the most negative i64 exact: i64.MIN's is 2^63.
pub fn unsigned_abs(x: i64) -> u64 {
    if x < 0 {
        0u64.wrapping_sub(x as u64)
    } else {
        x as u64
    }
}
