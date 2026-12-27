//! Translated from `std.bytes.Writer`.
use crate::bytes::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Consumes `w` and returns the written bytes as an owned `Vec<u8>` without copying.
    #[inline]
    pub fn into_vec(self) -> Vec<u8> {
        let Writer { out } = self;
        out
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// True iff zero bytes have been written.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Number of bytes written so far.
    #[inline]
    pub fn len(&self) -> u64 {
        self.out.len() as u64
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Creates an empty writer that allocates nothing until its first write.
    #[inline]
    pub fn new() -> Writer {
        Writer { out: Bytes::new() }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends every byte of `xs`.
    #[inline]
    pub fn push_bytes(&mut self, xs: &[u8]) {
        rt::push_bytes(&mut self.out, xs);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends `x` in hexadecimal in `case`, zero-padded on the left to at least `width` digits
    /// (`width == 0` emits the shortest spelling, `"0"` for zero; high digits never truncate),
    /// matching [[std.bytes.Bytes.push_hex]] and [[std.text.Builder.push_hex]].
    #[inline]
    pub fn push_hex(&mut self, x: u64, width: u64, case: Case) {
        rt::bytes::bytes_::push_hex(&mut self.out, x, width, case);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends `v` as two big-endian bytes.
    #[inline]
    pub fn push_u16_be(&mut self, v: u16) {
        rt::push_bytes(&mut self.out, &v.to_be_bytes());
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends `v` as two little-endian bytes.
    #[inline]
    pub fn push_u16_le(&mut self, v: u16) {
        rt::push_bytes(&mut self.out, &v.to_le_bytes());
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends `v` as four big-endian bytes.
    #[inline]
    pub fn push_u32_be(&mut self, v: u32) {
        rt::push_bytes(&mut self.out, &v.to_be_bytes());
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends `v` as four little-endian bytes.
    #[inline]
    pub fn push_u32_le(&mut self, v: u32) {
        rt::push_bytes(&mut self.out, &v.to_le_bytes());
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends `v` as eight big-endian bytes.
    #[inline]
    pub fn push_u64_be(&mut self, v: u64) {
        rt::push_bytes(&mut self.out, &v.to_be_bytes());
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends `v` as eight little-endian bytes.
    #[inline]
    pub fn push_u64_le(&mut self, v: u64) {
        rt::push_bytes(&mut self.out, &v.to_le_bytes());
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Appends one byte.
    #[inline]
    pub fn push_u8(&mut self, v: u8) {
        rt::push_byte(&mut self.out, v);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Borrows the bytes written so far without copying.
    #[inline]
    pub fn view_of(&self) -> &[u8] {
        &self.out
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Creates an empty writer with room for at least `cap` bytes. `cap == 0` allocates nothing.
    /// Traps on overflow or unsatisfiable capacity requests.
    #[inline]
    pub fn with_capacity(cap: u64) -> Writer {
        Writer {
            out: Bytes::with_capacity(cap as usize),
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites two big-endian bytes at `at..at + 2` within `0..len`, trapping `bounds_check` past `len`.
    #[inline]
    pub fn put_u16_be(&mut self, at: u64, v: u16) {
        store_u16_be(&mut self.out, at, v);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites two little-endian bytes at `at..at + 2` within `0..len`, trapping `bounds_check` past `len`.
    #[inline]
    pub fn put_u16_le(&mut self, at: u64, v: u16) {
        store_u16_le(&mut self.out, at, v);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites `at..at + xs.len()` with `xs` within `0..len`, trapping `bounds_check` if `at` or
    /// `at + xs.len()` exceeds `len`. An empty `xs` succeeds for any `at <= len` and traps when
    /// `at > len`.
    #[inline]
    pub fn put_bytes(&mut self, at: u64, xs: &[u8]) {
        copy_bytes(&mut self.out, at, xs, 0, xs.len() as u64);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Sets `w`'s length to `new_len`, truncating in place when `new_len <= len` and filling
    /// `len..new_len` with `fill` when growing so spare capacity is never exposed uninitialized.
    #[inline]
    pub fn resize(&mut self, new_len: u64, fill: u8) {
        self.out.resize(new_len as usize, fill);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites four big-endian bytes at `at..at + 4` within `0..len`, trapping `bounds_check` past `len`.
    #[inline]
    pub fn put_u32_be(&mut self, at: u64, v: u32) {
        store_u32_be(&mut self.out, at, v);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites one byte at `at` within `0..len`, trapping `bounds_check` at or past `len`.
    #[inline]
    pub fn put_u8(&mut self, at: u64, v: u8) {
        self.out[at as usize] = v;
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites four little-endian bytes at `at..at + 4` within `0..len`, trapping `bounds_check` past `len`.
    #[inline]
    pub fn put_u32_le(&mut self, at: u64, v: u32) {
        store_u32_le(&mut self.out, at, v);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites eight big-endian bytes at `at..at + 8` within `0..len`, trapping `bounds_check` past `len`.
    #[inline]
    pub fn put_u64_be(&mut self, at: u64, v: u64) {
        store_u64_be(&mut self.out, at, v);
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Writer {
    /// Overwrites eight little-endian bytes at `at..at + 8` within `0..len`, trapping `bounds_check` past `len`.
    #[inline]
    pub fn put_u64_le(&mut self, at: u64, v: u64) {
        store_u64_le(&mut self.out, at, v);
    }
}
