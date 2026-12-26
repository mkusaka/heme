//! Buffered standard output and the error type of one search.
use crate::regex::backtrack::LimitExceeded;
use std::io::{self, Write};
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;

pub const CHUNK: usize = 65_536;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flush {
    /// Keep everything; the caller takes the buffer.
    Never,
    Full,
    /// After every rendered chunk.
    Eager,
}

pub struct Sink {
    pub buf: Vec<u8>,
    pub flush: Flush,
}

#[derive(Debug)]
pub enum Fail {
    /// Reading the file failed.
    Read(io::Error),
    /// A `-P` match spent its budget.
    Limit,
    Zip(&'static str),
    /// Standard output failed, which ends the run.
    Write(io::Error),
}

impl From<LimitExceeded> for Fail {
    fn from(_: LimitExceeded) -> Fail {
        Fail::Limit
    }
}

pub type Res<T> = Result<T, Fail>;

pub fn write_stdout(data: &[u8]) -> io::Result<()> {
    if crate::os::stdout_was_closed() {
        return Err(io::Error::from_raw_os_error(libc::EBADF));
    }
    // SAFETY: descriptor 1 belongs to the process for its whole life; ManuallyDrop keeps this
    // borrowed File from closing it.
    let mut f = ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(1) });
    f.write_all(data)
}

impl Sink {
    pub fn new(flush: Flush) -> Sink {
        Sink { buf: vec![], flush }
    }

    pub fn flush(&mut self) -> Res<()> {
        if !self.buf.is_empty() {
            write_stdout(&self.buf).map_err(Fail::Write)?;
            self.buf.clear();
        }
        Ok(())
    }

    /// Writes out what the flush policy asks for.
    pub fn tick(&mut self) -> Res<()> {
        match self.flush {
            Flush::Full if self.buf.len() >= CHUNK => self.flush(),
            Flush::Eager => self.flush(),
            _ => Ok(()),
        }
    }
}
