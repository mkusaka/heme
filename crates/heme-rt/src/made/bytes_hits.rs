//! Translated from `std.bytes.Hits`.
use crate::bytes::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/ops.blood
impl Hits {
    /// The next hit in `d`, or None after the last. A trailing block under 64 bytes scans byte-wise.
    /// hand: `d` comes with every call until a struct can hold a view.
    pub fn next(&mut self, d: &[u8]) -> Option<u64> {
        loop {
            if self.mask != 0 {
                let i: u64 = self.mask.trailing_zeros() as u64;
                self.mask = self.mask & self.mask.wrapping_sub(1);
                break Some(self.base.wrapping_add(i));
            }
            if self.ahead >= d.len() as u64 {
                break None;
            }
            self.base = self.ahead;
            if (d.len() as u64).wrapping_sub(self.base) >= 64 {
                self.mask = rt::bytes::mask64(d, self.base, self.c);
                self.ahead = self.base.wrapping_add(64);
            } else {
                let rem: u64 = (d.len() as u64).wrapping_sub(self.base);
                if rem >= 32 {
                    let vn: U8x32 = U8x32::splat(self.c);
                    let lo: u64 = U8x32::load(d, self.base as usize).eq(vn).bitmask() as u64;
                    let hi_off: u64 = rem.wrapping_sub(32);
                    let hi: u64 = (U8x32::load(d, self.base.wrapping_add(hi_off) as usize)
                        .eq(vn)
                        .bitmask() as u64)
                        .wrapping_shl(hi_off as u32);
                    self.mask = lo | hi;
                } else if rem >= 16 {
                    let vn16: U8x16 = U8x16::splat(self.c);
                    let lo: u64 = U8x16::load(d, self.base as usize).eq(vn16).bitmask() as u64;
                    let hi_off: u64 = rem.wrapping_sub(16);
                    let hi: u64 = (U8x16::load(d, self.base.wrapping_add(hi_off) as usize)
                        .eq(vn16)
                        .bitmask() as u64)
                        .wrapping_shl(hi_off as u32);
                    self.mask = lo | hi;
                } else {
                    self.mask = {
                        let (mut i, mut m): (u64, u64) = (self.base, 0);
                        loop {
                            if i >= d.len() as u64 {
                                break m;
                            }
                            {
                                (i, m) = (
                                    i.wrapping_add(1),
                                    if d[i as usize] == self.c {
                                        m | 1u64.wrapping_shl(i.wrapping_sub(self.base) as u32)
                                    } else {
                                        m
                                    },
                                );
                                continue;
                            };
                        }
                    };
                }
                self.ahead = d.len() as u64;
            }
            continue;
        }
    }
}
