//! Buffered standard output and CSV field quoting.
use crate::fault::{Fault, Res, io};
use crate::parse::{Dialect, Kind, Record, unescape};
use crate::sys::check_open;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;

const FLUSH: usize = 1 << 16;

pub struct Out {
    pub buf: Vec<u8>,
    file: ManuallyDrop<File>,
}

impl Out {
    pub fn stdout() -> Out {
        Out {
            buf: Vec::with_capacity(2 * FLUSH),
            // SAFETY: the Rust runtime guarantees that descriptor 1 is open, and
            // `ManuallyDrop` keeps this handle from closing it.
            file: ManuallyDrop::new(unsafe { File::from_raw_fd(1) }),
        }
    }

    /// Output is only written in large pieces: a run that fails early prints
    /// nothing to standard output.
    #[inline]
    pub fn check(&mut self) -> Res<()> {
        if self.buf.len() >= FLUSH {
            self.flush()
        } else {
            Ok(())
        }
    }

    pub fn flush(&mut self) -> Res<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        match check_open(1).and_then(|()| self.file.write_all(&self.buf)) {
            Ok(()) => self.buf.clear(),
            Err(e) if e.kind() == ErrorKind::BrokenPipe => return Err(Fault::Closed),
            Err(e) => return Err(io("<stdout>")(e)),
        }
        Ok(())
    }
}

/// Appends `s`; much cheaper than `extend_from_slice` for the short runs that
/// CSV is made of, because short copies have a fixed size.
#[inline(always)]
pub fn push(out: &mut Vec<u8>, s: &[u8]) {
    let n = s.len();
    if n > 32 {
        return out.extend_from_slice(s);
    }
    out.reserve(32);
    let len = out.len();
    // SAFETY: 32 bytes were reserved and `n <= 32`. Each arm copies the first and
    // the last `k` bytes of `s` with `k <= n <= 2k`, so all accesses stay inside
    // `s` and the reserved space, and together they initialize `n` bytes. A
    // borrowed slice cannot overlap the vector's spare capacity.
    unsafe {
        let (from, to) = (s.as_ptr(), out.as_mut_ptr().add(len));
        macro_rules! ends {
            ($k:literal) => {{
                std::ptr::copy_nonoverlapping(from, to, $k);
                std::ptr::copy_nonoverlapping(from.add(n - $k), to.add(n - $k), $k);
            }};
        }
        match n {
            16.. => ends!(16),
            8.. => ends!(8),
            4.. => ends!(4),
            2.. => ends!(2),
            1 => *to = *from,
            0 => {}
        }
        out.set_len(len + n);
    }
}

fn has(s: &[u8], a: u8, b: u8, c: u8) -> bool {
    if s.len() < 16 {
        s.iter().any(|x| *x == a || *x == b || *x == c)
    } else {
        memchr::memchr3(a, b, c, s).is_some()
    }
}

/// Writes fields of one input dialect in an output dialect.
pub struct Writer {
    input: Dialect,
    delim: u8,
    quote: u8,
    /// A first field starting with this byte must be quoted to survive.
    comment: Option<u8>,
    /// The input may contain the output delimiter outside of quotes.
    clash: bool,
    scratch: Vec<u8>,
}

impl Writer {
    pub fn same(d: Dialect, comment: Option<u8>) -> Writer {
        Writer::new(d, d.delim, d.quote, comment)
    }

    pub fn tsv(d: Dialect, comment: Option<u8>) -> Writer {
        Writer::new(d, b'\t', b'"', comment)
    }

    fn new(input: Dialect, delim: u8, quote: u8, comment: Option<u8>) -> Writer {
        Writer {
            input,
            delim,
            quote,
            comment,
            clash: false,
            scratch: vec![],
        }
    }

    /// Looks ahead at the next piece of input.
    pub fn begin(&mut self, data: &[u8]) {
        self.clash = self.delim != self.input.delim && memchr::memchr(self.delim, data).is_some();
    }

    fn wrap(&self, out: &mut Vec<u8>, s: &[u8]) {
        out.push(self.quote);
        push(out, s);
        out.push(self.quote);
    }

    fn quoted(&self, out: &mut Vec<u8>, s: &[u8]) {
        out.push(self.quote);
        for part in s.split_inclusive(|b| *b == self.quote) {
            push(out, part);
            if part.last() == Some(&self.quote) {
                out.push(self.quote);
            }
        }
        out.push(self.quote);
    }

    /// Writes field `i` of `r` as output column `col`.
    #[inline]
    pub fn field(&mut self, out: &mut Vec<u8>, col: usize, r: &impl Record, i: usize) {
        let (s, kind) = r.field(i);
        let guard = col == 0 && self.comment.is_some() && s.first() == self.comment.as_ref();
        let q = self.quote;
        if self.input.quote != q {
            let mut scratch = std::mem::take(&mut self.scratch);
            let s = if kind == Kind::Escaped {
                unescape(s, self.input.quote, &mut scratch);
                &scratch
            } else {
                s
            };
            if guard || has(s, self.delim, q, q) || has(s, b'\n', b'\r', b'\r') {
                self.quoted(out, s);
            } else {
                push(out, s);
            }
            self.scratch = scratch;
            return;
        }
        match kind {
            Kind::Escaped => self.wrap(out, s),
            Kind::Quoted => {
                let check = r.special() || self.clash;
                if guard || check && has(s, self.delim, b'\n', b'\r') {
                    self.wrap(out, s);
                } else {
                    push(out, s);
                }
            }
            Kind::Plain => {
                let quotes = self.clash && has(s, self.delim, self.delim, self.delim)
                    || r.irregular() && !self.input.strict && has(s, q, q, q);
                if guard || quotes {
                    self.quoted(out, s);
                } else {
                    push(out, s);
                }
            }
        }
    }

    /// `""` keeps a single empty field distinct from a blank line.
    pub fn empty(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[self.quote, self.quote, b'\n']);
    }

    pub fn row(&mut self, out: &mut Vec<u8>, r: &impl Record) {
        let same = self.delim == self.input.delim;
        if same && !r.quotes() {
            push(out, r.raw());
            out.push(b'\n');
            return;
        }
        if r.len() == 1 && r.field(0).0.is_empty() {
            return self.empty(out);
        }
        for i in 0..r.len() {
            if i > 0 {
                out.push(self.delim);
            }
            self.field(out, i, r, i);
        }
        out.push(b'\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_appends_every_length() {
        let source: Vec<u8> = (0..80).collect();
        for n in 0..=source.len() {
            let mut out = Vec::from(*b"head");
            out.shrink_to_fit();
            push(&mut out, &source[..n]);
            assert_eq!(out, [b"head", &source[..n]].concat());
        }
    }
}
