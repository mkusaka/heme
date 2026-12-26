//! Buffered standard output, and writing fields in an output dialect.
use crate::fault::{Fault, Res, io};
use crate::host::Host;
use heme_csv::{self as csv, FieldSpan, Options, Quoting};
use std::io::ErrorKind;

/// Output is written in pieces of at least this size, so that a run that fails
/// early prints nothing.
pub const FLUSH: usize = 1 << 16;
/// Room for one piece and the records that overshoot it.
pub const CAP: usize = FLUSH + (1 << 13);

/// `buf` stays as long as it ever was; `len` bytes of it are in use. Writing
/// never has to fill memory first.
#[derive(Default)]
pub struct Out {
    pub buf: Vec<u8>,
    pub len: usize,
    /// A first field that starts with this byte needs quotes to survive.
    pub comment: Option<u8>,
}

impl Out {
    pub fn new(comment: Option<u8>) -> Out {
        Out {
            comment,
            ..Out::default()
        }
    }

    #[inline]
    pub fn view(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    /// Makes room for `extra` more bytes.
    #[inline(always)]
    pub fn ensure(&mut self, extra: usize) {
        if self.buf.len() - self.len < extra {
            self.grow(extra);
        }
    }

    #[cold]
    fn grow(&mut self, extra: usize) {
        let need = self.len + extra;
        let len = (2 * self.buf.len()).max(need + 512);
        self.buf.resize(len, 0);
    }

    /// The next `n` bytes, which count as written.
    #[inline(always)]
    pub fn take(&mut self, n: usize) -> &mut [u8] {
        self.ensure(n);
        let from = self.len;
        self.len += n;
        &mut self.buf[from..from + n]
    }

    #[inline(always)]
    pub fn push(&mut self, b: u8) {
        self.take(1)[0] = b;
    }

    #[inline(always)]
    pub fn append(&mut self, s: &[u8]) {
        copy_to(self.take(s.len()), s);
    }

    /// Writes `s` behind the separator `b`.
    #[inline(always)]
    pub fn append_after(&mut self, b: u8, s: &[u8]) {
        let (first, rest) = self.take(s.len() + 1).split_at_mut(1);
        first[0] = b;
        copy_to(rest, s);
    }

    /// Writes `s` between two `q`s.
    #[inline(always)]
    pub fn wrap(&mut self, s: &[u8], q: u8) {
        let to = self.take(s.len() + 2);
        to[0] = q;
        to[s.len() + 1] = q;
        copy_to(&mut to[1..=s.len()], s);
    }

    pub fn flush(&mut self, host: &mut dyn Host) -> Res<()> {
        if self.len > 0 {
            write(host, &self.buf[..self.len])?;
            self.len = 0;
        }
        Ok(())
    }

    #[inline]
    pub fn check(&mut self, host: &mut dyn Host) -> Res<()> {
        if self.len >= FLUSH {
            self.flush(host)
        } else {
            Ok(())
        }
    }
}

pub fn write(host: &mut dyn Host, bytes: &[u8]) -> Res<()> {
    host.write_out(bytes).map_err(|e| match e.kind() {
        ErrorKind::BrokenPipe => Fault::Closed,
        _ => io("<stdout>")(e),
    })
}

/// Copies `s` to `to`, which has the same length. Short copies have a fixed
/// size: the first and the last bytes, which may overlap.
#[inline(always)]
pub fn copy_to(to: &mut [u8], s: &[u8]) {
    let n = s.len();
    let to = &mut to[..n];
    macro_rules! ends {
        ($k:literal) => {{
            to[..$k].copy_from_slice(&s[..$k]);
            to[n - $k..].copy_from_slice(&s[n - $k..]);
        }};
    }
    match n {
        0 => {}
        1 => to[0] = s[0],
        2..4 => ends!(2),
        4..8 => ends!(4),
        8..16 => ends!(8),
        16..=32 => ends!(16),
        _ => to.copy_from_slice(s),
    }
}

/// Copies `s` to `to[at..]` and returns the end.
#[inline(always)]
pub fn copy_into(to: &mut [u8], at: usize, s: &[u8]) -> usize {
    copy_to(&mut to[at..at + s.len()], s);
    at + s.len()
}

/// Whether `s` contains one of three bytes, some of which may be the same.
#[inline(always)]
pub fn has_any(s: &[u8], a: u8, b: u8, c: u8) -> bool {
    if s.len() < 32 {
        return s.iter().any(|x| *x == a || *x == b || *x == c);
    }
    if a == b && b == c {
        memchr::memchr(a, s).is_some()
    } else {
        memchr::memchr3(a, b, c, s).is_some()
    }
}

/// Whether `field` in column `col` would start a comment without quotes.
#[inline(always)]
pub fn needs_guard(comment: Option<u8>, col: usize, field: &[u8]) -> bool {
    comment.is_some() && col == 0 && field.first() == comment.as_ref()
}

/// Whether a plain input field needs quotes in the output, whose quote byte is
/// the same.
#[inline]
pub fn plain_needs_quotes(field: &[u8], input: &Options, output: &Options) -> bool {
    let (d, q) = (output.delimiter, output.quote);
    match (d == input.delimiter, input.strict_quotes) {
        (true, true) => false,
        (true, false) => has_any(field, q, q, q),
        (false, true) => has_any(field, d, d, d),
        (false, false) => has_any(field, d, q, q),
    }
}

/// Writes `field` in quotes, doubling the ones inside.
pub fn write_quoted(out: &mut Out, field: &[u8], q: u8) {
    out.push(q);
    for part in field.split_inclusive(|b| *b == q) {
        out.append(part);
        if part.last() == Some(&q) {
            out.push(q);
        }
    }
    out.push(q);
}

/// Writes output field `col`. `field` is decoded if the quote bytes differ, and
/// raw otherwise.
pub fn write_field(
    out: &mut Out,
    col: usize,
    field: &[u8],
    quoting: Quoting,
    input: &Options,
    output: &Options,
) {
    let (d, q) = (output.delimiter, output.quote);
    let guard = needs_guard(out.comment, col, field);
    if input.quote != q {
        if guard || csv::needs_quotes(field, output) {
            write_quoted(out, field, q);
        } else {
            out.append(field);
        }
        return;
    }
    match quoting {
        Quoting::Escaped => out.wrap(field, q),
        Quoting::Quoted if guard || has_any(field, d, b'\n', b'\r') => out.wrap(field, q),
        Quoting::Plain if guard || plain_needs_quotes(field, input, output) => {
            write_quoted(out, field, q);
        }
        _ => out.append(field),
    }
}

/// `""`, which a single empty field needs to differ from a blank line.
#[inline]
pub fn write_empty_row(out: &mut Out, q: u8) {
    out.append(&[q, q, b'\n']);
}

/// Writes a whole record in its own dialect.
pub fn write_row(out: &mut Out, data: &[u8], spans: &[FieldSpan], o: &Options) {
    if let [one] = spans
        && one.start == one.end
    {
        return write_empty_row(out, o.quote);
    }
    for (i, span) in spans.iter().enumerate() {
        if i > 0 {
            out.push(o.delimiter);
        }
        write_field(out, i, span.slice(data), span.quoting, o, o);
    }
    out.push(b'\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_copies_every_length() {
        let source: Vec<u8> = (0..80).collect();
        for n in 0..=source.len() {
            let mut out = Out::default();
            out.append(b"head");
            out.append(&source[..n]);
            assert_eq!(out.view(), [b"head", &source[..n]].concat());
        }
    }
}
