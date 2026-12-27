//! Translated from `std.hash.Xxh64`.
use crate::hash::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/hash.blood
impl Xxh64 {
    #[inline]
    pub fn finish(self) -> u64 {
        let acc: u64 = if self.total >= 32 {
            rt::hash::xxh64_merge(self.a, self.b, self.c, self.d)
        } else {
            self.seed.wrapping_add(rt::hash::XXH64_P5)
        };
        rt::hash::xxh64_finish_tail(&self.buf, 0, self.fill, self.total, acc)
    }
}

// std/hash.blood
impl Xxh64 {
    #[inline]
    pub fn new(seed: u64) -> Xxh64 {
        Xxh64 {
            a: seed
                .wrapping_add(rt::hash::XXH64_P1)
                .wrapping_add(rt::hash::XXH64_P2),
            b: seed.wrapping_add(rt::hash::XXH64_P2),
            c: seed,
            d: seed.wrapping_sub(rt::hash::XXH64_P1),
            seed,
            total: 0,
            buf: [0u8; 32],
            fill: 0,
        }
    }
}

// std/hash.blood
impl Xxh64 {
    pub fn update(&mut self, data: &[u8]) {
        let len: u64 = data.len() as u64;
        if len == 0 {
            return;
        }
        self.total = self.total.wrapping_add(len);
        let fill: u64 = self.fill;
        if fill > 0 && fill < 32 {
            let room: u64 = 32u64.wrapping_sub(fill);
            if len < room {
                rt::hash::copy_short_bytes(&mut self.buf, fill, data, 0, len);
                self.fill = fill.wrapping_add(len);
                return;
            }
        }
        // Load the four lanes into local scalars so LLVM keeps scalar `imul`/`rorx` instead of
        // SLP-vectorizing struct field loads/stores into AVX2 `vpmuludq` emulation.
        // Load the four lanes into local scalars so LLVM keeps scalar `imul`/`rorx` instead of
        // SLP-vectorizing struct field loads/stores into AVX2 `vpmuludq` emulation.
        let mut a: u64 = self.a;
        let mut b: u64 = self.b;
        let mut c: u64 = self.c;
        let mut d: u64 = self.d;
        let mut at: u64 = 0;
        if fill > 0 && fill < 32 {
            let room: u64 = 32u64.wrapping_sub(fill);
            rt::hash::copy_short_bytes(&mut self.buf, fill, data, 0, room);
            a = rt::hash::xxh64_round(a, load_u64_le(&self.buf, 0));
            b = rt::hash::xxh64_round(b, load_u64_le(&self.buf, 8));
            c = rt::hash::xxh64_round(c, load_u64_le(&self.buf, 16));
            d = rt::hash::xxh64_round(d, load_u64_le(&self.buf, 24));
            at = room;
        }
        if len.wrapping_sub(at) >= 32 {
            at = at.wrapping_add(rt::hash::xxh64_stripes(
                &data[at as usize..len as usize],
                &mut a,
                &mut b,
                &mut c,
                &mut d,
            ));
        }
        self.a = a;
        self.b = b;
        self.c = c;
        self.d = d;
        let tail: u64 = len.wrapping_sub(at);
        if tail > 0 {
            rt::hash::copy_short_bytes(&mut self.buf, 0, data, at, tail);
        }
        self.fill = tail;
    }
}
