//! Translated from `std.io.FdLineReader`.
use crate::io::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// Closes the owned descriptor quietly (for `defer std.io.FdLineReader.close_quiet(move r)`).
    pub fn close_quiet(self) {
        let FdLineReader { core, fd, label } = self;
        let _ = core;
        let _ = label;
        rt::sys::close_quiet(fd);
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// Opens a linear reader taking ownership of `fd`. `label` names the stream in an I/O error that
    /// carries no path.
    pub fn new(fd: Fd, label: &str, opts: rt::io::Options) -> FdLineReader {
        FdLineReader {
            core: rt::io::line_buf_new(opts),
            fd,
            label: rt::owned(&label),
        }
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// The next line as raw bytes with no UTF-8 check, or `None` at end of input.
    pub fn next_line_bytes(&mut self) -> Result<Option<Vec<u8>>, rt::OneOf2<IoError, TooLong>> {
        match self.take_span()? {
            None => Ok(None),
            Some(pair) => {
                let (from, end): (u64, u64) = pair;
                Ok(Some((&self.core.buf[from as usize..end as usize]).to_vec()))
            }
        }
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// The 1-based number of the line [[std.io.FdLineReader.next_line]] returns next.
    pub fn line(&self) -> u64 {
        self.core.line
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// The next line as owned UTF-8 text, or `None` at end of input. Fails `Malformed` on invalid
    /// UTF-8 (having already consumed that line) and `TooLong` past `opts.max_line_bytes`.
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
impl FdLineReader {
    /// Consumes `r` and returns the owned [[std.os.Fd]] to the caller without closing it.
    pub fn into_fd(self) -> Fd {
        let FdLineReader { core, fd, label } = self;
        let _ = core;
        let _ = label;
        fd
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// Closes the owned descriptor through [[std.sys.Fs.close]] and consumes `r`.
    pub fn close(self) -> Result<(), IoError> {
        let FdLineReader { core, fd, label } = self;
        let _ = core;
        let _ = label;
        rt::sys::fs::close(fd)
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// Reads the next line body as raw bytes from a descriptor that must already be non-blocking,
    /// without polling, waiting, or consulting a clock. A read reporting `EAGAIN` returns `.NeedMore`
    /// with every partial byte and the scan position retained for the next call; `EINTR` is retried
    /// by the active [[std.sys.Fs]] layer. `.Eof` is reported once the stream ended and every line,
    /// including a final unterminated one, was returned; later calls keep returning `.Eof`.
    ///
    /// Ending follows [[std.io.FdLineReader.next_line_bytes]]: `\n` ends a line, one `\r` immediately
    /// before `\n` is dropped, a mid-line `\r` stays, and at EOF a final line without `\n` is still
    /// returned with one trailing `\r` dropped. Bytes after a returned line stay buffered, so
    /// successive calls yield every complete line one read delivered before reading again. Scanning
    /// resumes from the last scanned offset, so a line split across many reads is never rescanned
    /// from the start. A body longer than `max_line_bytes` fails [[std.io.TooLong]] and fails the
    /// reader closed: its buffer is dropped and every later call fails `TooLong` without I/O. Other
    /// read failures fail [[std.sys.IoError]] labelled with the reader's label.
    pub fn try_next_line_bytes(&mut self) -> Result<LineRead, rt::OneOf2<IoError, TooLong>> {
        Ok(loop {
            match rt::io::scan_step(&mut self.core).map_err(rt::OneOf2::B)? {
                rt::io::Step::Line { from, end } => {
                    break LineRead::Line((&self.core.buf[from as usize..end as usize]).to_vec());
                }
                rt::io::Step::Eof => break LineRead::Eof,
                rt::io::Step::NeedFill => match self.try_fill().map_err(rt::OneOf2::A)? {
                    Fill::Read => continue,
                    Fill::Eof => continue,
                    Fill::NeedMore => break LineRead::NeedMore,
                },
            }
        })
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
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
impl FdLineReader {
    /// Reads one chunk without waiting for readiness. `EAGAIN` leaves every partial byte buffered and
    /// reports `NeedMore`; zero bytes mark `Eof`. Other failures carry `r.label` when they name no path.
    pub(crate) fn try_fill(&mut self) -> Result<Fill, IoError> {
        rt::io::compact_for_fill(&mut self.core);
        let got: Option<u64> = match 'try_1: {
            Ok(Some(
                match {
                    let fd = self.fd;
                    rt::sys::fs::read_some(fd, &mut self.core.buf)
                } {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => {
                if matches!(e.kind, IoKind::WouldBlock) {
                    None
                } else {
                    return Err(e.with_path(&self.label));
                }
            }
        };
        match got {
            None => Ok(Fill::NeedMore),
            Some(n) => {
                if n == 0 {
                    self.core.eof = true;
                    Ok(Fill::Eof)
                } else {
                    Ok(Fill::Read)
                }
            }
        }
    }
}

// std/io.blood
#[cfg(test)]
impl FdLineReader {
    /// Reads one chunk from `r.fd` into `r.core.buf`, labelling path-less errors with `r.label`.
    pub(crate) fn fill(&mut self) -> Result<(), IoError> {
        rt::io::compact_for_fill(&mut self.core);
        let got: u64 = {
            let fd = self.fd;
            rt::sys::fs::read_some(fd, &mut self.core.buf)
        }
        .map_err(|e| e.with_path(&self.label))?;
        if got == 0 {
            self.core.eof = true;
        };
        Ok(())
    }
}
