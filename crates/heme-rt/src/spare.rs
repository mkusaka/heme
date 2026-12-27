//! `std.bytes.SpareWriter`. By hand: Blood's cursor owns a buffer whose spare bytes are not
//! initialized and counts the written ones. Here the list's own length counts them.
use crate::*;

/// A sequential cursor that only writes to the spare room of a buffer.
pub struct SpareWriter {
    data: Vec<u8>,
    start: usize,
    cap: usize,
}

impl SpareWriter {
    /// Number of bytes written since the cursor was made.
    #[inline]
    pub fn written_len(&self) -> u64 {
        (self.data.len() - self.start) as u64
    }
    /// Bytes written before and through the cursor.
    #[inline]
    pub fn total_len(&self) -> u64 {
        self.data.len() as u64
    }
    /// Bytes that still fit.
    #[inline]
    pub fn remaining(&self) -> u64 {
        (self.cap - self.data.len()) as u64
    }
    /// All bytes the cursor was given.
    #[inline]
    pub fn capacity(&self) -> u64 {
        (self.cap - self.start) as u64
    }
    #[inline]
    fn check(&self, n: usize) {
        assert!(n <= self.cap - self.data.len(), "bounds_check");
    }
    #[inline]
    pub fn push(&mut self, byte: u8) {
        self.check(1);
        self.data.push(byte);
    }
    /// Appends `count` bytes from `f`, or none if it fails.
    #[inline]
    pub fn push_with<E>(
        &mut self,
        count: u64,
        mut f: impl FnMut() -> Result<u8, E>,
    ) -> Result<(), E> {
        self.check(count as usize);
        let pos = self.data.len();
        for _ in 0..count {
            match f() {
                Ok(b) => self.data.push(b),
                Err(e) => {
                    self.data.truncate(pos);
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    #[inline]
    pub fn push_bytes(&mut self, src: &[u8]) {
        self.check(src.len());
        self.data.extend_from_slice(src);
    }
    #[inline]
    pub fn fill(&mut self, byte: u8, count: u64) {
        self.check(count as usize);
        self.data.resize(self.data.len() + count as usize, byte);
    }
    /// Appends the bytes of `a` and `b`, which have the same length, combined by exclusive or.
    #[inline]
    pub fn push_xor(&mut self, a: &[u8], b: &[u8]) {
        assert_eq!(a.len(), b.len(), "bounds_check");
        self.check(a.len());
        self.data.extend(a.iter().zip(b).map(|(a, b)| a ^ b));
    }
    /// Appends `count` bytes that were written `dist` bytes ago. They may overlap the new ones.
    #[inline]
    pub fn copy_within(&mut self, dist: u64, count: u64) {
        let (dist, mut left) = (dist as usize, count as usize);
        assert!(dist > 0 && dist <= self.data.len(), "bounds_check");
        self.check(left);
        while left > 0 {
            let from = self.data.len() - dist;
            let n = left.min(dist);
            self.data.extend_from_within(from..from + n);
            left -= n;
        }
    }
    #[inline]
    pub fn byte_at(&self, index: u64) -> u8 {
        self.data[index as usize]
    }
    #[inline]
    pub fn last_byte(&self) -> u8 {
        *self.data.last().expect("bounds_check")
    }
    #[inline]
    pub fn written(&self) -> &[u8] {
        &self.data[self.start..]
    }
    #[inline]
    pub fn history(&self) -> &[u8] {
        &self.data
    }
}

/// `Bytes.write_spare`: grants `f` a cursor over `max_add` spare bytes and keeps what it wrote.
/// The buffer grows by the rule of `Bytes.reserve`.
#[inline]
pub fn write_spare(b: &mut Bytes, max_add: u64, f: impl FnOnce(&mut SpareWriter)) -> u64 {
    let start = b.len();
    let cap = start + max_add as usize;
    bytes_reserve(b, max_add);
    let mut w = SpareWriter {
        data: std::mem::take(b),
        start,
        cap,
    };
    f(&mut w);
    // `f` may have exchanged the writer for that of another buffer.
    let added = w.written_len();
    *b = w.data;
    added
}

/// `Bytes.write_spare` with a function that can fail. Then nothing it wrote stays.
#[inline]
pub fn write_spare_or<E>(
    b: &mut Bytes,
    max_add: u64,
    f: impl FnOnce(&mut SpareWriter) -> Result<(), E>,
) -> Result<u64, E> {
    let start = b.len();
    let cap = start + max_add as usize;
    bytes_reserve(b, max_add);
    let mut w = SpareWriter {
        data: std::mem::take(b),
        start,
        cap,
    };
    let end = f(&mut w);
    let added = w.written_len();
    if end.is_err() {
        w.data.truncate(w.start);
    }
    *b = w.data;
    end.map(|()| added)
}

/// Lends the next `count` bytes to `f`, which has to write all of them. Here they are zeroes before.
pub fn spare_write_exact_uninit(w: &mut SpareWriter, count: u64, f: impl FnOnce(&mut [u8])) {
    let at = w.data.len();
    w.fill(0, count);
    f(&mut w.data[at..]);
}
