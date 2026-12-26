//! A byte buffer that keeps its spare room initialized, like Blood's `Bytes`.
use std::io::{self, Read};

/// Slack behind the text that short copies may overwrite.
const SLACK: usize = 96;

#[derive(Default)]
pub struct Buf {
    space: Vec<u8>,
    len: usize,
}

impl Buf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(n: usize) -> Self {
        Self {
            space: vec![0; n],
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn text(&self) -> &[u8] {
        &self.space[..self.len]
    }

    pub fn text_mut(&mut self) -> &mut [u8] {
        &mut self.space[..self.len]
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Makes room for `n` more bytes, zeroing only fresh memory.
    pub fn reserve(&mut self, n: usize) {
        let need = self.len + n;
        if self.space.len() < need {
            // A new zeroed block costs nothing until it is touched.
            let mut space = vec![0; need.max(self.space.len() * 2)];
            space[..self.len].copy_from_slice(self.text());
            self.space = space;
        }
    }

    pub fn push(&mut self, data: &[u8]) {
        self.reserve(data.len());
        self.space[self.len..self.len + data.len()].copy_from_slice(data);
        self.len += data.len();
    }

    /// Drops the text and returns room for `n` bytes and the slack behind them. `filled` says
    /// afterwards how much was written.
    pub fn room(&mut self, n: usize) -> &mut [u8] {
        self.len = 0;
        if self.space.len() < n + SLACK {
            self.space = vec![];
            self.space = vec![0; n + SLACK];
        }
        &mut self.space
    }

    pub fn filled(&mut self, len: usize) {
        self.len = len;
    }

    /// Reads once into the spare room; 0 is the end of the input.
    pub fn read_from(&mut self, mut input: impl Read) -> io::Result<usize> {
        loop {
            match input.read(&mut self.space[self.len..]) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
                Ok(n) => {
                    self.len += n;
                    return Ok(n);
                }
            }
        }
    }

    pub fn spare(&self) -> usize {
        self.space.len() - self.len
    }

    /// Removes the first `n` bytes.
    pub fn consume(&mut self, n: usize) {
        self.space.copy_within(n..self.len, 0);
        self.len -= n;
    }
}

impl From<&[u8]> for Buf {
    fn from(data: &[u8]) -> Self {
        Self {
            space: data.to_vec(),
            len: data.len(),
        }
    }
}
