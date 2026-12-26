//! The standard streams. Unit tests replace them by buffers of the thread, like
//! the capture provider of Blood's tests.
use std::fs::File;
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;

/// Standard streams are borrowed: they must stay open when the handle drops.
pub fn standard(fd: i32) -> ManuallyDrop<File> {
    // SAFETY: the Rust runtime guarantees that descriptors 0..=2 are open, and
    // `ManuallyDrop` keeps this handle from closing them.
    ManuallyDrop::new(unsafe { File::from_raw_fd(fd) })
}

pub use streams::*;

#[cfg(not(test))]
mod streams {
    use super::standard;
    use std::io::{Read, Result, Write};

    pub fn read(buf: &mut [u8]) -> Result<usize> {
        standard(0).read(buf)
    }

    pub fn write(data: &[u8]) -> Result<()> {
        standard(1).write_all(data)
    }

    pub fn complain(msg: &[u8]) {
        // Nothing useful can be done when stderr itself fails.
        let _ = standard(2).write_all(msg);
    }
}

#[cfg(test)]
mod streams {
    use std::cell::RefCell;
    use std::io::{ErrorKind, Read, Result};

    #[derive(Default)]
    pub struct Capture {
        pub input: Vec<u8>,
        pub out: Vec<u8>,
        pub err: Vec<u8>,
        /// Whether writing to standard output fails with EPIPE.
        pub broken: bool,
    }

    thread_local!(static STREAMS: RefCell<Capture> = RefCell::default());

    /// Starts over with `capture`; returns what happened since the last call.
    pub fn replace(capture: Capture) -> Capture {
        STREAMS.replace(capture)
    }

    pub fn read(buf: &mut [u8]) -> Result<usize> {
        STREAMS.with_borrow_mut(|s| {
            let n = (&s.input[..]).read(buf)?;
            s.input.drain(..n);
            Ok(n)
        })
    }

    pub fn write(data: &[u8]) -> Result<()> {
        STREAMS.with_borrow_mut(|s| {
            if s.broken {
                return Err(ErrorKind::BrokenPipe.into());
            }
            s.out.extend_from_slice(data);
            Ok(())
        })
    }

    pub fn complain(msg: &[u8]) {
        STREAMS.with_borrow_mut(|s| s.err.extend_from_slice(msg));
    }
}
