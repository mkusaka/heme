//! Translated from `std.os.SockValue`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os.blood
impl SockValue {
    /// The little-endian `u32` at byte offset `at` of `value`: the integer a `getsockopt` option or an
    /// `ioctl` request answers with. Both kernels' numbers are little-endian on the targets `std`
    /// supports (x86_64 and arm64), so the bytes are read in place.
    pub fn load_u32_le(self, at: u64) -> u32 {
        assert!(at <= 124);
        load_u32_le(&self.bytes, at)
    }
}

// std/os.blood
impl SockValue {
    /// Writes little-endian `x` at byte offset `at` of `value`, the layout `std.os.SockValue.load_u32_le` reads
    /// and a fake layer answers a `getsockopt`/`ioctl` with.
    pub fn put_u32_le(&mut self, at: u64, x: u32) {
        assert!(at <= 124);
        store_u32_le(&mut self.bytes, at, x);
    }
}

// std/os.blood
impl SockValue {
    /// The little-endian `u64` at byte offset `at` of `value`.
    pub fn load_u64_le(self, at: u64) -> u64 {
        assert!(at <= 120);
        load_u64_le(&self.bytes, at)
    }
}

// std/os.blood
impl SockValue {
    /// Writes little-endian `x` at byte offset `at` of `value`.
    pub fn put_u64_le(&mut self, at: u64, x: u64) {
        assert!(at <= 120);
        store_u64_le(&mut self.bytes, at, x);
    }
}
