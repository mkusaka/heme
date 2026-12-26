//! The output buffer rows are painted into.

/// A byte buffer whose storage stays initialized past `len`, so a short copy is one fixed
/// 32-byte move instead of a `memcpy` call.
pub struct Buf {
    data: Vec<u8>,
    len: usize,
}

const WILD: usize = 32;

impl Buf {
    pub fn new(capacity: usize) -> Self {
        Buf {
            data: vec![0; capacity.max(WILD)],
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data[..self.len]
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[cold]
    fn grow(&mut self, extra: usize) {
        let want = (self.len + extra).max(self.data.len() * 2);
        self.data.resize(want, 0);
    }

    /// Append `src[from..to]`. Bytes of `src` past `to` let a copy run over its end cheaply.
    #[inline(always)]
    pub fn put(&mut self, src: &[u8], from: usize, to: usize) {
        let n = to - from;
        if n <= WILD
            && let Some(s) = src.get(from..from + WILD)
            && let Some(d) = self.data.get_mut(self.len..self.len + WILD)
        {
            d.copy_from_slice(s);
            self.len += n;
        } else {
            self.push(&src[from..to]);
        }
    }

    #[inline]
    pub fn push(&mut self, s: &[u8]) {
        if self.data.len() - self.len < s.len() {
            self.grow(s.len());
        }
        self.data[self.len..self.len + s.len()].copy_from_slice(s);
        self.len += s.len();
    }

    #[inline(always)]
    pub fn byte(&mut self, b: u8) {
        if self.len == self.data.len() {
            self.grow(1);
        }
        self.data[self.len] = b;
        self.len += 1;
    }

    /// Append `ESC[0m`.
    #[inline(always)]
    pub fn reset(&mut self) {
        const RESET: &[u8; 4] = b"\x1b[0m";
        if let Some(d) = self.data[self.len..].first_chunk_mut::<4>() {
            *d = *RESET;
            self.len += 4;
        } else {
            self.push(RESET);
        }
    }

    pub fn fill(&mut self, b: u8, n: usize) {
        if self.data.len() - self.len < n {
            self.grow(n);
        }
        self.data[self.len..self.len + n].fill(b);
        self.len += n;
    }

    pub fn repeat(&mut self, s: &[u8], n: usize) {
        for _ in 0..n {
            self.push(s);
        }
    }
}
