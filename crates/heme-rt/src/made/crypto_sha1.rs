//! Translated from `std.crypto.Sha1`.
use crate::crypto::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/sha1.blood
impl Sha1 {
    /// Finishes `h` in place, wipes `h`, and returns the 20-byte digest.
    pub fn finish(&mut self) -> [u8; 20] {
        assert!(!self.wiped);
        let mut out: [u8; 20] = [0u8; 20];
        self.finish_into_wipe(&mut out);
        out
    }
}

// std/crypto/sha1.blood
impl Sha1 {
    /// Starts an empty SHA-1 digest.
    #[inline]
    pub fn new() -> Sha1 {
        Sha1 {
            state: rt::crypto::SHA1_IV,
            block: [0u8; 64],
            fill: 0,
            total: 0,
            wiped: false,
        }
    }
}

// std/crypto/sha1.blood
impl Sha1 {
    /// Absorbs `data` of any length, compressing full 64-byte blocks directly (using the 2-block SIMD
    /// schedule whenever 128 or more aligned bytes remain) and wiping any temporary message schedule.
    /// Refuses a wiped state: call [[Sha1.reset]] first to start a new message.
    pub fn update(&mut self, data: &[u8]) {
        assert!(!self.wiped);
        let n: u64 = data.len() as u64;
        if n == 0 {
            return;
        }
        let fill: u64 = self.fill;
        if n < 64 - fill {
            let next_total: u64 = self.total + n;
            rt::crypto::sha256_len_ok(next_total);
            rt::crypto::sha512_copy_lt128(&mut self.block, fill, data);
            self.fill = fill + n;
            self.total = next_total;
            return;
        }
        rt::crypto::sha1_update_blocks(self, data);
    }
}

// std/crypto/sha1.blood
impl Sha1 {
    /// Pads `h` in place (FIPS 180-4 §5.1.1), writes the 20-byte big-endian digest into `out`,
    /// and wipes `h`.
    pub fn finish_into_wipe(&mut self, out: &mut [u8]) {
        assert!(!self.wiped && out.len() >= 20);
        rt::crypto::sha256_len_ok(self.total);
        self.block[self.fill as usize] = 0x80;
        let pos: u64 = self.fill.wrapping_add(1);
        if pos > 56 {
            rt::crypto::sha1_finish_two_blocks(self, pos, out);
            return;
        }
        for i in pos..56 {
            self.block[i as usize] = 0;
        }
        store_u64_le(&mut self.block, 56, self.total.wrapping_mul(8).swap_bytes());
        rt::crypto::sha1_block_one_roll(&mut self.state, &self.block);
        rt::crypto::sha1_store_digest(self.state, out);
        self.wipe();
    }
}

// std/crypto/sha1.blood
impl Sha1 {
    /// Overwrites the chaining state and partial block of `h` in place, resets counters, and marks
    /// `h` wiped. Idempotent: wiping an already wiped state is always safe.
    pub fn wipe(&mut self) {
        rt::volatile_zero(&mut self.block);
        rt::volatile_zero(&mut self.state);
        self.fill = 0;
        self.total = 0;
        self.wiped = true;
    }
}
