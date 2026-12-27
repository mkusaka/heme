//! Translated from `std.rand.Rng`.
pub use crate::made::types::*;
use crate::rand::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/rand.blood
impl Rng {
    /// A number in `0..n`, each equally likely: draws below `2^64 mod n` are thrown away so the
    /// remainder has no bias.
    #[inline]
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0);
        let skip: u64 = rt::rejection_skip(n);
        {
            let mut x: u64 = self.next();
            loop {
                if x >= skip {
                    break x % n;
                } else {
                    {
                        x = self.next();
                        continue;
                    };
                }
            }
        }
    }
}

// std/rand.blood
impl Rng {
    #[inline]
    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(rt::rand::SPLITMIX_GAMMA);
        rt::rand::splitmix_mix(self.state)
    }
}

// std/rand.blood
#[cfg(test)]
impl Rng {
    /// An unsigned integer in `[lo, hi)`, each equally likely via `Rng.below`. Returns `lo` without
    /// advancing `r` when `lo >= hi`, matching `Rng.range_i32`.
    #[inline]
    pub fn range_u64(&mut self, lo: u64, hi: u64) -> u64 {
        if lo >= hi {
            return lo;
        }
        lo + self.below(hi - lo)
    }
}
