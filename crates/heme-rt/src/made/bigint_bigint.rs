//! Translated from `std.bigint.BigInt`.
use crate::bigint::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bigint.blood
impl BigInt {
    /// The number of significant bits; `0` for zero.
    pub fn bit_len(&self) -> u64 {
        let n: u64 = self.limbs.len() as u64;
        if n == 0 {
            0
        } else {
            let top: u64 = self.limbs[(n - 1) as usize];
            (n - 1) * 64 + (64 - top.leading_zeros() as u64)
        }
    }
}

// std/bigint.blood
impl BigInt {
    pub fn to_str(&self) -> Str {
        rt::bigint::big_to_str(self, 10)
    }
}

// std/bigint.blood
impl BigInt {
    /// `0`, the canonical empty magnitude.
    pub fn zero() -> BigInt {
        BigInt {
            neg: false,
            limbs: Vec::new(),
        }
    }
}
