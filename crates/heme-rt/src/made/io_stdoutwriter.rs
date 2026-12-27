//! Translated from `std.io.StdoutWriter`.
use crate::io::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Flushes buffered bytes to standard output. On failure, [[std.sys.SystemStdio]]
    /// keeps the unwritten suffix. If a Windows console stops between UTF-16 surrogates,
    /// the next flush retries the whole scalar. Custom layers, including forwarding
    /// layers, report only whole writes, so a failed write leaves the full buffer intact.
    pub fn flush(&mut self) -> Result<(), IoError> {
        rt::sys::stdio::flush_out(&mut self.buf)
    }
}

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Whether no buffered bytes remain unflushed.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
}

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Number of buffered bytes not yet flushed to standard output.
    pub fn len(&self) -> u64 {
        self.buf.len() as u64
    }
}

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Creates a `StdoutWriter` that flushes once at least `cap` bytes are buffered (`0` writes each
    /// non-empty chunk immediately).
    pub fn with_capacity(cap: u64) -> StdoutWriter {
        StdoutWriter {
            buf: Bytes::with_capacity(cap as usize),
            cap,
        }
    }
}

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Appends UTF-8 `text`, flushing when the buffer reaches its threshold.
    pub fn write_str(&mut self, text: &str) -> Result<(), IoError> {
        self.write_bytes(text.as_bytes())
    }
}

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Appends `bytes`, flushing to standard output when the buffer reaches its threshold.
    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), IoError> {
        if bytes.is_empty() {
            return Ok(());
        }
        if bytes.len() as u64 >= self.cap {
            self.flush()?;
            rt::sys::stdio::write_out(bytes)?;
            return Ok(());
        }
        if self.buf.len() as u64 >= self.cap - bytes.len() as u64 {
            rt::push_bytes(&mut self.buf, bytes);
            self.flush()?;
            return Ok(());
        }
        rt::push_bytes(&mut self.buf, bytes);
        Ok(())
    }
}

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Creates a `StdoutWriter` with the default 64 KiB flush threshold.
    pub fn new() -> StdoutWriter {
        rt::StdoutWriter::with_capacity(rt::io::STDOUT_BUFFER_BYTES)
    }
}

// std/io.blood
#[cfg(test)]
impl StdoutWriter {
    /// Formats directly into the staging buffer (avoiding a scratch buffer or extra copy), then
    /// flushes when buffered bytes reach `cap` (including `cap == 0`, emitting one whole write).
    pub fn write_with(&mut self, mut f: impl FnMut(&mut Bytes)) -> Result<(), IoError> {
        f(&mut self.buf);
        if self.buf.len() as u64 >= self.cap {
            self.flush()?;
        };
        Ok(())
    }
}
