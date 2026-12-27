//! Translated from `std.io.StdinLineReader`.
use crate::io::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io.blood
#[cfg(test)]
impl StdinLineReader {
    /// Opens a reader over the process's standard input.
    pub fn new(opts: rt::io::Options) -> StdinLineReader {
        StdinLineReader {
            core: rt::io::line_buf_new(opts),
        }
    }
}

// std/io.blood
#[cfg(test)]
impl StdinLineReader {
    /// The next line from standard input as owned UTF-8 text, or `None` at end of input.
    pub fn next_line(&mut self) -> Result<Option<Str>, rt::OneOf3<IoError, Malformed, TooLong>> {
        match self.take_span().map_err(|e| match e {
            rt::OneOf2::A(e) => rt::OneOf3::A(e),
            rt::OneOf2::B(e) => rt::OneOf3::C(e),
        })? {
            None => Ok(None),
            Some(pair) => {
                let (from, end): (u64, u64) = pair;
                Ok(Some(
                    rt::bytes::bytes_::to_str_range(&self.core.buf, from, end)
                        .map_err(rt::OneOf3::B)?,
                ))
            }
        }
    }
}

// std/io.blood
#[cfg(test)]
impl StdinLineReader {
    /// Drives `scan_step` + `fill` until a line span is ready or EOF is reached.
    pub(crate) fn take_span(&mut self) -> Result<Option<(u64, u64)>, rt::OneOf2<IoError, TooLong>> {
        Ok(loop {
            match rt::io::scan_step(&mut self.core).map_err(rt::OneOf2::B)? {
                rt::io::Step::Line { from, end } => break Some((from, end)),
                rt::io::Step::Eof => break None,
                rt::io::Step::NeedFill => self.fill().map_err(rt::OneOf2::A)?,
            }
        })
    }
}

// std/io.blood
#[cfg(test)]
impl StdinLineReader {
    /// Reads one chunk from standard input into `r.core.buf`.
    pub(crate) fn fill(&mut self) -> Result<(), IoError> {
        rt::io::compact_for_fill(&mut self.core);
        let got: u64 = rt::sys::stdio::read_in(&mut self.core.buf)?;
        if got == 0 {
            self.core.eof = true;
        };
        Ok(())
    }
}
