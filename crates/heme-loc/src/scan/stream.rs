//! Reading a file in pieces of 256 KiB.
use super::{Counts, State, js, scan_chunk};
use crate::lang::Spec;
use crate::lang::flag::JS_REGEX;
use crate::sys;
use std::ffi::c_int;

/// The most that one read adds.
pub const READ_CHUNK: usize = 256 * 1024;
/// How far back the last end of a line is looked for.
const TAIL: usize = 4096;

/// What was read and not counted yet.
#[derive(Default)]
pub struct Buffer {
    data: Vec<u8>,
    /// The bytes before are counted.
    from: usize,
}

impl Buffer {
    pub fn view(&self) -> &[u8] {
        &self.data[self.from..]
    }
    pub fn clear(&mut self) {
        self.data.clear();
        self.from = 0;
    }
    pub fn len(&self) -> usize {
        self.data.len() - self.from
    }
    #[cfg(test)]
    pub fn with_capacity(n: usize) -> Buffer {
        Buffer {
            data: Vec::with_capacity(n),
            from: 0,
        }
    }
    #[cfg(test)]
    pub fn capacity(&self) -> usize {
        self.data.capacity()
    }
    #[cfg(test)]
    pub fn push(&mut self, more: &[u8]) {
        self.data.extend_from_slice(more);
    }
    fn consume(&mut self, n: usize) {
        self.from += n;
    }
    /// One read. Returns how much came.
    fn read(&mut self, fd: c_int, most: usize) -> Result<usize, i32> {
        if self.from > 0 {
            self.data.drain(..self.from);
            self.from = 0;
        }
        self.data.reserve_exact(most);
        sys::read(fd, &mut self.data, most)
    }
}

/// A file that is in memory as a whole. The files and bytes always count; `None` for a binary
/// file, which holds a NUL byte.
pub fn count_bytes(d: &[u8], mut spec: Spec) -> Option<Counts> {
    let mut counts = Counts {
        files: 1,
        bytes: d.len() as u64,
        ..Counts::default()
    };
    let d = without_mark(d);
    if spec.flags & JS_REGEX != 0 && !js::needs_grammar(d) {
        spec.flags &= !JS_REGEX;
    }
    scan_chunk(d, spec, &mut State::new(), &mut counts, false)?;
    Some(counts)
}

/// The text without a byte order mark.
fn without_mark(d: &[u8]) -> &[u8] {
    d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(d)
}

/// Counts what can be counted before more is read. `false` for a binary file.
pub fn step(buf: &mut Buffer, spec: Spec, st: &mut State, counts: &mut Counts) -> bool {
    let d = buf.view();
    let tail = d.len().saturating_sub(TAIL);
    let used = match memchr::memrchr(b'\n', &d[tail..]) {
        // Whole lines, unless something at the end of the last one waits for what is here already.
        Some(nl) => {
            let to = tail + nl + 1;
            let saved = *st;
            match scan_chunk(&d[..to], spec, st, counts, true) {
                Some(0) if to < d.len() => {
                    *st = saved;
                    scan_chunk(d, spec, st, counts, true)
                }
                used => used,
            }
        }
        None if d.len() >= READ_CHUNK => scan_chunk(d, spec, st, counts, true),
        None => Some(0),
    };
    let Some(used) = used else {
        return false;
    };
    buf.consume(used);
    true
}

/// Counts the rest of the file.
pub fn finish(buf: &Buffer, spec: Spec, st: &mut State, mut counts: Counts) -> Option<Counts> {
    scan_chunk(buf.view(), spec, st, &mut counts, false)?;
    Some(counts)
}

/// Counts an open file. If `size` is known and the first read returns as much, that was all.
pub fn count_fd(
    fd: c_int,
    spec: Spec,
    buf: &mut Buffer,
    size: Option<usize>,
) -> Result<Option<Counts>, i32> {
    buf.clear();
    let first = buf.read(fd, READ_CHUNK)?;
    let all = first == 0
        || first < READ_CHUNK && (size == Some(first) || buf.read(fd, READ_CHUNK - first)? == 0);
    if all {
        return Ok(count_bytes(buf.view(), spec));
    }
    count_rest(fd, spec, buf)
}

/// Goes on with a file whose first bytes are in `buf`.
pub fn count_rest(fd: c_int, spec: Spec, buf: &mut Buffer) -> Result<Option<Counts>, i32> {
    let mut counts = Counts {
        files: 1,
        bytes: buf.len() as u64,
        ..Counts::default()
    };
    while buf.len() < 3 {
        let more = buf.read(fd, READ_CHUNK)?;
        if more == 0 {
            break;
        }
        counts.bytes += more as u64;
    }
    buf.consume(buf.len() - without_mark(buf.view()).len());
    let mut st = State::new();
    loop {
        if !step(buf, spec, &mut st, &mut counts) {
            return Ok(None);
        }
        let more = buf.read(fd, READ_CHUNK)?;
        if more == 0 {
            return Ok(finish(buf, spec, &mut st, counts));
        }
        counts.bytes += more as u64;
    }
}
