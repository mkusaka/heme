//! Translated from `std.text.Builder`.
pub use crate::made::types::*;
use crate::text::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// The byte at offset `i`. Traps `bounds_check` at or past `len()`.
    #[inline]
    pub fn byte(&self, i: u64) -> u8 {
        self.out[i as usize]
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// How many bytes `b` can hold before reallocating (guard bytes not counted).
    #[inline]
    pub fn capacity(&self) -> u64 {
        self.out.capacity() as u64
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Consumes `b` and returns the accumulated text as an owned `str` without copying or
    /// re-scanning UTF-8. An empty builder returns `""` and drops any reserved block.
    #[inline]
    pub fn finish(self) -> Str {
        let Builder { out } = self;
        let len: u64 = out.len() as u64;
        if len == 0 {
            return Str::new();
        }
        let raw: Vec<u8> = out;
        rt::text_into_str(raw, len)
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// A builder initialized with a copy of `s`. An empty string allocates nothing.
    #[inline]
    pub fn from_str(s: &str) -> Builder {
        let mut b: Builder = rt::Builder::with_capacity(s.len() as u64);
        rt::push_bytes(&mut b.out, s.as_bytes());
        b
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// True iff the builder holds zero bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Length of the accumulated text in bytes.
    #[inline]
    pub fn len(&self) -> u64 {
        self.out.len() as u64
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// An empty builder that allocates nothing until its first non-empty write or reservation.
    #[inline]
    pub fn new() -> Builder {
        Builder { out: Bytes::new() }
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends one validated ASCII byte.
    #[inline]
    pub fn push_ascii(&mut self, c: u8) {
        rt::push_byte(&mut self.out, c);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `"true"` or `"false"`.
    #[inline]
    pub fn push_bool(&mut self, v: bool) {
        rt::push_bytes(&mut self.out, (if v { "true" } else { "false" }).as_bytes());
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends one ASCII byte (`< 128`). Use [[std.text.Builder.push_char]] or
    /// [[std.text.Builder.push_scalar]] for Unicode scalars.
    #[inline]
    pub fn push_byte(&mut self, byte: u8) {
        assert!(byte < 128);
        rt::push_byte(&mut self.out, byte);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `s` followed by a single `'\n'` byte, reserving once.
    #[inline]
    pub fn push_line(&mut self, s: &str) {
        bytes_reserve(&mut self.out, s.len() as u64 + 1);
        rt::push_bytes(&mut self.out, s.as_bytes());
        rt::push_byte(&mut self.out, b'\n');
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `s`.
    #[inline]
    pub fn push_str(&mut self, s: &str) {
        rt::push_bytes(&mut self.out, s.as_bytes());
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `s[from..from + count]` without allocating an intermediate slice.
    /// Both `from` and `from + count` must lie within `0..=s.len()` on UTF-8 scalar boundaries.
    #[inline]
    pub fn push_str_range(&mut self, s: &str, from: u64, count: u64) {
        assert!(
            from <= s.len() as u64
                && count <= s.len() as u64 - from
                && rt::text::is_char_boundary(s, from)
                && rt::text::is_char_boundary(s, from + count)
        );
        rt::bytes::push_str_range(&mut self.out, s, from, count);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Copies the accumulated text into an owned `str` without consuming `b` or re-scanning UTF-8.
    /// Strings up to 23 bytes are stored inline with zero heap allocations.
    #[inline]
    pub fn to_str(&self) -> Str {
        if self.out.is_empty() {
            return Str::new();
        }
        Str::from(rt::raw_str_view(&self.out))
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// An empty builder with room for at least `cap` bytes. `cap == 0` allocates nothing.
    /// Traps on overflow or unsatisfiable capacity requests.
    #[inline]
    pub fn with_capacity(cap: u64) -> Builder {
        Builder {
            out: Bytes::with_capacity(cap as usize),
        }
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Volatile-zeroes the full backing capacity (`0..cap()`) and resets `len()` to `0`, keeping
    /// the allocation for reuse.
    #[inline]
    pub fn zeroize(&mut self) {
        rt::bytes::bytes_::zeroize(&mut self.out);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends the UTF-8 encoding of Unicode scalar `c` (1 to 4 bytes).
    #[inline]
    pub fn push_char(&mut self, c: u32) {
        let _ = rt::bytes::bytes_::push_scalar(&mut self.out, c);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends the UTF-8 encoding of `cp` (1 to 4 bytes) and returns how many bytes were written.
    /// Surrogates (`0xD800..=0xDFFF`) and values past `0x10FFFF` emit `U+FFFD` (3 bytes),
    /// matching [[std.bytes.Bytes.push_scalar]] and [[std.text.from_scalar]].
    #[inline]
    pub fn push_scalar(&mut self, cp: u32) -> u64 {
        rt::bytes::bytes_::push_scalar(&mut self.out, cp)
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Validates `bytes` as UTF-8 and wraps it as a builder without copying.
    /// Fails with `std.Malformed { at }` at the first invalid byte.
    #[inline]
    pub fn from_bytes(bytes: Bytes) -> Result<Builder, Malformed> {
        rt::bytes::validate_utf8(&bytes)?;
        Ok(Builder { out: bytes })
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Consumes `b` and returns its underlying `std.bytes.Bytes` without copying.
    #[inline]
    pub fn into_bytes(self) -> Bytes {
        let Builder { out } = self;
        out
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Validates `bytes` as UTF-8 and appends it. Fails with `std.Malformed { at }` at the first
    /// invalid byte, leaving `b` unchanged.
    #[inline]
    pub fn push_utf8(&mut self, bytes: &[u8]) -> Result<(), Malformed> {
        rt::bytes::validate_utf8(bytes)?;
        rt::push_bytes(&mut self.out, bytes);
        Ok(())
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `bytes`, replacing each maximal ill-formed UTF-8 subsequence with `U+FFFD`.
    /// Valid UTF-8 appends directly with no intermediate string allocation; invalid input
    /// delegates to [[from_utf8_lossy_from]] from the first offending byte so incomplete lead
    /// prefixes are rewound cleanly (matching [[std.text.from_utf8_lossy]]).
    pub fn push_utf8_lossy(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        match 'try_1: {
            match rt::bytes::validate_utf8(bytes) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            rt::push_bytes(&mut self.out, bytes);
            Ok(())
        } {
            Ok(()) => {}
            Err(Malformed { at }) => rt::push_bytes(
                &mut self.out,
                rt::from_utf8_lossy_from(bytes, at).as_bytes(),
            ),
        }
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Ensures room for at least `spare` additional bytes without reallocating.
    /// Traps on `len() + spare` overflow or unsatisfiable capacity requests.
    #[inline]
    pub fn reserve(&mut self, spare: u64) {
        bytes_reserve(&mut self.out, spare);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Keeps the first `len` bytes while retaining capacity. A `len` at or past `b.len()` is a
    /// no-op; when `len < b.len()`, `len` must lie on a UTF-8 scalar boundary.
    #[inline]
    pub fn truncate(&mut self, len: u64) {
        assert!(len >= self.len() || self.is_char_boundary(len));
        self.out.truncate(len as usize);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Drops every byte while retaining allocated capacity for reuse.
    #[inline]
    pub fn clear(&mut self) {
        self.out.clear();
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `x` in hexadecimal in `case`, zero-padded on the left to at least `width` digits
    /// (`width == 0` emits the shortest spelling, `"0"` for zero; high digits never truncate).
    #[inline]
    pub fn push_hex(&mut self, x: u64, width: u64, case: Case) {
        rt::bytes::bytes_::push_hex(&mut self.out, x, width, case);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `x` in signed base-10 straight into the spare tail, including `std.i64.MIN`.
    #[inline]
    pub fn push_i64(&mut self, x: i64) {
        rt::bytes::bytes_::push_i64(&mut self.out, x);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Appends `x` in unsigned base-10 straight into the spare tail.
    #[inline]
    pub fn push_u64(&mut self, x: u64) {
        rt::bytes::bytes_::push_u64(&mut self.out, x);
    }
}

// std/text/builder.blood
#[cfg(test)]
impl Builder {
    /// Whether byte offset `at` starts a UTF-8 scalar or equals `len()`.
    #[inline]
    pub fn is_char_boundary(&self, at: u64) -> bool {
        let n: u64 = self.out.len() as u64;
        at == n || (at < n && (self.out[at as usize] & 192) != 128)
    }
}
