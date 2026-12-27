//! Translated from `std.bytes.Reader`.
use crate::bytes::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// True iff no unread bytes remain.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.pos >= self.bytes.len() as u64
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Creates a reader positioned at byte `0` of `bytes`.
    #[inline]
    pub fn new(bytes: &[u8]) -> Reader<'_> {
        Reader { bytes, pos: 0 }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Returns the next byte without advancing `r`, or `.None` at EOF.
    #[inline]
    pub fn peek_u8(self) -> Option<u8> {
        if self.pos >= self.bytes.len() as u64 {
            None
        } else {
            Some(self.bytes[self.pos as usize])
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Current byte offset from the start of the underlying slice.
    #[inline]
    pub fn pos(self) -> u64 {
        self.pos
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Number of unread bytes remaining.
    #[inline]
    pub fn remaining(self) -> u64 {
        let n: u64 = self.bytes.len() as u64;
        if self.pos >= n { 0 } else { n - self.pos }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Advances `r` by `n` bytes, or returns `.None` without moving `r` when fewer than `n` bytes
    /// remain. `n` is compared against `remaining()` so `pos + n` never overflows; `skip(0)` succeeds
    /// even at EOF.
    #[inline]
    pub fn skip(&mut self, n: u64) -> Option<()> {
        if n > self.remaining() {
            return None;
        }
        self.pos += n;
        Some(())
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Borrows the next `n` bytes and advances `r` by `n`, or returns `.None` without moving `r` when
    /// fewer than `n` bytes remain. The returned slice borrows from `r` (finish using it before the
    /// next mutating call on `r`). `n` is compared against `remaining()` so `pos + n` never overflows;
    /// `take(0)` succeeds with an empty slice even at EOF.
    #[inline]
    pub fn take(&mut self, n: u64) -> Option<&[u8]> {
        if n > self.remaining() {
            return None;
        }
        let start: u64 = self.pos;
        let end: u64 = start + n;
        self.pos = end;
        Some(&self.bytes[start as usize..end as usize])
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a big-endian `u16` and advances `r` by 2, or returns `.None` without moving `r`.
    #[inline]
    pub fn u16_be(&mut self) -> Option<u16> {
        if self.remaining() < 2 {
            return None;
        }
        let v: u16 = load_u16_be(self.bytes, self.pos);
        self.pos += 2;
        Some(v)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a little-endian `u16` and advances `r` by 2, or returns `.None` without moving `r`.
    #[inline]
    pub fn u16_le(&mut self) -> Option<u16> {
        if self.remaining() < 2 {
            return None;
        }
        let v: u16 = load_u16_le(self.bytes, self.pos);
        self.pos += 2;
        Some(v)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a big-endian `u32` and advances `r` by 4, or returns `.None` without moving `r`.
    #[inline]
    pub fn u32_be(&mut self) -> Option<u32> {
        if self.remaining() < 4 {
            return None;
        }
        let v: u32 = load_u32_be(self.bytes, self.pos);
        self.pos += 4;
        Some(v)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a little-endian `u32` and advances `r` by 4, or returns `.None` without moving `r`.
    #[inline]
    pub fn u32_le(&mut self) -> Option<u32> {
        if self.remaining() < 4 {
            return None;
        }
        let v: u32 = load_u32_le(self.bytes, self.pos);
        self.pos += 4;
        Some(v)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a big-endian `u64` and advances `r` by 8, or returns `.None` without moving `r`.
    #[inline]
    pub fn u64_be(&mut self) -> Option<u64> {
        if self.remaining() < 8 {
            return None;
        }
        let v: u64 = load_u64_be(self.bytes, self.pos);
        self.pos += 8;
        Some(v)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a little-endian `u64` and advances `r` by 8, or returns `.None` without moving `r`.
    #[inline]
    pub fn u64_le(&mut self) -> Option<u64> {
        if self.remaining() < 8 {
            return None;
        }
        let v: u64 = load_u64_le(self.bytes, self.pos);
        self.pos += 8;
        Some(v)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads one byte and advances `r` by 1, or returns `.None` at EOF without moving `r`.
    #[inline]
    pub fn u8(&mut self) -> Option<u8> {
        if self.pos >= self.bytes.len() as u64 {
            return None;
        }
        let v: u8 = self.bytes[self.pos as usize];
        self.pos += 1;
        Some(v)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a canonical boolean byte (`0` -> `false`, `1` -> `true`) and advances `r` by 1, or
    /// returns `.None` without moving `r` at EOF or when the byte is `>= 2` (matching `bind.Pack`
    /// for `bool`).
    #[inline]
    pub fn bool(&mut self) -> Option<bool> {
        if self.pos >= self.bytes.len() as u64 {
            return None;
        }
        let b: u8 = self.bytes[self.pos as usize];
        if b > 1 {
            return None;
        }
        self.pos += 1;
        Some(b == 1)
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a big-endian two's-complement `i16` and advances `r` by 2, or returns `.None` without moving `r`.
    #[inline]
    pub fn i16_be(&mut self) -> Option<i16> {
        if let Some(v) = self.u16_be() {
            Some(v as i16)
        } else {
            None
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a little-endian two's-complement `i16` and advances `r` by 2, or returns `.None` without moving `r`.
    #[inline]
    pub fn i16_le(&mut self) -> Option<i16> {
        if let Some(v) = self.u16_le() {
            Some(v as i16)
        } else {
            None
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a big-endian two's-complement `i32` and advances `r` by 4, or returns `.None` without moving `r`.
    #[inline]
    pub fn i32_be(&mut self) -> Option<i32> {
        if let Some(v) = self.u32_be() {
            Some(v as i32)
        } else {
            None
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a little-endian two's-complement `i32` and advances `r` by 4, or returns `.None` without moving `r`.
    #[inline]
    pub fn i32_le(&mut self) -> Option<i32> {
        if let Some(v) = self.u32_le() {
            Some(v as i32)
        } else {
            None
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a big-endian two's-complement `i64` and advances `r` by 8, or returns `.None` without moving `r`.
    #[inline]
    pub fn i64_be(&mut self) -> Option<i64> {
        if let Some(v) = self.u64_be() {
            Some(v as i64)
        } else {
            None
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a little-endian two's-complement `i64` and advances `r` by 8, or returns `.None` without moving `r`.
    #[inline]
    pub fn i64_le(&mut self) -> Option<i64> {
        if let Some(v) = self.u64_le() {
            Some(v as i64)
        } else {
            None
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Reads a two's-complement `i8` and advances `r` by 1, or returns `.None` without moving `r`.
    #[inline]
    pub fn i8(&mut self) -> Option<i8> {
        if let Some(v) = self.u8() {
            Some(v as i8)
        } else {
            None
        }
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl Reader<'_> {
    /// Moves `r` to absolute byte offset `at`, or returns `.None` without moving `r` when `at` lies
    /// past the end of the underlying slice. Seeking to `r.view_of().len()` places `r` at EOF.
    #[inline]
    pub fn seek(&mut self, at: u64) -> Option<()> {
        if at > self.bytes.len() as u64 {
            return None;
        }
        self.pos = at;
        Some(())
    }
}

// std/bytes/cursor.blood
#[cfg(test)]
impl<'a> Reader<'a> {
    /// Borrows the full underlying slice from byte `0` without copying or moving `r`. Finish using the
    /// returned slice before the next mutating call on `r`.
    #[inline]
    pub fn view_of(self) -> &'a [u8] {
        self.bytes
    }
}
