//! Translated from `std.crypto.Sha256`.
use crate::crypto::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/sha256.blood
impl Sha256 {
    /// Finishes `h` in place, wipes `h`, and returns the 32-byte digest.
    pub fn finish(&mut self) -> [u8; 32] {
        assert!(!self.wiped);
        let mut out: [u8; 32] = [0u8; 32];
        self.finish_into_wipe(&mut out);
        out
    }
}

// std/crypto/sha256.blood
impl Sha256 {
    /// Writes the digest of everything absorbed so far into `out`, leaving `h` usable.
    pub fn finish_into(self, out: &mut [u8]) {
        assert!(!self.wiped && out.len() == 32);
        let mut c: Sha256 = self;
        c.finish_into_wipe(out);
    }
}

// std/crypto/sha256.blood
impl Sha256 {
    /// Pads `h` in place (FIPS 180-4 §5.1.1), writes the 32-byte big-endian digest into `out`,
    /// and wipes `h`.
    pub fn finish_into_wipe(&mut self, out: &mut [u8]) {
        assert!(!self.wiped && out.len() >= 32);
        rt::crypto::sha256_len_ok(self.total);
        self.block[self.fill as usize] = 0x80;
        let pos: u64 = self.fill.wrapping_add(1);
        if pos > 56 {
            for i in pos..64 {
                self.block[i as usize] = 0;
            }
            rt::crypto::sha256_blocks(&mut self.state, &self.block);
            for i in 0u64..7 {
                store_u64_le(&mut self.block, i.wrapping_mul(8), 0);
            }
        } else {
            for i in pos..56 {
                self.block[i as usize] = 0;
            }
        }
        store_u64_le(&mut self.block, 56, self.total.wrapping_mul(8).swap_bytes());
        rt::crypto::sha256_blocks(&mut self.state, &self.block);
        rt::crypto::sha256_store_digest(self.state, out);
        self.wipe();
    }
}

// std/crypto/sha256.blood
impl Sha256 {
    /// Whether `h` has been finished or wiped and requires [[Sha256.reset]] before reuse.
    #[inline]
    pub fn is_wiped(self) -> bool {
        self.wiped
    }
}

// std/crypto/sha256.blood
impl Sha256 {
    /// Starts an empty SHA-256 digest.
    #[inline]
    pub fn new() -> Sha256 {
        Sha256 {
            state: rt::crypto::SHA256_IV,
            block: [0u8; 64],
            fill: 0,
            total: 0,
            wiped: false,
        }
    }
}

// std/crypto/sha256.blood
impl Sha256 {
    /// Restarts `h` from the FIPS 180-4 initial hash value after wiping its old state, so a digest
    /// that was finished or wiped can absorb a new message.
    pub fn reset(&mut self) {
        self.wipe();
        self.state = rt::crypto::SHA256_IV;
        self.wiped = false;
    }
}

// std/crypto/sha256.blood
impl Sha256 {
    /// Absorbs `data` of any length, routing full 64-byte blocks directly to `sha256_blocks`.
    /// Refuses a wiped state: call [[Sha256.reset]] first to start a new message.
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
        rt::crypto::sha256_update_blocks(self, data);
    }
}

// std/crypto/sha256.blood
impl Sha256 {
    /// Overwrites the chaining state and partial block of `h` in place, resets counters, and marks
    /// `h` wiped. Idempotent: wiping an already wiped state is always safe.
    pub fn wipe(&mut self) {
        rt::volatile_zero(&mut self.block);
        rt::crypto::sha_wipe_u32_8(&mut self.state);
        self.fill = 0;
        self.total = 0;
        self.wiped = true;
    }
}
